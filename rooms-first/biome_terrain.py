"""Terrain for the rooms-first floor prototype. Not production game code."""
from collections import Counter
from functools import lru_cache
from dataclasses import dataclass
from heapq import heapify, heappop, heappush
from random import Random
from decimal import Decimal
from pathlib import Path
from json import loads
from grow_partitions import INTERIOR, generate, nbr, distances
from hallway_claims import claim_routes

# name, artificial, room ground, hallway ground, weights by depth band
CATALOG = [
    ('Dungeon', True, 'chiseled stone', 'chiseled stone', (32,16,8,3)),
    ('Cave', False, 'rocky earth', 'rocky earth', (24,16,8,3)),
    ('Early Flesh', False, 'flesh', 'flesh', (15,22,14,6)),
    ('Meadow', False, 'grass', 'grass', (17,10,4,1)),
    ('Forest', False, 'grass', 'grass', (15,14,6,2)),
    ('Archipelago', False, 'sand', 'shallow water', (5,13,12,7)),
    ('Mountain', False, 'uneven stone', 'uneven stone', (5,12,14,8)),
    ('Saidribee Nest', True, 'honeycomb', 'honeycomb', (0,4,10,6)),
    ('Corn Dimension', False, 'Extradimensional Space', 'Extradimensional Space', (0,2,8,11)),
    ('Icey Tundra', False, 'snow', 'snow', (0,5,10,8)),
    ('Hell', False, 'contorted flesh', 'contorted flesh', (0,0,9,18)),
    ('Belly of the Beast', False, 'stomach lining', 'tongue', (0,0,11,19)),
    ("R'lyeh", True, 'otherworldly stone', 'otherworldly stone', (0,0,5,13)),
    ('Apollyonic', False, 'otherworldly stone', 'otherworldly stone', (0,0,0,16)),
]
BIOME_IDS = ('dungeon','cave','early-flesh','meadow','forest','archipelago','mountain',
             'saidribee-nest','corn-dimension','icey-tundra','hell','belly-of-the-beast','rlyeh','apollyonic')
APOLLYONIC = BIOME_IDS.index("apollyonic")
CORN_DIMENSION = BIOME_IDS.index("corn-dimension")
CORN_MIN_DEPTH = 25
FORCED_FIRST_APOLLYON = {20,30}
ARCHIPELAGO = 5
FOREST = 4
DOORLESS = frozenset({ARCHIPELAGO, FOREST})
HALL_ICE = .18

def load_biome_odds(path):
    """Read the editor's exported percentage rows without altering stored choices."""
    doc=loads(Path(path).read_text(),parse_float=Decimal)
    if not isinstance(doc,dict) or doc.get('schema')!='cotcg.biome-odds/v1' or not isinstance(doc.get('depths'),dict):
        raise ValueError('Not a Corpse Gods biome-odds export')
    rows={}
    for k,row in doc['depths'].items():
        if k not in {str(d) for d in range(1,41)}:
            raise ValueError(f'Invalid floor {k}')
        if not isinstance(row,dict) or set(row)!=set(BIOME_IDS):
            raise ValueError(f'Floor {k} must assign all 14 biomes')
        weights=[row[b] for b in BIOME_IDS]
        if any(type(w) not in (int,Decimal) or not 0<=w<=100 for w in weights) or sum(weights)!=100:
            raise ValueError(f'Floor {k} needs percentages from 0 to 100 totaling 100%')
        rows[int(k)]=tuple(map(float,weights))
    return rows

@lru_cache(maxsize=1)
def authored_biome_odds():
    return load_biome_odds(Path(__file__).with_name('spawn-design') / 'corpse-gods-biome-odds.json')

def force_biomes(biomes,depth):
    biomes=list(biomes)
    if not biomes:raise ValueError('A floor needs at least one biome partition')
    if depth==40:return [APOLLYONIC]*len(biomes)
    if depth in FORCED_FIRST_APOLLYON:biomes[0]=APOLLYONIC
    return biomes

def biome_roll(seed, depth, biome_odds=None):
    if not 1<=depth<=40:raise ValueError('depth must be 1–40')
    k=Random(seed).randint(2,6)
    weights=(authored_biome_odds() if biome_odds is None else biome_odds).get(depth)
    if weights is None:weights=[b[4][min(3,(depth-1)//10)] for b in CATALOG]
    if depth==40:return [APOLLYONIC]*k
    if depth<CORN_MIN_DEPTH:
        weights=[0 if i==CORN_DIMENSION else w for i,w in enumerate(weights)]
        if not any(weights):
            raise ValueError(f'Floor {depth} needs a non-Corn biome with positive weight')
    picks=Random(f'{seed}:{depth}:biomes').choices(range(len(CATALOG)),weights,k=k)
    return force_biomes(picks,depth)

def automaton(cells, rng, p, threshold, passes, protected=()):
    # A live cell survives only when enough of its eight neighbours are live.
    # Dead cells stay dead; updates are simultaneous and scoped to this room.
    active = {q for q in sorted(set(cells)-set(protected)) if rng.random()<p}
    for _ in range(passes):
        active = {(x,y) for x,y in active
                  if sum((x+i,y+j) in active for i in (-1,0,1) for j in (-1,0,1)
                         if i or j)>=threshold}
    return active

def shallow_entrance(cells, threshold, inward):
    """Reserve the straight approach up to and including the first wide tile."""
    dx,dy = inward[0]-threshold[0], inward[1]-threshold[1]
    assert abs(dx)+abs(dy)==1
    approach=[]
    x,y=inward
    while (x,y) in cells:
        approach.append((x,y))
        if (x-dy,y+dx) in cells and (x+dy,y-dx) in cells:
            break
        x,y=x+dx,y+dy
    return tuple(approach)


def enclosed_water(cells, land, entrances=()):
    """Water with no orthogonal route to the shoreline or a protected entrance."""
    water = cells - land
    exterior = {p for p in water if any(q not in cells for q in nbr(p))}
    exterior.update(water.intersection(entrances))
    queue = list(exterior)
    for p in queue:
        for q in nbr(p):
            if q in water and q not in exterior:
                exterior.add(q)
                queue.append(q)
    return water - exterior


def mountain_repair(cells, chasms, terminals):
    """Exact minimum number of chasm tiles to restore; orthogonal only.

    A dry connected component needs only one representative door. The
    subset dynamic program joins terminal groups then propagates their
    optimal endpoint costs. A mask of restored tile IDs tracks a witness.
    """
    # A threshold leading straight into a hole must also be repaired.
    paid = set(terminals)&chasms
    chasms = chasms-paid
    dry=cells-chasms
    unseen=set(terminals)
    reps=[]
    while unseen:
        p=min(unseen)
        unseen.difference_update(distances(dry,p))
        reps.append(p)
    if len(reps)<=1: return paid
    coords=sorted(cells)
    ix={p:i for i,p in enumerate(coords)}
    adj=[[ix[q] for q in nbr(p) if q in ix] for p in coords]
    cost=[int(p in chasms) for p in coords]
    bits=[(1<<i) if c else 0 for i,c in enumerate(cost)]
    big=len(coords)+1
    n=1<<len(reps)
    dp=[None]*n
    for mask in range(1,n):
        dd=[big]*len(coords)
        bb=[0]*len(coords)
        if mask&(mask-1)==0:
            at=ix[reps[mask.bit_length()-1]]
            dd[at]=cost[at]; bb[at]=bits[at]
        else:
            a=(mask-1)&mask
            while a:
                b=mask^a
                if a<b:
                    da,ba=dp[a]; db,bc=dp[b]
                    for i,c in enumerate(cost):
                        val=da[i]+db[i]-c
                        if val<dd[i]: dd[i]=val; bb[i]=ba[i]|bc[i]
                a=(a-1)&mask
        todo=[(v,i) for i,v in enumerate(dd) if v<big]
        heapify(todo)
        while todo:
            v,i=heappop(todo)
            if v!=dd[i]: continue
            for j in adj[i]:
                val=v+cost[j]
                if val<dd[j]:
                    dd[j]=val; bb[j]=bb[i]|bits[j]; heappush(todo,(val,j))
        dp[mask]=dd,bb
    dd,bb=dp[-1]
    i=min(range(len(coords)),key=dd.__getitem__)
    assert dd[i]<big and bb[i].bit_count()==dd[i]
    return paid|{p for j,p in enumerate(coords) if bb[i]&(1<<j)}

@dataclass
class Floor:
    seed:int
    depth:int
    biomes:list
    rooms:list
    routes:object
    owners:dict
    fights:list
    terrain:dict
    doors:set
    mouths:dict
    restored:set
    raw_chasms:set
    trees:set

def build(seed,depth,biomes=None,*,fill_island_holes=True,biome_odds=None):
    if not 1<=depth<=40: raise ValueError('depth must be 1–40')
    # Explicit biome lists are fixture/debug layouts, never used by normal rolls.
    biomes=biome_roll(seed,depth,biome_odds) if biomes is None else force_biomes(biomes,depth)
    rooms,_,r,_,_=generate(seed,[not CATALOG[b][1] for b in biomes])
    owners,fights=claim_routes(rooms,r,seed)
    mouths={p:next(q for q in nbr(p) if q in r.owner) for p in r.doors}
    entrances=[set() for _ in rooms]
    for p,q in mouths.items():
        i=r.owner[q]
        room=rooms[i]
        if biomes[room.part]==ARCHIPELAGO:
            entrances[i].update(shallow_entrance(room.tiles,p,q))
        else:
            entrances[i].add(q)
    terrain={}
    restored=set(); raw_chasms=set()
    for i,room in enumerate(rooms):
        b=biomes[room.part]
        base=CATALOG[b][2]
        cells=room.tiles
        terrain.update(dict.fromkeys(cells,base))
        rng=Random(f'{seed}:{depth}:terrain-room:{i}')
        if b==5:
            land=automaton(cells,rng,.62,3,2,entrances[i])
            water=cells-land
            deep=automaton(water,rng,.66,3,2,entrances[i])
            terrain.update(dict.fromkeys(water,'shallow water'))
            terrain.update(dict.fromkeys(deep,'deep water'))
            if fill_island_holes:
                terrain.update(dict.fromkeys(enclosed_water(cells,land,entrances[i]),'sand'))
        elif b==6:
            chasm=automaton(cells,rng,.41,2,2)
            repairs=mountain_repair(cells,chasm,entrances[i])
            raw_chasms.update(chasm)
            restored.update(repairs)
            terrain.update(dict.fromkeys(chasm-repairs,'chasm'))
        elif b==9:
            ice=automaton(cells,rng,.52,3,2)
            terrain.update(dict.fromkeys(ice,'ice'))
    for p,g in owners.items():
        b=biomes[g]
        base=CATALOG[b][3]
        if b==9 and Random(f'{seed}:{depth}:hall-ice:{p}').random()<HALL_ICE:
            base='ice'
        terrain[p]=base
    trees=set()
    for room in rooms:
        if biomes[room.part]!=FOREST:
            continue
        radius=room.radius
        offsets=[(dx,dy) for dx in range(-radius,radius+1) for dy in range(-radius,radius+1)
                 if abs(dx)+abs(dy)<=radius]
        trees.update((x+dx,y+dy) for x,y in room.tiles for dx,dy in offsets)
    trees.intersection_update(INTERIOR)
    trees.difference_update(terrain)
    doors={p for p in r.doors if biomes[rooms[r.owner[mouths[p]]].part] not in DOORLESS}
    return Floor(seed,depth,biomes,rooms,r,owners,fights,terrain,doors,mouths,restored,raw_chasms,trees)
