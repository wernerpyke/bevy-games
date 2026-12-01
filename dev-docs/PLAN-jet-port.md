# PLAN: port Jet from Pyxel to Bevy

Port the Pyxel game Jet into a new workspace game, `games/jet/`. This is not a 1:1 port: the port also improves the game (larger screen, richer art, path finding, particles), and uses the kit patterns from the start.

Source brief: `~/Dark/pyxel/games/jet/BRIEF-port.md` (outside this repo). Step 0 copies its rules into `games/jet/docs/SPEC.md`, so the game docs do not depend on the Pyxel repo.

## Resume here (2026-12-01)

**Steps 0 to 8 and 8b are done, play tested, committed and pushed** (`main`). Step 8b is the liquid fill (`adr-jt25`), accepted by the user on 2026-12-01. **Next: step 9 (final check), then step 10 (migrate and delete this plan).**

Start of a session: run `./dev-scripts/rust.sh size`; read step 8b below, `games/jet/docs/SPEC.md` section 7 ("House damage") and `adr-jt25`.

Step 8b questions (all answered 2026-12-01, "Agreed" under 8b):

1. Keep the ten-level gauge, change its rule (the tables under 8b), or use an entirely different indicator (the user said they may)?
2. Must the indicator show the HP left exactly (one mark per HP), or only a rough share?
3. How high may max HP go? The user said on 2026-12-01 that a power-up will raise the house's max HP later (`rm105`). There is no house HP power-up yet; `HouseDamage::max_hp` is 3 at the start, and `house_hp:<n>` sets it in a scripted run.
4. If the art changes, the user draws it; agree the tag names first and list them in `art-tags.md` (the "When the user has drawn a file" steps below).

What step 8 left (details under step 8 "Build order"; game rules in `games/jet/docs/balance.md`, b1 to b9):

- The slime (2 × 2, HP 2, from level 3 at 20%) walks by its own flow fields (kit `blocked_for_body`, `adr-x67`), spawns only where its body can reach the house, and ricochets on its first hit (40 cells/s, 20 cells, bouncing, spinning). Play tested and accepted by the user.
- Pickups (`pickup.rs`, `adr-jt24`): one pool every 12 s, 50/50 star or shockwave, at least 6 cells from the house, 10 s on the field. The shockwave power-up (+1 cell for its own 30 s, stacking) was play tested and accepted. The star burst (`stars.rs`, 10 kit projectiles) was seen in a scripted run, not yet play tested by the user.
- The dynamic forest is a stub: `forest:<column>:<row>:<on|off>[:<width>:<height>]` (`rm104`).
- First values to tune by play: the slime level and share (`spawning.rs`), the pickup gap, distance and time (`pickup.rs`), the ricochet speed, distance and spin (`ricochet.rs`).
- Roadmap: `rm103` (move Jet mechanics to the kit with a second game), `rm104` (dynamic forest), `rm105` (more enemies, pickups, power-ups).
- Not seen on screen: the stretched shockwave sprite (a scripted `hold` releases the key before a screenshot), a star hitting a slime, a slime killed in flight. A screenshot late in a run can come out black (seen before step 8 too).

When the user has drawn a file:

1. `./dev-scripts/aseprite.sh check <file> palette=games/jet/assets/art/palette.aseprite`. A colour outside the palette: show the list and ask which to add and which to merge (`adr-a8`). Add with `extend_palette`, merge with `remap_colors`. Then make the swatch strip in `palette.aseprite` match (one 8 px swatch per entry; no repo script does this yet; a one-off script was used on 2026-12-01).
2. Agree the tag names with the user, and what each tag does in the game.
3. Update the file's row in `art-tags.md` and the palette table. Commit only when the user says so.

## History

**Steps 0 to 4 and 4b are done, play tested, committed and pushed** (`main`). Since step 4 (2026-11-28):

- `4fa1802`: 32 px cells (`adr-jt2` updated). `CELL_SIZE` 32, `VIEW_HEIGHT` 1024, HUD bar 56 px; the Pyxel sprites resized 2× again; the forest is the user's `trees.aseprite` (64 × 64, 4 variants).
- `cc14c6c`: step 4b, the game gives the map cell size and map files have no `cell:` line (`adr-x64`).
- `5231ccb`: the house tag is `Idle` (the user renamed `Smoke` and merged the smoke layer).
- `1c58013`: black line art on snow, ground `#F4F8FB` (palette index 14), every backdrop the snow colour (`adr-jt5` updated).
- The palette has 31 entries (`art-tags.md`): indexes 15 to 20 for shading, 21 to 25 added by the user, 26 to 28 the slime greens, 29 the slime orange (2026-11-30), 30 the star pickup yellow (2026-12-01).
- New art for step 8 (2026-11-30): `slime.aseprite` (64 × 64, HP 2: `Move`, then `Move_Damaged` after the first hit, `Die` on the second, `Kill` at the house), `diamond.aseprite` (pickup, empty; drawn and renamed `pickup_star.aseprite` on 2026-12-01), `power_shockwave.aseprite` (power-up, empty; drawn on 2026-12-01).
- `3da5980`: the forest picks any frame of `trees.aseprite` (kit `RandomStaticFrame`, no tree count in code). `31208bc`: `adr-jt19`, colour feedback is drawn in the art; empty `particles.aseprite`. `ce1a7b9`: the house damage gauge (`Damage_1` to `Damage_3`). The next commit: the `Charged` overlay and the drawn particles.

**The user is shading the sprites by hand for a more 3D look, a little at a time** (`art-tags.md`, "Common rules"). Do not redraw or recolour a sprite. When a file changes, update `art-tags.md` and check its tags against the code (the house tag rename broke the game once).

**Step 5 is done and committed (2026-11-29, `48974b4`), then the particles were made more spectacular after play testing: layered effects at 1:1 pixel size, a light ice dusting for the house hit, and new particle frames drawn by Claude and accepted by the user (`particles.aseprite`, `Blood`, `Ice`, `Heal`).** Kit `DrawNextToParent` (`adr-x65`) committed in `cbe15bd`. Jet: `combat.rs` (attack zone swept over the frame, `adr-jt20`; kills; `Kills`; heal charge and `Charged` overlay), `house.rs` (`HouseDamage`, gauge, `Hurt`/`Heal`, pulse, `HouseDestroyed` sent once, nothing else happens yet: game over is step 6), `effects.rs` and `assets/effects/*.particle.ron` (first values; the user tunes them), `PlayerStats` and `Travel` in `player.rs`. Scripted runs seen: a kill (blood, overlay), a hit (gauge 1), a heal (gauge gone, `Heal`, particles), a charged bump at an undamaged house (charge kept, ran out at 2.0 s), 4 hits (destroyed). Not seen: the pulse and the `Hurt` frames (too fast for a screenshot), the feel. **Next: step 6.** Q9 is answered: the user draws the colour states as tags (`adr-jt19`). Agree the tag names with the user and list them in `art-tags.md` before the code plays them.

**Step 7 is done (2026-11-30, `61c2cd5`). Next: step 8 (extension points).** The Spinners move by a flow field with steering (`adr-jt22`, `swarm.rs`); after step 7 the field and the steering parts moved to the kit as plain Rust (`flow_field.rs`, `steering.rs`, `adr-x66`, `flow-fields.md`; option B; `eddde15`); the kit `Mover`, `NavPlugin` and `MovementDebugPlugin` are removed from Jet. Details under step 7.

**Before step 7 (2026-11-30, `8af24f4`): house max HP and a ten-level gauge** (`adr-jt21`). The gauge is its own file, `house_damage.aseprite` (`Damage_1` to `Damage_10`, the `outline` layer), split out of `house.aseprite`. `HouseDamage` has `damage` and `max_hp` (3 at the start); the house is destroyed at 0 HP, so the 3rd hit now ends the game (was the 4th). The gauge plays the level nearest to damage ÷ max HP × 10. Seen in a scripted run: `Damage_3` after 1 hit, `Damage_7` after 2, game over on the 3rd. The rule stays as it is for now; step 8b revisits the indicator (the user may pick a different one).

**Step 6 is done, play tested by the user, committed and pushed (2026-11-29). ** `hud.rs` (stopwatch `MM:SS.tt`, kills, icons at the left of the bar), `flow.rs` (kit `AppFlowPlugin` in `Playing`, `Escape` pause with "PAUSED", `GameplaySet`, game over with frozen game time and a screen, `Enter` restarts through the F1 reload path; `reset_counts` in the map `load` hook). Kit: script keys `enter` and `space`. Fonts DSEG7 and DSEG14 Classic Bold (OFL). Seen in scripted runs: the HUD, a kill counted, pause, game over after 4 hits, the screen 6 s later, the restart (time and kills at zero, new house). Two early runs gave all-black screenshots after game over; undisturbed runs did not, and the user had touched the window then. Not seen in the user's play test.

**Settled 2026-11-29: the house damage is a gauge overlay** (`adr-jt19`). The user added a `damage` layer and the ping-pong tags `Damage_1` to `Damage_3` to `house.aseprite`. A throwaway test (a child sprite of the house looping `Damage_3`) showed it lines up with the house and animates; the user accepted it as the mechanism for step 5, and the test code was removed. The heal charge uses the same technique: the user drew `Charged` (frames 11–12, a looping teal sparkle) in `player.aseprite`, played on a child sprite while charged (replaces `IdleCharged` and `MoveCharged`). **All art for step 5 is drawn** (2026-11-29): the gauge, the `Charged` overlay, and `Blood`, `Debris`, `Heal` in `particles.aseprite` (one frame each; `art-tags.md`).

| Step | Commit | What exists |
|---|---|---|
| 0 | `a3a2b79` | Crate, `SPEC.md`, `adr-jt1` to `adr-jt12`, `adr-x61` |
| 1 | `262a0ad` | `assets/art/*.aseprite` on the Jet palette (`art-tags.md`, `adr-jt13`) |
| 2 | `338fc7b`, `b82b5b4` | Kit `cell_area` (`adr-x62`); map `assets/maps/1.txt` (checked by the user), house, forest, empty top HUD bar, F1/F2/F3, depth sort (`adr-jt14`, `adr-jt15`) |
| 3 | `358fd77` | `input.rs` (key rules), `player.rs` (collision `adr-jt16`, confirmed), kit `screen_fx` (`CameraShake`, `CameraFollowSet`); the camera shakes on every block except the house (`adr-jt10`) |
| 4 | `f52ff1f` | Kit spawner groups, places, `set_every`, `first_after_gap`, `CollisionWorld::is_blocked` (`adr-x63`); `enemy.rs` (Spinner, `RaidHouse`, hit on the target point, `adr-jt17`); `spawning.rs` (difficulty from the level number, `adr-jt18`); kit fix: `segment_hit` stops a line through a convex corner into a shape (Spinners had stalled at a corner contact and backed out) |
| 5 | `48974b4`, `245f321` | `combat.rs`, `house.rs` damage gauge, heal charge, `effects.rs` and layered particles (`adr-jt20`); kit `DrawNextToParent` (`cbe15bd`, `adr-x65`) |
| 6 | `f38f372` | `hud.rs` (stopwatch, kills, `hud.aseprite` icons, DSEG fonts), `flow.rs` (pause, game over, restart); kit script keys `enter`, `space` |
| 6b | `8af24f4` | House max HP, ten-level gauge in `house_damage.aseprite` (`adr-jt21`) |
| 7 | `61c2cd5` | `swarm_field.rs`, `swarm.rs` (flow field and steering, `adr-jt22`), `perf.rs` (`swarm`, `house_hp`, `JET_PERF`); kit `Mover`, `NavPlugin`, `MovementDebugPlugin` removed from Jet |
| 7b | `eddde15` | Kit `flow_field.rs` and `steering.rs` (option B, `adr-x66`, `flow-fields.md`), Jet `swarm_field.rs` removed; `swarm.rs` lists what moves with a second game |
| 8 | `1c75eca`, `5906cb0`, `2470fd7`, `04bb5a8`, and the forest stub | Kit `blocked_for_body` (`adr-x67`); enemy HP, the slime and its ricochet (`adr-jt23`), pickups and power-ups (`adr-jt24`), the star burst, the forest stub; `balance.md` |
| 8b | the liquid fill commit | The house damage is a liquid fill; a hit past full destroys the house (`adr-jt25`) |

What step 5 builds on (all in `games/jet/src/`):

- `enemy.rs`: `Enemy`, `EnemyKind` (table: speed, art; add the hit box size here), `Dead` (set at once, the `Alive` filter skips it), `remove_finished` (despawns a `Dead` enemy on `AnimationEvents::Finished`), `hit_house` (plays `Kill`, sends `HouseHit`). The Spinner's `Die` tag (grey, 2 frames) is not used yet. The sprite is on the enemy entity itself (no child, no `FacingTags`).
- `house.rs`: `House`, `HouseHit { by }` (only logged now: damage is step 5), `HousePlugin`.
- `player.rs`: `Player`, `PlayerBlocked { by: House | Wall, direction, at }` (healing reads `by == House`), `Steering`, the shockwave child one cell ahead (`Attached` marker), `SPEED`. No `HitBox` yet: the attack zone is step 5.
- Debug tools: script commands `level:<n>` and `spinner:<column>:<row>[:<target>]` (rows from the top, as on the F3 grid; targets 0 to 3 are left, right, below left, below right of the house); `JET_SEED=<n>` for repeatable runs; a Spinner still for 0.2 s logs `enemy: ... stuck at` with its cell, target and path (`report_stuck`). Filter the log with `LOG_FILTER="jet::|..."` on `rust.sh script`.
- Known limits of step 4, settled in step 7: Spinners no longer stack (separation). A Spinner can still overlap a tree sideways by up to half a cell (the ungrown areas of `adr-jt16`), but the lanes keep away from walls.
- `target/` grows past 8 GB after a day of test rebuilds: run `./dev-scripts/rust.sh size` at the start and `prune` when it is over.

## Designer's intent (from the brief)

> Jet is a simple tower-defence game. However, rather than the tower defending itself, the player character moves around the tower killing enemies that attack the tower.
> - the player character is extremely fast and agile
> - the enemies swarm in on the tower, at first only a few but they increase in number

## Decisions made (2026-11-26)

Record each one as an ADR in `games/jet/docs/adr.md` (prefix `jt`) in step 0.

| Topic | Decision |
|---|---|
| Crate | `jet`, in `games/jet/`. |
| Not a 1:1 port | Improve the game while porting. Keep the player's speed and agility exactly. |
| Screen | 16:9. Window 960 × 540 logical pixels, one fixed screen, no scrolling. Since 2026-11-28 the view is 1920 × 1080 art pixels, 1× on a Retina screen (`adr-jt2`). |
| Cell | 32 px since 2026-11-28 (was 16 px, the 8 px Pyxel tiles at 2×). |
| Layout (Q2, 2026-11-26) | A HUD bar of 28 px at the top. Below it the map, 60 × 32 cells (960 × 512 px), at the bottom of the window. The play field is the middle 40 × 32 cells (640 × 512 px), with the house exactly in the centre. The 10 columns on each side are forest (160 px each side). Pixel sizes here are for 16 px cells; at 32 px cells (2026-11-28) all double. |
| Field edge (2026-11-26) | The side forest is solid trees. The camera shakes when the player hits any wall: every tree and the map edge, not the house (changed after the first play test, `adr-jt10`). |
| Screen effects in the kit (Q10, 2026-11-26) | A new kit concept `screen_fx` holds effects on the whole view. Camera shake is the first. The kit has no game values: Jet supplies the time, the distance and the direction. Later effects (for example a flash) go there too. |
| Field size (2026-11-26) | 40 × 32 was chosen so enemies take about as long to reach the house as in the original: 18 cells from the sides (4.8 s), 14 cells from the top and the bottom (3.7 s). A larger field makes the swarm slow to form. |
| Speeds | Same tiles per second as the real Pyxel speeds: player 30 cells/s, Spinner 3.75 cells/s (960 and 120 px/s at 32 px cells). Then tune by play. |
| Art | The `.aseprite` files are the source. Copy them, resize them 2×, and load them directly. No exported sprite sheets. Not marked `_placeholder`. Files and tags are checked and standardised with the user (step 1). |
| Palette | A new Jet palette (Q1, 2026-11-26). Sprites stay white line art on a black background. **Changed 2026-11-28: black line art on snow (`#F4F8FB`, index 14), and the user will give the sprites a more 3D look over time, by hand (`adr-jt5`).** The palette starts with the colours the game recolours to: white, black, and the feedback colours of the brief (grey for dying, magenta-red for the kill X and damage level 2, pink for damage level 1, purple for damage level 3, teal-green for the heal charge). More colours are agreed when particles and other effects are added. |
| Map | A text map file in the kit format (`map-files.md`), like Long Way. A dynamic forest comes later, and then the map stops being only a file. |
| Enemies | Real path finding, so Spinners go around trees. Spreading (not stacking) is wanted. A flow field is explored during the port. |
| Game over | On the 4th hit (since 2026-11-30: when the house's HP reaches 0, `adr-jt21`) the house is destroyed: play stops, a screen shows the survival time, and a key restarts. |
| HUD | Survival time and kill count. No house HP readout (the house colour shows the damage). |
| Title screen | None in the port. |
| Kit patterns | The player and the enemies use the kit patterns correctly from the start (`Mover`, strategies, `HitBox`, `Rng`, `layers.rs`, `fx`, `AppState`, `ScriptPlugin`, debug tools). |
| Future features | Stub the extension points now: more enemy kinds, pickups that spawn while playing (for example "kill all enemies on screen"), power-ups (for example a larger shockwave), a forest that changes over time. |

From the brief's section 12, taken as decided:

| # | Issue | Decision |
|---|---|---|
| 1 | No game-over | Game-over screen and restart (above). |
| 2, 3 | No path finding, Spinners stuck on trees | Path finding (above). A blocked Spinner finds a new path. It never freezes. |
| 4 | No HUD | Time and kills (above). |
| 5 | A dying enemy can be killed again | An enemy is marked dead at once and skipped by every hit check. |
| 6 | Speeds set by rounding | Use the real speeds in cells per second (above). |
| 7 | Diagonal enemies are faster | The kit `Mover` gives the same speed in every direction. |

## Rules kept from the original

These define the feel. Keep them unless the user changes them:

- Four directions only, no diagonal. Full speed at once, full stop at once.
- Key rules: a press starts or switches direction, one fallback direction is remembered, releasing the current key falls back or stops (brief section 4).
- Running into a wall stops the player and clears the held direction. A key held from before does not start movement.
- The moving player is the weapon. The shockwave sprite in front of the player shows the attack zone. A player standing still kills nothing.
- Enemies cannot hurt the player. Player and enemies pass through each other.
- A kill gives a heal charge for 2 s (a `Charged` overlay drawn by the user, `adr-jt19`). Running into the house while charged heals one damage level, if the house is damaged.
- The difficulty curve of brief section 9 (group size, spawn gap range, level-up every 10 s), in game time, so pause stops it.

## Open questions (ask at the step named)

| # | Question | Step |
|---|---|---|
| Q4 | Answered: one point at the leading edge on the centre line, no grown areas, no kit sliding (`adr-jt16`). | 3 |
| Q5 | Answered 2026-11-29: a hit box 3 cells wide and 1 cell deep in front of the moving player, the size of the shockwave. `PlayerStats` has one scale number, and it scales only the width (of the hit box and the shockwave sprite), never the depth. | 5 |
| Q6 | Answered: a Spinner hits the house when it arrives at its target point (`adr-jt17`). | 4 |
| Q7 | Answered: the kit spawner is extended (`adr-x63`, `adr-jt18`). | 4 |
| Q8 | Answered 2026-11-30: spreading and any flow field stay in Jet first. They move to the kit only when a second game needs them. | 7 |
| Q9 | Answered 2026-11-28: no tint and no palette swap. The user draws every colour state as frames and tags (`adr-jt19`). | 5 |
| Q11 | Answered 2026-11-29 (play tested): `Escape` (kit default) pauses, `Enter` restarts. | 6 |

## Facts found while writing this plan

- The Jet source files are `sprites.aseprite` (8 × 16, 9 frames: the player row of the sheet above the trail row, so one frame holds two sprites), `house.aseprite` (32 × 32, 4 frames), `forest.aseprite` (16 × 16, 8 frames, one tree per frame), `shockwave.aseprite` (24 × 8, 4 frames) and `sheet1.aseprite` (256 × 256, 1 frame). Every file has a visible `Background` layer. The only tags are `Loop` tags that do not match the brief, and every frame is 100 ms (the brief says 16 fps, 4 fps for the house). So step 1 must split `sprites.aseprite`, remove or hide the backgrounds, and set tags and durations.
- `collision::move_feet` returns only the new feet position. The game finds "blocked" by comparing it with the wanted position, and finds what blocked it (house, tree, screen edge) itself.
- The kit's bar layout fits the HUD: `ScreenMode::BarTop { ratio }` with ratio 28 / 512 = 0.0546875 gives a game region of 960 × 512 and a 28 px bar. With `VIEW_HEIGHT` 512, the game is a whole-number 2× on a 1080p screen. Long Way uses `BarBottom`, so `BarTop` is computed and tested, but no game uses it yet.
- The kit `Spawner` now has groups, places and a gap that changes during play (`adr-x63`, `spawners.md`).
- The kit `Mover` searches again after 0.5 s without progress (`STALL_TIME` in `movement.rs`), and a goal with no path sets `MoveState.unreachable`; `RaidHouse` then picks another target.
- `Mover` runs at most 4 path searches per frame (`enemy-movement.md`). A large swarm queues its searches.

## Steps

Each step ends with `./dev-scripts/rust.sh lint`, `test` for each changed crate, a scripted run with `--debug` and screenshots where it shows something, the user's play test, and a commit only when the user says so. Run `./dev-scripts/rust.sh size` at the start and after the steps that rebuild a lot.

### 0. Scaffold and docs (done)

- Follow `dev-docs/WORKFLOW.md` steps 1, 5, 6 and 10. Create `games/jet/` with `Cargo.toml` (`bevy`, `game-kit`, `bevy_aseprite_ultra`, all `.workspace = true`), `src/main.rs`, `input/` and `docs/`.
- `docs/SPEC.md` (template in `WORKFLOW.md`): the rules of the brief, converted to 16 px cells and the decisions above. Keep section 12 of the brief as the open-question list.
- `docs/adr.md`: one ADR per decision above. Add the prefix `jt` to `dev-docs/adr/README.md`.
- Add Jet to the games table in `CLAUDE.md`, and a run line to `docs/README.md`.
- Check: `lint`, `build jet`, and `run jet` opens an empty window.

### 1. Art: copy, check and standardise (done)

- Copy `sprites`, `house`, `forest` and `shockwave.aseprite` from `~/Dark/pyxel/games/jet/assets/` into `games/jet/input/`. Ask whether `sheet1.aseprite` is needed.
- Go through each file with the user (`aseprite.sh check`, `frame_grid`). Agree on:
  - files: split `sprites.aseprite` into `player.aseprite` (tags `Idle`, `Move`, `Trail`) and `spinner.aseprite` (tags `Move`, `Die`, `Kill`), or keep one file with clear tags;
  - tags for the house (`Smoke`), trees (one tag or frame per variant) and shockwave (`Wave`);
  - durations: 16 fps is 62.5 ms, so 62 or 63 ms per frame; the house is 250 ms;
  - the background layers: remove them, or keep them hidden.
- Make the palette file `assets/art/palette.aseprite` (`new_sprite` needs an existing palette file, so this needs a small script or the user in Aseprite; the colours of the palette decision; ask whether to keep the brief's exact hex values or adjust them). Then move each file onto it with `remap_colors` and `set_palette`.
- Resize 2× with `dev-scripts/aseprite/resize.lua`, and save into `games/jet/assets/art/`.
- Write `docs/art-tags.md`: every file, frame and tag, as in R-Town.
- The user checks the files in Aseprite before step 2.

### 2. Screen, map and static world (done)

- `camera.rs`: `VIEW_HEIGHT` 512, `CELL_SIZE` 16, colours. Window 960 × 540. `PixelCameraPlugin` with no follow (fixed screen), `ScreenPlugin { mode: BarTop { ratio: 28.0 / 512.0 } }` (an empty bar for now), `CameraBounds` set to the map. Check that the bar is 28 px and the game region 960 × 512 at scale factors 1 and 2.
- **Kit: cell areas** (Q3 answered 2026-11-26: `adr-x62`, `adr-jt14`). A forest is drawn in the map as outlines, the loader fills the inside, and the forest is a grid of cells that can change while the game runs. Design (confirm with the user before coding):
  - New kit module `crates/game-kit/src/cell_area.rs`.
  - Pure part: `CellGrid` (size, one flag per cell, `get`, `set`, filled cells, and the blocked rectangles: runs of filled cells in a row, merged with equal runs in the rows above). `fill_enclosed(size, outline)`: the outline cells plus every empty cell that cannot reach the map border through empty cells (4 neighbours).
  - From a map: `CellGrid::from_map(&map, kind)` takes the cells of one legend kind. The legend parameter `fill=enclosed` (for example `"F": forest fill=enclosed`) applies `fill_enclosed`; without it the cells are used as drawn. A bad value is a load error with the legend line.
  - ECS part: a component `CellArea { grid, cell_size, origin, grow }` on one entity per area (the game adds its own marker, for example `Forest`). The kit keeps one `Blocker` child per blocked rectangle, grown by `grow` (the game's actor size, set in step 3, Q4), and rebuilds the collision world when the grid changes, so the nav grid follows. It sends `CellAreaChanged { area, cells }` with the changed cells (all cells on spawn), so the game redraws only those sprites. The blockers must exist before the map's `rebuild` hook runs at load; a kit test proves it.
  - A change while playing: `CellArea::set(cell, filled)` through `Mut`, nothing else. Kit tests: the fill (a closed outline, an outline closed by the map border, a strip with no inside, an open outline that does not fill, a closed clearing that is filled, the known limit), the rectangles, `from_map` with and without `fill`, the blockers and the collision world after a change, the message.
  - Docs: an extension doc `dev-docs/extensions/cell-areas.md` (index and symptom index), the module table in `lib.rs`, a section in `map-files.md` for `fill=enclosed`.
- Write `assets/maps/1.txt` (60 × 32, `origin: top-left`, legend after `adr-x37`: `@` the player start, `H` the house, `F` the forest with `fill=enclosed`). The middle 40 columns are the field, drafted from the brief's layout (section 3) fitted to 40 × 32 with the house in the centre. The 10 columns on each side are forest outlines. There are no passable forest cells (`adr-jt14`). The user edits it.
- The field has a hard edge: the map edge at the top and bottom, and the side forest at the left and right.
- `map.rs` (kinds, loading), `house.rs` and `forest.rs`. The house is an object with `Blocker` rects; its top row is passable, as in the original. The forest is a `CellArea`. `forest.rs` draws trees from the grid when it gets `CellAreaChanged`: a tree every 2 columns and every row over the filled cells, so the rows overlap as in Pyxel, with a random variant (frame 5 twice as likely) and a small random offset from a seed per cell, so F1 gives the same forest.
- Kit plugins: `CollisionPlugin`, `CollisionDebugPlugin`, `DebugPlugin` (F2, F3), `DepthPlugin`, `ReloadPlugin` (F1), `ScriptPlugin { env_prefix: "JET" }`, `AnimationHelpPlugin` (random start frames for the house smoke if wanted).
- Check: a screenshot with `--debug` shows the map, the grid and the collision overlay. Compare the blocked cells with the drafted map.

### 3. Player (done)

- `input.rs`: the key rules of brief section 4 as a plain function (pressed, released and held keys in, direction and fallback out). Unit tests for every rule: start, switch, fall back, stop, the fallback dropped, a held key that does not start movement after a wall.
- `player.rs`: `Controlled`, `DepthSort`, `SlideAssist`, a `HitBox`. Move at 480 px/s with `move_feet`. Ask Q4 and tune. Blocked means: stop, clear the held direction, and report what blocked (`PlayerBlocked { by: Edge | Tree | House }` as a message).
- At 480 px/s the player moves 8 px a frame at 60 fps, more on a slow frame. Check that a long frame cannot carry the player through a thin tree band. Test it in the kit if the kit is the cause.
- Animation: `Move` plays once, rotated to the direction, then holds the last frame. `Idle` is not rotated. The trail (one cell behind) and the shockwave (one cell ahead, 3 cells wide) are children, so they move and rotate with the player, and they are removed on stop.
- Wall shake with a new kit module `crates/game-kit/src/screen_fx.rs` (Q10):
  - The game asks for a shake with a message (duration, distance, direction). The kit moves the `GameCamera` by an offset, flipping sides each frame, and puts it back exactly when the shake ends.
  - Its order with `CameraFollowPlugin` and the whole-pixel rounding (`adr-x17`) must be right, so a scrolling game can use it too. The offset is in whole art pixels. It uses game time, so it stops while paused.
  - Kit tests: the offset per frame, the flip, the exact end position, a new shake while one runs, a pause. Prove each test can fail (`dev-docs/testing.md`).
  - An extension doc `dev-docs/extensions/screen-fx.md` (added to the index and the symptom index), an ADR in `dev-docs/adr/EXTENSIONS-SCREEN.md`, and a row in the module table of `crates/game-kit/src/lib.rs`.
  - Jet values: 0.1 s, 2 px along the direction of travel. It happens on every block except the house (`PlayerBlocked { by: House | Wall }`).
- Check: scripted runs for each direction, a switch, a fallback, a wall stop at a tree, at the house and at the screen edge.

### 4. Spinners and spawning (done)

- `enemy.rs`: an `EnemyKind` enum (only `Spinner` now) with a values table (speed, hit box, art file), so a new kind is a new row and its own art.
- Spinners use the kit `Mover` (60 px/s), `NavPlugin`, `MovementPlugin` and a Jet strategy `RaidHouse` in `StrategySet`: it picks one of the target points around the house at random, and then goes for the house (ask Q6). An enemy whose search fails searches again later. It never freezes.
- States: moving (`Move` loop), dying (`Die` once, then despawn), hitting the house (`Kill` once, the house takes 1 damage, then despawn). Mark the enemy `Dead` at once, so no hit check sees it again (brief #5). Follow the `FacingSet` order rule of `enemy-movement.md` rule 7b.
- Ask Q7. Then build spawning: each Spinner starts at a random cell on a random edge of the field (top row, bottom row, or the first or last field column next to the side forest; only on free ground), with the difficulty curve of brief section 9 as a plain struct with unit tests (level-ups, limits, group size rounding, the first spawn one gap after the start).
- Check: a scripted run of 90 s with `JET_SEED` set. Spinners come around trees, the spawn rate rises, and the movement debug (F3) shows the paths.

### 4b. Remove `cell:` from the map files (done, `cc14c6c`)

Every game uses one cell size for all its maps, and sets it in code. The `cell:` line in a map file is a second copy that can disagree: Jet's map still said `cell: 16` after the change to 32 px cells, and the kit then took the map rectangle as a quarter of the world (player start, F3 grid, nav bounds all wrong, 2026-11-28).

- Kit: the game gives the cell size once (from `CollisionPlugin.cell_size`, which every game sets, or one map setting: confirm with the user). Answered: a `cell_size` field on `MapLifecyclePlugin` and `MapTransitionPlugin`; the transition scaling is removed (`adr-x64`). Map loading fills `Map.cell_size` from it. The parser takes the cell size as an input.
- A file that still has `cell:` fails to load, with a message to remove the line. No transition period.
- Map transitions keep working (every map has the same cell size). Their scaling for different cell sizes stays or goes: ask.
- Remove `cell:` from all map files: Long Way `1.txt`, `2.txt`, `3.txt`, R-Town `test.txt`, Jet `1.txt`. Remove Jet's own cell check in `map.rs` if the kit makes it impossible.
- Kit tests: the cell size comes from the input, a `cell:` line is an error with its line. Update the tests that read `cell:`.
- Docs: `map-files.md` (header table, examples), a new ADR in `dev-docs/adr/EXTENSIONS-MAPS.md` (and its index row in `EXTENSIONS.md`).
- Check: `lint`, `test game-kit`, `build` (all games), a scripted run of each game with `--debug`.
- Commit on its own, when the user says so.

### 5. Combat, house and particles (done)

- Kill: an enemy in the zone gets `Dead` at once, stops (kit `Stunned`), plays `Die` once; `remove_finished` already despawns it. Count kills for the HUD (step 6).
- Attack zone (Q5): a `HitBox` ahead of the moving player, taken from a `PlayerStats` resource with one width scale (1.0 now), so a power-up can widen the zone and the shockwave later; the depth stays 1 cell. Every live enemy in it dies. Test the zone for all four directions, a still player (no kill), and a dead enemy (skipped).
- `house.rs`: damage = hits − heals, 0 to 3, then destroyed at 4 (`HouseDestroyed` message). A gauge overlay: a child sprite of `house.aseprite` above the house plays `Damage_<n>`, hidden at 0 (`adr-jt19`, changed 2026-11-29). The house plays `Hurt` once on a hit and `Heal` once on a heal, then `Idle`. Check in a screenshot that the `damage` layer's opacity comes through. A pulse of 1.0 → 1.2 → 1.0 over 0.1 s about the centre.
- Draw order of child sprites (answered 2026-11-29, done): a kit component, `DrawNextToParent::Above` / `::Below` in `depth.rs` (`adr-x65`, `draw-order.md` rule 6b). The gauge and the `Charged` overlay use `Above`. The trail and the shockwave do not overlap the player, so they need none.
- Heal charge: a kill sets it to 2 s, and each kill resets the time. A child sprite of `player.aseprite` loops `Charged` over the player while charged, and is removed when the charge ends (`adr-jt19`); same draw order question as the gauge. Blocked by the house while charged and the house is damaged: heal one level, use the charge, pulse. Not damaged: keep the charge. Unit tests for these rules.
- Particles with `game_kit::fx` (`particles.md`): a blood burst on a kill (it replaces the Pyxel pixel splatter), a burst at the house on damage, a heal effect on the house and on the player. Effect files in `assets/effects/`, particle sprites from `.aseprite` tags through `FxLooks`. The user tunes the look.
- Check: scripted runs of a kill, a house hit, a heal, and a heal with no damage.

### 6. HUD, pause and game over (done)

- `AppFlowPlugin` starts in `Playing` (no title). Pause with the kit pause key (Q11). The timers use game time, so pause stops spawning and level-ups.
- HUD: survival time and kill count in the 56 px top bar (children of the kit `Hud` root, kit `label`). Agreed 2026-11-29:
  - Icons from `assets/art/hud.aseprite` (48 × 48, tags `Clock` and `Skull`, made empty; the user draws them; `art-tags.md`), each in front of its number.
  - Font: DSEG7 Classic Bold (`assets/fonts/DSEG7Classic-Bold.ttf`, OFL, from the official DSEG v0.46 release; licence in `assets/fonts/OFL.txt`), a seven-segment LCD look. Add it to the game's asset loading so the HUD never shows a missing font.
  - The clock is a stopwatch in game time (pause stops it): `MM:SS.tt`, in hundredths of a second (for example `01:23.45`; confirmed by the user). Fixed width, so the digits do not move.
- `HouseDestroyed` → `AppState::GameOver`. A `state_root` screen shows "house destroyed" and the survival time. A key restarts: a full reset (enemies, house, timers, difficulty, player, HUD counts). Reuse the F1 reset path where it fits.
- Check: a scripted run with a fast difficulty (a test seed or a script command) that reaches the game-over screen and restarts.

### 7. Swarm: flow field and spreading (done)

**Measured 2026-11-30** (dev build, 60 fps vsync, player still): one path search 0.46 ms mean, 2.3 ms max. Kit `FollowSet` 1.4 ms mean at 200 Spinners, 2.4 ms at 1,000; 60 fps held in every run. The limit is the queue of 4 searches per frame: a new Spinner stands at the edge until its turn (0.8 s at 200, 4 s at 1,000). The look is the problem: single file on the same straight lines, piles at forest corners and at the targets. Tools kept (`perf.rs`): `swarm:<n>`, `house_hp:<n>`, and `JET_PERF=1` for a log once a second (`pathcost` was removed with the `Mover`). The user wants less rigid, more organic paths.

Decided 2026-11-30: Spinners move by a flow field with steering, in Jet (Q8). The flow field alone is not organic (every Spinner takes a shortest path, so they share lanes); the organic look comes from the steering on top. The kit `Mover` stays selectable until the user has compared the two.

**Done 2026-11-30: accepted by the user as it is. The old movement is removed from Jet (no `Mover`, `NavPlugin`, `MovementDebugPlugin`, `JET_MOVE` or `pathcost`); the Spinners' sets are Jet's `SwarmSet` (`raid_house` before it, `EnemySet` after it). `adr-jt22` written; SPEC section 6 and the game README updated.** First values accepted by the user; a Spinner that loses its way picks a random other target; values stay in code. `swarm_field.rs`, `swarm.rs`, `house::solid_cells`; 16 new tests, each seen to fail when its line is broken. Changes from the design found while building: the wall lift is per axis (a blocked side is `WALL_LIFT` above the higher of the cell and the opposite side; the first version leaned about 40° off the way next to a border); feet exactly on a cell line (pushed against a wall or the map edge) read the free cell beside it (`distance_at`); feet stay 1 px inside the map (`EDGE_MARGIN`), because on the edge itself a Spinner slid past the end of a side-forest wall into the forest. Measured (dev build, `--debug`): `FollowSet` 0.22 ms at 50, 0.5 ms at 200, 1.4 ms at 1,000; no Spinner waits; CPU update 3.3 ms at 1,000 (11 ms with the `Mover`, most of it probably the kit F3 path view, which flow-field Spinners do not use). `perf.rs` spikes of 13 to 24 ms in the `FollowSet` window during house hits are not `steer` (timed alone: under 1.5 ms); they are other systems in the window, probably the hit effects. `house_hp` stops at 255, so a 1,000 swarm ends the game. Seen in screenshots: loose groups and curved streams, no single file; brief pauses in the bottom field corners, which clear. Not seen: motion and feel.

#### Design (agree with the user before coding)

**The field** (`swarm_field.rs`, plain Rust, no Bevy systems):

- One grid cell per map cell (32 px, 60 × 32). Built from Jet's own data, not from the kit `NavGrid` (its links are private, and reading them would be a kit change): blocked = the forest `CellGrid` plus the house's 3 solid rows. These are the same cells the collision world blocks, so the field and collision agree.
- One distance field per house target (4 fields, 4 × 1,920 cells), so `RaidHouse` keeps its target choice and the swarm still arrives on all four sides.
- Dijkstra out from the target cell. 8 neighbours, cost 1 straight and √2 diagonal, no diagonal step past a blocked corner.
- Clearance cost: a free cell next to a blocked cell costs extra (first value +0.5). Lanes then run through the middle of gaps, away from tree corners, where Spinners pile up now.
- A blocked cell takes a value higher than its free neighbours, so the slope near a wall points away from it.
- Direction at a point: the downhill slope of the distance, blended bilinearly between the four nearest cell centres. It changes smoothly across a cell; no grid zig-zag.
- A cell that cannot reach the target has no value. A Spinner there gets "unreachable" (below).
- Rebuilt at map load (the `load` hook) and on `CellAreaChanged` (the dynamic forest of step 8). A rebuild costs well under 1 ms.

**The steering** (`swarm.rs`, a Jet component `Swarmer` on each Spinner, replaces `Mover`):

Each frame, for each live, not `Stunned` Spinner, the wanted direction is the sum of:

| Term | What it does | First value |
|---|---|---|
| Field | Downhill direction of its target's field | weight 1.0 |
| Wander | A slow random drift per Spinner: an angle that drifts at random, so each Spinner weaves its own way | weight 0.5, changes over about 1 to 2 s |
| Separation | A push away from each Spinner nearer than a radius, stronger when closer. Neighbours from a bucket grid of one cell, so 1,000 Spinners stay cheap. | radius 0.8 cell, weight 1.0 |

- **Turn rate**: the heading turns towards the wanted direction by at most a set angle per second, so the paths curve. First value 6 rad/s (turn radius about 20 px at 120 px/s).
- **Speed**: `EnemyKind::speed`, unchanged (option C, speed differences, is not in this step).
- **Collision**: the step goes through the kit `move_feet` (with `SlideAssist`) and is kept inside the map, as the `Mover` does. Steering never pushes a Spinner into a tree.
- **Arrival**: within 2 cells of its target point, wander and separation fade to zero and the Spinner steers straight at the point. Arrived at 2 px, as now. `hit_house` is unchanged (`adr-jt17`).
- **Stuck**: the Spinner's field value has not dropped for 0.5 s → wander and separation are off for 1 s, and it follows the field only. It never freezes (brief issues 2 and 3). `report_stuck` logs it, as now.
- **Unreachable**: no field value at the Spinner's cell, or its target cut off → `RaidHouse` picks another target, as now. No target reachable → it stands and logs once.
- **State for the other systems**: the steering writes the kit `MoveState` (`walking`, `facing`, `arrived`, `unreachable`), so `hit_house`, `raid_house` and combat do not change. Kills keep using `Dead` and `Stunned`.
- **Order**: the steering runs in the kit `FollowSet`, so `EnemySet` and the kill order stay as they are.
- **Values**: in one `const` table at the top of `swarm.rs`. They move to a hot-reloaded `.ron` file only if the user wants to tune them while the game runs (ask).

**Switch for the comparison**: `JET_MOVE=kit` spawns Spinners with the kit `Mover` as now; the default is the flow field. Removed 2026-11-30, when the user chose the flow field.

**Debug view** (with the F3 grid, `DebugSettings::show_grid`): a short line sprite per free cell, pointing downhill, for one target field; the script command `field:<target>` picks the target (0 by default). Sprites on a layer from `layers.rs`, not gizmos. The kit F3 path lines do not show for flow-field Spinners.

**Tests** (inline in `swarm_field.rs` and `swarm.rs`, plain functions; vary the grids):

- Field: distances on an open grid, around a wall, no diagonal past a corner, the clearance cost, an unreachable pocket, blocked cells above their neighbours.
- Direction: points downhill at a cell centre, blends between cells, points away from a wall.
- Steering: the turn rate limit (both turning directions), separation (direction, zero beyond the radius, two Spinners on the same point get a push, not NaN), the fade near the target, the stuck rule (starts at 0.5 s, ends after 1 s).

**Checks**:

- `perf.rs` runs at 50, 200 and 1,000 Spinners, compared with the measurement above: `FollowSet` time, and no Spinner waiting at the edge.
- Screenshots of 200 Spinners with `--debug`: lanes through the middle of gaps, no single file, no stacks. Motion and feel are not visible in screenshots: the user's play test, with `JET_MOVE=kit` for comparison.
- The known limits of step 4 (a Spinner overlaps a tree sideways by up to half a cell; Spinners stack): say whether each one is gone.
- After the user accepts it: an ADR `adr-jt22` (flow field with steering in Jet, and why), and the SPEC section 6 updated.

Open points for the user: the first values in the table; whether a Spinner that loses its way may switch to the nearest target instead of a random one; a `.ron` file for tuning.

### 8. Slime, star pickup, shockwave power-up, forest stub

Changed 2026-12-01: step 8 is no longer stubs only. The slime, the star pickup and the shockwave power-up are playable. Only the dynamic forest stays a stub. Each part is documented in the SPEC; values in code `const` tables, tuned by play testing.

#### Answers (the user, 2026-12-01)

| Topic | Answer |
|---|---|
| Slime hit box | 2 × 2 cells |
| Slime collision | Must be solved for larger bodies. There will be several larger enemies, but only a few sizes. The user asks whether the flow field can be made more intelligent (see 8.2) |
| Slime speed | Half the Spinner's (1.875 cells/s, 60 px/s) |
| Slime spawning | Spawned like Spinners. The level where slimes first appear and their share of all spawns are tuned by play |
| Slime first hit | It ricochets away from the hit: it is launched fast in a ricochet direction until it meets a tree or the map edge, then stops and walks to the house again |
| Two hits in one sweep | No |
| Slime at the house | 1 damage |
| Slime kill | 1 kill and 1 heal charge, on the second hit (the kill) |
| Star pickup | The house launches 10 stars outward in a circle. Each star is a projectile and draws one random frame of `pickup_star.aseprite` (no animation). A star that hits an enemy gives the same hit as the player. A star that hits a tree or the map edge disappears. A later power-up raises the number of stars |
| Collection | By the attack zone |
| Pickup spawn | One spawn pool for all pickups and power-ups. A random free cell at least X cells from the house. The frequency is tuned by play |
| Pickup lifetime | None: a pickup stays until collected |
| Shockwave power-up | +1 cell of attack width, for 30 s. Power-ups stack |
| HUD for power-ups | None now |
| House max HP power-ups | Yes, later (input for 8b) |
| Dynamic forest | A stub only |
| Balance doc | `games/jet/docs/balance.md`, as in Long Way |

#### 8.1 Enemy HP and the balance doc

- `EnemyKind` table: add `hp`, the hit box from a size in cells, and the body size class (8.2). Spinner HP 1, slime HP 2.
- A Jet component `EnemyHp`. A hit (player zone or star) takes 1 HP. At 0: `Dead`, `Die`, a kill, the heal charge (as now). Above 0: the kind's hurt reaction (the slime's ricochet, 8.3).
- One hit per sweep: a hit enemy cannot be hit again until it has left the attack zone once (proposal, open point 3).
- Combat's kill check becomes a hit check in one place, used by the player zone and by stars.
- `games/jet/docs/balance.md`, in the format of Long Way's `balance.md`: rules with IDs, each enforced by a test or "by hand". Rule proposals in the open points.

#### 8.2 Large bodies in the flow field

The field works on whole cells and does not know body size (`flow-fields.md`, "Limits"). Proposal: **one set of fields per body size class**.

- For a body w cells wide, grow the blocked cells by ⌈(w − 1) / 2⌉ cells (kit `blocked_for_body`, done 2026-12-01, `adr-x67`) before the field is built, and read the field at the body centre. Then each free cell of that field is a place where the whole body fits, so the downhill path keeps the slime's body off trees.
- Cost: one field per target per size class. With 2 classes (1 and 2 cells) that is 8 fields of about 0.2 ms each, built at load and on `CellAreaChanged`.
- Effect: a slime uses only gaps at least 3 cells wide. A gap of exactly 2 cells is closed to it. A narrower gap needs exact alignment, which the steering cannot hold.
- The house targets for a 2 × 2 body are half a body further out, so a slime stops with its body next to the house. `hit_house` is unchanged (`adr-jt17`).
- Separation uses the body radius of each pair, so slimes and Spinners keep apart by their sizes.
- Collision stays one point at the feet (`adr-jt16`). The grown field keeps the body off walls while walking. The ricochet (8.3) checks the whole body box.
- The growing of a `CellGrid` is plain Rust. Proposal: put it in the kit next to `FlowField`, and update `flow-fields.md` "Limits" (open point 1).

#### 8.3 The slime

- Art `slime.aseprite`: `Move` while at full HP, `Move_Damaged` after the first hit, `Die` on the kill, `Kill` at the house.
- Spawned by the same spawner as Spinners. Each spawned enemy is a slime with the level's slime share, from the first slime level (both tuned by play; first values: level 3, 20%). A slime needs a free 2 × 2 place at the edge.
- Ricochet on a hit that does not kill: the slime is launched at the ricochet speed along the ricochet direction (open point 2). It stops when its body box meets a tree, the house or the map edge. Then it walks to its target again. During the ricochet it does not steer, and it passes through other enemies.

#### 8.4 Pickups and the spawn pool

- `PickupKind { Star, Shockwave }`, a table: art, effect. Not the kit `Collectable` (that collects on a feet touch); collected by the attack zone, in the same check as the enemy hits.
- One pickup director: on a gap (tuned by play), it picks a kind by weight and a random free cell at least `PICKUP_MIN_CELLS` from the house (first value 6). A free cell is not forest, not house, and no other pickup. Game time, so pause stops it; F1 and restart clear the pickups.
- The pickup sprite loops `Loop` (ping-pong) while it lies on the field.
- A script command `pickup:<kind>:<column>:<row>` for scripted runs.

#### 8.5 The star burst

- A `HouseStats { stars: 10 }` resource (a later power-up raises it).
- On a `Star` pickup: the house launches `stars` kit projectiles, evenly spaced around a circle (a random start angle), from the house centre, `ignoring` the house rect (`projectiles.md` rule 9). Each draws one random still frame of `pickup_star.aseprite` (kit `RandomStaticFrame`).
- A tree or the map edge removes a star (kit `ProjectileHit`). An enemy it hits takes the same hit as from the player (8.1).

#### 8.6 The shockwave power-up

- `PlayerStats::attack_width_scale` becomes a width in cells: 3 + 1 per active shockwave power-up. The Q5 rule stays: only the width changes, never the depth.
- Each collected power-up has its own 30 s timer in game time (proposal, open point 6).
- The shockwave sprite follows the width (open point 5).

#### 8.7 Dynamic forest stub

- The forest is already a kit `CellArea`, and the swarm fields already rebuild on `CellAreaChanged`. The stub adds a script command `tree:<column>:<row>:<on|off>` that sets a forest cell, and the tree sprites follow the change.
- Check: remove trees in the side forest, then a scripted run shows a Spinner going through the gap.
- A roadmap item for the real dynamic forest.

#### Open points: answered (the user, 2026-12-01)

1. Large bodies: yes, size-class fields. Put in `game-kit` now only the parts that match what the kit has (the grid growing and anything else on the `FlowField` side), not steering. Update `flow-fields.md` and an ADR.
2. Ricochet: like a billiard ball, along the line from the hitter's centre (the player, or the star) through the slime's centre. It stops at a tree, the house or the map edge (no bounce). Speed 15 cells/s (first value). A ricocheting slime can be hit once it has left the attack zone (point 3).
3. One hit per sweep: yes, a hit enemy cannot be hit again until it has left the attack zone once.
4. Stars: a star stops at the first enemy it hits. Speed: the player's (30 cells/s). A star kill counts in the HUD kills but gives no heal charge.
5. The wider shockwave sprite: the game stretches it.
6. Stacking: each power-up has its own 30 s. No cap.
7. The spawn pool: weights 50/50 to start. No cap. An expiry time for pickups may come later.
8. Balance rules: accepted, with point 4: a player kill gives a kill and a heal charge; a star kill gives a kill only; a hit that does not kill gives neither.

#### Build order

Each part ends with `lint`, `test` (the changed crates), a scripted run with `--debug`, and is shown to the user before the next.

1. Kit: `CellGrid` growing for body sizes, with tests; `flow-fields.md`, ADR. Done, `1c75eca`.
2. Jet: enemy HP, the hit check (player zone, one hit per sweep), `balance.md`. Done 2026-12-01.
3. Jet: size-class fields, the slime (spawn share, targets, ricochet). Done 2026-12-01, with the facing flip (the user) and spawn places per body width (the user chose this over moving a slime after the spawner picked a cut-off place, and to keep the map; `adr-jt23`). The ricochet stays in Jet: roadmap `rm103`. After the user's play test: the ricochet flies at 40 cells/s for 20 cells, bouncing, with a spin and the animation paused (b8 changed, b9 added).
4. Jet: pickups, the spawn pool, the shockwave power-up. Done 2026-12-01 (`adr-jt24`): every 12 s, 50/50, at least 6 cells from the house; the shockwave sprite is stretched; the script command refuses forest and house cells (the user saw a test star on the house). After the play test: the shockwave power-up and stacking work; each pickup expires after 10 s.
5. Jet: the star burst. Done 2026-12-01: `stars.rs`, kit `ProjectilePlugin`, enemies are `ProjectileTarget` until they die (an observer on `Dead`); `HouseStats::stars` 10.
6. Jet: the forest stub, the SPEC, the roadmap item. Done 2026-12-01: `forest:<column>:<row>:<on|off>[:<width>:<height>]` in `forest.rs`; seen: a Spinner walks through a gap cut in the left clump; roadmap `rm104` (dynamic forest) and `rm105` (more enemies, pickups, power-ups). **Step 8 is done.**

### 8b. Revisit the house damage indicator (done)

Decided 2026-11-30: keep the current gauge rule until here, then look at it again. The user may choose an entirely different visual indicator, so ask before any change.

The current rule (`adr-jt21`): level = damage ÷ max HP × 10, to the nearest level (a half rounds up), at least 1 while damaged, none at 0. The tags are `Damage_1` to `Damage_10` in `house_damage.aseprite`. The problem: the hit that destroys the house always gives `Damage_10`, and the game-over screen covers it at once. So the player never sees `Damage_10`, and at small max HP most tags are never used.

Current rule (the destroying hit in bold):

| Max HP | 1 | 2 | 3 | 4 | 5 | 6 | Tags never used |
|---|---|---|---|---|---|---|---|
| 3 | 3 | 7 | **10** | | | | 1, 2, 4, 5, 6, 8, 9 |
| 4 | 3 | 5 | 8 | **10** | | | 1, 2, 4, 6, 7, 9 |
| 5 | 2 | 4 | 6 | 8 | **10** | | 1, 3, 5, 7, 9 |
| 6 | 2 | 3 | 5 | 7 | 8 | **10** | 1, 4, 6, 9 |

Other rounding methods change a level by at most 1, and only where 10 × damage ÷ max HP is not whole (max HP 5 is the same for all). Down (floor) keeps the gauge lower: max HP 3 gives 3, 6; max HP 4 gives 2, 5, 7; max HP 6 gives 1, 3, 5, 6, 8. Up (ceiling) keeps it higher: max HP 3 gives 4, 7; max HP 6 gives 2, 4, 5, 7, 9. Half to even differs only at max HP 4 (2, 5, 8). Rounding does not fix the unseen `Damage_10`.

A `Damage_9` scale that was looked at: level = 9 × damage ÷ (max HP − 1), nearest, half up, at least 1. The last damage before destruction is always `Damage_9`; the destroying hit stays `Damage_10`.

| Max HP | 1 | 2 | 3 | 4 | 5 | 6 | Seen while playing |
|---|---|---|---|---|---|---|---|
| 3 | 5 | 9 | **10** | | | | 5, 9 |
| 4 | 3 | 6 | 9 | **10** | | | 3, 6, 9 |
| 5 | 2 | 5 | 7 | 9 | **10** | | 2, 5, 7, 9 |
| 6 | 2 | 4 | 5 | 7 | 9 | **10** | 2, 4, 5, 7, 9 |

Trade-offs: the player always sees `Damage_9` before the end, but the first hit looks worse at small max HP (`Damage_5` at max HP 3). `Damage_1` is used only from max HP 10. The steps stay uneven. Rejected: forcing the first hit to `Damage_1` and the last standing hit to `Damage_9` (at max HP 3 it jumps from 1 to 9).

#### Agreed 2026-12-01: a liquid fill replaces the ten-level gauge

**Built 2026-12-01.** The user drew the slosh on the house canvas (`house_damage2.aseprite`, teal line `#19959C` on `outline` at y 50, where the roof begins), set the `damage` layer to 70% opacity, and kept `outline` (hidden). Claude cropped it to x 28–99, y 34–50 (72 × 17) and saved it as `house_damage.aseprite`; the copy was deleted. Code in `house.rs` (`FillBar`, `Slosh`, `Fill`, `fill_layout`, `eased_fill`, `HouseDamage::fill_height`; destroyed when damage > max HP). Tests: 3 new, 3 changed (incl. `combat.rs`), each seen to fail when its line is broken. `house_hp` caps at 254 (damage must fit in a `u8`). Seen in a scripted run (max HP 3): fills of a third, two thirds, full (the slosh in the roof, crossing the roof line by a few pixels), the window showing through, no seam, the 4th hit ends the game. The layer opacity comes through `bevy_aseprite_ultra`. Not seen: the easing and the slosh in motion. Docs: `adr-jt25` (and notes on `adr-jt8`, `adr-jt19`, `adr-jt21`), SPEC sections 3, 7 and healing, `art-tags.md`, the game README, `rm105`.

| Topic | Answer |
|---|---|
| The fill | A solid `#EF0000` bar, colour from a code constant, 70% alpha, across the house interior (x 28–99, 72 px), from the floor (y 113) up. Height = damage ÷ max HP × 63 px, rounded to whole art pixels. 100% = the bar's top directly below the teal line (the roof begins at y 50), so the slosh mostly fits inside the roof |
| The slosh | `Loop` of the `damage` layer, drawn on top of the bar: its solid bottom row covers the bar's top row. The user sets the layer's alpha to 70% in Aseprite. The bar stops 1 px lower, under the slosh's bottom row, so the two alphas do not stack into a darker seam |
| The window | Shows through the 70% alpha |
| Movement | The bar's height changes smoothly on a hit and on a heal |
| Game over | When a hit pushes the damage above 100%. Start max HP stays 3: the 4th hit destroys the house |
| The art file | After the code is agreed: remove `outline`, crop the canvas to the slosh (72 × 17), the slosh on the bottom row. The code places it by the interior position |
| At 0 damage | Bar and slosh hidden |

Heights at max HP 3 to 7 (63 px): 3 → 21, 42, 63; 4 → 16, 32, 47, 63; 5 → 13, 25, 38, 50, 63; 6 → 11, 21, 32, 42, 53, 63; 7 → 9 per HP. At 100% the slosh crosses the roof line by a few pixels on some frames (frames 1, 2, 7, 8 most).

Inputs for the choice (before 2026-12-01): how high max HP can go with power-ups (the user, 2026-12-01: a power-up will raise it later, `rm105`; the house has `HouseStats` since step 8, for the star count), and whether the indicator must show the HP left exactly (for example one mark per HP) or only a rough share.

### 9. Final check

- `./dev-scripts/rust.sh lint`, `test` (all crates), `build` (all games, so Long Way and R-Town still build).
- A full scripted run: start, kills, a heal, level-ups, game over, restart. Screenshots with `--debug`. Say what was not seen on screen (motion, feel). Delete `target/screenshots/` files after.
- `./dev-scripts/rust.sh size`.

### 10. Migrate and delete this plan

- `games/jet/docs/`: SPEC (current state, open questions left), `adr.md`, `art-tags.md`, a README with the source layout and the run commands.
- `docs/README.md`: the run command and any troubleshooting found.
- `dev-docs/`: kit changes in their extension docs and `adr/EXTENSIONS*.md`, new Bevy patterns in `bevy/notes.md`, lessons in `WORKFLOW.md`.
- `dev-docs/ROADMAP.md`: one item each (next free IDs) for more enemies, pickups, power-ups and the dynamic forest.
- Delete this plan.
