# Monster Profile Editor

This opt-in tool never changes the game or calls a server. Open the generated HTML in a desktop browser, find a monster by name, family, floor or ability, and enter replacements next to the immutable originals. Export one JSON to hand the complete batch back for implementation. Import requires the same source revision and exact original data; it rejects the entire import if any row is invalid, and keeps conflicting local edits. Browser draft storage is best effort.

```sh
CORPSE_MONSTER_EXPORT=/tmp/corpse-monster-runtime.json cargo test --locked -p corpse-desktop --bin corpse-desktop export_current_monster_profiles -- --ignored
python3 tools/monster-editor/build.py --runtime /tmp/corpse-monster-runtime.json --output /tmp/Corpse-Gods-Monster-Editor.html
node tools/monster-editor/test-editor.mjs /tmp/Corpse-Gods-Monster-Editor.html
```

The Node test covers the embedded JavaScript without a browser. For a full browser test, install Playwright and set `CHROMIUM_PATH` to a local Chromium binary if needed, then run `node tools/monster-editor/test-browser.mjs /tmp/Corpse-Gods-Monster-Editor.html`.

The native exporter starts with all Bestiary entries and adds the Flesh Administrator, Ahvamitt and eight Phantasmii Nightmare tiers. It does not use a save or existing actor. It uses the Bestiary's revisioned birth constructors, current roaming recipes and setup admission, the twenty-floor route, the actual Godbeast cadence and event eligibility, and relevant scripted constructors. Unresolved special placements and summons are identified as conditional, with a source reference rather than invented game floors. Runtime disguises, transformations, mounts, buffs, summons, depth transfers, and legacy saves can differ; listed birth stats aren't a live matchup or exhaustive variants. Factory-local ability metadata and editable Bestiary mechanics are kept separate. Nominal melee is the actual Bestiary projection before damage reduction and variance. Offense and Defense are additionally included as authoring values. Only a reviewed implementation of the exported proposals can alter generation or mechanics.
