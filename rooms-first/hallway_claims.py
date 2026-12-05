"""Assign biome partitions to corridor tiles without changing map geometry."""
from collections import deque
from random import Random
from typing import NamedTuple

class Contest(NamedTuple):
    chain: tuple
    left: int
    right: int
    cut: int
    wins: int
    left_won: bool

def neighbors(p):
    x,y=p
    return ((x-1,y),(x,y-1),(x,y+1),(x+1,y))

def fight(tile_count, coin):
    """(Left tile count, wins by the opening victor, left opened)."""
    mid=tile_count//2
    if not tile_count: return 0,0,False
    left_won=coin()
    left=mid+1 if left_won else (tile_count-1)//2
    direction=1 if left_won else -1
    wins=1
    while 0<left<tile_count:
        if coin()!=left_won:
            break
        left+=direction
        wins+=1
    return left,wins,left_won

def hallway_ownership(halls, doorway_partitions, seed):
    """Return hallway/door tile ownership and an ordered contest log.

    Doors retain their room's partition. Assign junctions to their nearest
    door along the hallway graph (seeded tie breaks), then treat each run
    between doors/junctions independently. Same-part runs need no contest.
    """
    cells=set(halls)|doorway_partitions.keys()
    graph={p:tuple(q for q in neighbors(p) if q in cells) for p in cells}
    order=sorted(doorway_partitions)
    Random(f'{seed}:hall-junctions').shuffle(order)
    nearest=dict(doorway_partitions)
    queue=deque(order)
    while queue:
        p=queue.popleft()
        for q in graph[p]:
            if q not in nearest:
                nearest[q]=nearest[p]
                queue.append(q)
    if cells!=nearest.keys():
        raise ValueError("hallway network must connect to room doorways")

    fixed=set(doorway_partitions)|{p for p,q in graph.items() if len(q)!=2}
    owner={p:nearest[p] for p in fixed}
    seen=set()
    contests=[]
    for start in sorted(fixed):
        for nxt in graph[start]:
            if (start,nxt) in seen: continue
            seq=[start,nxt]
            while seq[-1] not in fixed:
                a,b=seq[-2:]
                seq.append(next(c for c in graph[b] if c!=a))
            for a,b in zip(seq,seq[1:]):
                seen.update(((a,b),(b,a)))
            a,b=seq[0],seq[-1]
            aligned=seq[1:-1]
            left,right=nearest[a],nearest[b]
            if aligned and left!=right:
                rng=Random(f'{seed}:hall-contest:{tuple(seq)}')
                cut,wins,left_won=fight(len(aligned),lambda:rng.getrandbits(1)==1)
                contests.append(Contest(tuple(seq),left,right,cut,wins,left_won))
            else:
                cut=len(aligned)
            for j,p in enumerate(aligned):
                owner[p]=left if j<cut else right
    assert owner.keys()==cells
    return owner,contests

def claim_routes(rooms,r,seed):
    door_parts={p:rooms[next(r.owner[q] for q in neighbors(p) if q in r.owner)].part for p in r.doors}
    return hallway_ownership(r.halls,door_parts,seed)
