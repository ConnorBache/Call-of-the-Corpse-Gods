"""Prototype ordinary encounter selection; no native game integration."""
from dataclasses import dataclass
from decimal import Decimal
from functools import lru_cache
from pathlib import Path
from random import Random
import json
import math
import os
import sys
import warnings

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import numpy as np
from scipy.optimize import Bounds, LinearConstraint, linear_sum_assignment, milp
from scipy.sparse import coo_matrix
from biome_terrain import BIOME_IDS
from grow_partitions import l1, nbr
from loot_lottery import DROP_OK, graph_for, key, search
from floor_budgets import floor_rule

HERE=Path(__file__).resolve().parent
BASE_CATALOG=HERE/'corpse-gods-hordes-with-dryads.json'
ACTIVE_CATALOG=HERE/'corpse-gods-hordes-active.json'
POINT_SCALE=Decimal('0.60')  # Horde Builder export stores raw points.
OPAQUE={'wall','tree','brush','wall vent'}
WATER={'deep water','shallow water'}
# Innate flight at birth, not castable flight (e.g. Dragons) or transformations.
FLYING=frozenset({'cave-bat','short-saidri','giant-beetle','phoenix','chimera'})
FLIGHT_ONLY={'chasm','mouth','teeth','ice'}
SPAWN_HAZARDS={'deep water','lava','acid','acid river','hellfire','hellfire river','brimstone',
               'ground vent','wrongspace','speed-up','brush','portal'} | FLIGHT_ONLY
SCRIPTED={'flesh-administrator','saidribee-queen','ahvamitt','sphinx'}
TIERS={'heavy':(1.5,2.,2.5),'average':(.75,1.,1.25),'light':(.375,.5,.625)}
GENERATED_PACK_LIMIT=6

def bounded_milp(**kwargs):
    if os.environ.get('COT_ROOMS_DETERMINISTIC')!='1':
        return milp(**kwargs,options={'time_limit':2.})
    # A packaged seed/replay must not change with CPU speed. Bound the
    # single-threaded search by processed nodes rather than elapsed time.
    with warnings.catch_warnings():
        warnings.filterwarnings('ignore',message=r'Unrecognized options detected:.*threads',category=RuntimeWarning)
        return milp(**kwargs,options={'node_limit':2000,'threads':1})

@dataclass(frozen=True)
class Pack:
    id:str
    name:str
    points:float
    blessings:int
    members:tuple
    biomes:frozenset
    wet:int
    dry:int
    generated_extra:int=0

@dataclass(frozen=True)
class Lair:
    room:int
    anchor:tuple
    reason:str

@dataclass(frozen=True)
class Plan:
    placements:tuple=()
    reason:str|None=None
    points:float=0.
    blessings:int=0
    count:int=0
    tier_match:str|None=None
    lair_match:str|None=None

def ordinary_species(kind):
    return kind not in SCRIPTED and not kind.startswith(('zillennia:','phantasmii-nightmare'))

@lru_cache
def load_packs(catalog=ACTIVE_CATALOG):
    rules=json.loads((HERE/'monster-biomes.json').read_text())['assignments']
    water=json.loads((HERE/'r52-recipes.json').read_text())['aquatic']
    raw=json.loads(catalog.read_text(),parse_float=Decimal)
    rewards=species_blessings(catalog)
    result=[]
    for h in raw['hordes']:
        m=tuple((x['id'],x['quantity']) for x in h['members'])
        if not m or h['monsterPoints'] is None or not all(ordinary_species(i) for i,_ in m):
            continue
        biomes=set(h.get('allowedBiomes',BIOME_IDS))
        for i,_ in m:
            biomes &= set(rules[i]['allow'])-set(rules[i]['deny'])
        if not biomes:continue
        wet=sum(n for i,n in m if i in water)
        # Use the value dropped, not the number of hearts or possible later boosts.
        blessings=sum(n*rewards[i] for i,n in m)
        if h['blessings']!=blessings:
            raise ValueError(f"Stale blessing total for {h['id']}")
        result.append(Pack(h['id'],h['name'],float(Decimal(h['monsterPoints'])/POINT_SCALE),blessings,
                           m,frozenset(biomes),wet,sum(n for _,n in m)-wet))
    return tuple(result)

@lru_cache
def species_blessings(catalog=ACTIVE_CATALOG):
    raw=json.loads(catalog.read_text())
    return {h['members'][0]['id']:h['blessings'] for h in raw['hordes'] if h.get('preset')=='solo'}

def tier_slots(depth,rng):
    n=6+depth//5
    def rounded_fifth():return n//5+(rng.randrange(5)<n%5)
    hi,lo=rounded_fifth(),rounded_fifth()
    return ('heavy',)*hi+('average',)*(n-hi-lo)+('light',)*lo

def visible(start,destination,opaque):
    """Integer tile-centre ray; two touching opaque corners block diagonals."""
    x,y=start
    u,v=destination
    ax,ay=abs(u-x),abs(v-y)
    sx=1 if u>x else -1
    sy=1 if v>y else -1
    i=j=0
    while i<ax or j<ay:
        a,b=(1+2*i)*ay,(1+2*j)*ax
        if a==b:
            if opaque((x+sx,y)) and opaque((x,y+sy)):return False
            x+=sx;y+=sy;i+=1;j+=1
        elif a<b:x+=sx;i+=1
        else:y+=sy;j+=1
        if (x,y)!=destination and opaque((x,y)):return False
    return True

def room_cells(stairs, loot, reserved=(), *, hidden_only=True, with_flight=False):
    z=stairs.lighting.lake_floor;m=z.terrain
    occupied={d.where for d in loot}|set(reserved)|set(m.actors)|{t.at for t in stairs.fixtures}|stairs.scripted_occupied
    occupied|={n.approach for n in (stairs.up,stairs.down) if n}
    opaque=lambda p:p in stairs.doors or stairs.tile_at(p) in OPAQUE
    hidden=lambda p:not visible(stairs.up.middle,p,opaque)
    cells={}
    for i,r in enumerate(m.floor.rooms):
        tiles=[p for p in sorted(r.tiles-occupied-stairs.doors) if not hidden_only or hidden(p)]
        ground=tuple(p for p in tiles if stairs.tile_at(p) in DROP_OK-WATER)
        water=tuple(p for p in tiles if stairs.tile_at(p) in WATER)
        air=tuple(p for p in tiles if stairs.tile_at(p) in FLIGHT_ONLY) if with_flight else ()
        if ground or water or air:cells[i]=(ground,water,air) if with_flight else (ground,water)
    return cells,hidden

def spawn_capacity(stairs, pools):
    ground,water,*air=pools
    shallow=sum(stairs.tile_at(p)=='shallow water' for p in water)
    # Ground and aquatic monsters share shallows. Flyers can use any of these
    # squares plus flight-only terrain, so the shared totals matter as well.
    shared=len(ground)+len(water)
    return len(ground)+shallow,len(water),shared,shared+sum(map(len,air))

def spawn_demand(pack):
    flyers=sum(n for species,n in pack.members if species in FLYING)
    ground=pack.dry-flyers
    return ground,pack.wet,ground+pack.wet,pack.dry+pack.wet

def spawn_pools(stairs, pools):
    ground,water,*air=pools
    water=set(water)
    shallows={p for p in water if stairs.tile_at(p)=='shallow water'}
    return set(ground)|shallows,water,set(ground)|water|set().union(*air)

def place_bodies(stairs,cells,hidden,lairs,choices,slots):
    aquatic=load_aquatic()
    by_room={}
    for idx,(lair,pack) in enumerate(zip(lairs,choices)):
        members=by_room.setdefault(lair.room,[])
        for species,quantity in pack.members:
            members.extend((idx,species,lair.anchor) for _ in range(quantity))
    bodies=[[] for _ in choices]
    for i,members in by_room.items():
        tiles=sorted(set().union(*cells[i]))
        ground,water,air=spawn_pools(stairs,cells[i])
        # For a chosen lineup minimize visible bodies before distance to lair.
        visibility_weight=(1+max(l1(anchor,p) for _,_,anchor in members for p in tiles))*len(members)
        visible_cost={p:0 if hidden(p) else visibility_weight for p in tiles}
        costs=np.array([[l1(anchor,p)+visible_cost[p] if p in (
            water if species in aquatic else air if species in FLYING else ground)
            else np.inf for p in tiles] for _,species,anchor in members])
        rows,cols=linear_sum_assignment(costs)
        assert len(rows)==len(members),'validated lineup must place every member'
        for row,col in zip(rows,cols):
            idx,species,_=members[row]
            bodies[idx].append((species,tiles[col]))
    return tuple((pack,lair,tag,tuple(group))
                 for pack,lair,tag,group in zip(choices,lairs,slots,bodies))

@lru_cache
def load_aquatic():
    return frozenset(json.loads((HERE/'r52-recipes.json').read_text())['aquatic'])

@lru_cache
def load_threat_rows():
    data=json.loads((HERE/'horde-threat-rows.json').read_text())
    return data['referencePlayerDpr'],data['rows']

def generated_price(members):
    player_dpr,rows=load_threat_rows()
    has_pilot=any(i=='hemogoblin-inventor' for i,_ in members)
    attacks=[]; effective_hp=0.
    for species,quantity in members:
        row=rows[species]
        dpr=row.get('pilotDpr',row['dpr']) if has_pilot else row['dpr']
        attacks.extend([dpr]*min(2,quantity))
        effective_hp+=row['effectiveHp']*quantity
    raw=sum(sorted(attacks,reverse=True)[:2])*effective_hp/player_dpr
    return math.floor(raw*100+.5)/100/float(POINT_SCALE)

@lru_cache(maxsize=12)
def _generated_deck(authored):
    solo={p.members[0][0]:p for p in authored if p.id.startswith('solo:')}
    known=load_threat_rows()[1]
    aquatic=load_aquatic()
    original={tuple(sorted(p.members)) for p in authored}
    by_members={}
    for seed in authored:
        start=tuple(sorted(seed.members))
        count=sum(q for _,q in start)
        if not 0<count<GENERATED_PACK_LIMIT or any(i not in solo or i not in known or
                    not ordinary_species(i) for i,_ in start):continue
        frontier={start}
        for extra in range(1,GENERATED_PACK_LIMIT-count+1):
            frontier={m[:j]+((i,q+1),)+m[j+1:] for m in frontier for j,(i,q) in enumerate(m)}
            for members in sorted(frontier-original):
                biomes,prior_extra=by_members.get(members,(frozenset(),extra))
                by_members[members]=(biomes|seed.biomes,min(extra,prior_extra))
    result=[]
    for members,(biomes,extra) in sorted(by_members.items()):
        qty=sum(n for _,n in members)
        wet=sum(n for i,n in members if i in aquatic)
        ident='+'.join(f'{i}*{n}' for i,n in members)
        name=' + '.join(f"{n} {solo[i].name.removeprefix('Solo: ')}" for i,n in members)
        blessings=sum(solo[i].blessings*n for i,n in members)
        result.append(Pack('generated:'+ident,name,generated_price(members),blessings,members,biomes,wet,qty-wet,extra))
    return tuple(result)

def generated_candidates(authored, rule, biomes):
    """Expand existing ordinary rosters without broadening habitat or budgets."""
    _,ph=rule['monster_points']
    _,bh=rule['blessings']
    return tuple(p for p in _generated_deck(tuple(authored))
                 if p.biomes & biomes and p.points<=float(ph)+1e-7 and p.blessings<=bh)

def ordered_lairs(stairs,loot,cells,hidden,count):
    f=stairs.lighting.lake_floor.terrain.floor
    graph=graph_for(stairs)
    treasure={}
    # No authored valuation yet: equal-valued treasures, ranked by stack count per room.
    for d in loot:
        i=f.routes.owner.get(d.where)
        if i in cells and hidden(d.where):treasure.setdefault(i,[]).append(d.where)
    reps={i:min(sum(pools,()),key=lambda p:(l1(p,f.rooms[i].center),p)) for i,pools in cells.items()}
    order=[]
    for i,tiles in sorted(treasure.items(),key=lambda v:(-len(v[1]),v[0])):
        p=min(sum(cells[i],()),key=lambda p:(min(l1(p,t) for t in tiles),p))
        order.append(Lair(i,p,'treasure'))
    seen={l.room for l in order}
    if not order and cells:
        steps=search(graph,key(stairs.up.middle)).steps
        i=max(cells,key=lambda i:(steps[key(reps[i])],-i))
        order.append(Lair(i,reps[i],'far from stairs'));seen.add(i)
    sums={i:0 for i in cells}
    for prior in order:
        steps=search(graph,key(prior.anchor)).steps
        for i,p in reps.items():sums[i]+=max(0,steps[key(p)])
    while len(order)<count and len(seen)<len(cells):
        i=max(cells.keys()-seen,key=lambda i:(sums[i],-i))
        order.append(Lair(i,reps[i],'farthest average'));seen.add(i)
        steps=search(graph,key(reps[i])).steps
        for other,p in reps.items():sums[other]+=max(0,steps[key(p)])
    if not order:return ()
    first=tuple(order)
    while len(order)<count:
        lair=first[len(order)%len(first)]
        order.append(Lair(lair.room,lair.anchor,'reuse'))
    return tuple(order[:count])

def solve(stairs, cells, lairs, slots, rule, rng, packs, *, strict=True, maximize_blessings=False):
    """Public fixed-lair solver for inspection and budget audits."""
    selected,reason=_solve(stairs,cells,lairs,slots,rule,rng,packs,
                           strict=strict,maximize_blessings=maximize_blessings)
    return ([p for _,p in selected] if selected is not None else None),reason

def _solve(stairs, cells, lairs, slots, rule, rng, packs, *, strict=True,
           maximize_blessings=False, alternatives=(), keep_treasure=False):
    n=len(slots)
    plo,phi=map(float,rule['monster_points']);blo,bhi=rule['blessings']
    average=(plo+phi)/(2*n)
    f=stairs.lighting.lake_floor.terrain.floor
    cols=[]
    room_ids={i:k for k,i in enumerate(sorted({l.room for l in (*lairs,*alternatives)}))}
    capacities={i:spawn_capacity(stairs,cells[i]) for i in room_ids}
    demands={p.id:spawn_demand(p) for p in packs}
    biomes={i:BIOME_IDS[f.biomes[f.rooms[i].part]] for i in room_ids}
    room_rank={l.room:i for i,l in enumerate(alternatives)}
    room_opts={i:[p for p in packs if biomes[i] in p.biomes and
                 all(a<=b for a,b in zip(demands[p.id],capacities[i]))] for i in room_ids}
    blessing_upper=0
    for index,(lair,tag) in enumerate(zip(lairs,slots)):
        lo,target,hi=TIERS[tag]
        if not strict:
            lo,hi={'heavy':(1.,float('inf')),'average':(0.,float('inf')),'light':(0.,1.)}[tag]
        candidates=(lair,) if not alternatives or (keep_treasure and lair.reason=='treasure') else alternatives
        opts=[(lair if other.room==lair.room else other,p) for other in candidates
              for p in room_opts[other.room] if lo*average<=p.points<=hi*average]
        if not opts:
            where=biomes[lair.room] if len(candidates)==1 else 'any candidate room'
            return None,f'{tag} slot {index+1}: no horde fits {where} and its point band'
        blessing_upper+=max(p.blessings for _,p in opts)
        for other,p in opts:
            room_cost=(3+room_rank[other.room]/len(alternatives)) if other.room!=lair.room else 0
            extra_cost=8*p.generated_extra**2
            cols.append((index,other,p,abs(p.points/average-target)+room_cost+extra_cost+rng.random()*1e-5))
    if blessing_upper<blo:
        return None,f'{blo} blessings required but these slots can give at most {blessing_upper}, even before enforcing the total point cap'
    # Joint binary choice by slot with per-room physical capacities and both budget ranges.
    rb=n+2
    lower=[1.]*n+[plo,blo]+[0.]*(4*len(room_ids))
    upper=[1.]*n+[phi,bhi]
    for i in room_ids:
        upper.extend(capacities[i])
    if alternatives:
        # One reward variable per room, earned only if at least one slot
        # uses it. Prefer distinct rooms over reusing a room when feasible.
        lower.extend([0.]*len(room_ids))
        upper.extend([np.inf]*len(room_ids))
    occupancy=rb+4*len(room_ids)
    rr=[];cc=[];data=[]
    for col,(idx,lair,p,_) in enumerate(cols):
        j=room_ids[lair.room]
        row=rb+j*4
        entries=[(idx,1),(n,p.points),(n+1,p.blessings)]
        entries.extend((row+k,v) for k,v in enumerate(demands[p.id]))
        if alternatives:entries.append((occupancy+j,1))
        for r,v in entries:rr.append(r);cc.append(col);data.append(v)
    objective=[-x[2].blessings if maximize_blessings else x[3] for x in cols]
    if alternatives:
        for j in room_ids.values():
            rr.append(occupancy+j);cc.append(len(cols)+j);data.append(-1)
        objective.extend([-20*n]*len(room_ids))
    matrix=coo_matrix((data,(rr,cc)),shape=(len(lower),len(objective))).tocsc()
    answer=bounded_milp(c=objective,integrality=np.ones(len(objective)),bounds=Bounds(0,1),
                        constraints=LinearConstraint(matrix,lower,upper))
    if answer.x is None:
        return None, ('no combination meets points, blessings, and terrain'
                      if answer.status==2 else 'search hit its limit without a valid plan')
    if maximize_blessings and answer.status != 0:
        return None,'search did not prove the maximum blessing payout'
    groups=[col for col,v in zip(cols,answer.x) if v>.5]
    if [i for i,_,_,_ in groups]!=list(range(n)):return None,'solver did not produce a full selection'
    chosen=[p for _,_,p,_ in groups]
    points=sum(p.points for p in chosen)
    if not (plo-1e-7<=points<=phi+1e-7 and blo<=sum(p.blessings for p in chosen)<=bhi):
        return None,'solver returned a selection outside the hard floor ranges'
    return [(l,p) for _,l,p,_ in groups],None

def populate(stairs, loot, *, scripted=(), packs=None, allow_generated=True):
    """scripted: iterable of (species ID, coordinate), preserved and uncharged."""
    floor=stairs.lighting.lake_floor.terrain.floor
    depth=floor.depth
    rule=floor_rule(depth)
    scripted=tuple(scripted)
    reserved=[p for _,p in scripted]
    rng=Random(f'{floor.seed}:{depth}:ordinary-hordes')
    if 'only_monsters' in rule:
        # An explicit floor override replaces ordinary rolls, not caller-owned scripts.
        cells,hidden=room_cells(stairs,loot,reserved,hidden_only=False)
        land=[(i,p) for i,(g,_) in cells.items() for p in g]
        if len(land)<5:return Plan(reason='floor 40 needs five dry spawn squares',count=5)
        land.sort(key=lambda pair:(hidden(pair[1]),l1(stairs.up.middle,pair[1]),pair[1]),reverse=True)
        return Plan(tuple(('dragon',p,'fixed floor 40') for _,p in land[:5]),
                    blessings=5*species_blessings()['dragon'],count=5)
    slots=tier_slots(depth,rng)
    cells,hidden=room_cells(stairs,loot,reserved,with_flight=True)
    lairs=ordered_lairs(stairs,loot,cells,hidden,len(slots)) if cells else ()
    catalog=load_packs() if packs is None else tuple(packs)
    reason='no spawn rooms out of sight of the up stairs'
    hidden_timeout=None
    for fallback,expand in ((False,False),(False,True),(True,False),(True,True)):
        if expand and not allow_generated:continue
        if fallback and not expand:
            if hidden_timeout:return Plan(reason=hidden_timeout,count=len(slots))
            all_cells,_=room_cells(stairs,loot,reserved,hidden_only=False,with_flight=True)
            # Only rooms where hazards eat into ordinary ground may gain
            # visible cells. Do not relax habitat, loot, stairs or budgets.
            eligible={i:all_cells[i] for i in all_cells
                      if any(stairs.tile_at(p) in SPAWN_HAZARDS for p in floor.rooms[i].tiles)
                      and all_cells[i]!=cells.get(i)}
            if not eligible:break
            cells=cells | eligible
            if not lairs:lairs=ordered_lairs(stairs,loot,cells,hidden,len(slots))
        if not lairs:continue
        if expand:
            biomes={BIOME_IDS[floor.biomes[floor.rooms[i].part]] for i in cells}
            generated=generated_candidates(catalog,rule,biomes)
            if not generated:continue
        candidates=catalog+generated if expand else catalog
        initial=tuple(lairs)
        ranked=None
        for phase in ('preferred','keep-treasure','any-room'):
            if phase!='preferred':
                if phase=='keep-treasure' and all(l.reason=='treasure' for l in initial):continue
                if phase=='any-room' and not any(l.reason=='treasure' for l in initial):break
                if ranked is None:ranked=ordered_lairs(stairs,loot,cells,hidden,len(cells))
                alt=ranked
                if len(alt)<=1:break
            else:alt=()
            for strict in (True,False):
                choices,reason=_solve(stairs,cells,initial,slots,rule,rng,candidates,strict=strict,
                                      alternatives=alt,keep_treasure=phase=='keep-treasure')
                if choices:
                    locations,packs_chosen=zip(*choices)
                    placed=place_bodies(stairs,cells,hidden,locations,packs_chosen,slots)
                    match='strict' if strict else 'closest'
                    return Plan(placed,points=sum(p.points for p in packs_chosen),
                                blessings=sum(p.blessings for p in packs_chosen),count=len(slots),
                                tier_match=match+('-visible' if fallback else ''),lair_match=phase)
        # A timeout is not proof that hidden placement failed.
        if not fallback and reason and 'search hit its limit' in reason:hidden_timeout=reason
    return Plan(reason=reason,count=len(slots))
