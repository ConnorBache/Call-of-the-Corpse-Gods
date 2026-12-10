# Native Rooms First generation

The versioned native birth policy runs every generation stage inside the game process. Floor creation still uses the existing plan validation and actor/item installation boundary. Rooms First runs born before the native policy route through the released Python backend, including when replaying their original seed and when generating a lower floor not stored in an old save. Their generated contents are not migrated.

The native inputs are the run seed, requested depth, prior descent niche and Sphinx history, and authored extra-item requests. Construction order follows the released planner: room packing and buffer-limited digging, hallway routing and territory contests, authored biome roll and materials, meaningful features and wall carving, connectivity-constrained lakes, diagonal repair and currents, lighting and stairs, scripted sites, loot lottery, and horde allocation. Native generation keeps the Python and NumPy random streams where reproducing terrain and loot requires them. The horde budget solver is now native, with a different deterministic tie-breaking/search implementation. Identical terrain does not imply identical ordinary hordes across the two birth policies.

## Main costs

Here V counts map tiles (2,291), E counts legal graph edges (at most 8V), P is biome partitions (2–6), R is rooms, D is doors, I is loot slots, and U is placed bodies. A floor attempts at most 16 outer layouts, with up to 20 staircase attempts per layout and at most 12 geometry routing attempts per staircase attempt.

- Room packing caches legal placements for the 49 authored size pairs per room. Its summed-area terrain occupancy test is O(V) for one buffer, with O(49*P*R*V) worst-case distance work per room placement and O(49*P*V) temporary storage. Routing tests framed door candidates and uses grid BFS; at most eight detour shortcuts are accepted, each scanning reachable pairs.
- Room automata scale with room tile count and pass count (each neighborhood is at most eight cells). Exact Mountain threshold repair uses node-weighted Steiner subset DP across G initially disconnected entrance components: O(3^G*C + 2^G*C log C) time and O(2^G*C) records over C room cells, with a bounded bitmask per record.
- The territory pass is one flood from sorted open origins. Lake candidates use at most ten unique blobs for each attempted partition; each can roll at most twenty times. Each candidate may test every legal translation. Each reachability check labels O(V) tiles and inspects affected room components/pairs. Diagonal repair monotonically opens one cell per iteration; no cell can be reopened.
- Torch casting scans fixed-radius neighborhoods and bounded line-of-sight rays; Sphinx validation checks each potential door with a flood, O(D*(V+E)). Loot builds one graph, then makes one BFS and weighted sampling pass per item, O(I*(V+E)).
- Horde assignment uses authored catalogs, legal-shore/air constraints, strict budget bounds, and a bounded native search with relaxed tier/location phases. Native rectangular minimum-cost assignment places up to U bodies within each selected room; its dense worst case is O(U²*V), including costs to avoid upstairs LOS when possible.

## Verification

Rust stage tests compare order-sensitive fingerprints to the released Python oracle: 8 complete room/route/claim layouts, 18 base terrain/habitat maps, 22 meaningful-terrain and lake stage maps, and 13 actual full terrain/loot plans. The latter verify doors, currents, materials, vents, lighting, loot, stair histories, and scripted objectives independently of ordinary horde choices. Additional tests exercise CPython and NumPy compatible random draws and the native solver's own budgets and habitats. The full-depth native regression covers four seeds from depth 1 through the floor-40 exit, and checks landmark placement and overlapping entities.

## Blizzard and plant-grove feature slots

A Mountain or Icy Tundra Blizzard is chosen from the ordinary room feature
pool. It overlays only surviving uneven stone or snow/ice, respectively.
It cannot fill a chasm, carve a wall, or replace a door approach. An
independent seed/depth stream lazily generates the lake automaton masks
once per floor (384 samples per pass, five passes per roll, up to 200
rolls and ten retained masks). With `M` mask cells and `K` retained masks,
generation uses O(200 M log M + K² M) worst-case time and O(K M) memory,
including sorting accepted component cells and deduplication. Testing each
candidate room adds O(V log C + 9 K M log M) worst-case work and O(V + M)
temporary storage, where C is room area, including ordered set checks and the nine
translations. It keeps only a connected open footprint of at least four
tiles. `B` selected floor indices are stored sorted in O(B) space.

Meadow and Forest groves use the existing five-pass Brush growth, then
shuffle the `C` brush cells in O(C) time and memory and install floor(C/5)
distinct rooted, heartless creatures. Ordinary horde counts are not used
to allocate them. Both the Blizzard and Grove rolls are saved as separate
birth policies so older native or Python runs keep their original layout.
