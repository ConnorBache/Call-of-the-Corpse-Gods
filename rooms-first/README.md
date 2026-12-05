# Rooms-first generation program

This folder is the source for the deterministic offline dungeon-planning process
bundled with the native game. The Windows package supplies its own Python runtime
and pinned NumPy/SciPy, so the player does not install or run a separate tool.
The game drives creation and descent; the Python program does not process turns,
read saves on disk, render views, or contact a server.

The native game uses the version 1 newline-delimited JSON contract in
`game_bridge/generate.py`. A request supplies a game seed, depth, and the
prior floor's generation history. The result describes geometry, materials,
fixtures, links, item slots, exact horde bodies, and scripted landmarks.
Rooms-first runs store a birth policy and persist their installed floors.
Legacy runs and replays stay on their original generation policy.
The optimizer uses a single thread and a node-count limit instead of a
wall-clock cutoff for packaged generation.

For a development build, set `CORPSE_ROOMS_FIRST_PYTHON` to an absolute
Python path with the pinned dependencies installed, and
`CORPSE_ROOMS_FIRST_SCRIPT` to the absolute path to `game_bridge/generate.py`.
The shipped game finds both next to its executable in `rooms-first/`.

### Native population and loot

After converting the sidecar plan's tiles, the Rust bridge materializes ordinary actor births
and selected items at the exact planned coordinates. Formation membership is represented by
a native horde record for each **instance**, not each reusable recipe. New per-species heart
blessings and HP/damage calibration are applied only to the new population policy; old
births, saved actors and items retain their values. The category lottery also places the
legacy arrow bundle schedule, deterministic single Composite Bow and ordinary jewelry.
Ordinary chest-equivalent loot is not redrawn by the old generator.

The native path restores live interactions (not just glyphs) for the Flesh Administrator,
Pearl, Portal to Apollyon, seeded Godbeast events, and dream-side Nightmares/shards. The
first qualifying Saidribee nest adds a scripted Queen and Royal Honey; they are not counted
against the ordinary horde budget. The sidecar's Sphinx guarding a single stat ring does
not invoke the old four-reward layout.

Materialization costs O(M + L + P log P) besides deserializing the plan and initializing
native traits/quest placements (M actor receipts, L loot, P horde instances; fixed-size
packs). Selecting room quest placements costs O(V log V) with a bounded-grid
connectivity check per rejected solid landmark candidate, O(V²) worst case and O(V)
scratch. This work runs only on a new floor, with independent deterministic private RNG
and no per-turn placement/loot scans.
