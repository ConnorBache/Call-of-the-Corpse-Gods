"""Standalone rooms-first partition layout prototype, 79x29, no biome terrain."""
from collections import deque
from dataclasses import dataclass
from itertools import combinations
from random import Random
import numpy as np
from scipy.ndimage import distance_transform_cdt

W,H=79,29
D=((0,1),(1,0),(0,-1),(-1,0))
INTERIOR={(x,y) for y in range(1,H-1) for x in range(1,W-1)}
P=sorted(INTERIOR)
SIZE=[(w,h) for w in range(4,11) for h in range(4,11)]

def nbr(p):
    x,y=p
    return ((x+dx,y+dy) for dx,dy in D)

def l1(a,b):
    return abs(a[0]-b[0])+abs(a[1]-b[1])

def rect(x,y,w,h):
    return {(i,j) for i in range(x,x+w) for j in range(y,y+h)}

@dataclass
class Room:
    part:int
    radius:int
    natural:bool
    base:tuple
    center:tuple
    tiles:set

def dig(core, base, free, rng):
    x,y,w,h=base
    sides=[((0,-1),[(a,y) for a in range(x+1,x+w-1)]),
           ((0,1),[(a,y+h-1) for a in range(x+1,x+w-1)]),
           ((-1,0),[(x,b) for b in range(y+1,y+h-1)]),
           ((1,0),[(x+w-1,b) for b in range(y+1,y+h-1)])]
    occupied=set(core)
    for _ in range(3):
        following=[]
        for (dx,dy),strip in sides:
            run=[]
            def grow(run):
                if len(run)<3:
                    return
                farthest=[]
                middle=max(1,len(run)//2)
                for i,(a,b) in enumerate(run):
                    steps=max(2,middle) if (len(run)-middle)//2<=i<(len(run)-middle)//2+middle else 1
                    for step in range(1,steps+1):
                        p=(a+step*dx,b+step*dy)
                        if p not in free or p in occupied: break
                        occupied.add(p)
                        if step==1:
                            farthest.append(p)
                # Regrow only straight stretches on the newly exposed wall.
                byline={}
                for a,b in farthest:
                    # Use furthest dug tile at this longitudinal position.
                    while (a+dx,b+dy) in occupied:
                        a,b=a+dx,b+dy
                    byline.setdefault(a if dx else b,[]).append((a,b))
                for points in byline.values():
                    current=[]
                    for p in sorted(points):
                        if current and l1(current[-1],p)!=1:
                            following.append(((dx,dy),current))
                            current=[]
                        current.append(p)
                    if current:
                        following.append(((dx,dy),current))
            for p in [*strip,None]:
                if p is not None and rng.random()<.8:
                    run.append(p)
                else:
                    grow(run)
                    run=[]
        sides=following
        if not sides: break
    return occupied

def pack(seed, mode, k):
    rng=Random(seed)
    bag=list(SIZE); rng.shuffle(bag)
    # Shared starting targets across modes; RNG for shaping is separate.
    sites=[(rng.randrange(8,W-8), rng.randrange(6,H-6))]
    for _ in range(1,k):
        sites.append(max(rng.sample(P,220),key=lambda p:min(l1(p,q) for q in sites)+rng.random()*3))
    natural=(list(mode) if not isinstance(mode,str) else
             [True]*k if mode=='natural' else [i%2==0 for i in range(k)])
    if len(natural)!=k: raise ValueError('one room shape per partition required')
    rooms=[]
    groups=[[] for _ in range(k)]
    dist={3: np.full((H,W),999),4:np.full((H,W),999),5:np.full((H,W),999)}
    yy,xx=np.indices((H,W))
    boundary=(xx>=1)&(xx<W-1)&(yy>=1)&(yy<H-1)
    while True:
        want=rng.choices((3,4,5),weights=(60,30,10))[0]
        choices=[want]+[r for r in (3,4,5) if r!=want]
        for r in choices:
            free=boundary.copy()
            for old,val in dist.items():
                free &= val>max(r,old)
            sat=np.pad((~free).astype(int),((1,0),(1,0))).cumsum(0).cumsum(1)
            def valid(w,h):
                return np.argwhere(sat[h:,w:]-sat[h:,:-w]-sat[:-h,w:]+sat[:-h,:-w]==0)
            if len(valid(4,4)):
                radius=r
                break
        else:
            break
        ordered=list(range(k)); rng.shuffle(ordered)
        ordered.sort(key=lambda g:len(groups[g]))
        refs=[g or [sites[i]] for i,g in enumerate(groups)]
        cache={}
        fallback=None
        def points(w,h):
            nonlocal fallback
            if (w,h) in cache: return cache[w,h]
            pts=valid(w,h)
            if not len(pts):
                cache[w,h]=None
                return None
            cx=pts[:,1]+w//2; cy=pts[:,0]+h//2
            ds=np.array([np.min([abs(cx-a)+abs(cy-b) for a,b in ref],axis=0) for ref in refs])
            if fallback is None:
                fallback=(w,h)
            cache[w,h]=(pts,ds)
            return pts,ds
        selected=None
        for g in ordered:
            for w,h in bag:
                data=points(w,h)
                if data is None: continue
                pts,ds=data
                mine,other=ds[g],np.min(np.delete(ds,g,0),axis=0)
                fit=(mine<=other+3)
                if not np.any(fit): continue
                noise=np.array([rng.random()*4 for _ in mine])
                if not groups[g]:
                    score=1.5*mine+np.maximum(0,9-other)*2+noise
                else:
                    score=mine+np.maximum(0,mine-other+2)*4+noise
                best=int(np.argmin(np.where(fit,score,np.inf)))
                selected=(g,w,h,pts,best)
                break
            if selected is not None: break
        if selected is None:
            if fallback is None:
                bag=list(SIZE); rng.shuffle(bag)
                continue
            # Do not leave usable space empty if no frontier satisfies the
            # locality preference. Assign it to the nearest group.
            w,h=fallback
            pts,ds=points(w,h)
            best_g,best=np.unravel_index(np.argmin(ds),ds.shape)
            selected=(int(best_g),w,h,pts,int(best))
        g,w,h,pts,best=selected
        bag.remove((w,h))
        y,x=map(int,pts[best]); center=(x+w//2,y+h//2)
        base=(x,y,w,h); cells=rect(*base)
        if natural[g]:
            cells=dig(cells,base,{(int(a),int(b)) for b,a in np.argwhere(free)},
                      Random(f'{seed}:dig:{len(rooms)}:{g}'))
        rooms.append(Room(g,radius,natural[g],base,center,cells))
        groups[g].append(center)
        mask=np.ones((H,W),dtype=np.uint8)
        for a,b in cells: mask[b,a]=0
        dist[radius]=np.minimum(dist[radius],distance_transform_cdt(mask,metric='taxicab'))
    if any(not g for g in groups):
        raise ValueError("could not seed every partition")
    return rooms,natural

class Routes:
    def __init__(self,rooms):
        self.rooms=rooms
        self.owner={p:i for i,r in enumerate(rooms) for p in r.tiles}
        self.clear={p for p in INTERIOR if p not in self.owner and not any(q in self.owner for q in nbr(p))}
        self.halls=set(); self.doors={}; self.sides=set()
        self.exits=[[] for _ in rooms]
        for p in sorted(INTERIOR-self.owner.keys()):
            near=[q for q in nbr(p) if q in self.owner]
            if len(near)!=1: continue
            q=near[0]; dx,dy=p[0]-q[0],p[1]-q[1]
            out=(p[0]+dx,p[1]+dy)
            sides=((p[0]+dy,p[1]+dx),(p[0]-dy,p[1]-dx))
            if out in self.clear and not any(s in self.owner for s in sides):
                self.exits[self.owner[q]].append((p,out,sides))
    def candidates(self, ids, blocked):
        by_out={}
        for i in sorted(ids):
            for p,out,sides in self.exits[i]:
                if p in self.doors or p in self.sides or p in blocked or out in blocked or out in self.sides:
                    continue
                if any(s in self.halls or s in self.doors for s in sides):
                    continue
                if any((p[0]+dx,p[1]+dy) in self.doors for dx in (-1,0,1) for dy in (-1,0,1)):
                    continue
                by_out.setdefault(out,[]).append((p,sides))
        return by_out
    def link(self, a, b, ha, hb, blocked=frozenset()):
        starts=self.candidates(a,blocked)
        ends=self.candidates(b,blocked)
        free=self.clear-self.sides-blocked
        roots=sorted(ha)
        roots.extend(p for p in sorted(starts) if p not in ha)
        # Unit edge cost; starts on an existing hall cost zero, room exit
        # seeds cost one extra tile. Doors cannot be used as hall junctions.
        best={p:(0 if p in ha else 1) for p in roots}
        repl={p:None for p in roots}
        todo=deque(roots)
        for x in hb:
            if x in ha: return set(ha)|set(hb)
        while todo:
            p=todo.popleft()
            if p in hb or p in ends:
                path=[p]
                while repl[path[-1]] is not None:
                    path.append(repl[path[-1]])
                rock=set(path)
                sl=[None] if path[-1] in ha else starts[path[-1]]
                el=[None] if p in hb else ends[p]
                for sa in sl:
                    for sb in el:
                        doors=[d for d in (sa,sb) if d is not None]
                        if len(doors)==2 and max(abs(doors[0][0][j]-doors[1][0][j]) for j in (0,1))<=1: continue
                        close={q for d in doors for q in d[1]}
                        if close & (rock|{d[0] for d in doors}): continue
                        self.halls.update(rock); self.sides.update(close); self.doors.update(doors)
                        return set(ha)|set(hb)|rock
            for q in nbr(p):
                if q in free and q not in best:
                    best[q]=best[p]+1; repl[q]=p; todo.append(q)
        return None

def basic_routes(rooms,k):
    r=Routes(rooms)
    a=[]
    for g in range(k):
        queue={i for i,u in enumerate(rooms) if u.part==g}
        cur={min(queue)}; queue-=cur; used=set()
        while queue:
            # One multi-source search from the network to the nearest
            # remaining room; only the actual endpoint room joins.
            added=r.link(cur,queue,used,set(),r.halls-used)
            if added is None: return None
            new={i for p in r.doors for q in nbr(p) if (i:=r.owner.get(q)) in queue}
            if not new: return None
            queue-=new; cur|=new; used=added
        a.append((cur,used))
    have,used=a.pop(0)
    while a:
        rest=set.union(*(u for u,h in a))
        their_halls=set.union(*(h for u,h in a))
        added=r.link(have,rest,used,their_halls)
        if added is None: return None
        # link returns the entire destination hall set; identify connected
        # components directly on the grid rather than guessing from that set.
        walk=set(r.owner)|r.halls|r.doors.keys()
        reach=distances(walk,rooms[min(have)].center)
        remaining=[]
        for u,h in a:
            if rooms[min(u)].center in reach:
                have|=u
            else:
                remaining.append((u,h))
        if len(remaining)==len(a): return None
        a=remaining; used=r.halls & reach.keys()
    return r

def distances(walk,p):
    d={p:0}; todo=[p]
    for u in todo:
        for v in nbr(u):
            if v in walk and v not in d:
                d[v]=d[u]+1;todo.append(v)
    return d

def add_shortcuts(r,max_links=8):
    made=0
    while made<max_links:
        walk=set(r.owner)|r.halls|r.doors.keys()
        pts=[u.center for u in r.rooms]
        ds=[distances(walk,p) for p in pts]
        targets=[]
        for i,j in combinations(range(len(pts)),2):
            m=l1(pts[i],pts[j]); v=ds[i][pts[j]]
            if v>=2*m and v-m>15: targets.append((v-m,i,j))
        if not targets: break
        for excess,i,j in sorted(targets,reverse=True):
            halls=set(r.halls); doors=dict(r.doors); sides=set(r.sides)
            # Try a short new framed corridor. Existing rooms are not dug.
            route=r.link({i},{j},set(),set(),halls|doors.keys())
            if route is not None:
                newwalk=set(r.owner)|r.halls|r.doors.keys()
                new=distances(newwalk,pts[i])[pts[j]]
                if new<ds[i][pts[j]]:
                    made+=1;break
            r.halls,r.doors,r.sides=halls,doors,sides
        else:
            break
    return made

def generate(seed,mode):
    k=Random(seed).randint(2,6)
    for attempt in range(12):
        try:
            rooms,types=pack(seed+attempt*100003,mode,k)
        except ValueError:
            continue
        r=basic_routes(rooms,k)
        if r is not None:
            loops=add_shortcuts(r)
            return rooms,types,r,loops,attempt
    raise RuntimeError(f"could not route floor {seed} ({mode})")

if __name__=='__main__':
    from time import perf_counter
    for seed in (62,90,12,75):
        for mode in ('natural','mixed'):
            t=perf_counter();rooms,types,r,loops,attempt=generate(seed,mode)
            print(seed,mode,[sum(q.part==g for q in rooms) for g in range(len(types))],len(r.doors),loops,attempt,round(perf_counter()-t,3),flush=True)
