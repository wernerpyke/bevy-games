# Roadmap: workspace

Next free ID: `ws004`.

Open items for the workspace as a whole: the web build, disk use, dev scripts and tooling. This file also holds the rules for all roadmaps.

| Roadmap | Prefix | Contents |
|---|---|---|
| This file | `ws` | The workspace |
| `dev-docs/extensions/ROADMAP.md` | `gk` | The shared code, `crates/game-kit/` |
| `games/long-way/docs/ROADMAP.md` | `lw` | Long Way |
| `games/r-town/docs/ROADMAP.md` | `rt` | R-Town |
| `games/jet/docs/ROADMAP.md` | `jet` | Jet |

Done items from all roadmaps are in `ROADMAP-completed.md`.

## Rules for all roadmaps

- **IDs.** Each item has an ID made of its roadmap's prefix and a three-digit number, for example `gk004` or `lw012` (`adr-w9`). An ID is assigned once and never reused or renumbered (`adr-w8`). The number has three digits so that a search for `lw003` does not also find the ADR `adr-lw3`. To find an item, search for its ID.
- **New items.** Each roadmap has its own "Next free ID" line under its title. Use that ID for a new item, then increase the number.
- **Priority.** The priority is the number in the heading. Each roadmap is sorted by its own priorities, and the lowest number is next. To re-prioritise, change the number and move the item. Never change the ID.
- **Which roadmap.** An item goes in the roadmap of the code it changes. When an item has work in two areas (for example kit code and game code), split it into one item per roadmap, and let each part link to the other.
- **Merging.** When items in one roadmap are merged, the merged item keeps the lowest ID and its heading lists the IDs it absorbed. An absorbed ID is retired.
- **Done.** When an item is done, move it to `ROADMAP-completed.md` without its ID, name its area after the date (workspace, kit or the game), and update the documents that cite the ID. An item closed without being done moves there too, with the reason.
- **New game.** A new game gets `games/<game>/docs/ROADMAP.md` with the same header as the other games, a new prefix, and a row in the table above.

## Items

### ws001. Web build (priority 1)

Paused 2026-11-23 by the user's decision (`adr-e11`). No game has run in a browser yet. The `wasm32-unknown-unknown` target is pinned (`adr-e5`), and `[profile.wasm-release]` is set (`adr-e6`).

To bring it back:
1. A map source for the web: built-in copies, or loading over HTTP (the asset server already loads the art that way).
2. Run `./dev-scripts/rust.sh web` and fix what no longer compiles.
3. Decide the build tool (`wasm-bindgen` CLI, Trunk or another, checked for the pinned versions), the HTML shell, asset loading behind a loading state (including `.aseprite` files through `bevy_aseprite_ultra`), `wasm-opt` and the download size, and hosting (for example GitHub Pages, without `dev-docs/`).
4. A script that builds, serves and opens the page for testing.
5. Record the method in `dev-docs/adr/ENGINE.md`, and replace the "to define" lines in `CLAUDE.md` and `adr-e6`.

The kit input layer leaves touch and browser key handling to this item (`gk004`).
