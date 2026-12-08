# CLAUDE.md

## IMPORTANT: start the Rust LSP at the beginning of every session

**After the first prompt of every session, before doing anything else, start the Rust LSP server.** Do this even if the first prompt does not look like a coding task.

1. Load the deferred tool: ToolSearch with `select:LSP`.
2. Make one LSP call on a Rust file to start rust-analyzer, for example `documentSymbol` on `games/long-way/src/main.rs`. If it answers that the server is starting, carry on with the user's request and retry before you first need it. Indexing Bevy takes about a minute.
3. Use the LSP for definitions, references, types and dependency APIs (goToDefinition, findReferences, hover, workspaceSymbol), including `bevy-src/` and `~/.cargo/registry/src/`. Use `Read` for a known line range, and grep for text (docs, maps, `.ron` files, comments). Do not use `cat`, `sed` or grep to find Rust symbols. When `findReferences` returns nothing, check the position with `workspaceSymbol` before you believe it: a wrong position also returns nothing.

## Purpose

A workspace for 2D pixel art games built with Bevy (Rust). Long Way is a real-time top-down RPG (`games/long-way/docs/adr.md` adr-lw7). Several games are developed side by side. Claude writes all code. The user makes architectural decisions and does not hand-write code.

Game designs are not defined yet. Ask the user for design details before inventing mechanics.

User context: knows common game engine architecture and mechanics, so do not explain basics. Prior engines: LOVE2D, Pyxel. Pixel art editor: Aseprite. Prefers Rust for its strict compiler and linter.

## Conventions

- **Git:** Do NOT commit unless the human confirms. Include commits as steps in plans, but ask first. Remote is `https://github.com/wernerpyke/bevy-games.git`, branch `main`. Do not push unless asked.
- **Languages:** Rust (game), Lua (Aseprite scripts), shell (launchers). No Python and no `uv`. Ask before adding any other language (`dev-docs/adr/WORKSPACE.md` adr-w2).
- **Map legends** (`adr-x37`, `dev-docs/extensions/map-files.md`): the player is `@`. Features are letters, with upper and lower case for variants (`G` and `g`). Enemies are special characters (any ASCII punctuation except the reserved `. | "`, for example `! # $ % & * + ^ ~`). Pickups are digits. Use this for every new legend entry.
- **Diagrams:** Mermaid only. Rules and sequence diagram template in `dev-docs/diagrams.md`. Read it before writing a diagram.
- **Decision records:** Add an entry in `dev-docs/adr/<TOPIC>.md` for every architectural decision the user makes. Record why, not implementation details. Format in `dev-docs/adr/README.md`.

### Documentation

| Location | Purpose | Audience |
|---|---|---|
| `CLAUDE.md` | Machine-readable project reference | Claude |
| `docs/` | User-facing guides. `docs/README.md` is the single entry point: quick start, commands, all troubleshooting. | Humans |
| `dev-docs/` | ADRs, Bevy notes, extensions, roadmap, plans. Map in `dev-docs/README.md`. | Contributors |
| `games/<game>/docs/` | One game: values, object kinds, source layout, art pipeline | Contributors |

- Keep general rules in `dev-docs/extensions/` and game values (sizes, speeds, art pixels, object kinds) in the game's docs. Do not mix them in one file.
- Do not create a `notes/` folder. `dev-docs/` keeps developer material out of any shipped web build.

### Plans

- Write a PLAN to `dev-docs/PLAN-{description}.md`.
- Always add a final step that migrates lasting content: user guides and troubleshooting to `docs/`, technical decisions and context to `dev-docs/`.
- When a plan is completed, migrate the content, then delete the plan file. Git history keeps it.

### Roadmap

Open items are split by area, and each roadmap has its own ID prefix (`adr-w9`):

| Roadmap | Prefix |
|---|---|
| `dev-docs/ROADMAP.md` (workspace: web build, disk use, dev scripts; also the rules for all roadmaps) | `ws` |
| `dev-docs/extensions/ROADMAP.md` (game-kit) | `gk` |
| `games/long-way/docs/ROADMAP.md`, `games/r-town/docs/ROADMAP.md`, `games/jet/docs/ROADMAP.md` | `lw`, `rt`, `jet` |

An ID is the prefix and a three-digit number, for example `gk004`, never reused or renumbered (`adr-w8`). Each roadmap has a "Next free ID" line under its title and is sorted by the priority number in each heading. Put an item in the roadmap of the code it changes, and split an item that has work in two areas. Refer to an item by its ID. Each item has an H3 heading with paragraphs on goal, considerations and known issues or learnings. When an item is done, move it to `dev-docs/ROADMAP-completed.md` (no ID, name its area) and update the documents that cite its ID.

## Games and workspace rules

| Game | Crate and folder |
|---|---|
| Long Way | `long-way`, `games/long-way/` |
| R-Town | `r-town`, `games/r-town/` |
| Jet | `jet`, `games/jet/` |
| Shared code | `game-kit`, `crates/game-kit/` (a library, not a game) |

Rules (`dev-docs/adr/WORKSPACE.md` adr-w4 to adr-w6):
- Every game is a workspace member in `games/<name>/` with its own `src/` and `assets/`. Crate name and folder name are the same, in kebab-case.
- Games are self-contained. A game never depends on another game's crate or reads another game's assets.
- Art is copied into the game that uses it. A palette or sprite used by two games is copied twice.
- Shared code lives in `crates/game-kit/` (`adr-x12`). **Before you write game code for movement, draw order, collision, maps, projectiles, particles or the HUD, read the symptom index in `dev-docs/extensions/README.md`.** The module table is the `//!` doc of `crates/game-kit/src/lib.rs`. A kit feature derives, requires or warns about what a spawn site needs (`adr-x56`): never repeat a kit constant or rule by hand. Add code to the kit only when a second game needs it, or when the user says so. Otherwise keep it in the game. Ask first when it is not clear which case applies. A game keeps its own values, object kinds, art and rules. The kit has no assets and no game types. Build and test it alone with `./dev-scripts/rust.sh test game-kit`.
- Dependency versions are set once in the root `Cargo.toml` under `[workspace.dependencies]`. Games use `bevy.workspace = true`. Build profiles are set only in the root `Cargo.toml`.
- All commands name the game. When a request does not say which game, ask.

## Targets and scope

- macOS (native) only. The web build (WebAssembly) is paused (`dev-docs/adr/ENGINE.md` adr-e11): do not check it, and a dependency need not support it. Maps are read from disk, not built in, so a map edit needs no rebuild.
- 2D only. Disable unused Bevy default features where practical.
- Pixel art rendering: nearest-neighbour sampling, integer scaling, fixed low-resolution camera.
- Long Way is real-time: movement and collision use `time.delta_secs()`. It is not turn-based or grid-locked (adr-lw7). R-Town is also real-time (`games/r-town/docs/SPEC.md`), and so is Jet (`games/jet/docs/SPEC.md`). Other games state their own timing model, so ask.

## Working rules

1. Ask before making an architectural decision (state layout, plugin boundaries, save format, crate choice). Give a recommendation with a short trade-off.
2. Default to a maintained crate when one exists and supports the pinned Bevy version. Write custom code when a crate is stale or too heavy. Say which you chose and why. Crate versions are in `dev-docs/adr/ENGINE.md` adr-e4. Long Way uses its own collision (adr-lw1). Do not add a physics crate (`dev-docs/adr/ENGINE.md` adr-e10).
3. Bevy is pinned to 0.20.1 in the root `Cargo.toml`. Check every Bevy ecosystem crate for compatibility with that version before adding it.
4. Bevy APIs change between releases. Do not rely on memory or older examples. Bundles such as `SpriteBundle` are removed. Use required components.
5. Bevy reference order: (a) `bevy-src/` (git-ignored shallow clone of tag `v0.20.1`; update it when the version changes), especially `examples/` and `_release-content/migration-guides/`; (b) the LSP on dependency source; (c) docs.rs for the pinned version. Search for the exact API. Do not read whole files.
6. Read `dev-docs/bevy/notes.md` (verified patterns) before searching again, and record new verified patterns there. Keep it short. When the project uses a new Bevy concept for the first time, add its section to `dev-docs/bevy/concepts.md` (plain language, project code as the example). Put our own reusable, non-standard designs (such as `allow_sliding`) in `dev-docs/extensions/`, and link their ADR.
7. Run `./dev-scripts/rust.sh lint` before reporting work as done, and `test` for each crate you changed that has tests (`game-kit` has them; a game may have none).
8. The web build is paused (adr-e11). Do not run `./dev-scripts/rust.sh web` as a gate. When the web comes back (`ws001`), it is again run after adding dependencies.
9. When behaviour does not work in the real game, reproduce it with `./dev-scripts/rust.sh script` first, write a failing test for the cause, fix it, then rerun the script. Do not report a fix as working from unit tests alone. Say which parts you did not see on screen.
10. Match the style of surrounding code. Keep comments sparse.

## Architecture defaults (user may override)

- One Bevy plugin per feature area. Each plugin owns its components, resources, events and systems.
- Use Bevy `States` for app flow (loading, menu, playing, game over) and a sub-state or resource for play mode.
- Use events or messages between systems. Do not call across plugins directly.
- Keep game rules in plain Rust functions and types that do not need Bevy, so they are unit testable.
- Draw order comes from `crates/game-kit/src/layers.rs` and a game's own overrides (adr-x9, adr-x14). Do not write bare z numbers or `GlobalZIndex` values elsewhere. Debug drawings are sprites on the right layer, not gizmos.
- Use `bevy_asset_loader` style loading states so a game does not show missing assets.

## Tests

Read `dev-docs/testing.md` before you write or change a test, in any crate. Key rules:

- **Where tests go (`adr-w7`):** code in `game-kit` is tested in `game-kit`. A game adds unit tests only for mechanics that are not in the kit, inline in the file they test. Do not test kit behaviour (collision, map parser, depth sort) or its map files in a game, so maps can change freely. When a game rule moves to the kit, move its tests too.
- **Prove that each test can fail.** Break the line the test targets (remove the guard, swap the checks, change `<` to `<=`). Run the test, see it fail, then undo the change with Edit (not `git checkout`). A test that still passes is wrong.
- **Make the input cross the boundary that the name describes.** For "X wins over Y", X and Y must happen in the same step. For "ignored while Z", send the input while Z is active, in a later frame.
- **Assert exact values.** Do not put asserts inside an `if let` or `match` arm that may not run. Do not stop at `is_some()`, `is_ok()` or `matches!(x, Variant(_))`.
- **Vary the fixtures, and test every arm.** Use different cell sizes, origins and scales. Test each direction, input order and error message.
- **Do not add duplicates.** Read the module's tests first and make an existing test stronger instead of adding a looser copy. Do not test Rust, glam or Bevy behaviour. Use neutral values in kit tests, never game values.

## Art

Pipeline, palette rules and the list of copied files: `games/long-way/docs/art-pipeline.md`. Read it before any art work. Key rules:
- `.aseprite` files are the source of truth. Exports in `assets/generated/` are never edited by hand.
- **Animation speed is set as frame durations in the `.aseprite` file, not in code** (`adr-a6`). Do not use `Animation::with_speed` for a fixed animation. `set_durations` overwrites the file, so look at `git status` first. Rules: `dev-docs/extensions/pixel-art.md`, "Animation speed".
- **Do NOT copy, import, convert or reference any file from `~/Dark/graveyard_shift/diodrama-assets/` until the user names that file.** Never modify or delete anything there.
- Mark Claude-drawn placeholders with the `_placeholder` suffix.

## Commands

Use the wrapper so one allowlist rule `Bash(./dev-scripts/rust.sh:*)` covers all of them. Call it bare: no pipes, `;` or `$(...)`.

- Build, test: `./dev-scripts/rust.sh build|test [game]` (no game means all games)
- Run: `./dev-scripts/rust.sh run <game> [map]` (a map name such as `3` or `3.txt` starts in that map; add `--debug` to start with the F2 info box and the F3 grid visible, and `--skip-title` to skip a title screen; `--script "<commands>"` runs script commands at the start and leaves the game open, for example `--script "pickup:energy_red:2"` in Long Way; the flags are not passed to cargo)
- Scripted run: `./dev-scripts/rust.sh script <game> "<commands>" [map-file]` (the optional map file, for example `2.txt` or `2`, starts the game in that map), for example `script long-way "teleport:225:-150;hold:up:3;quit"`. **When testing or taking screenshots, always add `--debug`** (for example `script long-way "wait:0.5;screenshot:start;quit" --debug`), so the debug overlays are drawn. `screenshot:<name>` saves to `target/screenshots/<name>.png` (native only). Commands are in `crates/game-kit/src/script.rs` (adr-x5).
- Zoomed screenshot: `./dev-scripts/shot.sh <game> <name> "<commands>" [map=<map>] cx= cy= w= h= scale=` (cx, cy are world positions; the crop follows the camera). Aseprite checks: `./dev-scripts/aseprite.sh <script> <file> key=value ...`. Both are in `dev-docs/extensions/dev-scripts.md`. Allowlist: `Bash(./dev-scripts/shot.sh:*)`, `Bash(./dev-scripts/aseprite.sh:*)`.
- Lint (formats all crates with `cargo fmt` and lists the changed files, then clippy with `-D warnings`): `./dev-scripts/rust.sh lint`
- Web compile check: `./dev-scripts/rust.sh web` (paused, adr-e11; kept to bring the web back)
- Fast dev builds: `./dev-scripts/rust.sh run long-way --features bevy/dynamic_linking` (native only, never for release or web)
- Web release build: paused with the web build (adr-e11, `ws001`).
- Disk use: `./dev-scripts/rust.sh size` (sizes of `target/`) and `./dev-scripts/rust.sh prune` (see "Disk use")

## Disk use

`target/` must stay under **8 GB** (`dev-docs/adr/ENGINE.md` adr-e8: sizes, why there is no debug info, and more savings if the routine is not enough). Run this routine at the start of a session that builds Rust, after any change to `Cargo.toml`, and after work with many test rebuilds (such as mutation checks).

1. Run `./dev-scripts/rust.sh size`.
2. Over 8 GB: tell the user, then run `./dev-scripts/rust.sh prune`. Never while a build runs. It deletes the incremental cache, binaries of removed games, and debug-info objects (`.o`) in `target/*/deps` older than 15 minutes. On macOS every dev build leaves its `.o` files there and a rebuild never removes the old ones: on 2026-11-11 a day of test rebuilds left 24,000 of them (3.7 GB).
3. Still over 8 GB after the prune: find duplicate crates with `ls target/debug/deps | sed 's/-[0-9a-f]*\..*//' | sort | uniq -c | sort -rn | head`. A crate built many times means a feature or profile mismatch. Then ask before `cargo clean` (about 10 minutes to rebuild).
4. After a Bevy version or feature change, run `cargo clean` once (ask first, see 3).
5. Do not add `debug = true` or `bevy/dynamic_linking` as a default to a profile without asking. Every different Bevy feature set builds a full extra copy of Bevy (about 2 GB, 5 minutes).
6. Delete files in `target/screenshots/` when the check that needed them is done.
7. Never use `cargo clean --target <triple>`: on 2026-11-11 it deleted all of `target/` (15 GiB), not only that target. To drop only the wasm build, use `rm -rf target/wasm32-unknown-unknown`.
8. Normal sizes after a clean rebuild of all games (2026-11-11): 2.9 GB after `build`, 3.3 GB with `lint`, 3.9 GB with `test`, 4.3 GB with `web`, about 5 GB after the first `run <game>`. The first `build` takes about 9 minutes. A size near 8 GB means stale or duplicate outputs, not normal growth.
