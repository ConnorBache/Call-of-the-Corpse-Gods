"""Prototype depth deck and weighted location lottery."""
from dataclasses import dataclass
from bisect import bisect_right
from collections import deque
from itertools import accumulate
from random import Random
from biome_lakes import BLOCKED
from stairs_generation import STAIR_APPROACHES,W,H
from sphinx_generation import STAT_RING_GAINS, normal_stat_ring_tier

POTS=('Healing','Energy','Incineration','Caustic Gas','Paralysis','Telepathy',
      'Levitation','Speed','Invisibility','Descent','Fire Immunity','Darkness',
      'Teleportation','Shattering','Confusing','Floods')
AMULETS=('Iceblast','Lightning','Firebolt','Poison','Blinking','Vanish',
         'Roots','Wall','Discord','Beckoning')
STATS=tuple(name for name,_ in STAT_RING_GAINS)
DROP_OK=(STAIR_APPROACHES-{'ice'})|{'floor'}
IMPASSABLE=BLOCKED|{'wall','tree','grate','wall vent'}

def deck(run_seed,depth):
    """Prototype item slate. Separate from placement and native loot tables."""
    r=Random(f'{run_seed}:{depth}:loot-deck')
    items=['Potion of Power']*r.randint(1,2)+['Potion of Magick']*r.randint(1,2)
    if depth<=10:items.append(r.choice(AMULETS)+' Amulet')
    band=(depth-1)//5
    guaranteed=5*band+Random(f'{run_seed}:{band}:guaranteed-stat-ring').randint(1,2)
    if depth==guaranteed:
        tier=normal_stat_ring_tier(depth,r)
        items.append(f'{r.choice(STATS)} Ring · tier {tier}')
    # A small regular-potion slate just for measuring and visualizing placement.
    items+=['Potion of '+r.choice(POTS) for _ in range(r.randint(1,2))]
    r.shuffle(items)
    return items

def key(p):return p[1]*W+p[0]
def point(i):return i%W,i//W

@dataclass
class Graph:
    edges:list
    doors:set
    cool_bits:list
    eligible:list
    up:int
@dataclass
class Search:
    steps:list
    doors:list
    passed:list
    back:list
    source:int
    start_bit:int
    cool_bits:list
    def cool(self,i):
        return (self.passed[i]&~(self.start_bit|self.cool_bits[i])).bit_count()
    def scores(self,i):
        return self.steps[i],self.doors[i],self.cool(i)
    def path(self,i):
        if self.steps[i]<0:return ()
        out=[i]
        while out[-1]!=self.source:out.append(self.back[out[-1]])
        return tuple(map(point,reversed(out)))

@dataclass(frozen=True)
class Draw:
    name:str
    where:tuple
    from_where:tuple
    weight:int
    total:int
    roll:int
    steps:int
    doors:int
    cool_rooms:int
    path:tuple

def graph_for(stairs):
    z=stairs.lighting.lake_floor; m=z.terrain
    f=m.floor; size=W*H
    tiles=[stairs.tile_at(point(i)) for i in range(size)]
    blocked=[t in IMPASSABLE for t in tiles]
    corner=[t in {'wall','tree','grate','wall vent'} for t in tiles]
    edges=[[] for _ in tiles]
    for i in range(size):
        if blocked[i]:continue
        x,y=point(i)
        for dx,dy in ((0,-1),(1,0),(0,1),(-1,0),(1,-1),(1,1),(-1,1),(-1,-1)):
            a,b=x+dx,y+dy
            if not (0<=a<W and 0<=b<H):continue
            j=b*W+a
            if blocked[j]:continue
            if dx and dy and (corner[y*W+a] or corner[b*W+x]):continue
            edges[i].append(j)
    cool=set(m.blank)|{i for feature in m.features for i in feature.rooms}
    bits=[0]*size
    for p,i in f.routes.owner.items():
        if i in cool:bits[key(p)]=1<<i
    bits[key(stairs.up.middle)]=bits[key(stairs.up.approach)]
    doors={key(p) for p in stairs.doors}
    occupied={key(t.at) for t in stairs.fixtures}|{key(p) for p in m.actors}|{key(p) for p in stairs.scripted_occupied}
    hallway={key(p) for p in f.owners}
    # A standing hazard, a transition, a door or a pre-identified fixture
    # never becomes loot ground; route traversal is a separate question.
    eligible=[i for i,t in enumerate(tiles) if t in DROP_OK and i not in doors and i not in occupied and i not in hallway]
    return Graph(edges,doors,bits,eligible,key(stairs.up.middle))

def search(g,source):
    n=len(g.edges)
    steps=[-1]*n; doors=[0]*n; passed=[0]*n; back=[-1]*n
    steps[source]=0
    queue=[source]
    start_bit=g.cool_bits[source]
    for i in queue:
        for j in g.edges[i]:
            if steps[j]>=0:continue
            steps[j]=steps[i]+1
            doors[j]=doors[i]+(j in g.doors)
            passed[j]=passed[i]|g.cool_bits[j]
            back[j]=i
            queue.append(j)
    return Search(steps,doors,passed,back,source,start_bit,g.cool_bits)

def place(g,items,seed,trace=False):
    rng=Random(seed)
    weights=[0]*len(g.edges)
    source=g.up
    original=search(g,source)
    pool=[i for i in g.eligible if original.steps[i]>0]
    if len(items)>len(pool):raise ValueError('not enough reachable safe item tiles')
    output=[]
    for n,name in enumerate(items):
        q=original if n==0 else search(g,source)
        for i in pool:
            if q.steps[i]<0:continue
            k,d,c=q.scores(i)
            weights[i]+=k+20*d+40*c
        cumulative=list(accumulate(weights[i] for i in pool))
        total=cumulative[-1]
        roll=rng.randrange(total)
        i=pool.pop(bisect_right(cumulative,roll))
        k,d,c=q.scores(i)
        output.append(Draw(name,point(i),point(source),weights[i],total,roll,k,d,c,q.path(i) if trace else ()))
        source=i
    return output
