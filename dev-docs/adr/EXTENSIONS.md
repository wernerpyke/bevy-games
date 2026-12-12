# Extensions: decisions

Decisions about reusable code that Long Way implements first. They were `adr-lw2` to `adr-lw11` until 2026-11-02, when the prefix changed to `x` and the numbers stayed (`adr-lw2` is now `adr-x2`). Game only decisions are in `games/long-way/docs/adr.md` and `games/r-town/docs/adr.md`.

The decisions are split by area, all with the prefix `x`. This file holds `adr-x12` and the index of the others. To find a decision, search for its ID: `grep -rn "^## adr-x23" dev-docs/adr`.

## adr-x12. Shared code lives in one kit crate, `crates/game-kit` (2026-11-02)

**Decision.** Code that more than one game uses moves into the library crate `crates/game-kit`. One crate, not several. Games depend on it through `[workspace.dependencies]`. The kit has no assets and no game values.

**Rationale.** R-Town is the second game (adr-w6). One crate means one manifest and one import path. Splitting into small crates can happen later if compile times or dependencies demand it.

**How to apply.** A game supplies its values through plugin fields and marker components, not generics or Cargo features (`dev-docs/extensions/plugin-configuration.md`). Ask before adding game specific code to the kit.

## adr-x56. A kit feature derives, requires or warns about what a spawn site needs (2026-11-25)

**Decision.** When a kit feature needs a value or a companion component at the spawn site, the kit derives the value, requires the component with `#[require]`, or warns in debug builds when it is missing. A game never repeats a kit constant or rule by hand (for example, subtracting a sort bias).

**Rationale.** The draw-order bug came back three times because each spawn site had to remember a rule (`adr-x53`). The kit review of 2026-11-23 found more of the same shape: rocks and pickups that set their sort line by hand, two sources for the feet offset, `MapId` on each map object, and `DepthSort` on projectiles and emitters. Each one can cause the same bug again. A rule that the kit enforces cannot be forgotten, and a debug warning names the entity to fix.

**How to apply.** When you add a kit component, ask what a spawn site must also add or calculate, and make the kit do it.

## adr-x57. `DepthSort` owns the feet offset (2026-11-25)

**Decision.** The distance from an entity's `Transform` down to its feet is `DepthSort::feet_offset`, and nowhere else. `Mover` has no feet offset and requires a `DepthSort`. Kit code finds the feet with `DepthSort::feet` or `depth::feet_of(transform, Option<&DepthSort>)`.

**Rationale.** `Mover` and `DepthSort` each had a feet offset that had to be equal, and kit systems read one or the other; patrol and sentry read neither. The draw line and the collision line are one line (`adr-x2`), so the component that draws by the feet is the natural owner. Every drawn sprite has a `DepthSort`, so no entity needs a second component for its feet.

**How to apply.** Set the feet offset only on `DepthSort`. Do not compute feet from a `Transform` and a constant in kit code. A game's own helper for one entity type (Long Way's `player::feet_of`) uses the same constant as that entity's `DepthSort`. When you find game code that repeats a kit constant or rule, move the rule into the kit or add a warning. List the symptom it prevents in the symptom index (`dev-docs/extensions/README.md`).


## Index

| ID | Decision | File |
|---|---|---|
| x2 | Draw order sorted by feet | EXTENSIONS-SCREEN.md |
| x3 | Collision debug overlay | EXTENSIONS-DEBUG.md |
| x4 | Forgiving collision: `allow_sliding` | EXTENSIONS-COLLISION.md |
| x5 | Debug strategy: logging and scripted input | EXTENSIONS-DEBUG.md |
| x6 | Reusable visual debug tools in `debug.rs` | EXTENSIONS-DEBUG.md |
| x9 | Draw order layers | EXTENSIONS-SCREEN.md |
| x10 | Sliding along merged outlines, into notches | EXTENSIONS-COLLISION.md |
| x11 | Map file layout: Features and Map sections | EXTENSIONS-MAPS.md |
| x12 | Shared code lives in one kit crate, `crates/game-kit` | EXTENSIONS.md |
| x13 | Map object kinds are strings in the kit | EXTENSIONS-MAPS.md |
| x14 | Kit holds default layers, games override | EXTENSIONS-SCREEN.md |
| x15 | Scripted run tool is in the kit and extensible | EXTENSIONS-DEBUG.md |
| x16 | Collision blockers are a kit component, slide values scale with the cell size | EXTENSIONS-COLLISION.md |
| x17 | Camera follow in the kit, debug sizes scale with the cell size | EXTENSIONS-SCREEN.md |
| x18 | Map files are one drawn grid in a text file | EXTENSIONS-MAPS.md |
| x19 | Debug keys F2 info, F3 grid, F1 map reload | EXTENSIONS-DEBUG.md |
| x20 | Neighbour groups in the kit | EXTENSIONS-COLLISION.md |
| x21 | Projectiles are in the kit and collide as a ground point | EXTENSIONS-COLLISION.md |
| x22 | Input starts in the game and moves to the kit later | EXTENSIONS-INPUT.md |
| x23 | Path finding on a grid built from the collision edges | EXTENSIONS-COLLISION.md |
| x24 | Strategies are components that write a goal | EXTENSIONS-GAMEPLAY.md |
| x25 | Spawner settings are legend parameters | EXTENSIONS-GAMEPLAY.md |
| x26 | A seedable random number generator in the kit | EXTENSIONS-GAMEPLAY.md |
| x27 | Hit boxes, and projectiles hit at their flight height | EXTENSIONS-COLLISION.md |
| x28 | F1 sends `ReloadMap` from the kit, and `--debug` turns the debug tools on | EXTENSIONS-DEBUG.md |
| x29 | A corner contact between blocked areas is closed with a filler | EXTENSIONS-COLLISION.md |
| x30 | Exits and entries are front matter blocks, and `player_start` marks a start | EXTENSIONS-MAPS.md |
| x31 | A map transition is run by the kit through three game hooks | EXTENSIONS-MAPS.md |
| x32 | A seamless exit joins the next map into the world, the player crosses a doorway | EXTENSIONS-MAPS.md |
| x33 | An object can be an exit: `exit_to` names the map, the game makes the touch area | EXTENSIONS-MAPS.md |
| x34 | The window is split into screen regions, each with a camera and a UI root | EXTENSIONS-SCREEN.md |
| x35 | The kit knows the app flow states, and a game fills them in | EXTENSIONS-SCREEN.md |
| x36 | A map file can describe its ground in a `background:` block, and the kit places the images | EXTENSIONS-MAPS.md |
| x37 | Map legend characters follow a fixed convention | EXTENSIONS-MAPS.md |
| x38 | The kit has a touch trigger for collectable items, and the game keeps the inventory | EXTENSIONS-GAMEPLAY.md |
| x39 | The kit starts looping animations at a seeded random frame, and depends on `bevy_aseprite_ultra` | EXTENSIONS-SCREEN.md |
| x40 | `Sentry` is one strategy that patrols until it sees the player, then pursues for good | EXTENSIONS-GAMEPLAY.md |
| x41 | The kit reports touches on the controlled entity and plays facing tags | EXTENSIONS-GAMEPLAY.md |
| x42 | The kit turns a mouse click into a world position and sends it as a message | EXTENSIONS-INPUT.md |
| x43 | Walking to a clicked place: `Mover::feet_offset`, `NavInset` and `NavGrid::nearest_reachable` | EXTENSIONS-INPUT.md |
| x44 | A click on a UI panel over the game region is not a world click: `BlocksWorldClick` | EXTENSIONS-INPUT.md |
| x45 | The kit has an image button and a gauge for the HUD; the game handles the click | EXTENSIONS-SCREEN.md |
| x46 | The kit has a `Stunned` marker and a ray test against the collision outlines | EXTENSIONS-GAMEPLAY.md |
| x47 | The kit holds the particle code (`fx`), and builds particle sheets from `.aseprite` tags at run time | EXTENSIONS-SCREEN.md |
| x48 | The kit has area geometry and temporary blocked areas | EXTENSIONS-COLLISION.md |
| x49 | Map edges: the kit owns the edge rules, and each game chooses basic or smooth edges | EXTENSIONS-MAPS.md |
| x50 | `.` can be an edge cell: the legend value, objects on the ring, footprints and the start | EXTENSIONS-MAPS.md |
| x51 | Map edges are drawn on one of two edge layers, the ground or the canopy | EXTENSIONS-SCREEN.md |
| x52 | An edge tag with several frames is a set of variants, and the kit picks one per cell | EXTENSIONS-MAPS.md |
| x53 | An object that blocks sorts at its blocked area, set by the kit | EXTENSIONS-SCREEN.md |
| x54 | A thrown projectile follows a kit path and collides where it is drawn | EXTENSIONS-COLLISION.md |
| x55 | A projectile hit names the projectile, which is removed in `PostUpdate`; a projectile can skip all targets | EXTENSIONS-COLLISION.md |
| x56 | A kit feature derives, requires or warns about what a spawn site needs | EXTENSIONS.md |
| x57 | `DepthSort` owns the feet offset | EXTENSIONS.md |
| x58 | The kit puts everything a map's `load` hook spawns under a map root | EXTENSIONS-MAPS.md |
| x59 | The map lifecycle is a plugin of its own, and R-Town uses it | EXTENSIONS-MAPS.md |
| x60 | The kit gives a `MapId` to entities spawned during play | EXTENSIONS-MAPS.md |
| x61 | Effects on the whole view are a kit concept, `screen_fx` | EXTENSIONS-SCREEN.md |
| x62 | Cell areas: a grid of filled cells that can change while the game runs, drawn in the map as an outline | EXTENSIONS-MAPS.md |
| x63 | A spawner sends groups, picks free places, and its gap can change during play | EXTENSIONS-GAMEPLAY.md |
| x64 | The game gives the map cell size, map files do not say it | EXTENSIONS-MAPS.md |
| x65 | A child sprite is drawn next to its parent by a kit component, `DrawNextToParent` | EXTENSIONS-SCREEN.md |
| x66 | Flow fields and swarm steering parts are in the kit as plain Rust; the follower system stays in the game for now | EXTENSIONS-GAMEPLAY.md |
| x67 | A flow field for a large body is built over blocked cells grown by the body's size | EXTENSIONS-GAMEPLAY.md |
| x68 | A moving solid body blocks walkers through its own edges, not through the collision world | EXTENSIONS-COLLISION.md |
