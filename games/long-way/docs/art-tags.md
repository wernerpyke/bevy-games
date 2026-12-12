# Aseprite animation tags

Tag names are the contract between art and code (`art-pipeline.md`, rule 7). Names are case sensitive.

| File | Tags |
|---|---|
| `characters/player.aseprite` | `Idle`, `Run`, `Hurt`, `Die` (side view, faces right), `Up` and `Down` (drawn by the user). Layers: `Body`, `Weapon`, `background`; the game draws `Body` and optionally `Weapon`. See `player.md`. The player (`player.rs`) plays `Hurt` once when it loses HP (`PlayerHurt` message of `hp.rs`, `adr-lw28`). |
| `characters/ghost.aseprite` | `Down`, `Left`, `Up` (4 frames, 200 ms), `Attack` (2 frames, 200 ms, played once on touch), `Hurt` (4 frames, 100 ms, played once when a weapon hits it and it survives; the frames alternate a solid red ghost and the normal one), `Die` (8 frames, 100 ms, played once). `Left` also serves `Right` as a flip. One layer, `Body`. The ghost (`ghost.rs`) uses `Down`, `Left`, `Up`, `Attack`, `Hurt` and `Die`. |
| `characters/volcano.aseprite` | `Attack` (10 frames, 100 ms, loops; launches a shot at frames 7 and 9), `Hurt` (4 frames, 50 ms since 2026-11-26, played once on an interrupt, added by the user on 2026-11-25), `Projectile` (4 frames, 100 ms, the shot, drawn at 0.5x). Layers: `test_bg` (a drawing backdrop, never drawn), `base`, `rim`, `lava`. The volcano (`volcano.rs`, `adr-lw41`) draws only `base`, `rim` and `lava`, at 2x. |
| `characters/wolf.aseprite` | `Emerge` (6 frames, 100 ms, once at spawn), `Idle` (4 frames, 125 ms, loops twice in its 1 s phase), `Attack` (6 frames, 83 or 84 ms, loops 4 times in the 2 s beam), `Move_left`, `Move_right`, `Move_up`, `Move_down` (4 frames each, 200 ms, by the way it walks; no flip), `Hurt` (4 frames, 100 ms, once on a damaging hit), `Die` (4 frames, 150 ms, once). Layers: `background` (a drawing backdrop, never drawn), `art`. The wolf (`wolf.rs`, `adr-lw46`) draws only `art`, at 1x. The durations fit the phases: change them together. |
| `features/Green tree.aseprite` | none (all 8 frames loop) |
| `features/Red tree.aseprite` | none (all 8 frames loop) |
| `features/Rocks.aseprite` | `rock_0` (frame 1), `rock_1` (frame 2). Each tag is one frame and is a rock variant, not an animation. |
| `features/Markers.aseprite` | `lantern` (frame 1), `lantern_red` (frame 2), `marker` (frame 3), `marker_red` (frame 4). One frame each, a variant not an animation. Each tag is a map kind of the same name. |
| `pickups/pickups.aseprite` | `pickup_blue` (frames 1-8), `pickup_red` (frames 9-16), `pickup_violet` (frames 17-24), `pickup_black` (frames 25-32). Each tag is an 8 frame pulse loop (100 ms per frame, set in the file). One layer, `Pickup`. |
| `ui/hp.aseprite` | `Full` (frame 1), `Empty` (frame 2). One frame each, a state not an animation. One layer, `Icon`. The HUD shows one icon per point of max HP. |
| `ui/weapon_icons.aseprite` | `fireball`, `fire_ring`, `ice_ring`, `fire_wall`, `ice_wall`, `tornado` (renamed from `whirlpool` on 2026-11-13 with `rename_tag`) (frames 1 to 6, one frame each, a weapon icon not an animation). One layer, `Icon`. The tag name is `WeaponKind::icon_tag` in `weapon_menu.rs` (`adr-lw31`). Shown in the drawer and on the active weapon buttons. |
| `weapons/fireball_and_rings.aseprite` | `head` (frames 1-8, loop), `tail` (9), `fire_ring` (10-15), `ice_ring1` (16-19), `ice_ring2` (20-23), `ice_ring3` (24-27), `ice_ring4` (28-31). `head` is played as an animation. `tail` is the fireball trail and explosion particle: one full-size blob for the whole life, as the spike's `blob_last.png` (the user, 2026-11-13: the other `blob` frames removed and the tag renamed). The others are particle sprites: `fx_strip.rs` cuts each tag into a strip of cells (one cell per frame, cropped to the tag's visible pixels, square for the rings), so the frame order inside a tag is the particle's life order. Placeholder art. |
| `ui/weapon_button.aseprite` | `Up` (frame 1, raised), `Down` (frame 2, pressed), `Disabled` (frame 3, flat: no bevel, shown while the weapon costs more energy than the player has, `adr-lw39`). One frame each, a state not an animation. One layer, `Button`. The active weapon buttons in the HUD (`hud.rs`, `adr-lw34`). |
| `ui/weapon_drawer.aseprite` | none (one frame, the picture of the weapon drawer). One layer, `Background`. |

## Map kinds

Kinds are the names a map legend uses (`maps.md`). Each is defined in code (`map.rs`).

| Kind | Art | Tag used |
|---|---|---|
| `rock_0` | `features/Rocks.aseprite` | `rock_0` |
| `rock_1` | `features/Rocks.aseprite` | `rock_1` |
| `lantern` | `features/Markers.aseprite` | `lantern` |
| `lantern_red` | `features/Markers.aseprite` | `lantern_red` |
| `marker` | `features/Markers.aseprite` | `marker` |
| `marker_red` | `features/Markers.aseprite` | `marker_red` |
| `energy_blue` | `pickups/pickups.aseprite` | `pickup_blue` |
| `energy_red` | `pickups/pickups.aseprite` | `pickup_red` |
| `energy_violet` | `pickups/pickups.aseprite` | `pickup_violet` |
| `energy_black` | `pickups/pickups.aseprite` | `pickup_black` |
| `spawn_ghost` | `characters/ghost.aseprite` | `Down`, `Left`, `Up`, `Attack`, `Hurt`, `Die` |
| `spawn_volcano` | `characters/volcano.aseprite` | `Attack`, `Hurt` (the volcano), `Projectile` (its shots) |
| `spawn_wolf` | `characters/wolf.aseprite` | `Emerge`, `Idle`, `Attack`, `Move_left`, `Move_right`, `Move_up`, `Move_down`, `Hurt`, `Die` |
| `green_tree` | `features/Green tree.aseprite` | none, all frames loop |
| `red_tree` | `features/Red tree.aseprite` | none, all frames loop |
| `green_tree_medium` | `features/green_tree_medium.aseprite` | none, one frame |
| `red_tree_medium` | `features/red_tree_medium.aseprite` | none, one frame |
| `red_tree_small` | `features/red_tree_small.aseprite` | none, one frame |
| `green_shrub` | `features/green_shrub.aseprite` | none, one frame |
| `green_shrub_small` | `features/green_shrub_small.aseprite` | none, one frame |
