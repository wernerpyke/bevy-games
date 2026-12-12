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

## Still open (choose during the work)

- How far the random new location can be: anywhere on the map, or within a radius.
- How each weapon energy affects the wolf, and whether a hit stops the beam.

## Steps

1. Done: art reviewed, on the game palette, `Hurt` tag, frame durations.
2. Code in `wolf.rs`: marker, state loop (plain Rust rules with unit tests), movement with the kit `Mover` and a wolf strategy, beam, damage. Then a scripted run with `--debug`.
3. Docs: values row and wolf section in `enemies.md`, marker in `maps.md`, tags in `art-tags.md`.
4. Commit (only after you confirm).
5. Move lasting content into the game docs, then delete this plan.
