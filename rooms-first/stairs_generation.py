"""Final wall-niche stairs for the standalone floor prototype."""
from dataclasses import dataclass, field
from typing import TYPE_CHECKING
from random import Random
from biome_lakes import install_lakes, DiagonalClosureError, route_mask, room_areas, components, ORTHO, label
from grow_partitions import INTERIOR, W,H,nbr,l1
from lighting_generation import light_floor,Fixture,Subject,add_light,add_lava_glow
from meaningful_terrain import build,decorate
from sphinx_generation import SphinxEncounter, SphinxHistory

if TYPE_CHECKING:
    from apollyon_objectives import Objective

STAIR_APPROACHES={'chiseled stone','rocky earth','flesh','grass','sand','uneven stone',
  'honeycomb','Extradimensional Space','snow','ice','contorted flesh',
  'stomach lining','tongue','otherworldly stone','shallow water','honey'}
@dataclass(frozen=True)
class Niche:
    middle:tuple
    sides:tuple
    approach:tuple
    part:int

@dataclass
class StairFloor:
    lighting:object
    up:Niche
    down:Niche|None
    anchor:tuple
    tiles:dict
    doors:set
    fixtures:list
    light:dict
    objective:"Objective | None"=None
    sphinx:SphinxEncounter|None=None
    extra_reserved: set=field(default_factory=set)
    lava_light: dict=field(default_factory=dict)

    @property
    def scripted_occupied(self):
        occupied = self.extra_reserved | (set(self.sphinx.occupied) if self.sphinx else set())
        if self.objective is not None:
            occupied.add(self.objective.at)
        return occupied

    def runtime_hazards(self):
        from terrain_turns import FloorHazards
        return FloorHazards.from_floor(self)

    def tile_at(self,p):
        return self.tiles.get(p,self.lighting.lake_floor.tile_at(p))

class StairPlacementError(ValueError):pass

def candidates(z):
    f=z.terrain.floor
    walk=route_mask(z.tiles)
    common=set.intersection(*components(walk,room_areas(f)))
    if not common:return []
    labels,_=label(walk,structure=ORTHO)
    out=[]
    for p in sorted(INTERIOR):
        if z.tile_at(p)!='wall':continue
        x,y=p
        for q in nbr(p):
            a,b=q
            if z.tile_at(q) not in STAIR_APPROACHES or labels[b,a] not in common or q in z.doors or q in z.terrain.actors:
                continue
            dx,dy=a-x,b-y
            # The three old walls are a straight row. Behind the middle
            # stays solid so a stair does not create an unrelated shortcut.
            neighbors=((x+dy,y-dx),(x-dy,y+dx))
            if any(z.tile_at(s)!='wall' for s in neighbors):continue
            if z.tile_at((x-dx,y-dy)) not in {'wall','tree'}:continue
            if any(z.tile_at((a-dx,b-dy)) not in {'wall','tree','wall vent','grate'}
                   for a,b in neighbors):continue
            part=z.terrain.control.partition[q]
            if z.terrain.control.partition[p]!=part:continue
            out.append(Niche(p,tuple(sorted(neighbors)),q,part))
    return out

def place_stairs(lighting,anchor=None,*,terminal_depth=40,reserved=()):
    z=lighting.lake_floor
    f=z.terrain.floor
    if anchor is None: anchor=f.rooms[0].center
    extra_reserved=set(reserved)
    options=[n for n in candidates(z) if extra_reserved.isdisjoint((n.middle,n.approach,*n.sides))]
    if not options:raise StairPlacementError('no accessible three-wall stair niche')
    up=min(options,key=lambda s:(l1(anchor,s.middle),s.middle[1],s.middle[0],s.approach))
    reserved={up.middle,*up.sides}
    down=None
    if f.depth<terminal_depth:
        possible=[p for p in options if p.part!=up.part and not reserved.intersection((p.middle,*p.sides))]
        if not possible:raise StairPlacementError('no downward stair niche in another partition')
        down=Random(f'{f.seed}:{f.depth}:down-stair').choice(possible)
    positions=[n for n in (up,down) if n is not None]
    reserved={p for n in positions for p in (n.middle,*n.sides)}
    fixtures=[t for t in lighting.fixtures if t.at not in reserved]
    tiles=dict(z.tiles)
    for i,n in enumerate(positions):
        tiles[n.middle]='up' if i==0 else 'down'
        markers=Subject('stair',i,frozenset({n.middle}))
        for side in n.sides:
            fixtures.append(Fixture('torch',side,n.middle,markers,lighting.light[side]))
    result=StairFloor(lighting,up,down,anchor,tiles,set(z.doors),fixtures,
                      {(x,y):0. for y in range(H) for x in range(W)},extra_reserved=extra_reserved)
    result.lava_light=add_lava_glow(result,result.light)
    for fixture in fixtures:add_light(result,fixture,result.light)
    return result

def generate_stair_floor(run_seed,depth,anchor=None,*,biome_odds=None,reserved=()):
    reserved=tuple(reserved)
    roll=Random(f'{run_seed}:{depth}:stair-layout')
    for attempt in range(20):
        seed=roll.randrange(1,2**30)
        try:
            floor=build(seed,depth) if biome_odds is None else build(seed,depth,biome_odds=biome_odds)
            result=place_stairs(light_floor(install_lakes(decorate(floor))),anchor,reserved=reserved)
        except (StairPlacementError, DiagonalClosureError):
            continue
        from apollyon_objectives import ObjectivePlacementError, place_apollyon_objective
        try:
            result.objective=place_apollyon_objective(result)
        except ObjectivePlacementError:
            continue
        return result,attempt
    raise StairPlacementError(f'could not satisfy stairs on floor {depth} for seed {run_seed}')


@dataclass(frozen=True)
class RunFloorHistory:
    sphinx:SphinxHistory=SphinxHistory()
    next_up_anchor:tuple|None=None

def generate_run_floor(run_seed,depth,history=None,*,biome_odds=None,reserved=()):
    """Stateful generation entry point, before ordinary loot and hordes."""
    from sphinx_generation import install_sphinx
    history = RunFloorHistory() if history is None else history
    stairs, attempt = generate_stair_floor(run_seed,depth,history.next_up_anchor,biome_odds=biome_odds,reserved=reserved)
    sf_history = install_sphinx(stairs,run_seed,history.sphinx)
    return stairs, RunFloorHistory(sf_history,stairs.down.middle if stairs.down else None), attempt
