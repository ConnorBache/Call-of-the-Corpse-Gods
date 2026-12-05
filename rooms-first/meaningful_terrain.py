"""Meaningful terrain pass for the standalone biome preview."""
from collections import defaultdict, deque
from dataclasses import dataclass, field
from random import Random
from json import loads
from pathlib import Path

from biome_terrain import ARCHIPELAGO, BIOME_IDS, build, shallow_entrance
from grow_partitions import INTERIOR, nbr, distances
from biome_control import Control, classify

CORPSE_FUNGUS = 'corpse fungus'
CORPSE_FUNGUS_ID = 'bastidion'
HABITATS = Path(__file__).with_name('spawn-design') / 'monster-biomes.json'

def corpse_fungus_biomes(path=HABITATS):
    rule=loads(path.read_text())['assignments'][CORPSE_FUNGUS_ID]
    return frozenset(rule['allow'])-set(rule.get('deny',()))

BASE_ELIGIBLE = (
    ('ground vent','wall vent'), ('river','chasm','ground vent'),
    ('mouth','teeth'), ('river','brush'), ('river','brush'), (),
    ('chasm',), (), ('portal','wrongspace','speed-up'), ('chasm',),
    ('portal','wrongspace','speed-up','hellfire river'),
    ('ground vent','mouth','teeth','acid river'),
    ('ground vent','wall vent','portal','wrongspace','speed-up','hellfire river'),
    ('portal','wrongspace','speed-up','hellfire river'),
)
def feature_options(fungus_biomes):
    return tuple(options + ((CORPSE_FUNGUS,) if name in fungus_biomes else ())
                 for name,options in zip(BIOME_IDS,BASE_ELIGIBLE,strict=True))

ELIGIBLE = feature_options(corpse_fungus_biomes())
HAZARDOUS = {'chasm','mouth','hellfire river','acid river'}
SAFE_BASE = {'chiseled stone','rocky earth','flesh','grass','sand','uneven stone',
   'honeycomb','Extradimensional Space','snow','ice','contorted flesh',
   'stomach lining','tongue','otherworldly stone'}
VENT_PERIOD = (10, 30)
VENT_RADIUS = (2, 4)  # provisional, editable; Connor set period limits only
WRONG_BIOMES = {i for i,opts in enumerate(ELIGIBLE) if 'wrongspace' in opts}

def add(p,d): return p[0]+d[0],p[1]+d[1]
def sub(p,q): return p[0]-q[0],p[1]-q[1]
def ring(ps): return {v for p in ps for v in nbr(p)}-ps
def disk(p,r=2):
    return {(p[0]+i,p[1]+j) for i in range(-r,r+1) for j in range(-r,r+1)
            if i*i+j*j<=r*r}

@dataclass
class Feature:
    kind:str
    rooms:tuple
    tiles:dict
    anchor:tuple
    data:dict=field(default_factory=dict)

@dataclass
class Terrain:
    floor:object
    features:list
    goal:list
    blank:set
    graph:list
    kept_free:set
    removed_doors:set=field(default_factory=set)
    paint:dict=field(default_factory=dict)
    extra_part:dict=field(default_factory=dict)
    actors:dict=field(default_factory=dict)  # position -> roster ID; never replaces the base tile
    control:Control|None=None
    milestone:Feature|None=None
    milestone_failure:str|None=None

    def install(self,f):
        self.features.append(f)
        self.paint.update(f.tiles)
        if actor:=f.data.get("actor"):
            self.actors[f.anchor]=actor
        if f.kind=='speed-up':
            self.removed_doors.update(f.data['doors'])
        part=self.floor.rooms[f.rooms[0]].part
        self.extra_part.update({p:part for p in f.tiles if p not in self.floor.terrain})

def geometry(f):
    hall=set(f.owners)
    rooms_at={p:f.routes.owner[q] for p,q in f.mouths.items()}
    by_room=defaultdict(set)
    for p,i in rooms_at.items():
        by_room[i].add(p)
    graph=[set() for _ in f.rooms]
    chains=defaultdict(list)
    for p,i in sorted(rooms_at.items()):
        queue=deque(q for q in nbr(p) if q in hall and q not in rooms_at)
        seen={p}|set(queue)
        while queue:
            q=queue.popleft()
            if q in rooms_at:
                j=rooms_at[q]
                if j!=i: graph[i].add(j)
                continue
            for z in nbr(q):
                if z in hall and z not in seen:
                    seen.add(z)
                    queue.append(z)
        # A hallway is an uninterrupted run between doors or junctions.
        for first in (q for q in nbr(p) if q in hall):
            path=[p,first]
            while path[-1] not in rooms_at:
                nexts=[q for q in nbr(path[-1]) if q in hall and q!=path[-2]]
                if len(nexts)!=1: break
                path.append(nexts[0])
            if len(path)>=2 and path[-1]!=p:
                chains[i].append(tuple(path))
    return graph,by_room,chains

def spread(seed,allowed,chance,generations,rng):
    # Newly grown cells have one chance to spread from their frontier.
    grown=set(seed)
    frontier=set(seed)
    for _ in range(generations):
        frontier={p for p in sorted(ring(frontier)&allowed-grown) if rng.random()<chance}
        if not frontier: break
        grown|=frontier
    return grown

def mouth_enter(feature,turn,flying=False):
    if flying or turn<feature.data.get('closed_until',0): return False
    feature.data['closed_until']=turn+100
    return True

def vent_pulses(feature,turn):
    return turn>=feature.data['first_pulse'] and (turn-feature.data['first_pulse'])%feature.data['period']==0

def river_geometry(f,i,free,forbidden,rng):
    room=f.rooms[i]
    cells=room.tiles
    x0,x1=min(x for x,y in cells),max(x for x,y in cells)
    y0,y1=min(y for x,y in cells),max(y for x,y in cells)
    axes=[(1,0)] if x1-x0>y1-y0 else [(0,1)] if y1-y0>x1-x0 else [(1,0),(0,1)]
    if max(x1-x0,y1-y0)<6: return
    open_other=set(f.routes.owner)-cells
    rock=(INTERIOR-set(f.terrain)-f.routes.sides-f.trees)-ring(open_other)
    # Permit digging through room walls, never beyond the perpendicular room bounds.
    permitted=(rock|free|f.routes.halls)-forbidden
    clipped=None
    for _ in range(24):
        u=rng.choice(axes)
        v=(-u[1],u[0])
        proj=lambda p:p[0]*u[0]+p[1]*u[1]
        side=lambda p:p[0]*v[0]+p[1]*v[1]
        lo,hi=min(map(proj,cells)),max(map(proj,cells))
        lv,hv=min(map(side,cells))-2,max(map(side,cells))+2
        starts=sorted(p for p in free if proj(p)==lo and add(p,u) in permitted)
        if not starts: continue
        p=rng.choice(starts)
        trace=[p,add(p,u)]
        lateral=0
        while proj(trace[-1])<hi:
            p=trace[-1]
            if rng.getrandbits(1):
                if not lateral: lateral=rng.choice((-1,1))
                d=(lateral*v[0],lateral*v[1])
            else:
                lateral=0
                d=u
            n=add(p,d)
            # Stop at a conflict with an open non-hall tile or protected feature.
            if n in forbidden or n in open_other or n in trace: break
            if not lv<=side(n)<=hv:
                break
            if n not in permitted: break
            trace.append(n)
            if n in f.routes.halls: break
        advance=proj(trace[-1])-lo
        if proj(trace[-1])==hi and len(trace)>=5:
            return trace
        if len(trace)>=5 and advance>=4 and (clipped is None or advance>clipped[0]):
            clipped=advance,trace
    return clipped[1] if clipped else None

def decorate(f, *, wrongspace_chance=.50, fungus_biomes=None, milestone_enabled=True):
    options_by_biome=ELIGIBLE if fungus_biomes is None else feature_options(fungus_biomes)
    rng=Random(f'{f.seed}:{f.depth}:meaningful-terrain')
    graph,by_room,chains=geometry(f)
    targets=[rng.randint(1,2) for _ in f.biomes]
    fixed=set(f.routes.doors)|{q for p in f.routes.doors for q in f.routes.doors[p]}
    for p,q in f.mouths.items():
        i=f.routes.owner[q]
        fixed.add(q)
        if f.biomes[f.rooms[i].part]==ARCHIPELAGO:
            fixed.update(shallow_entrance(f.rooms[i].tiles,p,q))
    out=Terrain(f,[],targets,set(),graph,fixed)
    used=set(); count=[0]*len(targets)
    groups=[[i for i,u in enumerate(f.rooms) if u.part==g] for g in range(len(targets))]
    room_biome=lambda i:f.biomes[f.rooms[i].part]

    def can_mark(*ids):
        proposed=used|set(ids)
        return (not used.intersection(ids)
                and all(graph[i]-proposed for i in proposed))
    def vent_faces():
        return {z.data['face'] for z in out.features if z.kind=='wall vent'}
    def ground(i):
        taken=fixed|out.paint.keys()|out.actors.keys()|vent_faces()
        return {p for p in f.rooms[i].tiles if f.terrain[p] in SAFE_BASE and p not in taken}
    def keeps_exits(i,hazard,extra=()):
        mouths={f.mouths[p] for p in by_room[i]}
        if not mouths: return True
        legal={p for p in f.rooms[i].tiles if f.terrain[p]!='chasm'
               and out.paint.get(p) not in HAZARDOUS and p not in out.actors}
        legal=(legal|set(extra))-hazard
        return mouths<=legal and mouths<=distances(legal,min(mouths)).keys()
    def vent_clock(p):
        # Separate draws avoid changing the layout or which gas is selected.
        clock = Random(f'{f.seed}:{f.depth}:vent:{p}')
        period = clock.randint(*VENT_PERIOD)
        return dict(period=period, first_pulse=clock.randrange(1, period + 1),
                    radius=clock.randint(*VENT_RADIUS))
    def fixture(i,kind,portal_ok=None):
        room=f.rooms[i]
        free=ground(i)
        if not free: return
        foreign=(set(f.routes.owner)-room.tiles)|set(f.owners)
        carve=INTERIOR-set(f.terrain)-f.trees-fixed-out.paint.keys()-out.actors.keys()-ring(foreign)
        def new(tiles,p,**data):
            return Feature(kind,(i,),tiles,p,data)
        if kind==CORPSE_FUNGUS:
            candidates=sorted(p for p in free if keeps_exits(i,{p}))
            if candidates:
                p=rng.choice(candidates)
                return new({},p,actor=CORPSE_FUNGUS_ID)
        if kind=='ground vent':
            p=rng.choice(sorted(free))
            gas=rng.choice(('caustic','paralysis','flammable'));rng.randrange(12)  # retain existing geometry draws
            return new({p:'ground vent'},p,gas=gas,**vent_clock(p))
        if kind=='wall vent':
            rock=INTERIOR-set(f.terrain)-f.trees-fixed-out.paint.keys()
            candidates=[]
            for face in sorted(free):
                for grate in nbr(face):
                    vent=add(grate,sub(grate,face))
                    if grate in rock and vent in rock and set(nbr(grate))&set(f.terrain)=={face} and not set(nbr(vent))&set(f.terrain):
                        candidates.append((grate,vent,face))
            if candidates:
                p,v,face=rng.choice(candidates)
                gas=rng.choice(('caustic','paralysis','flammable'));rng.randrange(12)  # retain existing geometry draws
                return new({p:'grate',v:'wall vent'},v,grate=p,face=face,gas=gas,
                           blocks_walk=True,blocks_sight=False,blocks_gas=False,**vent_clock(v))
        if kind in ('teeth','mouth'):
            safe=free if kind=='teeth' else {p for p in free if keeps_exits(i,{p})}
            if safe:
                p=rng.choice(sorted(safe))
                return new({p:kind},p,**({'damage':3,'grounded_only':True} if kind=='teeth' else
                    {'closes_for':100,'closed_until':0,'path_avoids':False,'open_effect':'chasm'}))
        if kind=='chasm':
            pts=sorted(free); rng.shuffle(pts)
            for p in pts:
                ch=disk(p)
                rim=ring(ch)
                if ch<=free and rim<=free|carve and keeps_exits(i,ch):
                    return new({**dict.fromkeys(rim,'uneven stone'),**dict.fromkeys(ch,'chasm')},p)
        if kind=='brush':
            eligible={p for p in free if f.terrain[p]=='grass'}
            pts=sorted(p for p in eligible if disk(p)<=eligible)
            if pts:
                p=rng.choice(pts)
                brush=spread(disk(p),eligible,.50,5,rng)
                return new(dict.fromkeys(brush,'brush'),p,opaque=True,dark=True,flammable=True)
        if kind=='wrongspace':
            eligible={p for p in free}|{p for p,g in f.owners.items() if f.biomes[g] in WRONG_BIOMES
                        and p not in fixed and p not in out.paint}
            pts=sorted(p for p in free if disk(p)<=eligible)
            if pts:
                p=rng.choice(pts)
                area=spread(disk(p),eligible,wrongspace_chance,10,rng)
                order=sorted(area);rng.shuffle(order)
                return new(dict.fromkeys(area,'wrongspace'),p,destinations=dict(zip(order,order[1:]+order[:1])))
        if kind=='portal':
            options=[j for j,u in enumerate(f.rooms) if room_biome(j)!=room_biome(i)
                     and 'portal' in options_by_biome[room_biome(j)]
                     and (portal_ok(i,j) if portal_ok is not None
                          else count[u.part]<targets[u.part] and can_mark(i,j))
                     and ground(j)]
            if options:
                j=rng.choice(options)
                p,q=rng.choice(sorted(free)),rng.choice(sorted(ground(j)))
                return Feature(kind,(i,j),{p:'portal',q:'portal'},p,{'destinations':{p:q,q:p}})
        if kind=='speed-up':
            options=[chain for chain in chains[i] if not ((out.paint.keys()|out.actors.keys()|vent_faces()) & set(chain))
              and all(f.biomes[f.owners[p]]!=5 for p in chain)
              and all(f.biomes[f.rooms[f.routes.owner[f.mouths[p]]].part]!=5
                      for p in chain if p in f.mouths)]
            if options:
                chain=rng.choice(options)
                # The far junction ends this hallway and is kept shareable.
                strip=chain if chain[-1] in f.mouths else chain[:-1]
                if len(strip)<2: return
                return new(dict.fromkeys(strip,'speed-up'),strip[len(strip)//2],
                           chain=chain,doors=set(strip)&f.doors,
                           destinations={p:q for a,b in zip(strip[::2],strip[1::2])
                                         for p,q in ((a,b),(b,a))})
        if kind in ('river','hellfire river','acid river'):
            forbid=fixed|out.paint.keys()|out.actors.keys()|vent_faces()|{p for p in room.tiles if f.terrain[p]=='chasm'}
            for _ in range(4):
                path=river_geometry(f,i,free,forbid,rng)
                if not path: return
                river=set(path)
                if kind!='river' and not keeps_exits(i,river): continue
                bank_space=free|carve
                inner=ring(river)&bank_space
                outer=ring(river|inner)&bank_space
                wet={p for p in sorted(outer) if rng.random()<.5}
                for _ in range(3):
                    stream=river|inner|wet
                    wet={p for p in outer if sum(q in stream for q in nbr(p))>=3}
                core='deep water' if kind=='river' else kind
                flow={p:sub(q,p) for p,q in zip(path,path[1:])}
                flow[path[-1]]=flow[path[-2]]
                return new({**dict.fromkeys(inner|wet,'shallow water'),**dict.fromkeys(river,core)},
                           path[len(path)//2],path=tuple(path),inner=inner,outer=wet,flow=flow,water_current=kind=='river')
    # Interleave groups so an early eligible portal can use a destination's slot.
    order=list(range(len(groups)));rng.shuffle(order)
    def mark(i):
        used.add(i)
        count[f.rooms[i].part]+=1
    for turn in (0,1):
        for g in order:
            if count[g]>=targets[g] or any(f.rooms[i].part==g for i in out.blank):
                continue
            ids=[i for i in groups[g] if can_mark(i)]
            rng.shuffle(ids)
            found=None
            for i in ids:
                opts=list(options_by_biome[room_biome(i)])
                rng.shuffle(opts)
                for kind in opts:
                    found=fixture(i,kind)
                    if found: break
                if found: break
            if found:
                out.install(found)
                for i in found.rooms: mark(i)
            elif not count[g] and ids:
                out.blank.add(ids[0]); mark(ids[0])
    if milestone_enabled and f.depth%5==0:
        # Keep the normal per-partition budget and feature rolls independent.
        rng=Random(f'{f.seed}:{f.depth}:milestone-feature')
        actual=[0]*len(f.rooms)
        for z in out.features:
            for i in z.rooms: actual[i]+=1
        ids=list(range(len(f.rooms)));rng.shuffle(ids)
        def admits(rooms, stacking):
            proposed=used|set(rooms)
            return (all(actual[i]<=(1 if stacking else 0) for i in rooms)
                    and all(graph[i]-proposed for i in proposed))
        for stacking in (False,True):
            for i in ids:
                if not admits((i,),stacking) or (stacking and actual[i]==0):
                    continue
                opts=list(options_by_biome[room_biome(i)]);rng.shuffle(opts)
                for kind in opts:
                    feature=fixture(i,kind,lambda a,b:admits((a,b),stacking))
                    if feature is None: continue
                    # Multi-room features still count as a single bonus.
                    out.install(feature)
                    out.milestone=feature
                    out.blank.difference_update(feature.rooms)
                    break
                if out.milestone is not None: break
            if out.milestone is not None: break
        if out.milestone is None:
            out.milestone_failure='No additional non-overlapping eligible feature fits.'
    out.control=classify(out)
    return out
