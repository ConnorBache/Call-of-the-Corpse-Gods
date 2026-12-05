"""Standalone horde budget proposal; not wired to the released game."""
from csv import DictWriter
from decimal import Decimal, ROUND_HALF_UP, localcontext
from pathlib import Path

CAP = Decimal('1.5')
TERMINAL_PACK = (('dragon', 5),)

def point_band(depth):
    if not 1 <= depth <= 39:
        raise ValueError('Floor 40 uses the fixed five-Dragon encounter rather than a point budget.')
    with localcontext() as ctx:
        ctx.prec = 48
        minimum = Decimal(400)
        for d in range(2, depth + 1):
            if d % 5 == 0:
                multiplier = Decimal(2) if d > 30 else CAP
            else:
                multiplier = Decimal('1.3' if d > 30 else '1.2' if d > 20 else '1.1')
            minimum *= multiplier
        return minimum, minimum * CAP

BLESSING_FIRST = 2
BLESSING_PLATEAU = 80
PLATEAU_START = 20
DRAGON_BLESSINGS = 20
TERMINAL_BLESSINGS = TERMINAL_PACK[0][1] * DRAGON_BLESSINGS

def blessing_band(depth):
    if not 1 <= depth <= 39:
        raise ValueError('Ordinary blessing bands apply only to floors 1–39.')
    if depth >= PLATEAU_START:
        minimum = BLESSING_PLATEAU
    else:
        with localcontext() as ctx:
            ctx.prec = 48
            fraction = Decimal(depth - 1) / Decimal(PLATEAU_START - 1)
            raw = Decimal(BLESSING_FIRST) * (Decimal(BLESSING_PLATEAU) / BLESSING_FIRST) ** fraction
            minimum = int(raw.to_integral_value(rounding=ROUND_HALF_UP))
    return minimum, minimum * 3 // 2

def floor_rule(depth):
    if depth == 40:
        return {'only_monsters': TERMINAL_PACK}
    return {'monster_points': point_band(depth), 'blessings': blessing_band(depth)}

def level_forecast(rewards, *, shards=lambda depth: 0):
    """Base route: first rank costs 1, then doubles; buy ranks as they open."""
    level = 1
    remaining = 0
    for depth, reward in enumerate(rewards, 1):
        remaining += reward
        discount = 3 * shards(depth)
        while remaining >= (cost := max(0, 2 ** (level - 1) - discount)):
            remaining -= cost
            level += 1
        yield level, remaining

def write_sheet(path):
    fields = ('depth', 'minimum_points', 'maximum_points', 'minimum_blessings',
              'maximum_blessings', 'cumulative_minimum_blessings', 'avatar_level_at_minimum_no_shards',
              'override')
    rewards = [blessing_band(d)[0] for d in range(1,40)] + [TERMINAL_BLESSINGS]
    levels = list(level_forecast(rewards))
    with path.open('w', newline='') as file:
        writer = DictWriter(file, fieldnames=fields)
        writer.writeheader()
        cumulative = 0
        for depth, reward in enumerate(rewards, 1):
            cumulative += reward
            rule = floor_rule(depth)
            row = dict(depth=depth, minimum_blessings=reward, cumulative_minimum_blessings=cumulative,
                       avatar_level_at_minimum_no_shards=levels[depth-1][0])
            if 'only_monsters' in rule:
                row.update(maximum_blessings=reward, override='Exactly 5 Dragons; fixed heart yield')
            else:
                lo, hi = rule['monster_points']
                row.update(minimum_points=f'{lo:.2f}', maximum_points=f'{hi:.2f}',
                           maximum_blessings=rule['blessings'][1])
            writer.writerow(row)

def check():
    for depth, points in ((1,'400'),(2,'440'),(5,'798.6'),(10,'1753.84539'),
                          (20,'8458.9275430666932750000')):
        assert point_band(depth)[0] == Decimal(points)
    lo = lambda d: point_band(d)[0]
    for depth, step in ((19,'1.1'),(20,'1.5'),(21,'1.2'),(25,'1.5'),(30,'1.5'),
                        (31,'1.3'),(35,'2'),(39,'1.3')):
        with localcontext() as ctx:
            ctx.prec = 48
            assert lo(depth) == lo(depth-1)*Decimal(step)
    assert [blessing_band(d)[0] for d in (1,5,10,15,20,39)] == [2,4,11,30,80,80]
    assert all(blessing_band(d)==(80,120) for d in range(20,40))
    rewards = [blessing_band(d)[0] for d in range(1,40)] + [TERMINAL_BLESSINGS]
    assert rewards == sorted(rewards)
    assert sum(rewards) == 2063
    levels = list(level_forecast(rewards))
    assert levels[19][0] == 9
    assert levels[-1] == (12,16)
    assert floor_rule(40) == {'only_monsters': TERMINAL_PACK}

if __name__ == '__main__':
    check()
    for name in ('corpse-gods-floor-budgets.csv','corpse-gods-blessing-budgets.csv'):
        write_sheet(Path(__file__).with_name(name))
