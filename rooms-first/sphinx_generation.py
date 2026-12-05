"""Generation-only scripted Sphinx challenge on finalized prototype floors."""
from dataclasses import dataclass
from math import comb
from random import Random
from grow_partitions import l1
from biome_terrain import BIOME_IDS

ELIGIBLE_BIOMES = frozenset({'dungeon', 'rlyeh', 'hell', 'apollyonic'})
# Native R52 catalog: Killspawn +481 Offense, authored Accuracy offset +128.
# Non-player R52 math: 5 + .5*offense damage and +15 to authored Accuracy.
KILLSPAWN_OFFENSE = 481
KILLSPAWN_ACCURACY = 143
KILLSPAWN_MELEE_DAMAGE = 245.5
STAT_RING_GAINS = (
    ('Damage', 6), ('Accuracy', 5), ('Dodge', 6), ('Max HP', 32),
    ('Damage Reduction', 2), ('Max Energy', 30),
)

@dataclass(frozen=True)
class SphinxHistory:
    first_depth: int | None = None

@dataclass(frozen=True)
class SphinxEncounter:
    biome: str
    room: int
    door: tuple
    ring_at: tuple
    ring_stat: str
    normal_ring_tier: int
    ring_tier: int
    ring_bonus: int
    kind: str = 'sphinx'
    offense: float = KILLSPAWN_OFFENSE
    accuracy: float = KILLSPAWN_ACCURACY
    melee_damage: float = KILLSPAWN_MELEE_DAMAGE

    @property
    def at(self):
        return self.door

    @property
    def ring_name(self):
        return f'{self.ring_stat} Ring +{self.ring_tier - 1}'

    @property
    def occupied(self):
        return frozenset((self.at, self.ring_at))


def normal_stat_ring_tier(depth, rng):
    """Same discrete distribution as R52 native depth-tiered attribute rings."""
    band = (depth - 1) // 5 + 1
    roll = rng.randrange(16)
    if band == 1:
        return (
            1 if roll < 6 else 2 if roll < 12 else 3 if roll < 14 else 4)
    for i in range(5):
        mass = comb(4, i)
        if roll < mass:
            return 2 * band - 2 + i
        roll -= mass
    raise AssertionError('unreachable tier roll')


def flood(edges, start, blocked=-1):
    if start == blocked:
        return set()
    seen = {start}
    queue = [start]
    for a in queue:
        for b in edges[a]:
            if b != blocked and b not in seen:
                seen.add(b)
                queue.append(b)
    return seen


def guarded_rooms(stairs, *, reserved=()):
    """O(D*V) over surviving doors and tiles using the final, portal-aware graph."""
    from loot_lottery import DROP_OK, graph_for, key

    m = stairs.lighting.lake_floor.terrain
    f = m.floor
    if f.depth < 16:
        return ()
    g = graph_for(stairs)
    edges = [set(ns) for ns in g.edges]
    for feature in m.features:
        for a, b in (feature.data.get('destinations') or feature.data.get('skips') or {}).items():
            # Treat unusual shortcuts as bidirectional conservatively. Don't
            # certify an optional single entrance when either way can bypass it.
            i, j = key(a), key(b)
            if edges[i] and edges[j]:
                edges[i].add(j)
                edges[j].add(i)
    up = key(stairs.up.middle)
    baseline = flood(edges, up)
    occupied = set(reserved) | stairs.scripted_occupied | set(m.actors) | {fixture.at for fixture in stairs.fixtures}
    transitions = {n.middle for n in (stairs.up, stairs.down) if n}
    transitions |= {n.approach for n in (stairs.up, stairs.down) if n}
    out = []
    for door in sorted(stairs.doors):
        inward = f.mouths.get(door)
        if inward is None or inward not in f.routes.owner or door in occupied | transitions:
            continue
        i = f.routes.owner[inward]
        room = f.rooms[i]
        biome = BIOME_IDS[f.biomes[room.part]]
        if biome not in ELIGIBLE_BIOMES:
            continue
        k = key(door)
        if k not in baseline or key(inward) not in baseline:
            continue
        outside = flood(edges, up, blocked=k)
        cut = baseline - outside - {k}
        # Every initially accessible room tile, including the inner threshold,
        # must be cut off. Reject progression/scripted zones behind this door.
        if key(inward) not in cut or any(key(p) in outside for p in room.tiles):
            continue
        if any(key(p) in cut for p in transitions | occupied):
            continue
        rewards = [p for p in room.tiles if key(p) in cut and p not in occupied
                   and stairs.tile_at(p) in DROP_OK and l1(p, door) > 1]
        if not rewards:
            continue
        # Place the payoff as deep into the guarded room as possible.
        distances = {k: 0}
        queue = [k]
        for a in queue:
            for b in edges[a] & cut:
                if b not in distances:
                    distances[b] = distances[a] + 1
                    queue.append(b)
        reward = max((p for p in rewards if key(p) in distances),
                     key=lambda p: (distances[key(p)], l1(p, door), p), default=None)
        if reward is not None:
            out.append((biome, i, door, reward))
    return tuple(out)


def install_sphinx(stairs, run_seed, history, *, reserved=()):
    """Attach at most one event and return run-owned history; no global state."""
    depth = stairs.lighting.lake_floor.terrain.floor.depth
    if stairs.sphinx is not None:
        first = history.first_depth
        return SphinxHistory(depth if first is None else min(depth, first))
    options = guarded_rooms(stairs, reserved=reserved)
    if not options:
        return history
    first = history.first_depth
    if first is not None and first < depth:
        if Random(f'{run_seed}:{depth}:sphinx-arrival').randrange(4) != 0:
            return history
    rng = Random(f'{run_seed}:{depth}:sphinx-room-and-ring')
    biome, room, door, reward = rng.choice(options)
    stat, gain = rng.choice(STAT_RING_GAINS)
    normal = normal_stat_ring_tier(depth, rng)
    tier = normal + 1
    stairs.sphinx = SphinxEncounter(biome, room, door, reward, stat, normal, tier, gain * tier)
    return SphinxHistory(depth if first is None else min(first, depth))
