"""Turn contracts for the rooms-first prototype (not the shipped engine).

Fire/gas events are inputs to ordinary propagation, not a replacement for
combustion or status code. No collapse front is ever scheduled here.
"""
from collections import deque
from dataclasses import dataclass, field
from enum import Enum
from grow_partitions import nbr
from meaningful_terrain import vent_pulses

class Brimstone(Enum):
    DOWN = 'Winding Down'
    UP = 'Winding Up'
    FIRE = 'On Fire'

NEXT = {Brimstone.DOWN: Brimstone.UP, Brimstone.UP: Brimstone.FIRE, Brimstone.FIRE: Brimstone.DOWN}
LAVA = 'lava'
ACID = {'acid','acid river'}
HELLFIRE = {'hellfire','hellfire river'}
SOLID = {'wall','tree','wall vent','grate'}  # Brimstone is ordinary traversable ground.
WATER_BANK = {
    'shallow water','floor','grass','sand','chiseled stone','rocky earth','flesh',
    'uneven stone','honeycomb','Extradimensional Space','snow','contorted flesh',
    'stomach lining','tongue','otherworldly stone','honey'
}
def add(p,q):
    return p[0]+q[0],p[1]+q[1]

@dataclass(frozen=True)
class Event:
    kind: str
    at: tuple
    value: object = None

@dataclass(frozen=True)
class Actor:
    id: int
    at: tuple
    hp: float
    max_hp: float
    fire_resistant: bool = False
    flying: bool = False
    decoy: bool = False

@dataclass
class FloorHazards:
    tile_at: object
    vents: dict = field(default_factory=dict)
    mouths: dict = field(default_factory=dict)
    brimstone: dict = field(default_factory=dict)
    hellfire: frozenset = frozenset()
    arrows: dict = field(default_factory=dict)
    doors: frozenset = frozenset()
    speedup: dict = field(default_factory=dict)
    mouth_clocks: dict = field(default_factory=dict)

    @classmethod
    def from_floor(cls,stairs):
        z=stairs.lighting.lake_floor
        arrows=dict(z.currents)
        for ft in z.terrain.features:
            if ft.kind=='river':
                arrows.update({p:v for p,v in ft.data['flow'].items() if stairs.tile_at(p)=='deep water' and p not in z.overlay})
        def survives(ft):
            return all(stairs.tile_at(p)==tile for p,tile in ft.tiles.items())
        out=cls(stairs.tile_at,
                {f.anchor:f for f in z.terrain.features if f.kind in {'ground vent','wall vent'} and survives(f)},
                {f.anchor:f for f in z.terrain.features if f.kind=='mouth' and survives(f)},
                {p:Brimstone.DOWN for p,t in z.tiles.items() if t=='brimstone'},
                frozenset(p for p,t in z.tiles.items() if t in HELLFIRE), arrows, frozenset(stairs.doors),
                {p:q for f in z.terrain.features if f.kind=='speed-up'
                 for p,q in f.data['destinations'].items()
                 if stairs.tile_at(p)==stairs.tile_at(q)=='speed-up'})
        out.arrows=out.repair_currents(arrows)
        return out

    def landing(self,a,turn):
        """Hazards on actual arrival, whether voluntary, forced, or teleported."""
        tile=self.tile_at(a.at)
        if a.hp<=0: return ()
        if tile==LAVA:
            fire=Event('burning',a.at,a.id)
            if a.fire_resistant:return (fire,)
            return (fire,Event('lava fatal bypass DR',a.at,(a.id,max(a.hp,a.max_hp))),
                    *self.death(a.at,a.id))
        if tile=='mouth' and a.at in self.mouths and not a.flying:
            if turn>=self.mouth_clocks.get(a.at,0):
                self.mouth_clocks[a.at]=turn+100
                return (Event('chasm fall',a.at,a.id),)
        if tile=='teeth' and not a.flying:
            return (Event('ground teeth damage',a.at,(a.id,3)),)
        return ()

    def exposure(self,a,caustic_packet):
        """Pass the existing unrounded caustic damage packet for this actor."""
        if a.hp>0 and self.tile_at(a.at) in ACID:
            return (Event('acid exposure',a.at,(a.id,2*caustic_packet)),)
        if a.hp>0 and a.at in self.hellfire:
            return (Event('collapse hellfire exposure',a.at,a.id),)
        return ()

    def death(self,p,actor_id):
        if self.tile_at(p)==LAVA:
            return (Event('no corpse or heart',p,actor_id),Event('ignite ordinary fire',p))
        return ()

    def thrown(self,p,item_id):
        if self.tile_at(p)==LAVA:
            return (Event('destroy item',p,item_id),Event('ignite ordinary fire',p))
        return ()

    def advance_brimstone(self,rng,*,ended=()):
        """Stage all rolls from one snapshot; a cascade is non-recursive."""
        old=self.brimstone.copy()
        ended={p for p in ended if old.get(p)==Brimstone.FIRE}
        direct={p for p in sorted(old) if rng.random()<.25}
        advance=direct|ended
        for p in sorted(direct):
            peers=set(nbr(p))&old.keys()
            if peers and rng.random()<.10:
                advance.update(peers)
        out=[]
        for p in sorted(advance):
            self.brimstone[p]=NEXT[old[p]]
            if old[p]==Brimstone.FIRE:out.append(Event('end brimstone fire',p))
            if self.brimstone[p]==Brimstone.FIRE:out.append(Event('ignite ordinary fire',p))
        return tuple(out)

    def vent_events(self,turn):
        for p,v in sorted(self.vents.items()):
            if not vent_pulses(v,turn):continue
            # Eruption radius is the maximum path distance, not through stone.
            # The grate permits gas to pass; closed doors/Walls do not.
            seen={p};front={p}
            for _ in range(v.data['radius']):
                front={q for a in front for q in nbr(a) if q not in seen and q not in self.doors
                       and self.tile_at(q) not in {'wall','tree'}}
                seen.update(front)
            yield Event('vent gas',p,(v.data['gas'],tuple(sorted(seen)),v.data['radius']))

    def hellfire_sources(self):
        # Permanent sources feed normal fire spread; neither source nor spread
        # writes any new Hellfire tile. Extinguishing ordinary fire cannot
        # suppress these permanent sources on following turns.
        return tuple(Event('permanent source of ordinary spread',p) for p in sorted(self.hellfire))

    def water(self,p):
        return p not in self.doors and self.tile_at(p)=='deep water'

    def bank(self,p):
        return p not in self.doors and self.tile_at(p) in WATER_BANK

    def destination(self,p,arrows=None):
        if arrows is None:arrows=self.arrows
        if not self.water(p) or p not in arrows:return None
        q=add(p,arrows[p])
        return q if self.water(q) or self.bank(q) else None

    def repair_currents(self,proposed):
        """Port of the existing shore policy: keep safe arrows; drain bad cycles."""
        waters={p for p in proposed if self.water(p)}
        # Include all connected deep cells, even if a river/lake seam has no arrow.
        queue=deque(sorted(waters))
        while queue:
            p=queue.popleft()
            for q in nbr(p):
                if q not in waters and self.water(q):
                    waters.add(q);queue.append(q)
        fallback={}
        for p in sorted(waters):
            b=next((q for q in bank_neighbors(p) if self.bank(q)),None)
            if b is not None:fallback[p]=b;queue.append(p)
        while queue:
            p=queue.popleft()
            for q in bank_neighbors(p):
                if q in waters and q not in fallback:
                    fallback[q]=p;queue.append(q)
        good={}
        for start in sorted(waters):
            p=start;trail={}
            while self.water(p) and p not in good and p not in trail:
                trail[p]=None
                p=self.destination(p,proposed)
                if p is None:break
            drains=p is not None and (self.bank(p) or good.get(p,False))
            good.update(dict.fromkeys(trail,drains))
        return {p:proposed[p] if good[p] else (fallback[p][0]-p[0],fallback[p][1]-p[1])
                for p in sorted(waters) if good[p] or p in fallback}

    def current_moves(self,actors):
        alive=sorted((a for a in actors if a.hp>0),key=lambda a:a.id)
        occupied={a.at for a in alive};reserved=set()
        for a in alive:
            if a.flying or a.decoy:continue
            q=self.destination(a.at)
            if q is None:continue
            if q in occupied|reserved:
                if not self.bank(q):continue
                q=next((p for p in bank_neighbors(a.at) if self.bank(p) and p not in occupied|reserved),None)
                if q is None:continue
            reserved.add(q)
            yield Event('forced current step',a.at,(a.id,q))

    def speedup_arrival(self,origin,entered):
        other=self.speedup.get(entered)
        return other if other is not None and other!=origin else entered

def bank_neighbors(p):
    x,y=p
    return ((x,y-1),(x+1,y),(x,y+1),(x-1,y))
