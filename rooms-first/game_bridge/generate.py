"""Versioned rooms-first desktop generator. The CLI serves JSON lines offline."""
import json
import os
import sys
from collections import defaultdict
from dataclasses import dataclass
from pathlib import Path

for name in ("OMP_NUM_THREADS", "OPENBLAS_NUM_THREADS", "MKL_NUM_THREADS",
             "VECLIB_MAXIMUM_THREADS", "NUMEXPR_NUM_THREADS"):
    os.environ[name] = "1"
os.environ["COT_ROOMS_DETERMINISTIC"] = "1"

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT))
sys.path.insert(0, str(ROOT / "spawn-design"))

from biome_terrain import BIOME_IDS, CATALOG
from grow_partitions import H, W, l1, nbr
from horde_placement import populate, species_blessings
from loot_lottery import deck, graph_for, key, place, search
from sphinx_generation import SphinxHistory, install_sphinx
from stairs_generation import RunFloorHistory, StairPlacementError, generate_stair_floor
from wall_art import materialize

VERSION = 1
EXTRA_PREFIX = "@native:"
GEOMETRY_ATTEMPTS = 16
STAT = {"Damage": "offense", "Accuracy": "accuracy", "Dodge": "dodge",
        "Max HP": "maxHp", "Damage Reduction": "dr", "Max Energy": "maxEnergy"}
AMULET = {"Blinking": "blinking", "Vanish": "teleportation", "Wall": "obstruction"}
POTION = {"Confusing": "confusion"}


class GenerationError(ValueError):
    """No legal layout could be produced, or a request was invalid."""


@dataclass(frozen=True)
class Objective:
    kind: str
    at: tuple
    room: int
    part: int
    effigy: tuple | None = None


def order(p):
    return p[1], p[0]


def parse_history(value, depth):
    if not isinstance(value, dict):
        raise GenerationError("history must be an object")
    point = value.get("next_up_anchor")
    if point is not None and (not isinstance(point, list) or len(point) != 2
            or any(type(v) is not int or not 0 <= v < limit
                   for v, limit in zip(point, (W, H)))):
        raise GenerationError("history has an invalid next_up_anchor")
    first = value.get("sphinx_first_depth")
    if first is not None and (type(first) is not int or not 16 <= first < depth):
        raise GenerationError("history has an invalid sphinx_first_depth")
    return RunFloorHistory(SphinxHistory(first), tuple(point) if point is not None else None)


def history_json(history):
    return dict(next_up_anchor=history.next_up_anchor, sphinx_first_depth=history.sphinx.first_depth)


def with_objective(stairs, depth):
    floor = stairs.lighting.lake_floor.terrain.floor
    objective = stairs.objective
    if depth == 40:
        graph = graph_for(stairs)
        reachable = search(graph, graph.up).steps
        eligible = set(graph.eligible)
        otherworldly = ((p, i, r) for i, r in enumerate(floor.rooms) for p in r.tiles
                        if key(p) in eligible and reachable[key(p)] > 0
                        and p != stairs.up.approach and stairs.tile_at(p) == "otherworldly stone")
        pick = max(otherworldly, key=lambda x: (reachable[key(x[0])], -l1(x[0], x[2].center),
                                               -x[1], x[0]), default=None)
        if pick is None:
            raise GenerationError("no reachable open Apollyon portal site")
        at, room, shape = pick
        objective = Objective("portal-to-apollyon", at, room, shape.part)
    if objective is None:
        return None
    effigy = None
    if depth == 30:
        reserved = stairs.scripted_occupied | {n.approach for n in (stairs.up, stairs.down) if n}
        room = floor.rooms[objective.room]
        choices = [p for p in nbr(objective.at) if p in room.tiles and p not in reserved
                   and stairs.tile_at(p) == "otherworldly stone"]
        if not choices:
            raise GenerationError("no dry adjacent Pearl effigy site")
        effigy = min(choices, key=lambda p: (l1(p, room.center), order(p)))
        stairs.extra_reserved.add(effigy)
    result = Objective(objective.kind, objective.at, objective.room, objective.part, effigy)
    stairs.objective = result
    return result


def loot_item(item, extras):
    name, at = item.name, item.where
    if name.startswith(EXTRA_PREFIX):
        return dict(extras[int(name.removeprefix(EXTRA_PREFIX))], at=at)
    if name.startswith("Potion of "):
        effect = name.removeprefix("Potion of ")
        return dict(kind="potion", id=POTION.get(effect, effect.lower()), tier=1, at=at)
    if name.endswith(" Amulet"):
        effect = name.removesuffix(" Amulet")
        return dict(kind="amulet", id=AMULET.get(effect, effect.lower()), tier=1, at=at)
    stat, tier = name.split(" Ring · tier ", 1)
    return dict(kind="ring", id=STAT[stat], tier=int(tier), at=at)


def links(stairs, features):
    portals = []
    direct = {}
    adjacent = defaultdict(set)
    kinds = {}
    for feature in features:
        kind = feature.kind
        if kind not in {"portal", "wrongspace", "speed-up"}:
            continue
        for p, target in sorted(feature.data["destinations"].items()):
            if stairs.tile_at(p) != kind or stairs.tile_at(target) != kind:
                continue
            if kind == "portal":
                portals.append(dict(at=p, to=target))
            else:
                direct[p] = target
                adjacent[p].add(target)
                adjacent[target].add(p)
        if kind != "portal":
            for p in feature.tiles:
                if stairs.tile_at(p) == kind:
                    adjacent[p]
                    kinds[p] = kind
    group = {}
    index = 0
    for p in sorted(adjacent, key=order):
        if p in group:
            continue
        index += 1
        group[p] = index
        queue = [p]
        for at in queue:
            for target in sorted(adjacent[at], key=order):
                if target not in group:
                    group[target] = index
                    queue.append(target)
    return sorted(portals, key=lambda p: order(p["at"])), [
        dict(at=p, to=direct.get(p), group=group[p], kind=kinds[p])
        for p in sorted(group, key=order)]


def niche_json(niche):
    if niche is None:
        return None
    return dict(middle=niche.middle, sides=niche.sides, approach=niche.approach, part=niche.part)


def result_json(stairs, objective, history, draws, plan, outer_attempt, extras):
    lake = stairs.lighting.lake_floor
    terrain = lake.terrain
    floor = terrain.floor
    hazards = stairs.runtime_hazards()
    art = materialize(stairs)
    tiles = []
    ground = []
    materials = []
    biomes = []
    for y in range(H):
        for x in range(W):
            p = x, y
            tile = stairs.tile_at(p)
            biome = terrain.control.biome[p]
            base = floor.terrain.get(p, "wall")
            if tile in {"wall", "tree"}:
                base = tile
            elif base in {"wall", "tree", "chasm", "deep water"}:
                base = CATALOG[biome][3 if p in floor.owners else 2]
            tiles.append(tile)
            ground.append(base)
            materials.append(art.finishes.get(p))
            biomes.append(BIOME_IDS[biome])

    loot = [loot_item(d, extras) for d in draws]
    mobs = []
    strengths = species_blessings()

    def mob(species, at, *, pack=None, instance=None, scripted=False):
        mobs.append(dict(species=species, at=at, pack=pack, pack_instance=instance,
                         scripted=scripted, blessings=strengths.get(species, 0)))

    if floor.depth == 40:
        for species, at, _ in plan.placements:
            mob(species, at, scripted=True)
    else:
        for index, (pack, _lair, _tag, bodies) in enumerate(plan.placements, 1):
            for species, at in bodies:
                mob(species, at, pack=pack.id, instance=index)
    for at, species in sorted(terrain.actors.items(), key=lambda entry: order(entry[0])):
        mob(species, at, scripted=True)
    if objective and objective.kind == "flesh-administrator":
        mob("flesh-administrator", objective.at, scripted=True)
    if stairs.sphinx:
        s = stairs.sphinx
        mob("sphinx", s.at, scripted=True)
        loot.append(dict(kind="ring", id=STAT[s.ring_stat], tier=s.ring_tier, at=s.ring_at))
    portals, wrongspace = links(stairs, terrain.features)
    return dict(
        version=VERSION, ok=True, width=W, height=H, depth=floor.depth,
        geometry_seed=floor.seed, geometry_retry=outer_attempt,
        tiles=tiles, ground=ground, materials=materials, biomes=biomes,
        up=niche_json(stairs.up), down=niche_json(stairs.down), doors=sorted(stairs.doors, key=order),
        torches=[dict(at=t.at, facing=t.facing, power=t.power, falloff=t.falloff)
                 for t in stairs.fixtures if t.kind == "torch"],
        currents=[dict(at=p, direction=d) for p, d in sorted(hazards.arrows.items())],
        lava_light=[(*p, v) for p, v in sorted(stairs.lava_light.items()) if v > 0],
        portals=portals, wrongspace=wrongspace,
        vents=[dict(at=p, kind=f.kind, **{key: f.data.get(key) for key in
                    ("gas", "radius", "period", "first_pulse", "grate", "face")})
               for p, f in sorted(hazards.vents.items())],
        mobs=mobs, loot=loot, objective=vars(objective) if objective else None,
        history=history_json(history),
        horde=dict(points=plan.points, blessings=plan.blessings, count=plan.count,
                   tier_match=plan.tier_match, lair_match=plan.lair_match),
        partitions=[BIOME_IDS[i] for i in floor.biomes],
        rooms=[dict(part=r.part, center=r.center, cells=sorted(r.tiles, key=order)) for r in floor.rooms],
        sphinx=vars(stairs.sphinx) if stairs.sphinx else None,
    )


def build_floor(seed, depth, history, extras=()):
    failures = []
    for attempt in range(GEOMETRY_ATTEMPTS):
        terrain_seed = seed if not attempt else f"{seed}:horde-layout-retry:{attempt}"
        try:
            stairs, _ = generate_stair_floor(terrain_seed, depth, history.next_up_anchor)
            objective = with_objective(stairs, depth)
            sf = install_sphinx(stairs, seed, history.sphinx)
            items = deck(seed, depth) + [f"{EXTRA_PREFIX}{i}" for i in range(len(extras))]
            graph = graph_for(stairs)
            reachable = search(graph, graph.up).steps
            if sum(reachable[i] > 0 for i in graph.eligible) < len(items):
                raise GenerationError("not enough reachable safe item tiles")
            draws = place(graph, items, seed)
        except (StairPlacementError, GenerationError) as error:
            failures.append(str(error))
            continue
        reserved = stairs.scripted_occupied | set(stairs.lighting.lake_floor.terrain.actors)
        plan = populate(stairs, draws, scripted=tuple(("reserved", p) for p in sorted(reserved)))
        if plan.reason:
            failures.append(plan.reason)
            continue
        new_history = RunFloorHistory(sf, stairs.down.middle if stairs.down else None)
        return result_json(stairs, objective, new_history, draws, plan, attempt, extras), new_history
    sample = "; ".join(dict.fromkeys(failures))
    raise GenerationError(f"Depth {depth}: {GEOMETRY_ATTEMPTS} layouts could not meet placement rules ({sample})")


def generate(request):
    if not isinstance(request, dict) or type(request.get("version")) is not int or request["version"] != VERSION:
        raise GenerationError("expected a version 1 request object")
    seed = request.get("seed")
    depth = request.get("depth")
    if not isinstance(seed, str) or not seed or len(seed) > 1000:
        raise GenerationError("seed must be a nonempty string of up to 1000 characters")
    if type(depth) is not int or not 1 <= depth <= 40:
        raise GenerationError("depth must be an integer from 1 to 40")
    extras = request.get("extras", [])
    if not isinstance(extras, list) or len(extras) > 128:
        raise GenerationError("extras must be a list of up to 128 items")
    for item in extras:
        if (not isinstance(item, dict) or set(item) != {"kind", "id", "tier"}
                or any(not isinstance(item[k], str) or not 0 < len(item[k]) <= 128
                       for k in ("kind", "id")) or type(item["tier"]) is not int
                or not 1 <= item["tier"] <= 100):
            raise GenerationError("each extra requires kind and id strings and a tier from 1 to 100")
    if request.get("history") is not None:
        return build_floor(seed, depth, parse_history(request["history"], depth), extras)[0]
    history = RunFloorHistory()
    for current in range(1, depth + 1):
        result, history = build_floor(seed, current, history, extras if depth == current else ())
    return result


def main():
    for line in sys.stdin:
        try:
            result = generate(json.loads(line))
            serialized = json.dumps(result, separators=(",", ":"), allow_nan=False)
        except (GenerationError, json.JSONDecodeError) as error:
            serialized = json.dumps(dict(version=VERSION, ok=False, error=str(error)))
        print(serialized, flush=True)


if __name__ == "__main__":
    main()
