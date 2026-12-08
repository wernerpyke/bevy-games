# Extensions: gameplay decisions

Enemy strategies, spawners, random numbers, touch and collectables. Index of all extension decisions: `EXTENSIONS.md`.

## adr-x24. Strategies are components that write a goal (2026-11-04)

**Decision.** A movement strategy is a component with a system in `StrategySet` that writes `MoveGoal`. One kit system (`movement.rs`) turns the goal into a path and steps. The kit provides `RandomPatrol` and `Pursue`. A game adds its own strategy the same way.

**Rationale.** It is the normal ECS style and needs no trait objects or boxed state. A strategy stays small and its pure parts are unit tested. The kit does not need to know the strategies of a game. A strategy can only say "go there": a special movement needs its own mover.

**How to apply.** See `dev-docs/extensions/enemy-movement.md`.

## adr-x25. Spawner settings are legend parameters (2026-11-04)

**Decision.** A legend entry of a map file may have `key=value` parameters after its kind, for example `"S": spawn_skeleton every=10 strategy=patrol radius=120`. The parser keeps them in `MapObject.params` and the line number in `Params::line`. The game decides what they mean and reports errors with the file and the line. `Spawner` (`spawner.rs`) reads `every` and `max`.

**Rationale.** The grid keeps one character per cell, and each legend character is one configured spawner. Different intervals use different characters. The change is small and backward compatible. It is a first step into objects with settings (`gk001`).

**How to apply.** See `dev-docs/extensions/spawners.md` and `map-files.md`.

## adr-x26. A seedable random number generator in the kit (2026-11-04)

**Decision.** `crates/game-kit/src/rng.rs` has `Rng` (SplitMix64) and `RngPlugin`, which adds `GameRng`. The seed is `<PREFIX>_SEED` when set, else the clock. The web build has no clock at start, so it starts from a constant and mixes in the time of the first frame.

**Rationale.** The `rand` crate needs `getrandom` and extra setup for the web build. About 60 lines with no dependency are enough. A seed that we control makes scripted runs repeatable.

**How to apply.** Take `ResMut<GameRng>` and call `f32`, `range` or `point_in_disc`. Set `R_TOWN_SEED=7` for a repeatable run.

## adr-x38. The kit has a touch trigger for collectable items, and the game keeps the inventory (2026-11-08)

**Decision.** The kit owns `Collectable { area, kind }` (with the `MapId` that the kit adds, `adr-x58`), the `Collected { kind }` message and `CollectablePlugin`. When the feet of the `Controlled` entity touch the area of an item of the current map, the plugin sends `Collected` and despawns the item. The game owns the art, the item kinds, the touch area size and the player state (the inventory). The kit has no inventory type.

**Rationale.** The touch test is the same for every game that has pickups, and it follows `ExitTrigger`. The shape of player state is not known yet: it will probably grow past counts (health, keys), so a kit inventory would be built on a guess. Kinds are strings from the legend, so the kit has no game types (`adr-x13`). Placed in the kit at the developer's request, before a second game needs it (`adr-x12`).

**How to apply.** `dev-docs/extensions/collectables.md`. Long Way: `adr-lw27`.

## adr-x40. `Sentry` is one strategy that patrols until it sees the player, then pursues for good (2026-11-09)

**Decision.** The kit has `strategies::Sentry { sight, .. }` and `can_see(from, to, range, edges)`. A sentry patrols like `RandomPatrol`, but within `radius` of its home (the feet in its first frame, so it keeps to a small area and does not drift), until the `Controlled` entity is within `sight` and no blocked edge of `CollisionWorld` crosses the straight line between the feet (`nav::segment_blocked`). It then walks to that entity and never goes back to patrolling. The legend parameters are `strategy=sentry radius=<px> sight=<px>`. Everything that blocks walking blocks sight.

**Rationale.** Long Way's ghost needs a sight rule and R-Town's `Pursue` has none (`enemy-movement.md`). A second game wants it, so it belongs in the kit (`adr-x12`). One composite component keeps the one-way switch in one place. The alternative is a sight system that adds and removes `RandomPatrol` and `Pursue`: it spreads one behaviour over several components and systems, and the state would live in which components exist. Patrol logic is shared with `RandomPatrol` through one function, not copied. Giving up the chase is not a rule yet: the developer wants the chase to last.

**Also in the kit (same day).** `strategies::Strategy` (`Patrol`, `Pursue`, `Sentry`) with `from_params` (reads `strategy=` and the parameters of the strategy it names, errors without the file name) and `insert` (adds the component). Both games parse the same legend entries, so R-Town's own copy was removed. The kit does not take enemy markers out of the map object list: a game that keeps all objects in `map.objects` (Long Way) picks its markers by kind, as it does for rocks and pickups.

**How to apply.** `dev-docs/extensions/enemy-movement.md`. Add `StrategiesPlugin` (it needs `CollisionPlugin`), give the entity `Mover` and a `Strategy` from `Strategy::from_params(&object.params)` (or `Sentry::new(radius, sight)`). Read `Sentry::alerted()` for a cue.

## adr-x41. The kit reports touches on the controlled entity and plays facing tags (2026-11-09)

**Decision.** `game_kit::touch` has `Touchable` (on an entity with a `HitBox`), the message `ControlledTouched { by }` and `TouchPlugin`. The message is sent in every frame in which the hit box of the `Controlled` entity overlaps that of a touchable entity. A game reads it `.after(TouchSet)` and chooses the result. `game_kit::animation` has `FacingTags { down, side, up, speed }` for the sprite child of an entity with `MoveState`, and `view_of(facing)`: a sprite with the tags `Down`, `Left` (the side view, looking left) and `Up` plays the tag for the way the entity faces, flipped for the right. It plays all the time, and removing the component hands the animation back to the game.

**Rationale.** R-Town killed the player on overlap and Long Way's ghost will cost HP on overlap: the test is the same, the result is not (`adr-x13`: no game types in the kit). Sending every frame keeps the kit free of state. A game that wants one hit removes `Touchable`. The facing rule matches the Long Way player (sideways wins a tie). R-Town's walk flip and bob stays in R-Town (`walk_animation.rs`): it is a different look, with no tags.

**How to apply.** `dev-docs/extensions/enemy-movement.md`. R-Town uses the touch (`death.rs`). The ghost of Long Way uses both.


## adr-x46. The kit has a `Stunned` marker and a ray test against the collision outlines (2026-11-13)

**Decision.** `movement::Stunned` is a marker a game adds and removes. A stunned mover does not walk (`follow_goals` reports it as not walking and keeps its goal and path), `animate_facing` leaves its sprite alone, and `hold_stunned` pauses the sprite children's animation when the marker is added and starts it again when it is removed. A tag played while stunned (a death) plays. `collision::ray_distance(from, dir, max, edges)` gives how far a ray goes before it meets an outline edge from its free side, with the rules of `resolve`.

**Rationale.** The user approved both for Long Way's ice ring (2026-11-13). Neither holds a Long Way value: a stun and "how far does this reach before a wall" are useful to any game, such as a spell or a trap in R-Town. A marker read by the kit's own systems is the smallest change: the alternative, removing `Mover` and the strategy and putting them back, would lose the path and the strategy's state. The ray test follows `resolve` so that the reach agrees with where a pushed body actually stops.

**How to apply.** `dev-docs/extensions/enemy-movement.md` (Stunned), `dev-docs/extensions/collision.md` (`ray_distance`). Long Way: `weapons/ice_ring.rs`.

## adr-x63. A spawner sends groups, picks free places, and its gap can change during play (2026-11-26)

**Decision.** The kit `Spawner` gets a group size (that many requests in one frame), an option to wait one gap before the first spawn, a gap the game can change while it runs (`set_every`, which restarts the timer), and `SpawnPlaces`: groups of points, each group with the same chance, and a free point of it at random. A point inside a blocked area is never picked. The kit still sends one request per entity.

**Rationale.** Jet spawns groups of enemies on random free cells of the four field edges, with a gap that its difficulty curve changes every 10 s. The user chose to extend the kit spawner for this rather than write a Jet spawner, so any game gets the same tools. Equal chance per group keeps each edge as likely as the others, whatever its length. Checking the collision world at request time keeps the places right when blocked areas change during play.

**How to apply.** The game keeps its own values and rules: it builds the places, and it decides when and how the gap and the group size change. A spawner with places needs `RngPlugin`. `max` still counts live entities and can cut a group short.

## adr-x66. Flow fields and swarm steering parts are in the kit as plain Rust; the follower system stays in the game for now (2026-11-30)

**Decision.** The kit has `flow_field` (a flow field to one target cell over a `CellGrid`, read at world points, with a `FlowTuning` the game supplies) and `steering` (`turn_towards`, `separation`, `fade`, `Wander`, `StuckWatch`). Both are plain Rust with no systems. The system that moves the entities, the fields resource, the rebuild and the F3 arrow view stay in Jet (`games/jet/src/swarm.rs`, `adr-jt22`) until a second game needs a swarm.

**Rationale.** The user chose to move the general core now (option B of three: nothing, the pure core, or a full kit feature like `Mover`). The core has no Jet types, its tests are plain, and moving it needs no ECS design. A kit follower would need decisions that only a second game can show: how an entity names its field, and where the blocked grid comes from. Designing that from one user risks the wrong shape.

**How to apply.** A game builds its fields when its blocked cells change and adds up the steering parts with its own weights (`dev-docs/extensions/flow-fields.md`). With a second game, move the parts listed in the module comment of `games/jet/src/swarm.rs` and in the guide's Limits, with their tests (`adr-w7`), and ask first.

## adr-x67. A flow field for a large body is built over blocked cells grown by the body's size (2026-12-01)

**Decision.** The kit `flow_field` has `blocked_for_body(blocked, width)`: every cell within `body_radius(width)` cells of a blocked cell or of the grid border is blocked. A game builds one field per target and body size class over that grid, and reads it at the body's centre. Only this field-side part is in the kit; steering for large bodies stays in the game.

**Rationale.** Jet's slime is 2 × 2 cells, and the user expects more large enemies but only a few sizes. A field over plain cells leads a large body into gaps it does not fit. Growing the blocked cells (the same idea as the grown collision areas of `cell_area`) makes every free cell a place where the whole body fits, at the cost of one extra field per size class. The user chose to put it in the kit now, but only the part that matches what the kit has: the pure `FlowField` side, not steering.

**How to apply.** `dev-docs/extensions/flow-fields.md`, "Large bodies". A body whose centre sits at a cell centre needs whole cells of clearance, so a 2-cell body uses only gaps of 3 cells or more.
