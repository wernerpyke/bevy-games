# Roadmap: R-Town

Next free ID: `rt003`.

Open items for R-Town. The rules for all roadmaps are in `dev-docs/ROADMAP.md`, and the kit items in `dev-docs/extensions/ROADMAP.md`. Done items are in `dev-docs/ROADMAP-completed.md`. Deferred design topics (combat, hit points, death and restart, progression, interaction, audio) are in `SPEC.md`, sections 7, 8, 12 and 13, not here.

Kit items that R-Town waits for or uses: `gk002` (tile layer), `gk003` (collision groups), `gk004` (one input layer, which replaces `src/input.rs`).

### rt001. Tiled ground (priority 1)

R-Town draws the ground as one flat colour (`GROUND_COLOR` in `src/map.rs`). Water is an ordinary map object kind until tiled ground exists (`adr.md`, nine `water_*` kinds). Goal: draw the ground and water with the tile layer of `gk002`, from the pack's `0-tileset.png`, and decide whether the water kinds become blocking tiles. Split from `gk002`. Waits for it.
