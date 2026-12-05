"""Scripted objective markers for the rooms-first prototype."""
from dataclasses import dataclass
from biome_terrain import APOLLYONIC
from grow_partitions import l1
from loot_lottery import graph_for, key, search

OBJECTIVES={20:('flesh-administrator','Flesh Administrator'),
            30:('pearl-of-the-flesh','Pearl of the Flesh')}

@dataclass(frozen=True)
class Objective:
    kind:str
    label:str
    at:tuple
    room:int
    part:int=0

class ObjectivePlacementError(ValueError):pass

def place_apollyon_objective(stairs):
    m=stairs.lighting.lake_floor.terrain
    f=m.floor
    if f.depth not in OBJECTIVES:return None
    if f.biomes[0]!=APOLLYONIC:raise ObjectivePlacementError('first partition must be Apollyonic')
    graph=graph_for(stairs)
    reachable=search(graph,graph.up).steps
    eligible=set(graph.eligible)
    reserved={n.approach for n in (stairs.up,stairs.down) if n}
    candidates=[]
    for i,r in enumerate(f.rooms):
        if r.part!=0:continue
        free=[p for p in r.tiles-reserved if key(p) in eligible and reachable[key(p)]>0
              and stairs.tile_at(p)=='otherworldly stone']
        if not free:continue
        p=min(free,key=lambda point:(l1(point,r.center),point))
        candidates.append((len(free),reachable[key(p)],-i,p))
    if not candidates:raise ObjectivePlacementError('no dry objective tile in the first Apollyonic partition')
    _,_,i,p=max(candidates)
    kind,label=OBJECTIVES[f.depth]
    return Objective(kind,label,p,-i)
