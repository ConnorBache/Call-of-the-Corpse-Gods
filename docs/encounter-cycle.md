# Five-floor encounter cycle

New standard 20-floor runs get a seeded Godbeast on floors 5, 10 and 15.
Floor 20 keeps the Flesh Administrator and no Godbeast. Existing saves and
recordings retain their original birth rules.

The authored roster lives in `crates/corpse-core/catalog/encounter-cycle-v1.json`.
It supports eight five-floor stretches through floor 40; only the first
four stretches are playable. The initial roster is provisional. Each
entry describes one ordinary encounter recipe, which may contain multiple
members. Carried effects, summons, machine placements, and special
encounters are outside the ordinary slot quota.

Each floor has nine ordinary encounter slots, divided evenly among its
available T1–T3 pools; the remainder rotates, and unavailable early tiers
do not get slots. Floor 4 of each stretch has a separate guaranteed
miniboss encounter. On floor 5 it joins the new T1 pool, and all older
entries move down one tier. Other minions can debut on steps 3–5 as T1.
An entry that reaches T4 leaves the ordinary pool. Groups retain their
normal placement, habitat, pair and same-floor restrictions.

For each active tier on that floor, all recipes have the same total
base heart reward: the largest natural heart total of any recipe in
that tier. A weaker-paying recipe makes up the difference on its
first heart-bearing member. This leaves ordinary blessing multipliers
unchanged, including the Epidite. The preview miniboss pays its future
T1 rate.

## Complexity

Roster parsing and validation runs once per process: O(R·M + F·R) time
and O(R·M) memory, where R is the recipe count (≤600), M is members
per recipe (≤12), and F=40 authoring floors. New-floor planning scans
O(R·S) time and O(R+S·M) scratch, S≤10 including the miniboss; habitat
and fixed-machine discovery additionally scan the existing floor map.
The existing population pass still owns the larger per-anchor placement
and reachability cost. Reward assignment visits each spawned member
once. Death looks up one fixed condition key before the usual heart
drop. No new per-turn scan or RNG.
