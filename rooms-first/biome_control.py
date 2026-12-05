"""Final biome influence pass: closest open tile, by Manhattan distance."""
from collections import deque
from dataclasses import dataclass
from grow_partitions import W,H,nbr

@dataclass
class Control:
    seed_partition:dict
    nearest:dict
    distance:dict
    partition:dict
    biome:dict

def paint_nearest(seeds, partition_biome, width=W, height=H):
    """Walls have a result but do not act as sources or obstruct distance.

    Equal-distance sources are ordered top-to-bottom, then left-to-right.
    Each tile enters the queue exactly once.
    """
    nearest={}
    distance={}
    todo=deque()
    for y in range(height):
        for x in range(width):
            p=(x,y)
            if p in seeds:
                nearest[p]=p
                distance[p]=0
                todo.append(p)
    if not todo or len(todo)!=len(seeds):
        raise ValueError('expected at least one open tile and all sources in bounds')
    while todo:
        p=todo.popleft()
        for q in nbr(p):
            if 0<=q[0]<width and 0<=q[1]<height and q not in nearest:
                nearest[q]=nearest[p]
                distance[q]=distance[p]+1
                todo.append(q)
    part={p:seeds[source] for p,source in nearest.items()}
    return Control(dict(seeds),nearest,distance,part,{p:partition_biome[g] for p,g in part.items()})

def classify(terrain):
    floor=terrain.floor
    # These are geometric openings, not strictly walkable tiles: water,
    # exposed pits, and door thresholds still identify the surrounding biome.
    seeds={p:floor.rooms[i].part for p,i in floor.routes.owner.items()}
    seeds.update(floor.owners)
    for p,g in terrain.extra_part.items():
        if terrain.paint[p] not in {'grate','wall vent'}:
            seeds[p]=g
    for p in floor.trees:
        seeds.pop(p,None)
    return paint_nearest(seeds,floor.biomes)
