# R52 Game Text Editor
This is an opt-in developer tool, not part of the Windows game. It builds a self-contained HTML file that runs offline. It does not modify the game or send anything automatically.

```sh
CORPSE_TEXT_EXPORT=/tmp/corpse-runtime.json cargo test --locked -p corpse-desktop --bin corpse-desktop export_current_game_text -- --ignored
python3 tools/text-editor/build.py --runtime /tmp/corpse-runtime.json --output /tmp/Corpse-Gods-Text-Editor.html
```

Use the type selector and search to locate copy. Original text is immutable in the editor; each entry takes a replacement. Export sends all edits, even hidden by a filter, with stable entry IDs, original text, source references, and the source commit. Import accepts only the same source revision and matching originals; current local edits win conflicts. Browser draft storage is best-effort. Export a JSON file before moving or deleting the HTML file.

**Starter scope:** current divine ability names and right-click descriptions, current base jewelry names and descriptions, short potion copy, creature and Bestiary authored prose, selected HUD labels, and tile/creature scene templates. Native projections show the current R52 ability wording and tier-one jewelry examples. This is not an exhaustive localization inventory. In particular, not every dynamically assembled creature mechanic, game log, warning, menu, or legacy state is indexed. When applying an export, verify each source and original again rather than globally replacing matching strings. Templates must keep appropriate placeholders; replacement spelling cannot change canonical game IDs or rules.

Build cost: scans the selected source bytes and catalog rows, sorts O(R log R) for R displayed entries, and embeds O(R + text bytes) output. The browser scans O(R + searchable text bytes) per filter change, renders at most 24 records, and stores/exports O(E + edited text bytes) for E edited rows. The Rust exporter only compiles in test builds and never runs in a player build.
