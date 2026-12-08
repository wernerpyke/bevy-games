# Roadmap: game-kit

Next free ID: `gk009`.

Open items for the shared code (`crates/game-kit/`). The rules for all roadmaps and the list of roadmaps are in `dev-docs/ROADMAP.md`. Done items are in `dev-docs/ROADMAP-completed.md`. Ask the user before each design decision.

### gk008. A despawn warning after a map change and F1 (priority 1)

In Long Way, a run that walks from map 2 into map 3 through the marker exit and then presses F1 logs `WARN bevy_ecs::error::handler: ... Entity despawned` once: a queued command targets an entity that is already despawned. A run that starts in map 3 and presses F1 does not log it. It also appears at `3e2d245`, before the map root (`adr-x58`). Seen again on 2026-12-08.

Reproduce: `./dev-scripts/rust.sh script long-way "wait:0.5;goto:2;wait:0.5;teleport:-520:-235;hold:right:1.5;wait:1;hold:f1:0.1;wait:0.5;quit" --debug`. Next step: build with the Bevy `debug` feature to get the command's name. Then make the command skip a missing entity, or run it before the despawn.

### gk004. One input layer (priority 2)

Goal: no game reads `KeyCode` or mouse buttons directly. Today all three games do: Long Way in `player.rs` and `hud.rs`, R-Town in `input.rs` (`PlayerInput`, `adr-x22`), Jet in `input.rs` and `flow.rs`. The kit has the mouse part (`pointer.rs`, `WorldClick`, `adr-x42`). Long Way keyboard play (`lw003`) builds on this item.

Considerations: named actions with default bindings that a game can override, later rebinding and gamepads; keyboard and mouse write the same state, and the last device wins; the script runner writes into `ButtonInput` and must keep working. Game actions and key rules stay in the game (`adr-x12`). Touch and browser key handling wait for the web build (`ws001`).

### gk002. Tile layer (priority 3)

For the R-Town ground (`rt001`). The pack's `0-tileset.png` (a 16 px grid of 20x12 tiles) is the first source.
1. First decide whether the reserved `pattern` mode of the `background:` block (`adr-x36`) is enough. Ask the user what a pattern should look like before inventing the format.
2. If not: a maintained crate that fits the pinned Bevy version (for example `bevy_ecs_tilemap`, to be checked) or custom code; how a map file describes the layer; whether blocking tiles such as water feed `CollisionWorld` (`adr-rt5`); and whether the kit or the game owns the layer.

### gk003. Collision groups (priority 4)

Objects are grouped when their footprints overlap or touch (`groups.rs`, `adr-x20`, `dev-docs/extensions/groups.md`). The rule is invisible, and the canopy counts as much as the trunk.
1. Show groups in the debug tools: draw each footprint coloured by group, show the group size, and let a scripted run print the groups of a map.
2. A solid shape per kind apart from its footprint (the cells of the trunk or base), preferably from a named Aseprite slice such as `solid` (check that `bevy_aseprite_ultra` reads slices). Group on the solid cells. This fixes the known shrub issue in `games/long-way/docs/collision.md`.
3. A footprint per item in `neighbour_groups`, which takes one size for all items today, so the games stop expanding footprints into cells first.

### gk001. Visual map editor (priority 5)

Edit a map by clicking cells, and save it in the text format (`map-files.md`), which stays the source of truth. A round trip must not change what the user did not edit: comments, rulers, row labels, blank footprint cells and the front matter. The parser does not keep these, so the editor needs a writer that edits the text in place.

Options: an in-game editor on the F3 grid (Rust, draws the real art and footprints), or a separate tool (Rust, Lua or shell only, `adr-w2`). Features: paint and erase with a legend kind, undo, the player start, resizing, and errors from `parse`. Existing editors (Tiled, LDtk, Ogmo) need their own formats.

### gk006. Move Jet mechanics to the kit when a second game needs them (priority 6)

Mechanics that Jet built stay in Jet until a second game needs them (`adr-x12`). Then they move to the kit with their tests (`adr-w7`), the pure core first. Ask the user before each move. The module comments list the parts:
- The swarm follower, `games/jet/src/swarm.rs` (`adr-x66`). Its pure core is already in the kit (`flow_field`, `steering`, `adr-x67`).
- The ricochet, `games/jet/src/ricochet.rs` (`adr-jt23`). Long Way's knockback is the likely second user.

### gk007. Kit module structure (priority 7)

Goal: each kit helper lives next to its job, so no module writes it again. Checked against the code on 2026-12-08:
- Rect helpers are written more than once: `rects_overlap` (`map_transition/seamless.rs`) and `hitbox::overlaps` do the same job. A small `geom` module would hold them, with `area::closest_point` and `distance_to_rect`.
- `debug.rs` imports `rects_overlap` from `map_transition`.
- `ease_out` is in `area.rs`, and the Long Way weapon menu uses it too.
- `map.rs` and `map_edge.rs` depend on each other, and so do `hud.rs` and `screen.rs`.
- `animation.rs` has three nearly identical "wait for the asset" systems.
- Low: a few `let Ok(..) = q.single() else { return }` could be `Single`.

Do it when a kit change touches these modules anyway, as pure moves with `pub use` at the old paths. Size alone is no reason to split a file: much of `collision.rs` (1,363 lines) is tests.
