# Debug tools

Visual debug tools drawn in the game: a grid, an info box and a collision overlay.

## Summary

- **Grid.** A red grid with one line per cell, numbered along the edges.
- **Info box.** A text box where any system shows live values.
- **Collision overlay.** The collision outline, interior shapes and feet markers, drawn as sprites.
- **Movement debug.** Magenta paths and goal squares of every mover and orange squares at the spawners (`movement_debug.rs`), on `MOVEMENT_DEBUG_Z`. It follows the F3 switch.

The sizes of lines, ticks, labels and markers are tuned for a cell size of 64 and scale with `cell_size` (adr-x17), so the overlay looks the same at any art scale.

All tools are sprites or UI on named layers ([draw-order.md](draw-order.md)), not gizmos, because gizmos always draw on top.

## Status

| Tool | Code today | Shared? |
|---|---|---|
| Grid and info box | `crates/game-kit/src/debug.rs` | Shared, configured by `DebugPlugin` fields |
| Collision overlay | `crates/game-kit/src/collision_debug.rs` | Shared, uses the collision extension |
| Movement debug | `crates/game-kit/src/movement_debug.rs` | Shared, uses the enemy movement extension |

Decisions: `adr-x3`, `adr-x6`, `adr-x9`, `adr-x12`, `adr-x14`, `adr-x28`.

## Specification

### Grid (key F3)

1. Lines at every `cell_size`, in `grid_color`, over the area the camera shows (the `GameCamera`, orthographic). Thin sprites on `grid_z` (default `GRID_DEBUG_Z`). The grid follows a scrolling camera: it is rebuilt when the camera crosses a line.
2. Column numbers stay on the top edge and row numbers on the left edge of the view, also while the camera moves.
3. `grid_origin` sets where (0, 0) is: `Center`, `BottomLeft` or `World(Vec2)`. `BottomLeft` is the corner of the visible area, which moves when the window is resized or the camera moves. Use `World(Vec2)` for a fixed origin.
3b. `DebugGrids` (a resource, empty by default) holds one `GridRegion { origin, rect }` per map. When it is not empty the grid is drawn once per region in view: lines only inside the region, numbers counted from the region origin, the info box "cell" and "x/y" counted from the region that holds the feet. `map_transition.rs` fills it from the active maps. Column labels stay on the top edge of the view but not above their map, row labels on the left edge but not left of their map. The lines at the top and right edge of a map have no label. With no regions there is one grid from `grid_origin`, as before.
3a. `DebugSettings::rows_from_top` is `None` by default. A game with a `top-left` map file sets it to the number of map rows (R-Town does this at startup from `Map.origin`). Row numbers on the grid and the "cell" and "x/y" rows of the info box then count down from the top, so they match the file. Only the numbers change, not the lines.

### Info box (key F2)

4. A text box at the top left, in the HUD layer (`hud_z_index`). It shows the grid position, cell and world position of the feet of the entity with the `Controlled` component, named by `target_name` (Long Way: "player").
5. A system shows a value with `ResMut<DebugInfo>` and `info.set("label", value)`. Rows keep the order of first use.

### Collision overlay (follows F3)

6. Yellow lines are every outline edge, with a tick on the blocked side. Cyan boxes are interior shapes. White boxes are solid bodies (`SolidBody`, `adr-x68`): the area round the feet as grown for the walker. They follow the body every frame, are redrawn when the area changes and go when the body goes. Green squares are the feet of every `DepthSort` entity.
7. All are sprites under one root entity with a `Visibility`, on the feature debug layers. The overlay is drawn once in `PostStartup`, after every blocked area is registered.

## Usage

- Run with `./dev-scripts/rust.sh run <game> --debug` (also `script`). The flag sets `GAME_KIT_DEBUG=1`, and `DebugPlugin::new` reads it into `DebugPlugin::start_visible`. Without it the tools start hidden. F2 and F3 toggle them either way. A web build has no flag, so the tools are off there (`adr-x28`).
- Add `Controlled` to the player entity. Add `DebugPlugin::new(cell_size, grid_color, grid_origin)` (set `target_name`, `grid_z` or `hud_z_index` with struct update syntax) and `CollisionDebugPlugin::default()` (fields `outline_z`, `interior_z`, `body_z`, `feet_z`).
- Report a value from any system through `DebugInfo`.
- Add a new tool as a new system in the kit `debug.rs`, with a key toggle in `toggle_tools` and a field in `DebugSettings`.

## Limits

- Not seen on screen by Claude except through scripted screenshots ([dev-feedback.md](dev-feedback.md)).
- The outline and interior areas are static. Areas added after `PostStartup` are not shown. Solid bodies and feet follow their entities.
- Remove the tools or gate them behind a debug feature before a release build.
- With a bottom left origin the column 0 label and the top row label used to overlap; the row label on a map's top edge is now skipped.
- The grid, the collision overlay and the movement overlay each draw their own lines. Only one constant is shared and the drawing code differs, so a shared line helper was considered and rejected (kit review, 2026-11).
