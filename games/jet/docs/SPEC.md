# Jet: specification

Status: draft (2026-11-26). The port from Pyxel is in progress: the map, the house, the forest, the player, the Spinners and the spawning are built. The combat (kills, house damage, the heal charge, particles) is built; the HUD, pause and game over are built; the Spinners move by a flow field with steering (`adr-jt22`). Decisions: `adr.md`.

Source: the Pyxel game Jet and its port brief, `~/Dark/pyxel/games/jet/BRIEF-port.md` (outside this repo). This file copies the rules of the brief that the port keeps, converted to the new cell size, and the changes the user decided. Where this file and the brief differ, this file wins.

## 1. Summary

Jet is a tower defence game in which the tower does not defend itself. The player character moves around the tower (a house) and kills the enemies that attack it.

The designer's intent:

> - the player character is extremely fast and agile
> - the enemies swarm in on the tower, at first only a few but they increase in number

The port is not 1:1. It keeps the player's feel and the core loop, and adds a larger 16:9 screen, a new palette, path finding, particles, a HUD and a game over (`adr-jt1`).

## 2. Targets and timing model

- Target: macOS native (workspace rule; the web build is paused, `adr-e11`).
- Timing model: real time. Movement uses `time.delta_secs()`. Not turn-based and not grid-locked. Timers use game time, so pause stops them.
- Distribution: personal, in this repo. The art is the user's own.

## 3. Core loop

1. Spinners come in from the edges of the field and move to the house.
2. The player dashes through them. The moving player is the weapon.
3. A Spinner that reaches the house damages it. A kill gives a short heal charge, and the player spends it by running into the house.
4. Spawns speed up over the first minute, then the groups slowly grow.
5. When a hit pushes the damage above the house's max HP (the 4th hit at the start), the house is destroyed and the game is over. A key restarts.

## 4. Player

### Input

- The four arrow keys only. No attack button. Four directions, no diagonal.
- The player moves only while a key is held. Release all keys and the player stops at once.
- Key rules (the "agile" feel):
  1. Still, and an arrow key is **pressed**: move that way.
  2. Moving, and a **different** arrow key is pressed: switch to it at once. The old direction becomes the fallback.
  3. The key of the current direction is released: go on in the fallback direction if its key is still held, or stop.
  4. Only one fallback direction is remembered.
- A press starts movement, not a held key. A key held from before (for example after a wall stop) does not start movement.

### Movement

| Item | Value |
|---|---|
| Start | Next to the house: 2 cells left of its left edge, on its bottom row (the brief's tile (18, 23) against the house at (20, 20)). The map file marks it with `@`. |
| Speed | 30 cells/s, 960 px/s (`adr-jt4`). The player crosses the 40-cell field in about 1.3 s. |
| Acceleration | None. Full speed at once, full stop at once. |
| Grid | None. The player moves freely in pixels along one axis. |

The speed and the instant start and stop are the core of the feel. Keep them.

### Blocked

Running into a tree, the house or the field edge stops the player **and clears the held direction**. Holding a key against a wall does nothing.

| Blocked by | Result |
|---|---|
| A wall: any tree (in the field or the side forest), or the map edge | Stop. Camera shake: 0.1 s, 4 px along the direction of travel, flipping sides each frame (`adr-jt10`). |
| The house | Stop. Heals the house if a heal is charged (section 7). No shake. |

Collision tests one point, as in the original: the middle of the leading edge, on the centre line. The blocked areas are not grown. So the player slides past a tree corner that only its side overlaps, and fits through a gap of one cell (`adr-jt16`). A long frame cannot carry the player through a tree: the whole step is tested.

### Animation and attached sprites

- Idle: one frame, not rotated.
- Start moving or change direction: the move animation plays once at 16 fps, rotated to the direction, and holds its last frame. A trail one cell behind and a shockwave one cell ahead (3 cells wide, across the direction) loop their frames, move with the player and turn with it. Stop: the trail and the shockwave go, and the idle frame shows.
- Art faces up. Right is 90° clockwise, down 180°, left 270° clockwise, about the sprite's centre.
- Heal charged: a second sprite over the player loops the `Charged` tag (a teal sparkle drawn by the user) while the charge lasts, and goes when it ends (`adr-jt19`).

## 5. World and map

| Item | Value |
|---|---|
| Window | 960 × 540 logical pixels, 16:9; 1920 × 1080 art pixels, 1× on a Retina or 1080p screen (`adr-jt2`) |
| HUD bar | 56 px at the top |
| Map | 60 × 32 cells of 32 px (1920 × 1024 px), below the bar, fixed. No scrolling. |
| Field | The middle 40 × 32 cells (1280 × 1024 px) (`adr-jt3`) |
| Side forest | 10 columns on each side, solid trees |
| Ground | Snow, a blue-tinted off-white `#F4F8FB` (2026-11-28) |

- The map is a text file in the kit format (`dev-docs/extensions/map-files.md`, `adr-jt6`). The legend follows `adr-x37`: `@` is the player start, letters are features.
- **House:** 4 × 4 cells, exactly in the centre of the field. Its top row (roof and chimney) is passable; the lower three rows are solid. It loops a 4-frame chimney smoke at 4 fps.
- **Trees:** 2 × 2 cells. The original places them in groups every 2 columns and every 1 row, so the rows overlap and the clusters look dense. Each tree picks one of the frames of `trees.aseprite` at random (5 on 2026-11-28, each as likely; the Pyxel game had 8, the 5th twice as likely) and a small random offset: x −16 to +16 px (twice the Pyxel range at 4×, so the columns of trees do not line up) and y 0 to 8 px up. Each tree stands on the bottom of its cell, so the trunk ends on the blocked area's edge and on its sort line; the canopy covers the row above, and the top row of a cluster reaches one cell above it (2026-11-26). 15% of the tree places stay empty at random, to break up the rows, but only inside the forest, where the trees beside and below hide the gap; a tree at the edge is always drawn. A tree at the end of a row shifts only outwards, so its thin art does not leave the end cell bare (2026-11-26). The offset and the gaps are only visual: every forest cell still blocks. Every forest cell is solid (`adr-jt14`); the player passes forest corners by its centre-line collision (`adr-jt16`). The Pyxel game's passable edge tiles are dropped.
- **Forest in the map file:** the forest is a kit cell area (`adr-x62`). The file draws only the outline of each forest area with `F`; the loader fills the inside. The game places the tree sprites over the forest cells. The forest can change while the game runs (section 12).
- The field layout is the brief's map (section 3 of the brief) fitted to 40 × 32. The brief's 40 × 40 collision map is the reference.
- The forest will change over time in a later version (section 12, `jet001`). Then the map file is only the start state. The path exists (step 8 stub, 2026-12-01): setting a forest cell rebuilds the collision world, redraws the trees, and rebuilds the flow fields and the slime spawn places. The script command `forest:<column>:<row>:<on|off>[:<width>:<height>]` (rows from the top, the cell is the top left of the rectangle) plants or clears cells; seen: a Spinner walks through a gap cut through a clump.

### Draw order

Trees, the house, enemies and the player are one world layer, sorted by their feet with the kit depth sort (`adr-jt15`): a tree at its cell, the house at its blocked area. The ground is below it and effects above it. Layers come from `game_kit::layers` (`adr-x9`). The Pyxel game drew fixed layers instead.

## 6. Enemies

Two kinds (the `EnemyKind` table in `src/enemy.rs`; rules in `balance.md`):

| Kind | Body | HP | Speed | First hit | Art |
|---|---|---|---|---|---|
| **Spinner** | 1 × 1 cell | 1 | 3.75 cells/s | Dies | `spinner.aseprite` |
| **Slime** (step 8, 2026-12-01) | 2 × 2 cells | 2 | 1.875 cells/s, half the Spinner's (b7) | Ricochets (below), then loops `Move_Damaged`; the second hit kills | `slime.aseprite`, art faces right, flipped while it moves left |

### Spawning

- Each spawn puts a group of enemies on the map. Each enemy's kind comes from the level: from level 6 (30 s), each one is a slime with a chance of 20% (the user, 2026-12-02; balance.md b10; `pick_kind` in `src/spawning.rs`).
- A Spinner starts on a random free cell of a random field edge: the top row, the bottom row, or the field column next to the left or right forest (equal chance per edge). The kit spawner picks the cell and skips forest cells (`adr-jt18`, `adr-x63`).
- A slime starts at a random place of its own list, again with an equal chance per edge. The list is rebuilt with the flow fields: each edge cell, moved in by at most 2 cells so the body fits, and kept only if the body can reach the house from there. Edges joined to the house only by gaps too narrow for the slime have no place (on map 1: most of the top edge, and the pockets top left and at the bottom; the user chose to keep the map, 2026-12-01). With no place at all, a Spinner spawns instead and a warning is logged.
- Each enemy picks one of four target points next to the house at random. For a Spinner, relative to the house's top-left cell (x right, y down): left side (−1, +1), right side (+4, +1), below left (0, +4), below right (+3, +4). The brief has (+4, +4) for below right, which touches the house only at a corner; the port uses the cell under the bottom right cell, so every target touches a wall (`adr-jt17`). The feet go at the bottom middle of the target cell, so the sprite fills the cell. A larger body's targets put its body against the house: beside it, the body's middle on the second house row from the top; below it, the body lined up with the house's left or right wall (`target_feet_for`).
- When it arrives at its target point it hits the house (`adr-jt17`). When its flow field has no way from where it stands, it picks another of the four at random.

### Movement

| Item | Value |
|---|---|
| Speed | 3.75 cells/s, 120 px/s (`adr-jt4`). The player is 8 times faster. |
| Path | A flow field per target point, with steering (`adr-jt7`, `adr-jt22`): the field direction, a slow wander of its own and a push away from close Spinners, turned at a limited rate (6 rad/s), so the paths curve and the swarm spreads out. Lanes run through the middle of gaps, away from tree corners. Within 2 cells of its target the wander and the push fade out, and within 1 cell it steers straight at the point. The same speed in every direction. A Spinner whose field distance has not dropped for 0.5 s follows the field alone for 1 s; it never freezes. Values: the table at the top of `src/swarm.rs`. |
| Large bodies | One set of four fields for each body width (`adr-x67`): the field of a 2-cell body is built over the blocked cells grown by 1 cell, so it leads the slime only where its body fits (gaps of 3 cells or more). A Spinner reads its field at its feet, a larger body at its centre. In the target cell, or within 1 cell of the target point, it steers straight at the point. |
| Collisions | Trees, the house and the field edge, with the kit feet point (the bottom middle of the sprite) against the same ungrown blocked areas as the player (`adr-jt16`), so a Spinner can overlap a tree sideways by up to half a cell; the slime's grown field keeps its body off trees. The feet stay 1 px inside the map. Enemies pass through the player. Enemies push each other apart within 0.8 cell × their mean width (two Spinners 0.8 cell, two slimes 1.6), so they do not stack (`adr-jt22`). |
| Animation | Spinner: a 4-frame spin, looped at 16 fps, while moving, the same in every direction. Slime: `Move` (10 frames, 100 ms) at full HP, `Move_Damaged` after the first hit; flipped while it moves left (the sideways part of its move below −0.2; between −0.2 and 0.2 it keeps its facing, so it does not flicker on a move up or down). |

### Ricochet (slime)

A hit that does not kill launches the slime like a billiard ball (the user, 2026-12-01; changed after the play test the same day): along the line from the hitter's centre (the player's, or a star's) through the slime's centre, at 40 cells/s, faster than the player (b9). When the leading side of its body meets a tree, the house or the map edge it bounces: the part of its direction into the wall turns round (both parts in a corner). It stops after 20 cells of travel, bounces included (0.5 s), or when it is wedged and cannot move. It passes through other enemies. While it flies its animation is paused on the current `Move` frame and the sprite spins at 3 turns per second, the way it rolls; when it stops it is upright again, loops `Move_Damaged` and walks to its target. Killed in flight, it stops spinning and plays `Die`. It can be hit again once it has left the attack zone (b2). Code: `src/ricochet.rs`.

### Events

| Event | Result |
|---|---|
| Hits the house | Stops and is marked dead at once. Plays `Kill` once (the Spinner's red X, 2 frames). The house takes 1 damage, whatever the kind (b4). Removed when the animation ends. |
| Hit with HP left | Loses 1 HP; the slime ricochets (above). |
| Hit on its last HP | Dies (section 7). |

## 7. Combat and the house

### The player attacks

- The moving player is the weapon. The attack zone is a strip 3 cells wide, one cell ahead of the player, across the direction of travel: where the shockwave is drawn. It covers the whole step of each frame, so a fast frame cannot pass an enemy (`adr-jt20`). `PlayerStats::attack_width` (3 cells, plus 1 per running shockwave power-up, section 7 "Pickups and power-ups") sets the width of the zone; the shockwave sprite is stretched to it. A power-up never deepens it. An enemy is hit when its hit box (its body square) overlaps the zone.
- Each hit takes 1 HP. One sweep hits an enemy once: the zone does not hit it again until it has been outside the zone for a frame; a player who stops has no zone (b2).
- The hit that takes the last HP kills: the enemy stops, is marked dead at once (so no check sees it again, `adr-jt11`), plays `Die` once, shows a burst of particles, and is removed when the animation ends. Two hits on the last HP in one frame kill once.
- Each player kill gives the player a heal charge for 2 s. Each player kill resets the 2 s. A hit that does not kill gives nothing (b5).
- A player standing still kills nothing. Enemies never hurt the player. The player has no HP.

### House damage

The house has a max HP, 3 at the start (a power-up may raise it later). Damage = enemy hits − heals, 1 HP each (b4). It starts at 0 and never goes below 0. At damage = max HP the house is full and still stands, and a heal still works. A hit that pushes the damage above the max HP destroys the house: game over (section 9). The house itself keeps its look (`Idle`, with `Hurt` on a hit and `Heal` on a heal). A red liquid fills the house interior from the floor and shows the damage as a part of the max HP (`adr-jt25`):

- The interior is 72 px wide, and full is 63 px high: up to the row where the roof begins.
- Height = damage ÷ max HP × 63, to the nearest whole art pixel. At 0 damage there is no fill.
- The fill is a solid bar of `#EF0000` at 70% alpha (the game draws it), with the sloshing surface on top: `Loop` of `house_damage.aseprite` (ping-pong, its `damage` layer at 70% opacity). The surface's solid bottom row is the fill's top row.
- On each hit and heal the height eases out to its new value over 0.3 s.
- At full, the surface rises into the roof and crosses the roof line by a few pixels on some frames.

| Max HP | Fill height after each hit (px) | Destroyed on hit |
|---|---|---|
| 3 | 21, 42, 63 | 4 |
| 4 | 16, 32, 47, 63 | 5 |
| 5 | 13, 25, 38, 50, 63 | 6 |
| 7 | 9 per hit | 8 |

The user tunes the surface's look and speed in Aseprite. The interior size is in code (`house.rs`), in `house.aseprite` pixels.

Each damage and each heal makes the house pulse: scale 1.0 → 1.2 → 1.0 about its centre, 0.1 s in all.

### Pickups and power-ups (step 8, 2026-12-01)

One spawn pool for all of them (`src/pickup.rs`). The first pickup comes at level 4 (20 s of game time, about 4 enemies on screen; b10), then one about every 10.7 s (tuned by play). Each time, a kind is drawn by weight (star 1.25, shockwave 1: stars 25% more often than with the first values of 12 s and 50/50, shockwaves as often; the user, 2026-12-02) and put on a random free field cell: not forest, not the house, not another pickup, and at least 6 cells (first value) from the house footprint. A pickup loops its `Loop` tag (ping-pong). It can be collected for 10 s of game time, then it goes (the user, after a play test, 2026-12-01). Pause stops the timer; F1 and a restart remove the pickups and the power-ups.

The player collects a pickup by sweeping the attack zone over it (the zone of the frame, as for hits).

| Kind | Art | Effect |
|---|---|---|
| Star | `pickup_star.aseprite` | The house launches a burst of 16 stars (`HouseStats::stars`; 10 until the user's play test of 2026-12-02; a later power-up raises it) from the middle of its solid rows, evenly round a circle from a random start angle, at the player's speed (30 cells/s). Each star is a kit projectile and shows one random still frame of the art. A star that reaches an enemy gives it the same hit as the player's zone (b3), from the star's point (so a slime ricochets away from it), and is gone; a tree or the map edge removes it. A star kill counts in the HUD but gives no heal charge (b5). Dead enemies are not targets. `src/stars.rs`. |
| Shockwave | `power_shockwave.aseprite` | The attack zone is 1 cell wider for 30 s of game time (b6). Each one has its own 30 s; they stack (3, 4, 5 cells, ...), with no cap. The shockwave sprite is stretched to the width. No HUD shows it. |

Script command: `pickup:<star|shockwave>:<column>:<row>` (rows from the top) puts one on a free field cell, also near the house; a forest or house cell is refused with a warning.

### Healing

1. A kill gives a heal charge for 2 s. The player is teal-green while charged.
2. While charged, the player runs into a solid house cell (not the roof row).
3. House damaged (full included): the damage goes down by 1, the fill follows, the charge is used and the player is drawn as normal again, the house pulses.
4. House not damaged: nothing happens and the player keeps the charge.
5. 2 s with no kill: the charge is lost.

## 8. Difficulty

No waves or levels on screen. Difficulty rises quietly. The pace and its targets are rule b10 of `balance.md`, with the full table and the estimates of enemies on screen.

- The first enemy spawns 1 s after the start.
- Every 5 s of game time the level goes up. Each level has a gap range for the spawn timer (`GAPS` in `src/spawning.rs`). At each level-up, a new gap is chosen at random from the range and the spawn timer restarts. The gap stays until the next level-up.
- The group size is 1 + 0.02 per level, rounded to a whole number.
- Slimes start at level 6 (30 s); the first pickup comes at level 4 (20 s).

| Time | Level | Group size | Spawn gap |
|---|---|---|---|
| 0 s | 0 | 1 | 2.0 – 3.4 s |
| 10 s | 2 | 1 | 1.6 – 3.2 s |
| 20 s | 4 | 1 | 0.8 – 1.4 s |
| 30 s on | 6 | 1 | 0.5 – 0.85 s |
| 125 s | 25 | 2 | 0.5 – 0.85 s |
| 375 s | 75 | 3 | 0.5 – 0.85 s |

These numbers are settings the designer tunes. The ramp of the Pyxel game (a level every 10 s, a gap formula down to 0.8 – 1.2 s) was replaced after a play test on 2026-12-02: its start was too slow.

## 9. UI and flow

- No title screen in the port (`adr-jt8`). The game starts playing.
- HUD bar (56 px, top), at the left: the clock icon and the survival time, then the skull icon and the kill count (`adr-jt9`). Icons: `hud.aseprite` (48 × 48). The time is a stopwatch in game time, `MM:SS.tt` in hundredths (cut, not rounded), fixed width, up to 99:59.99. Fonts: DSEG7 Classic Bold for numbers, DSEG14 Classic Bold for words (OFL, `assets/fonts/`); DSEG draws `!` as a full-width blank, so words are separated with `!`, not a space.
- Pause: the kit pause, `Escape`. The game is dimmed and shows "PAUSED". Jet systems that change the game (`PlayerSet`, `EnemySet`, `flow::GameplaySet`) run only while playing and not paused; the kit systems stop with game time.
- Game over: the hit that pushes the damage above the house's max HP stops play (`adr-jt25`). Game time is frozen, so the field stays as it was behind a snow-coloured screen with "HOUSE DESTROYED", the survival time, the kills and "PRESS ENTER". `Enter` restarts: the map is loaded again as on F1 (house, forest, player, spawner, enemies, difficulty), and the time and kills go back to zero (`adr-jt8`). F1 also resets the time and kills.
- Kit debug tools: F1 reload, F2 info box, F3 grid and overlays, scripted runs.

## 10. Art

- Files: `player`, `spinner`, `house`, `shockwave` and `palette.aseprite` in `assets/art/`, built from the Pyxel game's `.aseprite` files, resized 4×, and loaded directly; `trees.aseprite`, drawn new for 32 px cells. No exported sprite sheets (`adr-jt5`, `adr-jt13`). Every file, frame and tag: `art-tags.md`.
- Style: black line art on snow (`#F4F8FB`), since 2026-11-28; Jet takes place in a snowy realm. The trees are coloured. The user will give the sprites a more 3D look over time, by hand, a little at a time (`art-tags.md`). Colour is otherwise used for feedback.
- Palette: a new Jet palette. It starts with black, white `#EEEEEE`, the snow `#F4F8FB`, the tree colours and the feedback colours: grey `#A3A3A3` (dying), magenta-red `#D4186C` (kill X, damage 2), pink `#FF9798` (damage 1), purple `#7E2072` (damage 3), teal-green `#19959C` (heal charge). More colours are agreed with the particles.
- Animation speed is set as frame durations in the `.aseprite` files (`adr-a6`): 16 fps for the player, trail, shockwave and Spinner; 4 fps for the house.
- Particles: a burst when an enemy dies, at the house on damage, and on a heal (Enoki, `dev-docs/extensions/particles.md`).

## 11. Audio

None.

## 12. Scope

- **Port:** everything above. Done on 2026-12-02.
- **Step 8 (2026-12-01):** the slime, a second enemy kind (section 6); the star pickup and the shockwave power-up in one spawn pool (section 7); the dynamic forest as a stub (section 5).
- **Later (`adr-jt12`):** more enemy kinds, pickups and power-ups (`jet002`); a forest that changes over time (`jet001`).
- **Out of scope:** the web build, audio, a title screen.

## 13. Open questions

Still open:

- First values to tune by play: the spawn gap of each level and the slime share (`spawning.rs`); the pickup gap after the first, distance and time on the field (`pickup.rs`); the ricochet speed, distance and spin (`ricochet.rs`). The star burst was seen only in a scripted run, not yet play tested.
- Seen on screen (2026-12-02): the stretched shockwave sprite and a star hitting a slime (in play), and a slime killed in flight (scripted: it stops spinning and plays `Die` where it was hit). The script hits a slime, then teleports the player into its path: `slime:25:21:0;teleport:-272:-176;hold:right:0.15;teleport:200:-176;hold:left:0.09;screenshot:killfly`.
- The house without defence falls quickly at the start (about 14 s before the faster ramp of 2026-12-02). The user accepts this (2026-12-02).

Asked at their step of the port plan (git history, `dev-docs/PLAN-jet-port.md`):

- Q4: collision point and sliding for the player. Answered: `adr-jt16` (the Pyxel rule), confirmed in play.
- Q5: the attack zone size, and how a power-up changes it. Answered: 3 × 1 cells, one width scale (`adr-jt20`).
- Q6: when a Spinner counts as hitting the house. Answered: when it arrives at its target point (`adr-jt17`).
- Q7: spawning with the kit spawner (extended) or a Jet director. Answered: the kit spawner, extended (`adr-jt18`, `adr-x63`).
- Q8: the flow field and spreading: in the kit or in Jet first. Answered: in Jet (`adr-jt22`).
- Q9: answered, colour feedback is drawn in the art (`adr-jt19`).
- Q11: the pause key and the restart key. Answered (play tested): `Escape` (the kit default) and `Enter`.
