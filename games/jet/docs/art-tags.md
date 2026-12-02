# Jet: art files and tags

Every file in `games/jet/assets/art/` (`adr-jt5`, `adr-jt13`). The `.aseprite` files are the source of truth. Edit them in Aseprite; the game loads them directly.

## Common rules

- RGB colour mode, on the palette of `palette.aseprite`. Check with `./dev-scripts/aseprite.sh check <file> palette=games/jet/assets/art/palette.aseprite`.
- Black line art on transparent, on a snow ground (index 14, `#F4F8FB`), since 2026-11-28 (was white line art on black, `adr-jt5`). The trees are coloured. The art layers are visible. Each file has a hidden layer `backdrop` (the snow colour) at the bottom, for drawing on black in Aseprite. The game draws only visible layers (the `bevy_aseprite_ultra` default), so it never draws the backdrop. Keep it hidden.
- A cell is 32 px (`adr-jt2`, 2026-11-28). The sprites from the Pyxel game are at 4× the Pyxel size: 1 Pyxel pixel is 4 × 4 pixels, so one 8 px Pyxel tile is one 32 px cell. The trees are drawn new for 32 px cells.
- Frame durations are in the files (`adr-a6`): 62 ms (16 fps) for fast animations, 250 ms (4 fps) for the house.
- Sprites fill their cells, so most frames touch the canvas edge. That is expected.
- Player, trail and shockwave art face **up**. The game rotates them for the other directions.
- **The sprites will get a more 3D look over time.** The user will update the existing sprites by hand, a little at a time, so for a while some sprites will be flat line art and some shaded. Do not redraw, recolour or regenerate a sprite: the user owns these changes. When a file changes, update its row here (layers, tags, colours) and check that its tags still match the code.
- **When the user has drawn or changed a file:**
  1. Run `./dev-scripts/aseprite.sh check <file> palette=games/jet/assets/art/palette.aseprite`. For a colour outside the palette, show the list and ask which to add and which to merge (`adr-a8`). Add with `extend_palette.lua`, merge with `remap_colors.lua`. Then make the swatch strip of `palette.aseprite` match, one 8 px swatch per entry (no repo script does this yet).
  2. Agree the tag names with the user, and what each tag does in the game, before the code plays them.
  3. Update the file's row here and the palette table. Commit only when the user says so.
- Layer opacity comes through to the game (`bevy_aseprite_ultra` blends each layer at its opacity; seen with the 70% `damage` layer of `house_damage.aseprite`, 2026-12-01).

## Palette: `palette.aseprite`

248 × 8, one 8 px swatch per entry, layer `Swatches`. Index 0 is transparent.

| Index | Hex | Used for |
|---|---|---|
| 0 | transparent | |
| 1 | `#000000` | All line art (since 2026-11-28) |
| 2 | `#EEEEEE` | Was the line art until 2026-11-28; not used now |
| 3 | `#A3A3A3` | Spinner `Die` |
| 4 | `#D4186C` | Spinner `Kill`; house damage 2 |
| 5 | `#FF9798` | House damage 1 |
| 6 | `#7E2072` | House damage 3; power-up `power_shockwave` |
| 7 | `#19959C` | Player while a heal is charged; power-up `power_shockwave` |
| 8 | `#FFEDE4` | Trees: snow highlight |
| 9 | `#92BED2` | Trees: snow shade |
| 10 | `#4B3418` | Trees: bark |
| 11 | `#2F1A0F` | Trees: dark bark |
| 12 | `#645122` | Trees: bark light |
| 13 | `#9D8231` | Trees: bark highlight |
| 14 | `#F4F8FB` | Snow: the ground (`CLEAR_COLOR`) and the backdrops |
| 15 | `#1E110A` | Dark wood: deepest |
| 16 | `#5A3A22` | Dark wood: warm mid |
| 17 | `#1C3326` | Dark leaves: deep |
| 18 | `#2F5A3C` | Dark leaves: mid |
| 19 | `#C4DDE9` | Ice: light |
| 20 | `#5F8FA8` | Ice: deep |
| 21 | `#EF0000` | Added by the user (2026-11-28), used in `house` |
| 22 | `#F75200` | Added by the user, used in `house` and the body of slime `Move_Damaged` |
| 23 | `#2F63F8` | Added by the user, used in `house` |
| 24 | `#FFFFFF` | Added by the user, used in `house` |
| 25 | `#0E36B3` | Added by the user, used in `shockwave` and `power_shockwave` |
| 26 | `#4AEB97` | Slime: body (added 2026-11-30 from the user's `slime`) |
| 27 | `#00964D` | Slime: dark spots |
| 28 | `#44FF77` | Slime: light inner area and highlight (`#00FF81` merged into it on 2026-11-30, too close to keep) |
| 29 | `#FF7D00` | Slime: orange, the inner area of `Move_Damaged` (added by the user 2026-11-30; drawn as `#FF9B00`, changed to `#FF7D00`) |
| 30 | `#FFF400` | Star pickup: yellow (added 2026-12-01 from the user's `pickup_star`; 4 near-yellow stray pixels merged into it, and 45 near-black ones into `#000000`) |

More colours are added with the particles. Add a colour to this file first, then use it.

## Files

| File | Canvas | Frames | Layers | Tags |
|---|---|---|---|---|
| `player.aseprite` | 32 × 32 | 12 | `backdrop` (hidden), `art` | `Idle` 1–2 (500 ms), `Move` 3–6, `Trail` 7–10, `Charged` 11–12 (62 ms, forward): a teal sparkle, the heal charge overlay (added by the user 2026-11-29) |
| `spinner.aseprite` | 32 × 32 | 8 | `backdrop` (hidden), `art` | `Move` 1–4, `Die` 5–6 (grey), `Kill` 7–8 (red X) |
| `house.aseprite` | 128 × 128 | 8 | `backdrop` (hidden), `house`, `over`, `over2`, `anim` | `Idle` 1–4 (250 ms; named `Smoke`, with a separate `smoke` layer, until 2026-11-28), `Hurt` 5–6 (250 ms), `Heal` 7–8 (250 ms). The chimney smoke and a small shift of the window change between frames. The damage gauge frames and the `outline` layer moved to `house_damage.aseprite` on 2026-11-30 (the outline was fully covered by the house layers on frames 1–8, so the house looks the same). |
| `house_damage.aseprite` | 72 × 17 | 8 | `backdrop` (hidden), `outline` (hidden), `damage` (opacity 70%) | `Loop` 1–8 (150, 140, 120, 120, 120, 120, 140, 150 ms, ping-pong). The sloshing surface of the house's liquid fill (`adr-jt25`): red `#EF0000` with magenta `#D4186C` and orange `#F75200` waves; the bottom row is solid `#EF0000` on every frame and is the fill's top row. It spans the house interior wall to wall, so every frame touches the canvas edge on purpose. Drawn by the user on 2026-12-01 on the 128 × 128 house canvas (with a teal line `#19959C` on `outline` at row 50, where the roof begins); Claude cropped it to x 28–99, y 34–50 on 2026-12-01. The `outline` keeps only the part inside the crop. It replaced the ten-level gauge (`Damage_1` to `Damage_10`, 2026-11-30). |
| `trees.aseprite` | 64 × 64 | 5 | `backdrop` (hidden), `art` | None. Each frame is one tree variant (2 × 2 cells), shown as a still frame, each picked as often. The game picks from every frame of the file (kit `RandomStaticFrame`), so a new frame is a new tree with no code change. The 5th tree was added by the user on 2026-11-28. Drawn by the user (2026-11-26, as `trees2.aseprite`); it replaced the Pyxel trees (32 × 32, 8 variants) on 2026-11-28. |
| `shockwave.aseprite` | 96 × 32 | 4 | `backdrop` (hidden), `art` | `Wave` 1–4 |
| `particles.aseprite` | 32 × 32 | 9 | `backdrop` (hidden), `art` | Drawn by Claude on 2026-11-29 at the user's request, in 4 × 4 blocks (`draw_grids.lua`); accepted by the user and made the real file (it replaced the user's one-frame scatter of dots: `Blood`, `Debris`, `Heal`). `Blood` 1–3 (a shaded red drop that shrinks), `Ice` 4–6 (a blue flake with a light centre that shrinks; replaced `Debris` for the house hit), `Heal` 7–9 (a teal sparkle with a white centre that shrinks). One shape per frame: the emitters make the scatter. The user may redraw or replace it. |
| `hud.aseprite` | 48 × 48 | 2 | `backdrop` (hidden), `art` | `Clock` 1, `Skull` 2: the HUD icons for the survival time and the kill count (step 6). Made empty on 2026-11-29 with `new_sprite.lua` for the user to draw. Drawn by the user on 2026-11-29 (black line art: a clock face and a skull). 48 px fits the 56 px HUD bar with a 4 px margin. |
| `slime.aseprite` | 64 × 64 | 28 | `backdrop` (hidden), `art` | `Move` 1–10, `Move_Damaged` 11–20, `Die` 21–24, `Kill` 25–28 (all 100 ms, forward). A second enemy kind, 2 × 2 cells, HP 2 (step 8 `EnemyKind`). Drawn by the user on 2026-11-30. The art sits on the bottom row (feet y 63). `Move_Damaged` has the shapes of `Move`, recoloured by the user: body `#F75200` (22), inner area and highlight `#FF7D00` (29), dark spots stay green `#00964D` (27). A stray green (`#37D882`, 19 px) was merged into the body green, and the highlight `#00FF81` into the light inner green. `Die` and `Kill` drawn by the user on 2026-11-30. |
| `pickup_star.aseprite` | 32 × 32 | 4 | `backdrop` (hidden), `art` | `Loop` 1–4 (100 ms, ping-pong): a yellow four-point star (a plus shape) with a black outline that shrinks from the full cell (frame 1, touches the edge) to 12 × 12 px (frame 4). The first pickup (step 8 `PickupKind`). Made empty as `diamond.aseprite` on 2026-11-30; drawn by the user and renamed `pickup_star.aseprite` on 2026-12-01. Uses `#000000` (1) and `#FFF400` (30). |
| `power_shockwave.aseprite` | 32 × 32 | 4 | `backdrop` (hidden), `art` | `Loop` 1–4 (100 ms, ping-pong): arcs that open upwards and grow from the bottom (feet y 27): frame 1 a small purple arc, frame 2 adds a blue arc, frame 3 a teal arc, and in frame 4 the arcs widen to the full canvas (touches the edge). The shockwave power-up (step 8 `PowerUp`; a larger shockwave). Made empty on 2026-11-30 with `new_sprite.lua`; drawn by the user on 2026-12-01. Uses `#7E2072` (6), `#0E36B3` (25) and `#19959C` (7), all in the palette already. Not the same file as `shockwave.aseprite` (the attack wave). |

Tag use in the game (from `SPEC.md`):

- `player`: `Idle` while still (not rotated). `Move` plays once on a start or a turn, rotated, and holds its last frame. `Trail` loops on a separate sprite one cell behind the player. `Charged` loops on a second sprite over the player while the heal charge lasts; it turns with the player.
- `spinner`: `Move` loops while walking (not rotated). `Die` plays once when the player kills it. `Kill` plays once when it hits the house.
- `house`: `Idle` loops. `Hurt` and `Heal` play once on a hit and a heal, then `Idle` again.
- `house_damage`: `Loop` loops on a child sprite of the house, on top of the game's red fill bar; both move up and down with the damage share and are hidden at 0 damage (`adr-jt25`, SPEC section 7).
- `shockwave`: `Wave` loops one cell ahead of the moving player, rotated, and stretched across to the attack zone width (3 cells with no power-up, the art's width; 4 with one shockwave power-up).
- `slime` (step 8): `Move` loops while walking at full HP. The first hit (the player or a star) launches it: while it ricochets, the animation is paused and the sprite spins; when it stops, `Move_Damaged` loops from then on. The second hit kills it: `Die` plays once. `Kill` plays once when it hits the house (as the Spinner). The art faces right; the game flips it while the slime moves left.
- `pickup_star` (step 8): `Loop` loops (ping-pong) while the star pickup lies on the field. The stars of the burst (part 5) show one random still frame each.
- `power_shockwave` (step 8): `Loop` loops (ping-pong) while the power-up lies on the field.
- `hud`: `Clock` and `Skull` are still frames in the HUD bar and on the game over screen, each before its number.
- `particles`: `Blood` on a kill, `Ice` off the house on damage (a light dusting), `Heal` on the house and the player on a heal. Each event plays layers of effect files in `assets/effects/` (`kill_*`, `house_*`, `heal_*`; motion, size, fade), listed back to front in `effects.rs`. A layer shows its look at the drawn size or 2× (the kit crops each look to a square of its visible pixels: `Blood` 16, `Ice` 12, `Heal` 20 px), so no pixel is lost. Each frame is one shape, and the frames of a tag play over each particle's life; the user tunes the files.

## Tags to draw for step 5

All drawn by 2026-11-29. Agreed with the user on 2026-11-28 (`adr-jt19`: colour states are drawn, not recoloured). The user draws them; the code plays these names. Move a row up to "Files" when it is drawn.

| File | Tag | When it plays |
|---|---|---|
| `house.aseprite` | Done (2026-11-29) | The damage gauge replaced `Idle1` to `Idle3`: `Damage_1` to `Damage_3` are drawn and tagged, see "Files". `Hurt` and `Heal` stay one tag each. |
| `player.aseprite` | Done (2026-11-29) | `Charged` (an overlay, like the house gauge) replaced `IdleCharged` and `MoveCharged`, see "Files". |
| `particles.aseprite` | Done (2026-11-29) | `Blood`, `Ice` and `Heal`, drawn by Claude and accepted, see "Files". |

## Where the files came from

Built on 2026-11-26 from the Pyxel game's files (`~/Dark/pyxel/games/jet/assets/`), copied into `games/jet/input/` (git-ignored), with a one-off Lua script (not kept):

- `sprites.aseprite` (8 × 16, 9 frames) held two sprites per frame: the top half of frames 1–9 was player idle, player move (2–5) and Spinner move (6–9). The bottom half was the trail (under frames 2–5), Spinner die (6–7) and Spinner kill (8–9). The bottom of frame 1 was empty. It was split into `player.aseprite` and `spinner.aseprite`, one 8 × 8 sprite per frame. The brief puts the trail at sheet columns 1–4; it is really under columns 2–5, and the split follows the file. The art pixel count was checked: 262 before, 262 after.
- `house.aseprite`, `forest.aseprite` (now `trees.aseprite`) and `shockwave.aseprite`: art layers kept (`layer` renamed to `art`).
- In every file: the visible `Background` layer (the Pyxel transparent beige, navy in `sprites`) and the `bg` layer (beige or black) were removed, and the hidden `backdrop` was added. The old `Loop` tags were removed. Durations were set from 100 ms to the Pyxel speeds. Then the canvas was resized 2× (nearest neighbour), and the palette was set.
- Every colour was already one of the palette colours, so no pixel colour changed.
- 2026-11-28: `player`, `spinner`, `house` and `shockwave` resized 2× again (nearest neighbour, `dev-scripts/aseprite/resize.lua`) for 32 px cells. Tags and durations checked unchanged.
- 2026-11-28: the Pyxel `trees.aseprite` was deleted and the user's `trees2.aseprite` renamed to `trees.aseprite`. Its 6 colours were added to the palette as indexes 8 to 13 (`extend_palette.lua`; the swatches drawn with a one-off script).
- 2026-11-28: black line art on snow. In `player`, `spinner`, `house` and `shockwave` the line art `#EEEEEE` became `#000000` (`remap_colors.lua`). The backdrops became the snow colour `#F4F8FB`, added to the palette as index 14 (tried `#E6EDF2` and `#E9EDF0` first): the house backdrop from pink, the trees backdrop from black.