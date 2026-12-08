# Roadmap: R-Town

Next free ID: `rt003`.

Open items for R-Town. The rules for all roadmaps are in `dev-docs/ROADMAP.md`, and the kit items in `dev-docs/extensions/ROADMAP.md`. Done items are in `dev-docs/ROADMAP-completed.md`. Deferred design questions are also in `SPEC.md`.

Kit items that R-Town waits for or uses: `gk002` (tile layer), `gk003` (collision groups), `gk004` (one input layer, which replaces `src/input.rs`).

### rt001. Tiled ground (priority 1)

R-Town draws the ground as one flat colour (`GROUND_COLOR` in `src/map.rs`). Water is an ordinary map object kind until tiled ground exists (`adr.md`, nine `water_*` kinds). Goal: draw the ground and water with the tile layer of `gk002`, from the pack's `0-tileset.png`, and decide whether the water kinds become blocking tiles. Split from `gk002`. Waits for it.

### rt002. Player HP (priority 2)

R-Town has no player HP: a touch removes the player (`src/death.rs`). Ask the user for the design (HP, damage, a restart) before building it. Split from `lw004`.
