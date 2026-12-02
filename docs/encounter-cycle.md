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

For current Apollyon runs, each monster name has one fixed base heart.
Its rating pays **2 Energy per danger point**. For Blessings, divide danger
by 5, round to the nearest whole number (halves up), and enforce a minimum
of 1 for each natural heart. Hearts give no stat bonuses or leader bonus. A pack's payout is the sum of its
members' hearts; recipes in a tier can now pay different totals.
Ratings use the game's authored encounter danger for ordinary species,
and fixed supplemental ratings for Mercuria's fauna and Zillennia's
separately named grades. These ratings model baseline danger, not
situational difficulty for a particular build. Epidite blessings and
Borge quest provenance still apply after a heart drops. Heartless
creatures still drop nothing.

Older saves and replays retain the original equal-total tier rule: the
largest natural reward in each pool set the target, and the first eligible
heart made up any difference.

## Complexity

Roster parsing and validation runs once per process: O(R·M + F·R) time
and O(R·M) memory, where R is the recipe count (≤600), M is members
per recipe (≤12), and F=40 authoring floors. New-floor planning scans
O(R·S) time and O(R+S·M) scratch, S≤10 including the miniboss; habitat
and fixed-machine discovery additionally scan the existing floor map.
The existing population pass still owns the larger per-anchor placement
and reachability cost. Legacy reward assignment visits each spawned member once. Current drops instead
use the shared name-to-danger index described in the complexity ledger.
No new per-turn scan or RNG.
