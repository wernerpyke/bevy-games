# Roadmap: game-kit

Next free ID: `gk008`.

Open items for the shared code (`crates/game-kit/`). The rules for all roadmaps and the list of roadmaps are in `dev-docs/ROADMAP.md`. Done items are in `dev-docs/ROADMAP-completed.md`.

### gk001. Map format and tooling (priority 1)

Maps are text files with front matter and one drawn grid, one character per cell (`dev-docs/extensions/map-files.md`, `games/long-way/docs/maps.md`, `adr-x18`), read from disk (not built in since `adr-e11`) and parsed by our own code (`adr-lw8`). Done since this item was written: three Long Way maps joined by exits, entries and seamless doorways with a registry and a link check (`adr-x30`, `adr-x31`); an occupancy grid and A* path finding from the collision outlines (`adr-x23`); F1 reloads the map from disk on native (`reload.rs`, `adr-rt8`); the front matter holds nested blocks (`exits:`, `entries:`, `background:`), and a legend entry can carry settings (`adr-x25`, spawners).

Open, in three parts:
1. **Loading.** A Bevy asset loader with hot reload, so an edited map shows without a rebuild, also on the web build (F1 is native only). Validation with clear errors and line numbers. Dynamic obstacles (doors, destroyed objects) that rebuild one cluster (the kit has temporary blocked areas, `adr-x48`). A broad phase if many moving bodies come.
2. **Data beyond one grid.** Several layers (ground and objects), objects with their own settings, areas with triggers or dialogue, enemy paths, and typed values (numbers, lists, nested data). Options: more grids in one file (a `layer:` name per grid), a companion YAML or TOML file, chunk files for large maps, or seeded generated maps that return the same `Map` as the parser. Keep the parser behind one function (`parse`) so the format can change without touching the spawn code. Check any parser crate for wasm and the pinned Rust and Bevy.
3. **A visual editor.** Edit a map by clicking cells and save it in the text format, which stays the source of truth: a round trip must not change what the user did not edit (comments, rulers, row labels, blank footprint cells, front matter). The parser does not keep these, so the editor needs a writer that edits the text in place. Options: an in-game editor on the F3 grid and debug tools (Rust, native and web, draws the real art and footprints), or a separate tool (the language rule: Rust, Lua and shell only). Features: paint and erase with a legend kind, undo, live footprints and groups (`gk003`), the player start, resizing, errors from `parse`, and keeping `origin` and the row labels right. Existing editors (Tiled, LDtk, Ogmo) need their own formats, so they are not a fit for now. Build it after parts 1 and 2 settle.

Known issue: in Long Way, a run that walks from map 2 into map 3 through the marker exit and then presses F1 logs `WARN bevy_ecs::error::handler: ... Entity despawned` once. A queued command targets an entity that is already despawned. A run that starts in map 3 and presses F1 does not log it. It also appears at `3e2d245`, before the map root (`adr-x58`), so the root did not cause it. It is not yet known whether the warning comes from the map change or from the reload. Reproduce with `script long-way "wait:0.5;goto:2;wait:0.5;teleport:-520:-235;hold:right:1.5;wait:1;hold:f1:0.1;wait:0.5;quit" --debug`, build with the Bevy `debug` feature to get the command's name, then make the command skip a missing entity or run before the despawn.

Decide each part when a map needs it. Tiled maps (`bevy_ecs_tiled`) would touch all three and the ground layer (`gk002`).

### gk002. Tile layer and background patterns (priority 2)

Done: a decorative ground, a colour and random tile images per map (`adr-x36`, `adr-lw26`). Using the tile layer for the R-Town ground is `rt001`.

Open:
- **A tile layer** with blocking tiles, so maps can draw grass, paths, stone and water. The R-Town pack's `0-tileset.png` (a 16 px grid of 20x12 tiles) is the first source. Considerations: how a map file describes the layer (ties in with `gk001`); a maintained crate that fits the pinned Bevy version (for example `bevy_ecs_tilemap`, to be checked) or custom code, with chunked drawing for a 60x60 map; the draw order (`BACKGROUND_Z` and its sublayers); blocking tiles such as water feeding `CollisionWorld` (`adr-rt5`) in the same clusters as objects; the terrain tiles packed into an `.aseprite` file with tags (`adr-rt1`, `adr-rt6`); and whether the kit or the game owns the layer.
- **The `pattern` mode** of the `background:` block. It is reserved and the parser rejects it (`adr-x36`). Decide how a pattern is written (a short repeat of image names, or a tile image per cell row) and how it combines with `jitter` and `scale`. It may be enough for a tiled R-Town ground. Ask the user what a pattern should look like before inventing the format.

### gk003. Collision groups (priority 3)

Goal: blocked areas match what the player sees, and the developer can tell why. Long Way's known issue with groups (a shrub next to a tree canopy) is in `games/long-way/docs/collision.md`, "Known issues".

Every kind has a rectangular footprint (`Kind::footprint`), and objects are grouped when footprints overlap or touch, also at a corner (`adr-lw14`, `adr-lw23`). A member of a group blocks its anchor cell (a tree: its trunk cell, `adr-lw18`) and a lone object blocks a thin band (`adr-x20`, `adr-rt9`). Weak points: the canopy counts as much as the trunk, and the rule is invisible. Steps, in the suggested order:
1. Show groups in the debug tools: draw each footprint, colour it by group, print the group size, and let a scripted run print the groups of a map.
2. A solid shape per kind apart from its footprint (the cells that hold the trunk or base), preferably from a named Aseprite slice such as `solid` (check that `bevy_aseprite_ultra` reads slices), else a table per kind. Group on the solid cells and keep the footprint for placement and sorting.
3. Decide by gap width, not cell adjacency: the Long Way player is 28 px wide. A solid hedge needs its own kind or a legend parameter.
4. Keep corner contact for solid cells, drop it for canopy cells.

Known issue: the kit groups items of one size only, so the game expands footprints into cells first. A per-item footprint in `game_kit::groups` would be cleaner, and R-Town would follow.

### gk004. One input layer (priority 4)

Done: the kit turns a mouse click into a world position (`pointer.rs`, `WorldClick`, `adr-x42`). Long Way keyboard-only play is `lw003`.

Goal: no game reads `KeyCode` or mouse buttons directly. Today R-Town has its own `PlayerInput` (`games/r-town/src/input.rs`, `adr-x22`) and Long Way reads keys in `player.rs` and `hud.rs`. Considerations: named actions with default bindings a game can override, then rebinding and gamepads; keyboard and mouse writing the same state, last device wins; mouse aim for R-Town through the pixel camera (`pointer::cursor_to_world`) as an aim direction; the script runner writes into `ButtonInput` and must keep working; touch on the web (a first touch could send `WorldClick`); wasm differences (pointer lock, the browser scrolling on arrows and Space, Escape leaving full screen: the window's `prevent_default_event_handling`). Keep game actions out of the kit (`adr-x12`).

### gk005. Screens and app states (priority 5)

Done in the kit: screen regions, the HUD bar, `AppState` with loading, title, playing and game over, and pause with a dim layer and an empty `PauseDialog` (`adr-x34`, `adr-x35`). Jet pauses on Escape and restarts on Enter after game over. Long Way's death, restart and screen content are `lw005`.

Open:
- **Title and game over screens** on the full window with their own background (`state_root`); the title may need the game camera off or a world behind it. Kit systems are not gated by state, so a game must not spawn the player in the title.
- **The pause dialog** sits in the game region and may need a full-window position.
- **The overlay mode:** the HUD over a full-window game view. It is computed and tested but not used; its transparent root and picking need a try. A `ViewportNode` spike if one UI tree for all modes is wanted (not checked on wasm).
- Mouse to world must use the game viewport in every mode.

### gk006. Move Jet mechanics to the kit when a second game needs them (priority 6)

Goal: general mechanics that Jet built stay in Jet until a second game needs them (`adr-x12`), then move to `game-kit` with their tests (`adr-w7`). Ask the user before each move. Candidates:
- **The swarm follower** (`games/jet/src/swarm.rs`, `adr-x66`): the steering system, the fields resource and its rebuild, separation by body width, the large-body fit, and the F3 arrow view. The module comment lists the parts. The pure core is already in the kit (`flow_field`, `steering`, `adr-x67`).
- **The ricochet** (`games/jet/src/ricochet.rs`, `adr-jt23`): a body launched along a direction until the leading side of its box meets a blocked area or the map edge. Its pure core (`fly`, `leading_points`, `ricochet_direction`) is plain Rust and would sit next to `collision::ray_distance`. The plugin is tied to Jet types (`EnemyHurt`, `EnemyKind::ricochets`, `Swarmer`, the `Move_Damaged` tag). A kit version needs a message or component for "launch this body", and a hook for the end of the flight. Long Way's knockback (the ice ring's push, the tornado's bump) is the likely second user: compare it before designing the kit API.

Considerations: move the pure core first (as `adr-x66` did), and only then a plugin, when the second game shows which parts it needs.

### gk007. Kit module structure (priority 7)

Goal: each kit helper lives next to its job, so Claude finds it and no module writes it again. From the kit review of 2026-11 (item 19, not part of its five steps), checked against the code on 2026-11-25:
- Rect helpers are written again in several modules. A small `geom` module would hold them, with `area::closest_point` and `distance_to_rect`.
- `debug.rs` imports `rects_overlap` from `map_transition`.
- `ease_out` is in `area.rs`, and the Long Way weapon menu now uses it too.
- `map.rs` and `map_edge.rs` depend on each other, and so do `hud.rs` and `screen.rs`.
- `animation.rs` has three nearly identical "wait for the asset" systems.
- Low: a few `let Ok(..) = q.single() else { return }` could be `Single`.

Considerations: pure moves with `pub use` at the old paths, so the games do not change. Do it when a kit change touches these modules anyway. Large file sizes are partly tests (760 of the 1,219 lines in `collision.rs` were tests), so size alone is no reason to split.
