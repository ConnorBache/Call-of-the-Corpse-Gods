"""Final geometry -> wall-mounted torches for the floor prototype."""
from dataclasses import dataclass
from random import Random
from math import hypot, ceil
from grow_partitions import W,H,nbr

TORCH_POWER=86
TORCH_FALLOFF=11
LAVA_GLOW=52
LAVA_FALLOFF=13

@dataclass(frozen=True)
class Subject:
    kind:str
    id:int
    tiles:frozenset
@dataclass(frozen=True)
class Fixture:
    kind:str
    at:tuple
    facing:tuple
    subject:Subject
    previous_light:float
    power:int=TORCH_POWER
    falloff:int=TORCH_FALLOFF
@dataclass
class Lighting:
    lake_floor:object
    rolls:dict
    skipped:dict
    fixtures:list
    light:dict

def hallways(floor):
    # One run between structural thresholds, corridor junctions or dead ends.
    cells=set(floor.owners)
    graph={p:tuple(q for q in nbr(p) if q in cells) for p in cells}
    fixed=set(floor.mouths)|{p for p,adj in graph.items() if len(adj)!=2}
    edges=set()
    result=[]
    for s in sorted(graph):
        if s not in fixed: continue
        for nxt in graph[s]:
            if (s,nxt) in edges:continue
            chain=[s,nxt]
            while chain[-1] not in fixed:
                prev,now=chain[-2:]
                chain.append(next(p for p in graph[now] if p!=prev))
            for a,b in zip(chain,chain[1:]):
                edges.add((a,b));edges.add((b,a))
            result.append(tuple(chain))
    assert len(edges)==sum(map(len,graph.values()))
    return result

def artificial_subjects(z):
    f=z.terrain.floor
    rooms=[Subject('room',i,frozenset(q.tiles)) for i,q in enumerate(f.rooms) if not q.natural]
    group_type={u.part:not u.natural for u in f.rooms}
    halls=[]
    for i,chain in enumerate(hallways(f)):
        interior=[p for p in chain if p not in f.mouths]
        tiles={p for p in interior if group_type[f.owners[p]]}
        if tiles: halls.append(Subject('hallway',i,frozenset(tiles)))
    return rooms+halls

def in_bounds(p): return 0<=p[0]<W and 0<=p[1]<H
def opaque(z,p): return z.tile_at(p) in {'wall','tree','brush'} or p in z.doors

def lit_ray(z,source,target):
    x,y=source
    tx,ty=target
    dx,dy=abs(tx-x),-abs(ty-y)
    sx,sy=(1 if tx>x else -1),(1 if ty>y else -1)
    err=dx+dy
    while (x,y)!=target:
        oldx,oldy=x,y
        d=2*err
        if d>=dy:
            err+=dy
            x+=sx
        if d<=dx:
            err+=dx
            y+=sy
        if x!=oldx and y!=oldy and opaque(z,(x,oldy)) and opaque(z,(oldx,y)):
            return False
        if (x,y)!=target and opaque(z,(x,y)):
            return False
    return True

def candidate_walls(z,subject,occupied):
    # Adjacent wall face only. A wall behind a tree or door cannot mount
    # a torch for that walked stretch, and a lake may have swept it away.
    walls={}
    for face in sorted(subject.tiles):
        if opaque(z,face) or z.tile_at(face) in {'grate','wall vent'}: continue
        for p in nbr(face):
            if in_bounds(p) and p not in occupied and z.tile_at(p)=='wall':
                walls.setdefault(p,[]).append(face)
    return walls

def add_light(z,f,light):
    sx,sy=f.at;radius=ceil(f.power/f.falloff)
    # The mount is on the wall; the flame emits from its open-facing side.
    fx,fy=f.facing
    for y in range(max(0,sy-radius),min(H,sy+radius+1)):
        for x in range(max(0,sx-radius),min(W,sx+radius+1)):
            p=x,y
            charge=f.power-f.falloff*hypot(x-sx,y-sy)
            if charge>0 and (p==f.at or lit_ray(z,(fx,fy),p)):
                light[p]=min(100,light[p]+charge)

def add_lava_glow(z,light):
    # Tile emission is not a fixture. Use the strongest nearby lava tile to
    # avoid multiplying a broad lake into uniform max brightness. Return
    # that contribution so the renderer can tint lava light separately.
    glow={}
    radius=ceil(LAVA_GLOW/LAVA_FALLOFF)
    for (sx,sy),tile in z.tiles.items():
        if tile!='lava':continue
        for y in range(max(0,sy-radius),min(H,sy+radius+1)):
            for x in range(max(0,sx-radius),min(W,sx+radius+1)):
                p=x,y
                power=LAVA_GLOW-LAVA_FALLOFF*hypot(x-sx,y-sy)
                if power>glow.get(p,0.) and lit_ray(z,(sx,sy),p):
                    glow[p]=power
    for p,power in glow.items():light[p]=min(100.,light[p]+power)
    return glow

def light_floor(z,ambient=None):
    f=z.terrain.floor
    roll=Random(f'{f.seed}:{f.depth}:torch-roll')
    tie=Random(f'{f.seed}:{f.depth}:torch-positions')
    subjects=artificial_subjects(z)
    rolls={s:roll.random()<.5 for s in subjects}
    light={(x,y):0. for y in range(H) for x in range(W)}
    if ambient:
        for p,v in ambient.items():
            if p in light: light[p]=v
    add_lava_glow(z,light)
    fixtures=[];skipped={};occupied=set()
    for s,yes in rolls.items():
        if not yes:continue
        walls=candidate_walls(z,s,occupied)
        if not walls:
            skipped[s]='no surviving wall'
            continue
        low=min(light[p] for p in walls)
        p=tie.choice(sorted(p for p in walls if light[p]==low))
        q=tie.choice(walls[p])
        fixture=Fixture('torch',p,q,s,low)
        fixtures.append(fixture);occupied.add(p)
        add_light(z,fixture,light)
    return Lighting(z,rolls,skipped,fixtures,light)
