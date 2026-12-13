# Plan: the wolf enemy (Long Way)

Design decision: `adr-lw46` in `games/long-way/docs/adr.md`.

## Design (the user, 2026-12-12)

- A high-danger enemy that moves slowly: slower than the ghost (90 px/s), with more HP than the ghost (100). Exact values come from play testing.
- Placed by a map marker `spawn_wolf`. I suggest the legend character `&`.
- `Emerge` plays once at spawn. Then the wolf loops:
  1. `Idle` for 1 s. This is the only warning before the beam.
  2. Beam for 2 s, horizontal or vertical at random. `Attack` loops while the beam is on.
  3. Walk to a random new location, with the `Move_*` tags.
  4. Back to 1.
- Beam:
  - It covers the full row or column of the map through the wolf's body.
  - It is one cell (64 px) thick.
  - It passes through blocked areas and trees, and is drawn under blocking features.
  - It takes 1 HP once from a player it touches. Friendly fire is off (b16).
  - Drawn in code, not from an art file: 3 or 4 plain rectangles on top of each other, one per stripe, in the 4 colours of the library's `beam_*.png` (`#fe117bb3`, `#fa1474`, `#f41c66`, `#e13737`). The band grows at the start, stays on with a small pulse, and shrinks at the end. The area that hurts is the drawn rectangle. Particle sparks may come later, after play testing.

## Art

- Done: `characters/wolf.aseprite` is copied and resized to the player's size: 40x56 canvas, body about 31x50 (`art-pipeline.md`).
- Done: on the game palette (black, white, pink, red, blue; no colour added). `Emerge` and `Die` fade with see-through black and white.
- Done: the `Damage` tag is renamed to `Hurt`, to match the other enemies.
- Done: frame durations match the phases. `Idle` loops twice in its 1 s (125 ms frames). `Attack` loops 4 times in the 2 s beam (83 or 84 ms frames). `Move_*` is 200 ms, `Die` 150 ms, `Emerge` and `Hurt` 100 ms. If a phase length changes, change the durations too (`adr-a6`). The code must not set an animation speed.
- The beam has no art file: it is drawn in code (see "Beam" above).

## More answers (the user, 2026-12-12)

- **Walk:** to a random reachable place within a radius of where it stands now. Default 6 cells (384 px), set in the legend: `spawn_wolf radius=<px>`.
- **Weapons:** every energy is `Hit { damage 1, push 0 }`, no interrupt. HP is a placeholder: 300.
- **Hurt:** a damaging hit plays `Hurt` once in place of the current tag, then the current tag again. The phase timer keeps running, so a hit never delays or ends the beam, and the beam stays on during `Hurt`.
- **Body:** the wolf's body blocks the player, also while it walks. This is a new kit feature (below).
- Touching the wolf does not hurt the player. Only the beam does.

## Kit feature: a moving solid body (`game-kit`)

The kit can only block with areas fixed in the collision world (`Blocker`, `add_temporary`). Each change rebuilds the outline and the nav grid, so it cannot follow a moving body every frame.

Proposed design:
- A component `SolidBody(Rect)`: the area round the feet that the player's feet may not enter. Like `Blocker`, the game grows it by the player's half width (`grow_sideways`).
- Each frame, after enemies move and before the player moves, the kit lists the bodies (`SolidBodies`, a resource) and makes the 4 edges of each rectangle.
- The player's key walk and the kit `Mover` stop at these edges as well as at the world edges. A `Mover` that is itself a body skips its own edges.
- The collision world and the nav grid do not change. A path is searched as if the body were not there. A mover that a body stops is stalled, and searches again (as today).
- A body that moves onto the player leaves the player inside it. The player can walk out but not further in (the rule `crosses` already has: an edge stops only a move from its free side).
- The player is a body too (the user, 2026-12-12, `adr-lw47`), so a walking wolf stops at the player.
- Projectiles, sight and the beam ignore bodies.
- Unit tests in the kit; ADR `adr-x68` in `EXTENSIONS-COLLISION.md`; `collision.md` and the symptom index updated.

## Wolf code (`wolf.rs`)

- Map: `Kind::SpawnWolf`, legend `&`, `spawn_wolf radius=<px>`. Feet at the middle of the cell.
- Rules in plain Rust (unit tested): a phase `Emerging → Idle (1 s) → Beam (2 s) → Walking → Idle ...`. The beam axis is random (`GameRng`).
- Walk: kit `Mover` at 45 px/s (a placeholder, half the ghost). On entering `Walking`, the kit's `pick_target` chooses a reachable place within the radius. At arrival, `Idle`. If no place is found, `Idle` again where it stands.
- Animation from the phase: `Emerge`, `Idle`, `Attack`, `Move_*` by facing, `Hurt` once on a damaging hit, `Die`. No speed in code.
- Beam: full row or column of the map through the body centre, 64 px thick. 3 or 4 stacked rectangles. They grow at the start, pulse, and shrink at the end. The drawn rectangle is the area that hurts: 1 HP once per beam when it overlaps the player's hit box.
- Draw order: the beam is under every depth-sorted thing (trees, rocks, the player, the wolf) and over the ground, on a new Long Way layer between the ground edge and the debug grid. It cannot go over the player and under a tree at the same time, because the player and the trees sort together.
- `EnemyHp::full(300)`, `REACTIONS`, `HurtFrames`, `HitBox`, `SolidBody`. Dies with `Die`, then is removed.
- Test map: add one `&` to a map for the scripted runs. Which map, and where, is your choice.

## Steps

1. Done: art reviewed, on the game palette, `Hurt` tag, frame durations.
2. Done: kit `SolidBody` (`solid_body.rs`) with tests; the kit `Mover` and the Long Way key walk use it; the player is a body. `adr-x68`, `adr-lw47`, `collision.md`.
3. Done: wolf (`wolf.rs`): map kind `spawn_wolf`, phase rules with tests, spawn, animation, walk, body. Test map 4.
4. Done: beam drawn in code on the kit layer `GROUND_EFFECT_Z`, damage once per beam.
5. Done: scripted runs in map 4 with `--debug` (beam, hit once, walk, the body stops the player, `Hurt`, `Die`) and in map 1 (ghosts still attack the player body). Lint and all tests pass.
6. Done: `enemies.md`, `maps.md`, `art-tags.md`, `source-layout.md`, `draw-order.md`, `adr-lw46` amended.
7. Done: committed and pushed (2026-12-12).
8. First play testing done (2026-12-13): walk speed, beam width, grow time and pulse, HP (b18), fireball direct hit, blue reaction. "Good enough for now" (the user). Left: walk radius, the gaps below. Run with `./dev-scripts/rust.sh run long-way 4 --script "pickup:energy_red:3;pickup:energy_blue:3"`.
9. Move lasting content into the game docs (most is there already: `enemies.md`, `adr-lw46`, `adr-lw47`, `adr-x68`), then delete this plan.

## Play testing

Placeholders to tune, all in `games/long-way/src/wolf.rs` unless named:

- Done (2026-12-13): walk speed `SPEED_SHARE` 0.2 (60 px/s). Must stay slower than the ghost.
- Done (2026-12-13): `HIT_POINTS` 1500, fireball direct hit 1500 (balance rule b18).
- Walk radius: `DEFAULT_RADIUS` 384 (6 cells), or `radius=` in the map 4 legend.
- Done (2026-12-13): beam look (`STRIPES`) is good; `PULSE_SHARE` 0.25, `PULSE_HZ` 8. `BEAM_THICKNESS` 32 (half a cell), `BEAM_GROW_SECS` 0.05.
- Done (2026-12-13): weapon reactions `REACTIONS` (damage 1, push 0, no interrupt; blue damage 0.5, push 0.3).
- Phase times (`IDLE_SECS`, `BEAM_SECS`) are tied to the frame durations in `wolf.aseprite`: change both together.

## Known gaps after the first code (2026-12-12)

- Not seen on screen: a wolf that walks into a standing player, two wolves that meet, the ice ring and the tornado on the wolf (blue push 0.3).
- Seen (2026-12-13, scripted): a direct fireball kills the wolf mid-beam, and the beam goes at once while `Die` plays.
- Reported in play testing (2026-12-13), not reproduced: the beam stayed on until `Die` ended. `die_when_killed` removes it on the death frame; a fireball kill mid-beam showed no beam 0.41 s into `Die`. Three fire ring kills missed the beam window. Ask the user for the weapon and whether the beam was full width if it is seen again.
- A wolf exactly 2 cells away took 6 fire ring ticks per ring in one run, not the 5 of b2. b18 still holds (2 rings 1200 < 1500).
- Scripted `hold:z` casts sometimes drop one cast when pressed 0.2 s apart (seen 2026-12-13, not looked into).
- The collision debug overlay (F2) does not draw solid bodies.
