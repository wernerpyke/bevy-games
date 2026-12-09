# Roadmap: completed items

Items moved here from the roadmaps (listed in `ROADMAP.md`) when they were done. History only: the lasting rules are in the extension docs and the ADRs. Items are not numbered. Newest are at the end. Since 2026-12-08 each new entry names its area (kit, workspace or the game) after its date.

### Map backgrounds (random fill)

Done 2026-11-08. A map file has an optional `background:` block: a colour, and tile images drawn over it with a chance per cell (`fill`), a shift (`jitter`) and a size (`scale`, any number above 0). The kit parses it and places the images (`map.rs`, `map_background.rs`, `adr-x36`). Long Way draws it from `ground_tiles.aseprite` (`background.rs`, `adr-lw26`). Each cell rolls its own dice from the map name, `seed` and the cell, so the ground is the same on every load. Not seen on screen: fill 0 and fill 1 (covered by unit tests) and the web build in a browser. The repeating pattern mode is open in `gk002`.

### Screen layout, HUD bar and app states

Done 2026-11-07. The window is split into regions with a camera and a UI root each (`screen.rs`, `hud.rs`, `adr-x34`). Long Way has a HUD bar above the game: 576 by 180 on screen, 160 art pixels high, 31.25% of the game view, in a 576 by 756 window (`adr-lw24`), with one text label in Courier Prime. A `GameCamera` marker replaced `Camera2d` in every kit query, because a second camera silently stops a `Single` system. UI is written in art pixels through `UiScale`. The kit has the app states `Loading`, `Title`, `Playing` and `GameOver`, and pause as a sub state (`app_state.rs`, `adr-x35`): the layout follows the state, pause stops virtual time, dims the game and the HUD and opens an empty dialog slot, and `--skip-title` (always on for scripted runs) skips the title once. Learnings: the first camera on a window clears all of it, so the HUD camera has no clear and its background is a UI node; a UI root with no target goes to the camera marked `IsDefaultUiCamera`, which keeps the info box and the map fade in the game region; macOS shrinks a window that is taller than the screen, so a 720 by 945 window gave a wider view, and the window had to fit (`ws001`); the script clock now uses real time so scripts run while paused. Rules: `dev-docs/extensions/screen-layout.md`. Open: `lw005` (Long Way's screens) and `ws001` (adapting to the screen).

### Moving between maps

Done 2026-11-06 (`dev-docs/extensions/map-transitions.md`, `adr-x30` to `adr-x32`). Maps have exits and entries in their front matter. The kit checks the links between maps, runs a scene transition (fade) and a seamless transition (the next map joins the world and the player crosses a doorway), places the player at the same position along the entry strip, and eases the camera limits. The F3 grid has one grid per active map. Long Way has three maps joined by one seamless and two scene transitions. Known issues: no exit back from the second map, enemies and projectiles across a seam are not handled, `CameraBounds` is an eased box in a seamless game, and what a map keeps when the player returns (destroyed objects) is not decided (`dev-docs/extensions/map-transitions.md`, "Returning to a previous map"). The eased box means R-Town style systems that read `CameraBounds` as the map area do not fit seamless maps yet.

### Reusable dev-scripts for screenshots and art checks

Done 2026-11-05. `dev-scripts/shot.sh <game> <name> "<commands>" cx= cy= w= h= scale=` runs a scripted run with `--debug`, takes the screenshot and saves a zoomed crop in world units (`target/screenshots/<name>_crop.png`). `dev-scripts/aseprite.sh <script> <file> key=value ...` runs one of four Lua scripts in `dev-scripts/aseprite/`: `crop` (screen or world region, nearest scale), `frame_grid` (a tag or frame range as one scaled grid PNG), `check` (canvas, colour mode, layers, tags with frames and durations, palette check against the palette file (`palette.aseprite`, then named `game.aseprite`), bounds and feet row per frame, frames cut off at the edge) and `sheet_analysis` (per frame bounds and colours of a pack sheet). The crop is done in Lua and not in `script.rs`, so the kit has no new dependency. Known issues: the crop is centred on world coordinates you give, not on the player automatically; `shot.sh` reads `VIEW_HEIGHT` from `games/<game>/src/camera.rs` with a regex; `lib.lua` (art pipeline rule 1) is still not written, so the scripts stay standalone. Usage: `dev-docs/extensions/dev-scripts.md`.

### Enemies (R-Town)

Done 2026-11-04. A skeleton (random patrol within 120 px) and a goblin (pursues the player) spawn from legend entries of `test.txt` (`every=` and `strategy=` parameters), walk around trees and water with grid path finding, die when a projectile hits them, and kill the player on a touch. F1 resets the whole game state. The kit has the nav grid, goal movement, strategies, spawners, hit boxes, a seedable random number generator and a movement debug view (`dev-docs/extensions/nav.md`, `enemy-movement.md`, `spawners.md`, `adr-x23` to `adr-x27`, `adr-rt12`, `adr-rt13`). Known issues and follow-ups: the screens were not seen by Claude (the display was black during the scripted runs), no hit points or death screen, enemies may overlap, no check that a spawner stands on free ground, no rule against spawning next to the player, a fixed spawn interval only, and the sprites are one front view each.

### Projectile weapons (R-Town)

Done 2026-11-04. X fires a projectile along the player's facing at twice the walk speed. It disappears at blocked areas and the map edge (`dev-docs/extensions/projectiles.md`, `adr-x21`, `adr-rt11`). The flight, hit message and sprite turning are in `game-kit`. Input went through a game-local `PlayerInput` resource (`adr-x22`, `gk004`). Known issues and follow-ups: no damage or hit effects yet (nothing reads `ProjectileHit`), no cooldown or range, a shot stops up to 5 px before the side of a tree because it uses the player's collision areas.

### Text map files

Done 2026-11-02. A map is one text file with front matter and a drawn grid that shows every cell (`dev-docs/extensions/map-files.md`, `adr-x18`, `adr-lw8`, `adr-rt7`). The parser in `game-kit` reads blanks and `.` as empty, checks row labels, rulers and sizes, supports `origin: bottom-left` and `top-left`, and treats legend markers such as `player_start` as ordinary objects. Long Way (`rocks-test.txt`, 32x18) and R-Town (`test.txt`, 60x60, top-left) load their maps this way. The F3 grid can number rows from the top to match a top-left file. Known issues and follow-ups: no layers and one object per cell, footprint drawings are not checked against the real sizes, and the maps are bundled with `include_str!`, with a reload from disk on native.

### Shared code in the game-kit crate

Done 2026-11-02. A second game, R-Town, needed the code of Long Way, so the shared crate `crates/game-kit` was created (`adr-w6`, `adr-x12`). It holds the collision engine with merged outlines and sliding (`Blocker`, `SlideTuning`, `adr-x16`), the depth sort and default layers (`adr-x14`), the markdown map parser with string kinds (`adr-x13`), the pixel camera with a follow system (`adr-x17`), the debug grid, info box and collision overlay, and the scripted run tool (`adr-x15`). Games pass their values through plugin fields and the `Controlled` marker, with no generics. Long Way keeps `Trunk`, the player constants, its kinds and its art. The tests moved with the code, and the kit builds and tests on its own. Learnings: build and test the kit alone, because a workspace build unifies Bevy features and hid a missing `ui_api` feature. Debug sizes must scale with the cell size. Known issues and follow-ups: the scripted run tool has no way to register game specific commands yet (`adr-x15`), the kit has no camera shake or smoothing, and the scrolling debug grid was checked in R-Town only.

### Tune sliding by playing

Done 2026-11-02. The developer played with rocks and trees and accepted the slide rules as they are (`adr-x10`). The values stay: `SLIDE_RANGE_CAP` 64, `SLIDE_RANGE_FRACTION` 0.35, `SLIDE_CLEARANCE` 192, `SLIDE_DELAY` 0.2 s and `SLIDE_SPEED` 120. Options not built: a 96 px cap, or the nearest outline corner with a cap. Known issue: `SLIDE_CLEARANCE` assumes a 64 pixel cell, so write it in cells if the cell size changes. Not checked: a slide past a corner of the lower left patches, a tree touching a rock, and a flicker check of overlapping rocks over several frames.

### Rock clusters, trees and markdown maps

Done 2026-11-01. A markdown map file (replaced on 2026-11-02 by a text grid, `adr-x18`; `dev-docs/extensions/map-files.md` and `games/long-way/docs/maps.md`, `adr-lw8`, `adr-x11`) places rocks and trees. Blocked areas of trunks and rocks merge into clusters with one outline (`outline.rs`), and the player walks around the outline, sliding past edges and into notches (`adr-x10`). Draw order uses layers (`adr-x9`). The debug grid and collision overlay (F3) are sprites on the debug layers. A spec-first review of the collision code found and fixed several problems (the merge of trunks and rocks, corner-touching shapes, slide targets inside shapes). Research and geometry are in `dev-docs/extensions/collision-research.md`, the rules in `dev-docs/extensions/collision.md`, the values in `games/long-way/docs/collision.md`. Known issues and follow-ups: the player clamp to the view can move the player's feet into a shape, the player placed inside a shape can walk freely, `outline` builds one grid over all rectangles so large maps need chunking, and the maps are bundled with `include_str!`, with a reload from disk on native.

### Plugin compatibility check

Checked 2026-10-31. All candidate crates have releases that depend on Bevy 0.20. Versions and caveats are in `dev-docs/adr/ENGINE.md` adr-e4. WebAssembly behaviour of each crate is not yet verified and is checked when the crate is first added.

### Project scaffold

Done 2026-10-31. Bevy 0.20.1 (2D feature profile) with pinned Rust 1.97.1. Native build, `lint` and the `wasm32-unknown-unknown` check pass. `main.rs` opens a window with a nearest-sampling 2D camera only. The pixel art camera is done since (a fixed-height camera in the kit, `adr-e7`, `adr-x17`). The web release pipeline (`wasm-bindgen`, HTML shell, hosting) is not done and is not a roadmap item yet (`CLAUDE.md`: "Web release build (to define)").

### First test: the player walks with the arrow keys

Done 2026-10-31. The player starts in the centre and walks with the arrow keys, using the `Idle`, `Walk`, `Up` and `Down` tags of `Guy.aseprite` through `bevy_aseprite_ultra`. Code is in `games/long-way/src/player.rs` and `camera.rs`. This is the real-time movement the game uses (`adr-lw7`). It builds, lints and compiles for the web, and starts without errors. Key presses were not tested by Claude. The web build has not been run in a browser. Since then: the player is the Hunter and plays `Run`, not `Walk` (`adr-lw15`).

### Keep the player on screen

Done 2026-10-31. The player's 60x60 canvas is clamped to the visible area. The visible width follows the window aspect ratio at the fixed 180-pixel view height. The sideways walk direction was corrected (`WALK_ART_FACES_RIGHT = false`). Key presses were not tested by Claude. Since then: the view height is 1200 (`adr-e7`), the Hunter canvas is 128x128 and `WALK_ART_FACES_RIGHT` is `true` (`adr-lw15`).

### Trees in Long Way

Done 2026-10-31. `Green tree.aseprite` and `Red tree.aseprite` are copied from the legacy library and drawn near the player, each playing all 8 frames in a loop (`games/long-way/src/trees.rs`). Both carry a `Tree` marker component for the coming collision work. Both copies were resized to 128x128 with nearest-neighbour scaling (`dev-scripts/aseprite/resize.lua`); the library originals are unchanged (Green tree was 512x512, Red tree 64x64). Known issues: both trees use their own palettes (12 and 6 colours), not the game palette. Draw order was fixed (trees behind the player), not depth-sorted; depth sorting by the feet came later (`adr-x9`, `adr-x14`). Not run in a browser.

### Tree collision

Done 2026-10-31. The player cannot overlap a trunk from the left or right, can overlap it by 50% of its height when walking up from below, and can walk behind the tree from above but not into its bottom 10%. Draw order follows the feet so it passes behind and in front correctly. The rules are in `games/long-way/src/collision.rs` with 8 unit tests that pass. The blocked areas were first shown with F1 (now the F3 overlay). See `games/long-way/docs/adr.md`. Not tested by hand: the real feel at the screen edge, whether the debug gizmos draw on top of sprites, and the trunk edges (taken from art pixels) and the player's body width (20 each side, an estimate) on screen. Since then: the 50% overlap from below was replaced by a stop at the base line (2026-11-02, `adr-lw1`) and the half width is 14 (`adr-lw15`).

### Forgiving collision (`allow_sliding`)

Done 2026-10-31. `CollisionPlugin { allow_sliding }` is set to `true` for Long Way. Walking straight into a trunk stops the player. After 0.2 seconds of pushing (first 0.5, shortened after the developer tried it), if it is near an edge of the face (within 35% of its length), it slides past it and carries on. The middle of a face never slides it. With the flag off, any blocked move stops it completely. Fixed 2026-10-31 after the developer found it did not work: the push timer reset every few frames because directions were compared as floats (`adr-x5`). Verified in the real game with scripted input: from feet x = 225 the player stops at the trunk, slides left after the delay and walks on; from x = 240 (too far from an edge) it stays stopped. 16 unit tests pass. Tuning constants (`SLIDE_DELAY`, `SLIDE_SPEED`, `SLIDE_RANGE_FRACTION`) were guesses at the time and were tuned by playing later (see "Tune sliding by playing"). See `adr-x4`.

### Visual debug tools and screenshots

Done 2026-11-01. `debug.rs` (now in `crates/game-kit`) has a red grid (F3) with one line per 64 pixel cell, numbered along the top and left edges, drawn below the sprites, with a configurable origin (bottom left for Long Way). It also has an info box (F2) that any system can add values to, starting with the player's position. The scripted input tool has a `screenshot:<name>` command that saves the window to `target/screenshots/` so Claude can check the result. See `adr-x6` and `adr-x5`. Known issues: the corner label overlap (fixed later, see "Debug grid: overlapping corner labels"). With a bottom left origin the grid x numbers shifted against the world when the window was resized, because the view width follows the window aspect ratio. Fixed for Long Way: cell (0, 0) is a fixed world position (`adr-lw8`). Screenshot is native only.

### Ghost enemy and player HP (Long Way)

Done 2026-11-09 (`games/long-way/docs/adr.md` adr-lw28 and adr-lw29, `adr-x40`, `adr-x41`). The `spawn_ghost` legend entry (`!`) puts a ghost in a map when it loads, once, with no saved state. The ghost patrols near its home (`Sentry`), pursues for good when it sees the player (clear line, inside `sight`), is slow (0.3 times the player's speed) and is drawn at 60% of the art. When it touches the player it plays `Attack`, the player loses 1 HP and plays `Hurt`, and the ghost plays `Die` and is removed. The player has 3 HP, shown as a row of heart icons in the HUD. At 0 HP the player stays alive (no game over screen yet, `lw005`). The kit gained the `Sentry` strategy and sight rule, `Strategy` parsing from a legend entry, `touch.rs` and facing tags; R-Town uses them too. Known issues and follow-ups: ghosts cannot be killed yet, the hit lands when `Attack` ends (revisit with several enemies), sight is not seen blocked by a rock or tree in the real game (kit tests only), the web build was compiled but not run, and R-Town enemies were not seen after the refactor (tests only).

### Click to move (Long Way)

Done 2026-11-09 (`adr-x42`, `adr-x43`, `adr-lw30`). The Long Way player walks to the place you click with the left mouse button and goes around blocked cells. A click on a blocked or outside place goes to the nearest place the player can reach. One click sets one goal (no hold-to-follow) and the arrow keys no longer move the player. The kit gained `pointer.rs` (`WorldClick`), the `click:` script command, `Mover::feet_offset`, `NavGrid::nearest_reachable` and `NavInset`. The nav corner bug is fixed: a path leg that starts exactly on a convex box corner and heads into the box is now blocked. Checked in the real game with scripted clicks (open ground, around the tree cluster, a tree cell, the four map edges, a click during a map change, walking while a ghost hits). Known issues and follow-ups: a real mouse click was not tried (the window to world conversion and the HUD bar rejection are checked only by unit tests of the rule), the hurt animation while walking was not seen on screen, touch taps on the web are not handled, the web build was compiled but not run, ghosts now use a nav grid that is 14 px narrower on the sides and 50 px shorter at the top (they never patrol there in the current maps), and seamless joins are still not supported by nav.

### Weapons: fire ring, ice ring, tornado, fireball (Long Way)

Done 2026-11-13 (`PLAN-weapons.md`, in git history). The particle spike's code moved into the kit (`fx`, `fx_strip`, `area`, temporary blocked areas: `adr-x47`, `adr-x48`, `adr-e9`) and Long Way. Enemies have float hit points and die through `Die` (`adr-lw32`). Weapons are cast from the active weapon buttons through `CastWeapon` and hit through `WeaponHit`; every number is in `weapons/values.rs`, and the balance rules b1 to b14 in `balance.md` are enforced by tests where they can be. Each weapon was designed from the user's intent, play tested and tuned: the fire ring kills a ghost with its first tick (`adr-lw33`); the ice ring is a shield that stops at features and stuns a pinned enemy (`adr-lw35`, kit `Stunned` and `ray_distance`, `adr-x46`); the tornado is a mobile shield with a growing push edge and bumps (`adr-lw36`); the fireball is aimed by the game, steers to its target and explodes with a blast (`adr-lw37`). Learnings: particles in flight do not follow a moving emitter, so the tornado's push edge is drawn with sprites placed each frame; a particle sheet made from a growing tag starts each particle as a dot, so the fireball trail uses one full-size frame (`tail`); the weapons run after the kit moves the enemies (`WeaponSystems::Effect` after `FollowSet`), so a barrier can undo a step in the same frame. Not measured: frame time for the ice ring, tornado and fireball, and anything on the web (`PLAN-walls.md` checks all weapons). The fire wall and ice wall: `PLAN-walls.md`.

### Debug grid: overlapping corner labels

Done 2026-11-11 (found in the roadmap review of 2026-11-14), with the seamless maps (`795f692`). With the grid origin at the bottom left, the column 0 label and the highest row label overlapped in the top left corner. The row label of the line on a map's top edge is now skipped (`debug.rs`): that line has no row above it, and it is also the bottom line of the map above.

### Evaluate avian2d (closed without a spike)

Closed 2026-11-14 by the user's decision (`adr-e10`). The item was to spike `avian2d` (and `bevy_rapier2d`) against the custom collision. The custom collision has since grown a nav grid, groups, temporary blocked areas and sliding, all tested without a running world, and its rules are game rules rather than physics, so a physics crate is not wanted.

### Long Way: art pipeline (closed without being done)

Closed 2026-12-08, Long Way, in the review of the Long Way roadmap. The done parts are recorded in the ADRs (`adr-a4` to `adr-a11`, `adr-lw15`, `adr-lw28`). The sprite size rule was already answered: art is drawn at 1x or at a whole-number scale, and the scale is set in the game (`adr-a11`). The open player art questions (idle per direction, attack sheets, sprite size) are listed once, in `games/long-way/docs/player.md`, "Open". Playing `Die` moved to the death flow (`lw005`). The shared Aseprite helper became a workspace item, closed the same day (see below).

### Long Way: collision feel by play (closed without being done)

Closed 2026-12-08, Long Way, in the review of the Long Way roadmap. The item was a list of "check by playing" ideas (thinner tree footprints, gap size, the top inset under a neighbour, the lone rock band, a larger marker blocked area) with no reported problem. The user decided to drop the marker questions. The one known issue, a shrub next to a tree canopy, moved to `games/long-way/docs/collision.md`, "Known issues". The kit side of groups is still `gk003`.

### Kit: screens and app states (closed, done in Jet)

Closed 2026-12-08, kit, in the review of the kit roadmap. The kit flow (`AppFlowPlugin`, `state_root`, `PauseDialog`, the pause key) is proven by Jet: it shows a game over screen over the frozen field and a pause dialog (`games/jet/src/flow.rs`). The rest was the overlay mode, which no game uses or has asked for; `dev-docs/extensions/screen-layout.md`, "Limits", records it. Long Way's death, restart and screens are `lw005`.

### Kit: map loading and map data (closed without being done)

Closed 2026-12-08, kit, in the review of the kit roadmap. These were parts 1 and 2 of the map format item (`gk001`, which is now only the visual editor). Part 1 (loading) was mostly done: maps are read from disk and F1 reloads them (`adr-e11`), parse errors have line numbers (`MapError`), and dynamic obstacles have temporary blocked areas (`adr-x48`) and cell areas (`adr-x62`). Part 2 (several layers, objects with settings, triggers, a companion YAML or TOML file) was a list of format options that no map needed. A new item is added when a map needs one of them. The F1 despawn warning from that item became `gk008` ("A despawn warning after a map change and F1", below).

### Workspace: screen size and shape (closed without being done)

Closed 2026-12-08, workspace, in the review of the workspace roadmap (the user's decision). It was the second half of the web build item (`ws001`). No problem has been reported since the Long Way window was made to fit the monitor. Not handled: a free window shape, monitor fitting, fullscreen, and Long Way's view scale of 1.125, which is not a whole number. `dev-docs/extensions/screen-layout.md`, "Limits", records them.

### Workspace: shared Aseprite script helper (closed without being done)

Closed 2026-12-08, workspace, in the review of the workspace roadmap. The user removed rule 1 of `games/long-way/docs/art-pipeline.md` (write `lib.lua` first): the 22 scripts in `dev-scripts/aseprite/` are standalone and work. `adr-a2` in `dev-docs/adr/ART.md` is amended to match.

### Workspace: further disk savings for `target/` (closed without being done)

Closed 2026-12-08, workspace, in the review of the workspace roadmap. The item only applied if `target/` went over 8 GB even with the routine; it was 6.9 GB. The options and the learnings moved to `adr-e8` in `dev-docs/adr/ENGINE.md`, "Options".

### R-Town: player HP (closed as a duplicate)

Closed 2026-12-08, R-Town, in the review of the R-Town roadmap. `games/r-town/docs/SPEC.md` section 7 already lists hit points, damage, a death screen and restart flow as "not yet decided". The R-Town roadmap now points to the spec for its deferred design topics.

### A despawn warning after a map change and F1

Done 2026-12-09, kit (was `gk008`). In Long Way, walking from map 2 into map 3 and pressing F1 logged `WARN ... Entity despawned` once. F1 respawned the two pickups that the player had walked over, under the player's feet. In the next frame `collectable::collect` despawned a pickup, and `animation::apply_random_start` removed its `RandomStartFrame` with `remove`. When the despawn was applied first, the remove logged the warning. A run that starts in map 3 does not start on a pickup. The fix: the three one-shot frame systems in `animation.rs` use `try_remove`. Test: `an_entity_despawned_in_the_frame_its_first_frame_is_set_is_no_warning`, which collects the log, because `remove` and `despawn` bypass `FallbackErrorHandler`. Learnings in `dev-docs/bevy/notes.md`, "Pitfalls". Found without the Bevy `debug` feature (an extra Bevy build of about 2 GB): a temporary `On<Despawn<Transform>>` observer that logged the entity, its parent and a few known components.

### Keyboard-only play

Done 2026-12-09, Long Way (was `lw003`). The HUD shows the keys: Z, X, C, V on the active weapon buttons and 1 to 4 inside the gauges, which are now 28 art pixels high. The labels are made from `WEAPON_KEYS` (`hud.rs`). In an open drawer, Left and Right move a highlight that the pointer shares, Enter loads the highlighted weapon, and Escape closes the drawer. The arrows do not walk while a drawer is open, and the drawer still does not pause (`adr-lw45`). The keys came before the kit input layer (`gk004`), which can later replace the source of `WEAPON_KEYS`. Learnings: the label rows sit over the buttons and gauges with `Pickable::IGNORE`, because the active buttons rebuild their children; in the frame in which a drawer opens, the player can still take one step, because the drawer and the player plugins are not ordered. Pause and Escape are left to `lw005`.
