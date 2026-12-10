# Native desktop presentation complexity and coverage

Rust/SDL2, no browser engine or JavaScript runtime. Gameplay and replays use a 1280 × 720 reference canvas, with responsive space for other aspect ratios; fixed authored menus and dialog sheets retain 1280 × 800 coordinates. The framebuffer uses the actual SDL drawable resolution, up to the existing 33,554,432-pixel cap. At the gameplay reference size the 8 px grid fits three tracks of 736, 248 and 296 logical pixels. The full 79 × 29 dungeon fits beneath the Chronicle on a separate 9 × 14 logical pixel tile scale.

## Work and storage bounds

P = framebuffer pixels, C = observed cells, A = actors, I = items, F = source-footprint entries, B = destination glyph pixels, G = atlas source pixels (128 × 232). A dirty input creates one detached observation. Core perception performs shared/direct/telepathic visibility and lighting; those costs are not claimed O(C). The desktop adapter then visits C cells, A actors, I items and F detached light-footprint entries, with bounded cardinal neighbors per cell and O(C + F + A + I) working storage. Entity filtering includes core visibility calls with their own costs. The immutable ability catalog is parsed once.

Cosmetic frames reuse the cached View and its Arc-backed, knowledge-filtered terrain snapshot; they do not call live observation, dispatch, RNG or mutable core state. Animated profile lighting/materials rebuild detached terrain colors in O(C + F + known-ray expansion) work, plus O(C) temporary colors/cells. Actor/item foreground and background colors follow this field using detached knowledge, material background and light. Fire adds a bounded per-cell palette interpolation and source material tone; no animation queries Run. Menu and persistent ambient effects schedule up to 12 frames/second; detached transient cues schedule up to 60 frames/second for their 240 ms lifetime. Reduced motion holds a static frame. Game paint is O(P + cell glyph pixels + UI glyph pixels); texture upload O(P). OS compositor costs depend on the platform. There is no per-cell live-world query during animation. Event polling sleeps eight milliseconds when idle.

Menu fire computes fixed 320 × 180 pixels with twelve authored flame tongues: O(320 × 180 × 12 + P) work and O(320 × 180) temporary image storage. Cosmetic seed/hash is independent from simulation RNG. Logo art is cloned during paint, adding its decoded image size in bandwidth and transient memory.

Cold ASCII atlas masks cost O(G) per glyph/size; warm tint/blit O(B). Cache holds at most 513 entries before reclamation on a miss. Non-ASCII/compound identities preserve all characters and rasterize font outlines each repaint, then fit a temporary mask; this is an explicit remaining optimization. UI glyphs use a character/size cache; fontdue internals are not assumed constant-time. Fonts/logo/atlas decode at startup. Bestiary retains only one decoded creature picture; switching entries decodes a PNG, O(decoded pixels) plus decompressor storage. All 81 authored PNGs remain compressed on disk. Manual text wrapping scales with entry text length and text glyph metrics. Chronicle materializes all archived messages on opening, O(message count + copied text bytes), then renders a viewport.

## Coverage and regression evidence

Default source terrain/material/light color functions are translated to Rust. 615 known terrain backgrounds and615 primary glyph/ink draws from frozen v48 renderDungeon match the actual Avatar fixture observation exactly. A preserved source-recorder tool and golden JSON support this scene regression. In addition,600 source-generated color cases compare exactly across ten materials, four knowledge states, five illuminations and three distances. This is not a whole-scene visual parity claim. Additional suites cover 41 custom light fields, 54 flicker samples, ten actor-ink fields and ten semantic hazard/fixture/fire scenes. These bounded suites do not establish all boundaries, combinations or raster animation parity. Historical boundary neighbors are conservative when a remembered neighbor conflicts with currently visible terrain. Whole-floor fit, hidden live terrain/actors suppression, deterministic hellfire, manual catalog/art presence and raster output have headless tests.

Full glyph strings, player/ally mode superscripts, heartless markers, minotaur arrows, remembered hazards/items and creature > fire > item > corpse ordering are implemented. Known fire, water, gas, wall sources and reflected light use detached cosmetic parameters. Exact flame/fixture tone and alpha parity, complete event producer coverage, blocked-beam path parity, spell link threads and complete HUD tooltips remain incomplete. Source route planning and interrupted click-to-walk are integrated; detached target previews are undergoing source fixture validation. Replay files now create a native generated initial run and support stepping, timed command playback and restart, with strict simulation revision checks. Existing source profiles load into a high-score/details viewer; the genuine-run archive path is implemented behind a disabled release gate, and invalid files are preserved. Migration fixtures never write ranked scores. The full appearance editor parses all 1,665 source controls, with exact preset/history semantics and explicit stored-only labels for consumers still being ported. Map materials, entities, fonts, path styling and visual light-field controls have native consumers; remaining UI typography/layout and feature consumers are tracked in appearance-native-coverage.md.

Menu uses authored two-column composition and labels. Gameplay uses top Chronicle, right health/energy/blessings/abilities and Pack toolbar. All 81 bestiary entries, 40 depth rosters, alternate forms, companions, original prose and artwork are reachable. Native generation/gameplay coverage is owned separately by core; artwork availability does not claim mechanical coverage.

Headless PNGs prove raster output only. Real-window screenshots and recordings must launch the SDL binary with a display and actual inputs. No full-game performance claim follows from these asymptotic bounds.

## Detached event cues

`DispatchOutcome.events` supplies observed-only positions and optional origins. The desktop attaches a cosmetic epoch; source cue timing uses 240 ms lifetime, 140 ms bolt travel, 56/86 ms lattice flashes and 18 ms full-intensity plateau. Every interpolated cell is independently culled against the detached current-knowledge mask, and fields merge by maximum strength. Actor glyphs are repainted above fields. Explosions persist for the displayed tick; free actions retain them, new tick/depth/load/restart/time-return clears them. The queue is capped at 256 cues. A bolt traverses at most the observed floor diagonal; overall cue preparation is O(C + L log C), where L is total generated cue tiles, with O(C + L) temporary storage. No beam geometry consults hidden world state; producer-side collision/event parity remains a core responsibility. Source link-thread overlays remain pending; known-cell route overlays use a detached coordinate set, with O(C + route length) paint preparation.

Native new-run form calls core startup::create_run with an explicit seed and authored Avatar/Blessed/Unblessed mode. Fresh seed selection alone uses six OS-randomu32 values via getrandom; core RNG is untouched by menus or animation. Generated, controlled-fixture and loaded-session provenance stays outside Run. Startup geometry/population complexity and parity are tracked by the core owners.

Bestiary uses the six deterministic source plate families, paper/ink/accent palettes and prose-first hierarchy. Whole-folio scrolling clips drawing to its detail viewport. Portable OFL Liberation serif/bold-sans replace unavailable proprietary Georgia/Impact faces; this is an explicit typography fallback, not a claim of identical outlines. Serif text currently rasterizes on each manual repaint, adding O(text glyph raster work); it is not a gameplay animation hot path.

Compact Chronicle groups only consecutive equal message/provenance pairs in the last30 events; colors match source text classification. The archive remains ungrouped. Wrapping and top-bar scrolling cost O(recent text bytes). Visible-creature cards are detached from knowledge-filtered actors, sorted by Chebyshev distance then ID in O(A log A), with O(A) storage; nearest threat uses the same source selection rule when no creature is selected. Sensed actors expose only the resource facts already exposed by frozen source observation. Player and observed-creature condition meters use the source duration/reference rules; full scene/rules inspection and pointer-transparent observed-creature hover use detached reports, including source-tested dynamic ability prose and combat forecasts.

Replay playback alone deliberately dispatches recorded commands on its120ms play timer; this is distinct from cosmetic animation. Replay errors stop playback without advancing the cursor. Replay files and profiles have32MiB read limits. Current fixture, replay and incomplete generated sessions do not archive ranked scores. Genuine native save/resume preserves future ranking eligibility outside Run; loaded sessions are not blanket-excluded.

## Read-only controls and modal projections

Ability rows have 144 frozen-source display cases (72 abilities, inactive and active). Hazard confirmations have 40 frozen-source cases and immutable-run assertions. Holding Rest deliberately dispatches Wait every 45 ms until the source knowledge comparison detects damage, threats, conditions, movement, a hazard, a choice, or non-advancing time. This explicit action timer is separate from cosmetic updates. Threat iteration retains source actor order. Blessing choices are blocking modal inputs and dispatch the core Choose command.

The main painter accepts detached observations only. Read-only adapters for abilities, hazards, Pack, statuses and inspection may query core state at input boundaries; each must apply the source knowledge rules before producing presentation data. See [Pack bounds and tests](pack-complexity.md) and [status projection bounds and tests](status-ui-complexity.md).

Native save envelopes preserve session provenance outside canonical Run/RNG. Loading is capped at 32 MiB. Atomic same-directory replacement writes and syncs the temporary file before rename. Automatic persistence runs before another input can read or replace the accepted state, after action timers, and before quit. New descents are persisted on their first completed frame. Non-development genuine death removes the resumable save, including on manual Save; fixtures use a separate default path. Invalid existing saves and provenance conflicts preserve original bytes and show an error. A failed quit save keeps the window open for export. Each accepted-command/new-state save reads and compares the existing S bytes, serializes the complete state, writes S bytes and syncs/atomically renames: O(S) byte work plus state serialization and filesystem latency, never O(1). A cached exact byte string, path and provenance avoid Engine loading/migration/history reconstruction for our own unchanged last-written bytes. Initial/external byte or path changes invalidate verification and invoke the full loader; malformed external changes are preserved. The cache retains O(S) bytes. Force-save and quit bypass the revision skip but retain exact-byte verification. Idle frames compare the revision/session/path key without filesystem I/O or serialization. Defaults are APPDATA/corpse-gods, macOS Application Support/corpse-gods, or XDG_CONFIG_HOME (otherwise ~/.config)/corpse-gods; ordinary native-save.json and controlled fixture-save.json are separate. The default profile.json and replays/ also live under this per-user directory, independent of launch/installation CWD; explicit --save, --profile and --replay-dir paths are retained. A persistent error banner is painted on every screen, so failed menu/window quits cannot hide the failure. Terminal summaries use the core cumulative score and heart projection; profile/replay writes remain behind a false release gate. Enabled-path tests verify genuine resume eligibility and fixture/replay exclusion. Profile preparation sorts existing archives according to the core stable ranking contract; file serialization/writes are O(encoded bytes). Invalid profiles are not overwritten. Calendar formatting uses UTC epoch milliseconds independently of simulation time.

## Mouse travel, inspection and appearance

Click-to-walk deliberately dispatches one Move every 45 ms. It stops on damage, changed observed threats, hazards, displacement, paralysis, meaningful input, or arrival. Route previews and hover reports refresh at dirty input boundaries, never on cosmetic frames. See [travel bounds](travel-ui-complexity.md), [inspection bounds](inspection-ui-complexity.md), [appearance bounds](appearance-complexity.md), and [appearance consumer coverage](appearance-native-coverage.md). Screenshot/video evidence must still use an actual SDL window. A passing data/projection suite does not establish whole-game visual or input parity.

## Solid-color Natural History revision (2026-10-20)

The native manual now caches one 81-entry roster sorted by first ordinary or conditional depth, then name and ID. Companion-only entries follow the depth-bearing roster. Startup sorting is O(N log N) time/O(N) storage; selection is bounded by N=81. Depth-based full-screen fills interpolate original parchment [239,232,204] through blood red [143,28,32] at depth25 to black at40. No environment scenery or animated background is rendered. Foreground creature material interactions remain bounded decoration within the illustration stage.

The primary regions are fixed: left navigation, two prose columns and center art/stat stage. Eight stats stay in the approved order. Inconsolata Regular400 and ExtraBold800 are genuine static instances of the bundled variable font at width100, not stretched glyphs or synthesized bold. All manual labels, headings, prose and stats use those fonts. Font metrics and rasterization share rounded per-glyph advances; selected-entry text fitting is O(C) at each of five candidate sizes16–20, with O(C) temporary layout memory. Draw cost includes O(G) glyph raster/mask work at native scale plus O(W*H) framebuffer fill and aspect-preserving picture work. Here C is selected authored character count, G is summed glyph raster pixels, and W/H are physical framebuffer dimensions. No claim of constant-time text rasterization is made.

Each entry has a Natural History section backed by an optional naturalHistory field. Until the owner supplies text, it uses the explicitly requested Latin placeholder. This is not invented canon. Future long histories must be checked against the no-scroll layout tests before release; there is no promise that arbitrary-length prose fits without an editorial/layout decision. No core simulation, RNG, creature mechanics or spawn data changed.

## Main-menu heartbeat and mode selection (October 30, 2026)

The main menu schedules cosmetic redraws at a 33 ms cadence (about 30 Hz), while
its pre-existing fire/ember phase retains the original 83 ms tempo. At startup,
the unchanged source emblem is partitioned into three registered, disjoint
original-pixel layers: veins, heart, and static foreground (including ribs,
skull and crown). Source images are not edited or regenerated. A modest anchored
heart-only scale follows a 1.08-second double beat. Delayed brightness fronts
travel outward along visible vein pixels; ribs are composited on top and never
transformed. The reduced-motion baseline reconstructs the exact original image.

Layer preparation is O(S) time/storage for S source pixels, once per painter.
Cached layers are shared via Arc; there are no per-frame image clones or loads.
Painting three layers is O(L) time for L destination logo pixels and O(1)
additional per-frame storage, with no simulation state/RNG access. Transparent
pixels are skipped. Actual throughput is hardware/resolution dependent, not
guaranteed by the scheduling interval. No hidden anatomical pixels are invented;
foreground occlusion preserves the original rib arrangement.

Eight fixed main-menu hit regions include the selected vessel/mode beside Descend.
Mouse or keyboard cycles the same three existing modes in O(1) time/storage.
The normal seed form displays the selected mode read-only; DEBUG floor setup
retains its independent setup selector. No save/replay format or simulation rule
changes. Keyboard traversal is bounded by the eight-item menu and skips disabled
Continue. Input and paint share the same hit-region constants.

## Gameplay HUD mockup composition

The 1280 × 720 reference uses a 948 × 522 map track and two 166-wide side rails. The header orders Chronicle, navigation, depth, and HP/NRG/status/blessings. The two-level footer places gods below the inspector and active rings across the widened footer beside compact god panels; Hearts/Potions span both levels. Full Pack is still available with I. The map fits its full 79 × 29 floor with 12 × 18 logical-pixel tiles at the default reference profile, filling all four edges without padding at 16:9; geometry adapts independently of simulation. Dialog sheets, methods of spending turns, engine commands and save formats are unchanged. The HUD resolves a fixed number of paint/hit/damage rectangles in O(1) time and space. Pack shortcuts add an O(I+B) projection on view refresh, for I inventory entries and B owned abilities used to resolve actual category capacities, with as many labels as usable items; click admission calls existing Pack blockers on demand. Known ground G and admitted creature C descriptors share an unlabelled list ordered stairs, distance-sorted creatures, and then other ground entities, with one fixed divider and one HP-only bar per directly observed, independent creature. Rows consume only their rendered status lines. The two ability rails fit 15 divine rows and 14 item rows at the reference size, with right-side reserves or indicators, a shared bounded font search for all ability labels, one consistent name size per roster group, and scrolling only for additional overflow. Their split is proportional to the slot counts and shared O(1) integer row boundaries distribute the available height through the last row, identically for raster and hits. The four visible status slots use constant-time color selection per slot and mark only the affected status strip or creature rail when a temporary Burning pulse changes color (O(C+S) to admit burning among C visible creatures and S detached statuses); reduced motion uses a fixed tone. Footer rings reuse the inventory scan and aggregate duplicate types into boxes across a maximum of two rows. With R carried rings the grouping/split is O(R²) worst case plus measured label bytes, bounded by the live ring cap. The Chronicle projects only the latest five compact entries at one baseline; its expanded history retains full message text. Projection into cards and click identity remain O(G+C) apart from sorting and text layout. Ground jewelry projects only the base display name, while carried items retain full details; no save identities change. Text wrapping and visible raster retain the same bounds above. Retained and tile renderers invalidate the relocated regions and compare the detached quick-item/heart state, not hidden world data.

The compact item rail abbreviates the amulet name suffix as “Am.” while
keeping full names in details and on the floor. One volatile aimed-item ID is
set by the existing pending-action projection, even with no map cursor. The
read-only ownership check scans at most I inventory entries per aim refresh;
paint compares that ID once per visible item row and draws a fixed green dot
beside the selected amulet's reserve. The same width is reserved with or
without the marker, so selecting a target does not change the text size.
No simulation or saved data changes.

After a Potion of Magick upgrade, the map's lobed cellular nova is painted
over the upgraded item's tier suffix, not in a separate dialog. Its center
cell first conceals the old suffix, then the new suffix becomes visible as
the wave propagates and fades. The command commits immediately. One item ID
selects the visible row with an O(I) lookup when the upgrade first appears.
During animation, resolving the visible label uses the existing bounded
HUD size search over D divine and I item actions; composing the wave has
O(C² + 8C log C) time and O(C) scratch like its map counterpart, where C is
the small admitted envelope of at most 9×9 cells. Its finite native rectangle
is tracked as an overlay dependency and is repainted on expiry. Input is
not blocked; reduced/instant shows the new suffix without the wave.

In-run full menus including Pack, Hearts, Potions and Commands share the map’s inset bottom-right corner; authored dialog sheets share a single native transformation for painting, pointer inversion, and damage. Docking is O(1) time and space per panel and never queries simulation. Existing content measurement and scroll bounds are unchanged in complexity. The Chronicle remains a top-edge shutter, and passive hover and full-screen pages retain their respective placement.

Right-click details use the neighboring column instead. Divine ability details align with their clicked row and cover the roster and adjacent map, flipping upward like item and creature details if they would run past the screen. Roster items and creatures open immediately inside the map at their visible row's top; an overflowing detail instead ends at the row's bottom, clamped to the available screen. Carried item abilities use the same row behavior beside their rail. Direct map inspection opens beside the clicked creature. Anchor placement and sheet transforms are O(1) time and space after the existing measured roster hit test; recovering the visible row uses O(1) indexed geometry. Creature card damage covers both possible orientations without a second wrap pass, bounded by the tooltip's maximum width and height on the current screen. No simulation, save, or input command semantics change.

Tile inspection now composes a lone caption or an accompanied scene from the same admitted observation. Ordinary ground can be replaced in the scene by a door, bridge, grate, or blue entrance; portal wording and independent observed hazards remain. Local items/corpses are composed into the visible creature's scene, while linked items retain separate location copy. This adds O(F + L) temporary prose storage and work, for bounded per-tile feature layers F and local text bytes L; the existing admitted actor/ground scans and alias-query costs are unchanged. No inspection computation mutates the run.

Creature scene verbs share one selector based on movement traits and the visible tile. Water and ichor scenes put the liquid before local objects; rooted creatures, flight and the Dreamwalking body have separate placement verbs. The verb selection adds no scans beyond the existing flight/trait lookups; constructing a liquid sentence stays within the same O(F + L) overlay work and temporary storage. This is inspector copy only; it cannot grant flight, swimming or submersion.

Current gas joins the scene as a named cloud, as a clause above an object, or as the space around the creature. The string comes from the same admitted hazard snapshot as the unchanged exposure details and past-tense memory. Its added cost is O(G) time and temporary space for the gas label's bytes, included in L above; no concentration or visibility recomputation.

Active flame uses the same occupancy formatter. A brazier is identified by its observed fixture, not a reused simulation fire kind. Steam is a trailing clause, never a second gas caption. Checking these two layers adds O(1) work and temporary space apart from the existing scene text; embers, remembered hazards, and persistent-fire metadata remain separate.

Portal and Wrongspace locations replace the ordinary surface in the tile scene; local hazards and independently observed linked occupants remain separate facts. The renderer reuses the existing vision, pair/alias and group queries (including the existing known-exit details); location wording itself adds O(1) work and storage beyond scene text. Unexplored squares produce no fallback text, detected items use known snapshot names, and the inspector no longer scans actors for audible-only Banshee positions. Sound markers on the map and all simulation rules are unchanged.

Dreamwalking inspection groups already-visible local and linked entities by their plane, then formats dream before reality. It uses the existing terrain snapshot's plane provenance; it does not observe or copy unseen terrain, gas, fire, or fixtures from the opposite plane. This adds O(A + I + L) temporary work and space for the already-admitted actors A, items I and prose bytes L, plus existing appearance projection work for visible actors, with two planes at most. Corpses use ordinary object placement grammar and no longer scan the ground to decide a scene adjective; their glyph and roster heart indicator still use the existing local-heart test. Matching the known rally point is O(1).

Inspector sleep adjectives and lying posture use the existing actor-state predicate. The bloody-wall clause reuses the core's active wall-feeding state and existing direct sight/disguise gates. It only repeats the visibility query for an actual feeder, not for nearby or hungry creatures; the extra text work is linear in that sentence's bytes. Blood in water is descriptive, without projecting its numeric concentration. No turn or feeding state changes.

Epidite, Borge altar and Verdania hover cards reuse the detached creature-card layout without combat data. One admitted tile feature is projected in O(1 + L) time and text storage for L copy bytes; rendering uses the same wrapping and bounded viewport clip as creature cards. Combined creature-and-feature cards keep the tactical header. The Phantasmii altar stays in the ordinary fixture stack under fire, gas, items and linked-space wording, without a card or instruction text. Vent and Bulwark countdowns and the extra flowers/Death Gas copy are omitted without querying or changing simulation.

Dream tile terrain, fixtures and hazards do not contribute inspector text or hover cards. Named dream occupants keep their own verbs, including float for a Nightmare. Independently admitted waking terrain may still describe reality. This is a constant-time projection gate on the existing plane provenance, not a new waking visibility query.

Transient cards, context sheets, the inspection drawer, choice cards and danger prompts derive their bounds from visible, nonblank rows. Button stacks and modal footers retain their required space. Measurements reuse existing text wrapping (O(T²) worst-case, O(T) scratch for T text bytes) and shares measured sheet bounds between paint and pointer mapping; hover damage uses a conservative maximum footprint so it does not rewrap prose. The Chronicle uses the number of real history rows, capped by viewport capacity; blank entries are filtered once at open and animation bounds are O(1) per frame. Hearts/Potions height is the greater of the actual list and its three mandatory controls, plus chrome; the potion width measures the admitted rows on existing pack layout invalidation. Fixed HUD rails, full-screen workspaces and simulation stay unchanged.

The Inspector footer wraps its detached scene into up to three fixed-size lines, calibrated to the 206-character Wrongspace witness. It elides only the last visible row when there is another row; expanded inspection keeps the full text. The fixed logical panel and input/damage geometry are unchanged. Wrapping reuses the shared glyph measurements, O(T²) in the general helper and O(T) scratch for T text bytes.

R52 bulk ability copy overrides only right-click body text. The editor snapshots that body without the live availability warning. Cold load parses a fixed 36-entry table; each lookup hashes the ability ID and copies visible text, with no new gameplay lookup or mutation. Carried amulet context sheets place the existing Drop and Throw actions below the visible description, reserving a fixed strip before computing wrapped row capacity. Paint and pointer mapping use the same rectangles; rings retain side actions and ground items remain read-only.

Dismissible gameplay sheets share the painted close target and consume the
dismissal press before world input. A press checks the top panel only: fixed
bounds are O(1); measured context and ability sheets use their existing
O(T²) wrapping and O(T) scratch for T prose bytes. This work runs on mouse
press, not in the simulation. God hit testing examines at most three HUD
slots and invalidates only their HUD region when focus changes.

Corpse hover resolves at most one observed ground entity by tile with an O(G)
scan of detached ground rows and existing exact actor-ID lookup. It reuses the
creature card layout and hover damage tracking. Past Dream projects only its
saved anchor and checks displayed occupants in O(V) for V rendered cells, only
when an anchor is present. Its shimmer repaints one tile per color change with
O(1) animation bookkeeping and stores no hidden terrain or actor state.

Passive On the Floor cards use the hit-tested roster row's exact item index,
not a second coordinate-only search. They reuse the same sight-gated copy and
text wrapping as other inspection cards. The card anchors inside the map and
its exact painted bounds drive retained redraw; the anchor calculation is
O(1) after existing roster layout and text measurement.

## Uniform in-game panel type

The gameplay and replay canvases use the right rail's shared 11-logical-pixel
body size for both measurement and drawing. Modal canvas transforms retain the
text policy, so titles, descriptions, buttons and hints have the same nominal
size. Family, weight, spacing, and color remain independent. Map glyphs and
their attached counters/arrows retain cell-relative type. Standalone title
and Bestiary pages retain their separate display typography.

Selecting the logical size is constant time and needs no additional cached
glyphs or new per-frame allocation. Measured wrapping and ellipsis use the
existing bounds, measurement operations and line caches, with line heights
derived from the shared size at layout sites that use typography roles.

### Forced chasm fall prompt
A committed player fall emits a descent receipt. The desktop checks the
descent summary once per action, keeps one transient pause flag, and gives
the fall panel priority over health and ending panels after animations.
Admission and acknowledgment add O(1) work and memory; acknowledging the
panel does not dispatch a second action. Landing damage remains in core.

Remembered terrain preserves the hue left by its existing half-brightness gray
grade. Readability floors lift RGB channels together. Decorative ink gets the
same memory grade at paint time, not in a mutable cached color; O(1) per edge,
underlay, or overlay, with unchanged cell iteration, world visibility and fog
memory. Direct terrain, custom fog grading, and unknown terrain are unchanged.

Bestiary censorship uses the selected creature's actual folio (art, stats,
and prose) and its ordinary paper color. On a cache miss the CPU painter runs
the same folio layout into a reusable private 1280×800 scratch buffer.
Downsampling and six sliding-window passes are O(P) time and space over the
fixed folio area P; the scratch pixels are cleared before reuse. Only the
quarter-resolution-per-axis blurred image reaches the display. The one-page
cache is keyed by the resolved entry, rules, profile, and page color; its
warm path skips artwork decoding/rasterization and blur. The undiscovered
index still shows question marks. Discovery state is not modified by paint.

### Blizzard particles

Terrain observation performs one membership lookup per admitted physical tile (O(log B), B = marked blizzard cells) and projects one Boolean per tile. A visible blizzard adds one animation record and at most two clipped comma masks per affected painted tile, O(A) hot raster work across their clipped mask pixel areas. The existing glyph mask cache owns the bounded comma size/italic entries; remembered terrain adds no animation record. Full and tile-retained painters use the same cells, clip, illumination and time sample.
