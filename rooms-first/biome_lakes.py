"""Lake placement and map-scale spiral current field for the floor prototype."""
from dataclasses import dataclass
from math import atan2, cos, hypot, pi, sin, tau
from random import Random
import numpy as np
from scipy.ndimage import convolve, distance_transform_cdt, find_objects, label
from grow_partitions import W,H,INTERIOR,nbr
from biome_terrain import CATALOG

LIQUIDS=(
    (),('water','chasm','lava'),('water','acid','chasm'),('water',),('water',),
    ('water',),('chasm',),('honey',),(),('chasm','ice'),
    ('brimstone','lava','hellfire','chasm'),('acid',),(),
    ('hellfire','lava','chasm','acid'),
)
CAPS=[(30-2*i,15-i) for i in range(6)]+[(20,10)]*4
ORTHO=np.array([[0,1,0],[1,1,1],[0,1,0]],dtype=np.uint8)
MOORE=np.ones((3,3),dtype=np.uint8)
MOORE[1,1]=0
BLOCKED={'wall','tree','chasm','lava','hellfire','acid','hellfire river','acid river','mouth','grate','wall vent'}
STEP8=((1,0),(1,1),(0,1),(-1,1),(-1,0),(-1,-1),(0,-1),(1,-1))

def automaton(seed,allowed,iterations=5):
    cells=np.asarray(seed,dtype=bool)&allowed
    for _ in range(iterations):
        n=convolve(cells.astype(np.uint8),MOORE,mode='constant')
        cells=((n>=5)|(cells&(n==4)))&allowed
    return cells

def largest_blob(alive,cap):
    labels,_=label(alive,structure=ORTHO)
    scores=np.bincount(labels.ravel())
    pick=None
    for i,(ys,xs) in enumerate(find_objects(labels),1):
        w,h=xs.stop-xs.start,ys.stop-ys.start
        if 4<w<cap[0] and 4<h<cap[1] and (pick is None or scores[i]>scores[pick[0]]):
            pick=(i,ys,xs)
    return labels[pick[1],pick[2]]==pick[0] if pick else None

def candidates(mask,rng):
    # Each accepted candidate starts from a fresh 55% occupancy roll.
    # Duplicate blobs need no second exhaustive translation check.
    unique={}
    for cap in CAPS:
        for _ in range(20):
            g=largest_blob(automaton(rng.random(mask.shape)<.55,mask),cap)
            if g is not None:
                unique.setdefault((g.shape,g.tobytes()),g)
                break
    return sorted(unique.values(),key=lambda g:-np.count_nonzero(g))

def connected_overlap(blob,open_patch,minimum=4):
    overlap=blob&open_patch
    if np.count_nonzero(overlap)<minimum:
        return None
    labels,_=label(overlap,structure=ORTHO)
    sizes=np.bincount(labels.ravel())
    sizes[0]=0
    largest=sizes.argmax()
    return labels==largest if sizes[largest]>=minimum else None

def water_layers(g):
    # Edge tiles are distance 1; the second ring inland is distance 2.
    d=distance_transform_cdt(np.pad(g,1),metric='taxicab')[1:-1,1:-1]
    return g&(d>=3)

def blob_center(blob):
    ys,xs=np.nonzero(blob)
    n=len(xs)
    return (int((2*xs.sum()+n)//(2*n)),int((2*ys.sum()+n)//(2*n)))

def translations(mask,blob,center_mask=None):
    h,w=blob.shape
    my,mx=mask.shape[0]-h+1,mask.shape[1]-w+1
    if my<=0 or mx<=0: return []
    if center_mask is None:
        fits=np.ones((my,mx),dtype=bool)
    else:
        cx,cy=blob_center(blob)
        fits=center_mask[cy:cy+my,cx:cx+mx].copy()
    for y,x in np.argwhere(blob):
        fits &= mask[y:y+my,x:x+mx]
        if not fits.any(): return []
    return [tuple(map(int,p)) for p in np.argwhere(fits)]

def route_mask(tiles,deep=True):
    mask=np.zeros((H,W),dtype=bool)
    for (x,y),t in tiles.items():
        if t not in BLOCKED and (deep or t!='deep water'):
            mask[y,x]=True
    return mask

def room_areas(f):
    return [tuple(np.array(q) for q in zip(*[(y,x) for x,y in u.tiles])) for u in f.rooms]

def components(walk,areas):
    result,_=label(walk,structure=ORTHO)
    room_sets=[]
    for a in areas:
        ids=set(result[a]);ids.discard(0)
        room_sets.append(ids)
    return room_sets

def reachable_pairs(room_sets):
    return {(i,j) for i,r in enumerate(room_sets) for j in range(i,len(room_sets)) if r&room_sets[j]}

@dataclass
class Lake:
    part:int
    liquid:str
    tiles:dict
    origin:tuple
    shape:tuple
    open_overlap:set
    center:tuple

@dataclass
class Spiral:
    center:tuple
    turn:int
    pitch:float
    phase:float
    def vector(self,p):
        x,y=p[0]-self.center[0],p[1]-self.center[1]
        r=hypot(x,y)
        if not r: return cos(self.phase),sin(self.phase)
        # Angle advances in the chosen direction, radius grows by pitch/radian.
        ux,uy=x/r,y/r
        return (self.pitch*ux-self.turn*r*uy,self.pitch*uy+self.turn*r*ux)
    def step(self,p):
        dx,dy=self.vector(p)
        return STEP8[round(atan2(dy,dx)/(pi/4))%8]

@dataclass
class Lakes:
    terrain:object
    lakes:list
    overlay:dict
    spirals:list
    currents:dict
    attempts:dict
    tiles:dict
    trees:set
    doors:set
    carved_walls:set
    cleared_trees:set
    rolls:dict
    requested:int
    centers:dict
    attempt_order:tuple
    opened_diagonals:dict

    def tile_at(self,p):
        if p in self.tiles:
            return self.tiles[p]
        return 'tree' if p in self.trees else 'wall'

def field(seed,depth):
    rng=Random(f'{seed}:{depth}:spiral-field')
    return [Spiral((rng.uniform(i*W/5+3,(i+1)*W/5-3),rng.uniform(6,H-6)),
                   rng.choice((-1,1)),rng.uniform(1.5,2.7),rng.uniform(0,tau)) for i in range(5)]

def source(spirals,p):
    return min(spirals,key=lambda s:(p[0]-s.center[0])**2+(p[1]-s.center[1])**2)

def diagonal_pattern(mask):
    nw,ne,sw,se=mask[:-1,:-1],mask[:-1,1:],mask[1:,:-1],mask[1:,1:]
    return (nw==se)&(ne==sw)&(nw!=ne)

class DiagonalClosureError(ValueError):pass

def open_diagonals(opened, tiles, ground_at, *, protected=(), frames=()):
    """Replace one solid corner with local ground, never erase a tile.

    Each iteration opens one square, so at most V iterations are possible.
    Prefer leaving surviving doorframes intact, then prefer the least new
    diagonal contacts. An exact map border or fixture is never excavated.
    """
    protected=set(protected)
    frames=set(frames)
    additions={}
    while (cracks:=diagonal_pattern(opened)).any():
        options=set()
        for y,x in np.argwhere(cracks):
            for dx,dy in ((0,0),(1,0),(0,1),(1,1)):
                p=(int(x+dx),int(y+dy))
                if (not opened[p[1],p[0]] and p in INTERIOR and p not in protected
                    and tiles.get(p,'wall') in {'wall','tree'}):
                    options.add(p)
        if not options:
            raise DiagonalClosureError('diagonal opening would require carving a fixture or boundary')
        def cost(p):
            x,y=p
            # Only the four 2x2 squares bordering this tile can change.
            before=np.count_nonzero(cracks[y-1:y+1,x-1:x+1])
            view=opened[y-1:y+2,x-1:x+2].copy()
            view[1,1]=True
            change=np.count_nonzero(diagonal_pattern(view))-before
            return p in frames,change,y,x
        p=min(options,key=cost)
        x,y=p
        opened[y,x]=True
        additions[p]=tiles[p]=ground_at(p)
    return additions

ORDINARY_FLOORS=frozenset(b[i] for b in CATALOG for i in (2,3))

def corner_ground(terrain,p):
    """Extend the owning original room/hall substrate, not a later feature.

    For natural ground, the original source can be sand or shallow water.
    Deep water, chasms, transient ice and fixtures are never extended.
    """
    f=terrain.floor
    control=terrain.control
    source=control.nearest[p]
    biome=control.biome[p]
    if source in f.routes.owner:
        base=CATALOG[biome][2]
    elif source in f.owners:
        base=CATALOG[biome][3]
    else:
        # A feature can carve beyond the original scaffold. Treat that
        # extension as room ground; do not paint the feature itself.
        base=CATALOG[biome][2]
    if biome==5 and f.terrain.get(source) in {'sand','shallow water','deep water'}:
        return 'sand' if f.terrain[source]=='sand' else 'shallow water'
    local=f.terrain.get(source)
    return local if local in ORDINARY_FLOORS else base

def average_distance(g,placed,centers):
    if not placed: return 0
    x,y=centers[g]
    return sum(abs(x-centers[p][0])+abs(y-centers[p][1]) for p in placed)/len(placed)

def install_lakes(m, *, lake_chance=.25):
    f=m.floor
    if not 0<=lake_chance<=1: raise ValueError('lake odds must be within 0–1')
    eligibility=[g for g,b in enumerate(f.biomes) if LIQUIDS[b]]
    roll_rng=Random(f'{f.seed}:{f.depth}:lake-count')
    rolls={g:roll_rng.random()<lake_chance for g in eligibility}
    requested=sum(rolls.values())
    order_rng=Random(f'{f.seed}:{f.depth}:lake-spacing')
    controlled_by={g:set() for g in eligibility}
    for (x,y),g in m.control.partition.items():
        if g in controlled_by and 0<x<W-1 and 0<y<H-1:
            controlled_by[g].add((x,y))
    centers={g:(sum(x for x,y in pts)/len(pts),sum(y for x,y in pts)/len(pts))
             for g,pts in controlled_by.items() if pts}
    remaining=list(centers)
    order_rng.shuffle(remaining)
    attempt_order=[]
    rooms=room_areas(f)
    geometry={**f.terrain,**m.paint}
    milestone_reserved=set()
    if m.milestone is not None:
        milestone_reserved.update(m.milestone.tiles)
        if m.milestone.kind=='wall vent':
            milestone_reserved.add(m.milestone.data['face'])
    open_mask=np.zeros((H,W),dtype=bool)
    for x,y in m.control.seed_partition:open_mask[y,x]=True
    wet_route=route_mask(geometry)
    dry_route=route_mask(geometry,deep=False)
    lakes=[]; overlay={}; attempts={}
    while remaining and len(lakes)<requested:
        placed=[lake.part for lake in lakes]
        g=max(remaining,key=lambda q:average_distance(q,placed,centers))
        remaining.remove(g)
        attempt_order.append(g)
        rng=Random(f'{f.seed}:{f.depth}:lake-shape:{g}')
        b=f.biomes[g]
        liquid=rng.choice(LIQUIDS[b])
        controlled=controlled_by[g]
        x0,x1=min(x for x,y in controlled),max(x for x,y in controlled)
        y0,y1=min(y for x,y in controlled),max(y for x,y in controlled)
        mask=np.zeros((y1-y0+1,x1-x0+1),dtype=bool)
        for x,y in controlled: mask[y-y0,x-x0]=True
        gen=candidates(mask,np.random.default_rng(rng.getrandbits(64)))
        tried=0; chosen=None
        keep_pairs=reachable_pairs(components(dry_route,rooms))
        home=np.zeros((H,W),dtype=bool)
        for x,y in controlled: home[y,x]=True
        allowed=np.ones((H,W),dtype=bool)
        allowed[[0,-1],:]=False
        allowed[:,[0,-1]]=False
        for (x,y),owner in m.control.seed_partition.items():
            if owner!=g and open_mask[y,x]: allowed[y,x]=False
        for x,y in overlay.keys()|m.actors.keys()|milestone_reserved: allowed[y,x]=False
        for blob in gen:
            origins=translations(allowed,blob,home)
            cx,cy=blob_center(blob)
            rng.shuffle(origins)
            ys,xs=np.nonzero(blob)
            water=water_layers(blob) if liquid=='water' else None
            makes_deep=water[ys,xs] if water is not None else None
            new_labels=(np.where(makes_deep,'deep water','shallow water') if water is not None
                        else [liquid]*len(xs))
            live=liquid not in BLOCKED
            for y,x in origins:
                tried+=1
                py,px=y,x
                bh,bw=blob.shape
                connected=connected_overlap(blob,open_mask[py:py+bh,px:px+bw])
                if connected is None: continue
                yy,xx=ys+py,xs+px
                wet=wet_route.copy();wet[yy,xx]=live
                if not set.intersection(*components(wet,rooms)): continue
                dry=dry_route.copy()
                dry[yy,xx]=~makes_deep if makes_deep is not None else live
                if not keep_pairs<=reachable_pairs(components(dry,rooms)): continue
                chosen_tiles={(int(a),int(b)):str(t) for a,b,t in zip(xx,yy,new_labels)}
                center=(px+cx,py+cy)
                chosen=Lake(g,liquid,chosen_tiles,(px,py),blob.shape[::-1],
                            {(int(c+px),int(r+py)) for r,c in np.argwhere(connected)},center)
                wet_route,dry_route=wet,dry
                break
            if chosen: break
        attempts[g]=(liquid,len(gen),tried)
        if chosen:
            lakes.append(chosen)
            overlay.update(chosen.tiles)
    spirals=field(f.seed,f.depth)
    waters={p for p,t in overlay.items() if t=='deep water'}
    waters.update(p for p,t in geometry.items() if t=='deep water' and p not in overlay and
                  p not in m.paint and m.control.biome[p]==5)
    currents={p:source(spirals,p).step(p) for p in waters}
    carved_walls=set(overlay)-geometry.keys()-f.trees
    cleared_trees=f.trees&overlay.keys()
    tiles={**geometry,**overlay}
    doors=f.doors-m.removed_doors-overlay.keys()
    frames={q for p in doors for q in f.routes.doors[p]}
    opened=open_mask.copy()
    for x,y in overlay:opened[y,x]=True
    opened_diagonals=open_diagonals(opened,tiles,lambda p:corner_ground(m,p),
        protected=m.paint.keys()|m.actors.keys()|milestone_reserved,frames=frames)
    trees=f.trees-overlay.keys()-opened_diagonals.keys()
    return Lakes(m,lakes,overlay,spirals,currents,attempts,tiles,trees,doors,
                 carved_walls,cleared_trees,rolls,requested,centers,tuple(attempt_order),opened_diagonals)
