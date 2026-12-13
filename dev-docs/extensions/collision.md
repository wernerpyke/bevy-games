# Collision

Feet-point collision against merged outlines, with forgiving sliding. Top-down games where a character walks behind tall objects and around clusters of obstacles.

## Summary

- Only the feet of a character (one point) are tested. Obstacles become rectangles the feet may not enter.
- Rectangles that touch or overlap merge into clusters. Each cluster has one outline of straight edges.
- `resolve` moves the point one axis at a time and stops it at the first edge it crosses.
- `move_feet` adds the optional forgiving behaviour (`allow_sliding`): after a short push, the character is slid past a nearby edge.
- All rules are plain functions that use only `Vec2` and `Rect`, so they are unit tested without a running app.

## Status

| Part | Code today | Shared? |
|---|---|---|
| Outline: `build`, `Edge`, `Cluster` | `crates/game-kit/src/outline.rs` | Standalone, in the shared kit. |
| `resolve`, `move_feet`, sliding, `CollisionPlugin`, `CollisionWorld`, `SlideAssist`, `Blocker`, `SlideTuning` | `crates/game-kit/src/collision.rs` | Shared. The actor size is not in the code: the game grows each blocked area before it adds it. |
| `SolidBody`, `SolidBodies`, `SolidBodySet`, `collect_bodies`, `rect_edges` | `crates/game-kit/src/solid_body.rs` | Shared. Used by Long Way (the wolf and the player). |
| `Trunk`, rock blocked areas | `games/long-way/src/collision.rs`, `rocks.rs` | No. Game specific (see the Long Way collision doc). |

The shared code is in the `game-kit` crate (adr-x12). A game adds `Blocker(Rect)` components or calls `CollisionWorld::add_blocked`.

Decisions: `adr-x4`, `adr-x10`. Long Way rules: `adr-lw1`, `adr-lw13`. Background and alternatives: [collision-research.md](collision-research.md).

## Terms

- **Feet:** the point (x, y) used for all collision. The game defines where it is on the sprite.
- **Blocked area:** a rectangle the feet may not enter.
- **Cluster:** blocked areas that touch or overlap, merged into one shape.
- **Outline:** the straight edges around a cluster. An **edge** is also called a **face**.
- **Blocked side:** the side of an edge that is solid.
- **Convex end:** an end of a face where the shape turns away (an outside corner).
- **Concave end:** an end of a face where the shape turns inward (an inside corner).

## Parameters the game supplies

| Parameter | Meaning | Long Way |
|---|---|---|
| Actor half width | The game grows each blocked area sideways by this with `grow_sideways(area, half_width)`, so the body does not overlap it | 20 |
| Obstacle rules | How a game object becomes a blocked area (`Blocker`) | Trunk and rock rules |
| `cell_size` | `CollisionPlugin` field. The slide values below scale with it (`SlideTuning::for_cell_size`) | 64 |
| `SlideTuning::delay` | Seconds of pushing before help starts | 0.2 |
| `speed` | Slide speed in units per second | 120 |
| `range_fraction` | Share of the face length, from the nearer end, where help is given | 0.35 |
| `range_cap` | Upper limit of that range in units | 64 |
| `clearance` | Free distance beyond an end that lets the slide stop on the end | 192 |
| `past_corner` | How far past an end a slide stops when the way on is blocked | 0.5 |
| `TOLERANCE` (in `outline.rs`) | Distance within which a position counts as being on an edge | 0.01 |

Values are for a cell size of 64. `SlideTuning::for_cell_size` scales speed, range cap, clearance and past-corner with the game cell size (R-Town: 16).

## Specification

### A. Outline

1. All blocked areas go through one `outline::build` inside `CollisionWorld::add_blocked`. It merges overlapping rectangles into clusters with coordinate compression. Areas added in separate calls still merge.
2. Each cluster has edges. An edge knows its side (`blocked_positive`) and whether each end is concave.
3. A cluster member is interior when no cell it covers has an empty 4-neighbour. The flag is information only. Interior members stay in the input of `build`, because one can fill a hole. Collision uses edges only, so interior members cost nothing per frame.
4. A convex end is excluded from the face (`covers`), so feet on a corner line can walk along the outside. A concave end is included, because past it the feet would be inside the shape.
5. A vertex where two rectangles touch only at a corner (and the other two quadrants are empty) gets a small filler rectangle, 0.5 wide and 1.0 high, centred on it (`outline::FILLER_HALF`, `adr-x29`). The two rectangles become one shape, so there is no zero width gap to walk through, and feet stop just short of the vertex and can only back away. Fillers are not members of the cluster and do not change its bounds.
6. Positions within `TOLERANCE` of an end count as at the end.

### B. Moving

7. `resolve(old, new, edges)` moves x first, then y. Each axis stops at the first edge it crosses from the free side. A large step cannot jump over a shape, because the test is a crossing and not a position check.
8. A start within `TOLERANCE` on the blocked side counts as free. This absorbs rounding noise after stopping on an edge.
9. With `allow_sliding` off, any blocked move leaves the character where it was.
10. With it on, a diagonal move into an obstacle slides along it, because each axis is resolved alone.

### C. Assisted sliding (`allow_sliding`)

11. Help starts only when the input is straight along one axis. Pushing is tracked as the signs of the step, not as floats. The timer resets when the direction changes or when the character does not push.
12. The character must push for `delay` before any help. The pause makes the collision visible first.
13. The face is the edge that blocked the pushed axis. The range is the smaller of `range_fraction` of the face and `range_cap`, measured from the nearer end. If the nearer end is outside the range there is no slide. The middle of a long face never slides.
14. A concave nearer end refuses the slide.
15. At a convex end, the character slides along the face at `speed`. The target is the end itself if the way beyond is open for `clearance`. If the way is blocked, the target is `past_corner` beyond the end, so the character is off the face and walks on until the next face stops it.
16. The slide target goes through `resolve`, so a slide never ends inside another shape.
17. After the slide, normal movement continues. The next stop may start a new slide.

## Usage

```rust
app.add_plugins(CollisionPlugin { allow_sliding: true });
```

- Spawn each obstacle with a `Blocker(Rect)`. The kit fills the world with `rebuild_blockers` in `PostStartup`; a game that loads maps runs it again after every load and unload (Long Way: `MapHooks.rebuild`; R-Town: after its F1 reload). Use `CollisionWorld::add_blocked(&[Rect])` directly only in tests.
- Give every entity that moves with `move_feet` a `SlideAssist` component.
- Move with `move_feet(&settings, &mut assist, old_feet, step, dt, world.edges())`.
- Call `assist.reset()` on frames where the entity does not try to move.
- Read the setting from `Res<CollisionSettings>`. See [plugin-configuration.md](plugin-configuration.md).

## Temporary blocked areas

A blocked area that exists for a while (a wall made by a spell) is added with `CollisionWorld::add_temporary(Rect)`, which returns a `TemporaryBlocker`, and removed with `remove_temporary(id)`. Each call rebuilds the clusters and edges once, so `resolve`, `move_feet`, projectiles and `nav.rs` see the change in the next frame (`nav` rebuilds its grid when the world changes). Permanent area numbers do not change. `clear()` also drops temporary areas, and `remove_temporary` of an unknown id does nothing. A body that stands inside the area when it appears is not trapped, because a move that starts inside is allowed to walk out. The game owns the timer and calls `remove_temporary`.

Cost of one add or remove with 1000 blocked areas on a 1600 by 1000 map, measured on 2026-11-11 with the `cost_of_one_wall_with_many_areas` test (`--ignored --nocapture`): outline 1.7 ms, nav grid at a 16 unit step 6.5 ms. A wall is made once per cast, not every frame. A moving blocker (rebuilt every frame) needs a new measurement.

## Moving solid bodies

A character the player cannot walk through, also while it moves (`adr-x68`). Give it `SolidBody(rect)`: the area round its feet that other feet may not enter, relative to its feet, grown by the walker's half width (`grow_sideways`), and `DepthSort` for its feet.

- Each frame `collect_bodies` (in `SolidBodySet`, before `FollowSet`; `CollisionPlugin` adds it) fills the resource `SolidBodies` with the world edges and the four edges of each body (`rect_edges`). Nothing is rebuilt: the `CollisionWorld` and the nav grid do not change.
- A walker passes `SolidBodies::edges()` to `move_feet` in place of `CollisionWorld::edges()`, in a system after `SolidBodySet`. A walker that is itself a body uses `edges_except(own entity, &mut buffer)`. The kit `Mover` does both.
- A path is searched as if the bodies were not there. A mover that a body stops is stalled and searches again after `STALL_TIME`, and finds the same path while the body stays.
- A body that moves onto a walker leaves it inside: the walker can walk out, not further in (the `resolve` rule).
- One grown area serves every walker. A walker narrower than the half width it was grown by stops a little early; a wider one overlaps a little.
- Projectiles, sight (`can_see`) and the nav grid ignore bodies. The collision debug overlay (F3) draws each body as a white box.

## Ray test

`ray_distance(from, dir, max, edges)` gives how far a ray from `from` in the unit direction `dir` goes before it meets an edge from its free side, at most `max` (`adr-x46`). It uses `segment_hit`, which follows the rules of `resolve` along a straight line: an edge stops only a ray that moves towards its blocked side, and the ends of an edge count as in `Edge::covers`, so a ray that starts on an edge and leaves it is not stopped. A ray that reaches an edge exactly at a convex corner is stopped when it heads on into the shape, and passes when it goes on along the outside. Use it for the reach of an effect that stops at the first tree or rock. Long Way's ice ring casts 64 of them at the cast (`games/long-way/src/weapons/ice_ring.rs`). The map edge is not an outline edge: clip with the map rectangle yourself.

## Groups

A game may give an item a thin blocked area when it stands alone and a full footprint when it touches other items. The merge into one outline is the one described here. How groups are found is in `groups.md`.

## Pitfalls

- Never compare normalised float vectors for equality between frames. `Vec2::normalize` can return 0.99999994 or 1.0 for the same direction. Compare signs. Float comparison made the slide timer reset every few frames (`adr-x5`).
- Positions stored in one form and recomputed in another drift by millionths: feet at `translation.y - 30` can come back as 76.800003 instead of 76.8. Never test exact equality against an edge or corner coordinate. Use `TOLERANCE`. `collision::crosses` and `Edge::covers` already apply it.

## Limits

- The outline is built once per call to `add_blocked`, `add_temporary` or `remove_temporary`, over all areas. Doors or destroyed objects need a rebuild of one cluster.
- `outline::build` makes one grid over all rectangles, so large maps need chunking.
- Every moving entity tests every edge. A spatial hash is the later fix.
- A character placed inside a shape (for example by teleport) can walk freely inside it.
- A game that clamps the character to the view after collision can move the feet into a shape.
- Sliding works from all four sides of an obstacle, but starts only on straight input.

## Tests

Inline in `game-kit` `collision.rs` and `outline.rs`. Long Way keeps the trunk rule tests in its own `collision.rs`. Collision: stops, crossing, slide range, pockets, notches, long faces, float noise. Outline: shapes, concave flags, interior (including a random brute force check).
