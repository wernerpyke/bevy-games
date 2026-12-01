# Flow fields and swarm steering

A flow field gives every cell of a grid its distance to one target cell, and a downhill direction at any point. Many entities with the same target read one field, so a large swarm costs one search, not one per entity. Steering parts on top (wander, separation, a turn rate) make the swarm look organic.

## Summary

- `flow_field::FlowField::build(blocked, target, origin, cell_size, tuning)` searches out from the target over a `CellGrid` of blocked cells. Read it with `distance_at(feet)` and `sample(feet)` (world points).
- `steering` has the parts a game adds up: `turn_towards`, `separation`, `fade`, `Wander`, `StuckWatch`.
- `flow_field::blocked_for_body(blocked, width)` grows the blocked cells for a body `width` cells wide. A field over it leads the body only where it fits (`adr-x67`).
- Both are plain Rust with no systems. The game builds its fields when its blocked cells change, adds up the parts with its own weights, and moves its entities through `collision::move_feet`.

## Status

| Part | Code today | Shared? |
|---|---|---|
| `FlowField`, `FlowTuning` | `crates/game-kit/src/flow_field.rs` | Shared. Jet uses it for its Spinners (`adr-jt22`). |
| `turn_towards`, `separation`, `fade`, `Wander`, `StuckWatch` | `crates/game-kit/src/steering.rs` | Shared. Jet uses them. |
| The follower system, the fields resource, the F3 arrow view | `games/jet/src/swarm.rs` | Jet only. Move them with a second game (see Limits). |

Decisions: `adr-x66`, `adr-x67` (large bodies).

## Terms

- **Target cell**: the cell the field leads to. Its distance is 0 and it has no direction.
- **Distance**: steps from a cell to the target (1 straight, √2 diagonal), plus the clearance costs on the way. `None` for a blocked cell, a cell outside the grid, or a cell cut off from the target.
- **Clearance cost**: extra cost to enter a free cell that touches a blocked cell or the grid border.
- **Wall lift**: how far a blocked side counts above the cell when the slope is worked out.
- **Focus**: a short time in which the stuck rule tells the game to drop the parts that may hold an entity back.

## Parameters the game supplies

| Parameter | Meaning | Jet |
|---|---|---|
| Blocked cells | A `CellGrid`: filled cells block. Outside the grid blocks too. | The forest `CellArea` plus the house's solid rows |
| `origin`, `cell_size` | Where cell (0, 0) has its bottom left corner, and the cell size, as in `CellArea` | The map origin, 32 |
| `FlowTuning::clearance_cost` | 0 gives plain shortest ways; more keeps ways off walls and corners | 0.5 |
| `FlowTuning::wall_lift` | Larger leans the direction away from walls more | 1.0 |
| `turn_towards` `max_angle` | Radians per frame: the turn rate × the frame time | 6 rad/s |
| `separation` `radius`, `fallback` | The push radius in world units; a direction per entity for two on one point | 0.8 cell; from the entity bits |
| `fade` `fade_distance` | World units from the goal where the share reaches 1 | 2 cells |
| `Wander::random` `rate`, `swing` | Swing rate range (rad/s) and swing (rad) | 1.5 to 3.0, π |
| `StuckWatch::new` `stuck_after`, `focus_for` | Seconds without progress, seconds of focus | 0.5, 1.0 |

## Specification

### The field

1. The distance is a Dijkstra search out from the target over the free cells, with 8 neighbours: 1 straight, √2 diagonal. A diagonal step past a blocked corner is not allowed.
2. Entering a free cell that touches a blocked cell or the grid border (any of its 8 neighbours) costs `clearance_cost` more.
3. A blocked target gives a field with no values.
4. The direction of a cell is the downhill slope from central differences along x and y. A side without a distance counts as `wall_lift` above the higher of the cell and the opposite side, so the slope leans away from a wall and never into it. Two blocked sides cancel out. A flat slope (a ridge between two equal ways round an obstacle) points to the lowest neighbour. The target has no direction.
5. `sample(at)` blends the directions of the four nearest cell centres by nearness, leaving out cells without one, and normalises the sum. `None` when none of the four has a direction.
6. `distance_at(at)` reads the cell of `at`. When that has no distance, it reads the cells a 64th of a cell away in the 8 directions and takes the lowest. Feet pushed against a wall or the grid border stand exactly on a cell line, which `floor` puts in the blocked cell or outside.
7. A build is a full search. Build again when the blocked cells change (for a `CellArea`, on `CellAreaChanged`). A field of 60 × 32 cells builds in about 0.2 ms in a dev build.

### Large bodies

8. `body_radius(width)` is how many cells a body `width` cells wide reaches past the cell of its centre, when the centre is at the middle of that cell: ⌈(width − 1) / 2⌉, at least 0. So 0 for 1 cell, 1 for 2 or 3 cells, 2 for 4 or 5.
9. `blocked_for_body(blocked, width)` blocks every cell within that radius (8 neighbours, a square) of a blocked cell or of the grid border. Build the field for the body over the result, one field per target and body size class, and read it at the body's centre, not at its feet.
10. A body centred on a cell needs whole cells of clearance: a body of 2 cells uses only gaps of 3 cells or more. A narrower gap needs exact alignment, which steering cannot hold.

### Steering

11. `turn_towards(heading, wanted, max_angle)` turns by at most `max_angle` either way and takes a smaller turn whole.
12. `separation(me, others, radius, fallback)` adds, for each other nearer than `radius`, the unit vector away from it scaled from 1 (same point) to 0 (at the radius). An other on the same point pushes along `fallback`.
13. `fade(distance, fade_distance)` is 0 at the goal, rising to 1 at `fade_distance`, and 1 beyond.
14. `Wander::direction(age)` is the unit vector at `base + swing × sin(rate × age + phase)`.
15. `StuckWatch::update(value, dt)` is true while focused. When `value` has not dropped below its best for `stuck_after` seconds, the focus lasts `focus_for` seconds. Still stuck after that, it focuses again.

## Usage

```rust
let field = FlowField::build(&blocked, target_cell, area.origin, area.cell_size, FlowTuning {
    clearance_cost: 0.5,
    wall_lift: 1.0,
});

// Each frame, per entity:
let Some(distance) = field.distance_at(feet) else { /* no way from here */ };
let focused = watch.update(distance, dt);
let share = if focused { 0.0 } else { fade(to_goal, fade_distance) };
let wanted = (field.sample(feet)? * w_field
    + (wander.direction(age) * w_wander + separation(feet, others, radius, fallback) * w_push) * share)
    .try_normalize();
heading = turn_towards(heading, wanted, turn_rate * dt);
// Move with collision::move_feet, keep the feet a little inside the map, write MoveState.
```

Jet's `games/jet/src/swarm.rs` is the full example.

## Limits

- Only the pure core is in the kit (`adr-x66`). The follower system is still Jet's. When a second game needs a swarm, move from `games/jet/src/swarm.rs` (its module comment lists the parts): the follower (neighbour buckets, the step through `move_feet`, the edge margin, arrival, `Stunned`, `MoveState`), the weighted sum and the straight approach near the goal, a plugin that keeps fields and rebuilds them, and the F3 arrow view. The kit version needs a way to name an entity's field (for example one field per goal point), and a decision on where the blocked grid comes from (every `CellArea` and `Blocker`, or the `CollisionWorld` as `NavPlugin` does).
- The field works on whole cells. A gap narrower than a cell is closed. For a body wider than a cell, build its field over `blocked_for_body` (rule 9); a 2-cell body then loses gaps of exactly 2 cells.
- The field leads to one cell. A goal point inside a cell needs a straight approach at the end (Jet steers straight at it within one cell).
- Every build searches the whole grid. A very large grid that changes often may need a partial rebuild.

## Tests

`crates/game-kit/src/flow_field.rs` (distances, corners, pockets, directions, wall lift, blending, feet on a cell line, body radius and growing, a large body round a narrow gap) and `crates/game-kit/src/steering.rs` (turn limit, separation, fade, stuck rule, wander). Jet tests only its weighted sum (`games/jet/src/swarm.rs`).
