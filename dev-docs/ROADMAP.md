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

### ws001. Web build and screen size (priority 1)

Paused 2026-11-23 (`adr-e11`): the web is not checked, and the maps are no longer built into the program. Bringing it back starts with a map source for the web (built-in copies or loading over HTTP), then `./dev-scripts/rust.sh web`.

Done: the `wasm32-unknown-unknown` target is pinned (`adr-e5`), `./dev-scripts/rust.sh web` checks that the games compile for it, and `[profile.wasm-release]` is set for small builds (`adr-e6`). No game has run in a browser yet.

Open:
- **Build and host.** The tool that turns the `.wasm` into a page (`wasm-bindgen` CLI, Trunk or another, checked for the pinned versions); the HTML shell; asset loading over HTTP behind a loading state (`bevy_asset_loader` style), including `.aseprite` files through `bevy_aseprite_ultra`; the bundled `include_str!` maps (F1 reload and the script runner are native only); `wasm-opt` and the download size; one build per game; hosting (for example GitHub Pages for `wernerpyke/bevy-games`) without `dev-docs/`; a script that builds, serves and opens the page for testing. Record the method in `dev-docs/adr/ENGINE.md` and replace the "to define" lines in `CLAUDE.md` and `adr-e6`.
- **Screen size and shape.** Long Way has a fixed 576 by 756 window (`camera.rs`); a wider window shows more world, and nothing checks that the window fits the monitor (a 720 by 945 window did not fit this Mac). Considerations: read the monitor size and pick a window that fits; fullscreen and free resize; very wide or tall windows (more world, letterbox or a limited ratio, and what the camera bounds show); the integer scaling rule in `CLAUDE.md`, which the scale of 1.40625 already breaks (a whole-number scale, or accept a fractional one and say so); the web canvas and the browser window; whether the HUD is a fixed share of the view or adapts, for example to a phone shape; high-DPI screens; tests for the layout function with many window shapes. Ask the user for the target screens (desktop only, or phones and tablets on the web) first. Builds on `ScreenLayout` and `UiScale`, which already follow the window size.

### ws002. Shared Aseprite script helper (priority 2)

Write the shared helper `dev-scripts/aseprite/lib.lua` from `games/long-way/docs/art-pipeline.md` rule 1, or drop the rule: the scripts in `dev-scripts/aseprite/` are standalone and work (`dev-docs/extensions/dev-scripts.md`). Split from `lw001`.

### ws003. Further disk savings for `target/` (priority 3)

`target/` is 2.9 GB after a clean build of all games and 4.3 GB with `lint`, `test` and `web` (5.2 GB after the first `run`; it was 25 GB before debug info was removed and 13 GB with stale and duplicate builds, `adr-e8`). `cargo-sweep` is still not installed. Only look at more savings if `target/` grows past the limit in `CLAUDE.md` ("Disk use") even with the routine. Options, each to be measured before it is kept: `split-debuginfo = "unpacked"` for `[profile.dev]` (macOS only), no incremental builds for dependencies, one shared `CARGO_TARGET_DIR` for all projects (saves space when they share a Bevy version, but all builds lock one folder), and `cargo-sweep` (`cargo install cargo-sweep`, then test that `--time` removes the right files on macOS; `rust.sh prune` already runs it when installed). Install `cargo-sweep` earlier if the project starts to use several Bevy versions or toolchains, or a shared target folder. Do not make `bevy/dynamic_linking` a default: it makes a second full set of outputs. Known learning: each game binary stays about 140 MB because Bevy is built at `opt-level = 3`. The savings came from `target/debug/deps`.
