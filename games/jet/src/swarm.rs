//! Spinner movement by flow field and steering (step 7 of the port plan; Q8: in Jet first). Each house target has a
//! flow field (`swarm_field.rs`). Each frame a Spinner wants the sum of the field direction, a slow wander of its own
//! and a push away from close Spinners; its heading turns towards that at a limited rate, so the paths curve. Near the
//! target the wander and the push fade out and it steers straight at the point, so it arrives (`adr-jt17`).
//!
//! The steering writes the kit `MoveState` (`raid_house` and `hit_house` read it). Decision: `adr-jt22`.

use std::collections::HashMap;
use std::f32::consts::PI;

use bevy::prelude::*;
use game_kit::camera::CameraBounds;
use game_kit::cell_area::{CellArea, CellAreaChanged, CellAreaSet};
use game_kit::collision::{CollisionSettings, CollisionWorld, SlideAssist, move_feet};
use game_kit::debug::DebugSettings;
use game_kit::depth::DepthSort;
use game_kit::layers::MOVEMENT_DEBUG_Z;
use game_kit::movement::{MoveGoal, MoveState, Stunned};
use game_kit::rng::GameRng;
use game_kit::script::ScriptCommand;

use crate::camera::CELL_SIZE;
use crate::enemy::{Dead, Enemy, RaidHouse, target_feet};
use crate::forest::Forest;
use crate::house::solid_cells;
use crate::map::HouseCell;
use crate::swarm_field::{Blocked, FlowField};

/// The script command that picks the target whose field the F3 view shows: `field:<target>`.
pub const FIELD_COMMAND: &str = "field";

/// Weight of the field direction in the wanted direction.
const FIELD_WEIGHT: f32 = 1.0;
/// Weight of the wander.
const WANDER_WEIGHT: f32 = 0.5;
/// The wander angle swings by up to this much either side of its base angle.
const WANDER_SWING: f32 = PI;
/// Range of the wander's swing rate, in radians per second: a swing takes about 1 to 2 s.
const WANDER_RATE: (f32, f32) = (1.5, 3.0);
/// Spinners nearer than this push each other apart, in cells.
const SEPARATION_RADIUS: f32 = 0.8;
const SEPARATION_WEIGHT: f32 = 1.0;
/// Largest turn of the heading, in radians per second.
const TURN_RATE: f32 = 6.0;
/// Within this many cells of the target point, wander and separation fade to zero.
const FADE_CELLS: f32 = 2.0;
/// Within this many cells of the target point, the Spinner steers straight at it and turns at once.
const STRAIGHT_CELLS: f32 = 1.0;
/// The Spinner has arrived when its feet are this close to the target point, in world units.
const ARRIVE_DISTANCE: f32 = 2.0;
/// The feet stay this far inside the map, in world units. On the map edge itself a Spinner pushed along it could
/// slip past the end of a forest wall that starts exactly there.
const EDGE_MARGIN: f32 = 1.0;
/// Seconds without the field distance dropping before the Spinner follows the field alone.
const STUCK_SECONDS: f32 = 0.5;
/// Seconds it then follows the field alone.
const FOCUS_SECONDS: f32 = 1.0;

const DEBUG_COLOR: Color = Color::srgb(0.1, 0.55, 1.0);
/// Length of a debug arrow, in cells.
const DEBUG_LENGTH: f32 = 0.5;

/// Moves an enemy by the flow field of its `RaidHouse` target.
#[derive(Component, Clone, Debug)]
#[require(MoveGoal, MoveState, SlideAssist)]
pub struct Swarmer {
    speed: f32,
    heading: Option<Vec2>,
    age: f32,
    wander: Wander,
    progress: Progress,
}

impl Swarmer {
    pub fn new(speed: f32, rng: &mut GameRng) -> Self {
        Self {
            speed,
            heading: None,
            age: 0.0,
            wander: Wander {
                base: rng.range(-PI, PI),
                phase: rng.range(-PI, PI),
                rate: rng.range(WANDER_RATE.0, WANDER_RATE.1),
            },
            progress: Progress::default(),
        }
    }
}

/// A slow swing of an angle about a base angle, different per Spinner.
#[derive(Clone, Copy, Debug)]
struct Wander {
    base: f32,
    phase: f32,
    rate: f32,
}

impl Wander {
    fn direction(self, age: f32) -> Vec2 {
        Vec2::from_angle(self.base + WANDER_SWING * (self.rate * age + self.phase).sin())
    }
}

/// The stuck rule: when the field distance has not dropped for `STUCK_SECONDS`, focus (field only) for
/// `FOCUS_SECONDS`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Progress {
    best: Option<f32>,
    still: f32,
    focus: f32,
}

impl Progress {
    /// Adds a frame at field distance `distance`. True while focused.
    fn update(&mut self, distance: f32, dt: f32) -> bool {
        self.focus = (self.focus - dt).max(0.0);
        if self.best.is_none_or(|best| distance < best) {
            self.best = Some(distance);
            self.still = 0.0;
        } else {
            self.still += dt;
        }
        if self.still >= STUCK_SECONDS {
            self.focus = FOCUS_SECONDS;
            self.still = 0.0;
            self.best = Some(distance);
        }
        self.focus > 0.0
    }
}

/// The heading turned towards `wanted` by at most `max_angle` radians.
fn turn_towards(heading: Vec2, wanted: Vec2, max_angle: f32) -> Vec2 {
    let angle = heading.angle_to(wanted);
    if angle.abs() <= max_angle {
        return wanted;
    }
    Vec2::from_angle(max_angle.copysign(angle)).rotate(heading)
}

/// The push away from the `others` nearer than `radius`: each adds the unit vector away from it, scaled from 1
/// (same point) to 0 (at the radius). An other at the same point pushes along `fallback`.
fn separation(
    me: Vec2,
    others: impl IntoIterator<Item = Vec2>,
    radius: f32,
    fallback: Vec2,
) -> Vec2 {
    let mut push = Vec2::ZERO;
    for other in others {
        let away = me - other;
        let distance = away.length();
        if distance >= radius {
            continue;
        }
        let direction = away.try_normalize().unwrap_or(fallback);
        push += direction * (1.0 - distance / radius);
    }
    push
}

/// The share of wander and separation at `distance` from the target: 0 at the target, 1 from `fade` on.
fn fade(distance: f32, fade: f32) -> f32 {
    (distance / fade).clamp(0.0, 1.0)
}

/// The wanted direction from its parts. `None` when they cancel out.
fn wanted_direction(field: Vec2, wander: Vec2, push: Vec2, share: f32) -> Option<Vec2> {
    (field * FIELD_WEIGHT + (wander * WANDER_WEIGHT + push * SEPARATION_WEIGHT) * share)
        .try_normalize()
}

/// The fields of the four house targets.
#[derive(Resource, Default)]
pub struct SwarmFields {
    origin: Vec2,
    size: IVec2,
    fields: Vec<FlowField>,
    targets: Vec<Vec2>,
    /// Counts the builds, so the debug view knows when to redraw.
    builds: u32,
}

impl SwarmFields {
    fn cell_at(&self, at: Vec2) -> IVec2 {
        ((at - self.origin) / CELL_SIZE).floor().as_ivec2()
    }

    /// The field distance at `feet`. Feet pushed against a wall or the map edge stand exactly on a cell line, which
    /// `floor` puts in the blocked cell (or outside); then the best free cell within `NUDGE` counts.
    fn distance_at(&self, field: &FlowField, feet: Vec2) -> Option<f32> {
        const NUDGE: f32 = 0.5;
        field.distance(self.cell_at(feet)).or_else(|| {
            [
                (1, 0),
                (-1, 0),
                (0, 1),
                (0, -1),
                (1, 1),
                (-1, 1),
                (1, -1),
                (-1, -1),
            ]
            .into_iter()
            .filter_map(|(x, y)| {
                field.distance(self.cell_at(feet + Vec2::new(x as f32, y as f32) * NUDGE))
            })
            .min_by(f32::total_cmp)
        })
    }

    fn cells_at(&self, at: Vec2) -> Vec2 {
        (at - self.origin) / CELL_SIZE
    }
}

/// The Spinners move here. Their goal (`raid_house`) is set before it, and the house hits (`EnemySet`) run after it.
#[derive(SystemSet, Debug, Hash, PartialEq, Eq, Clone)]
pub struct SwarmSet;

/// The target whose field the F3 view shows.
#[derive(Resource, Default)]
struct ShownField(usize);

pub struct SwarmPlugin;

impl Plugin for SwarmPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SwarmFields>()
            .init_resource::<ShownField>()
            .add_systems(Startup, spawn_debug_root)
            .add_systems(
                Update,
                (
                    build_fields.after(CellAreaSet).before(SwarmSet),
                    steer.in_set(SwarmSet),
                    (pick_shown_field, draw_field).chain(),
                ),
            );
    }
}

/// Builds the fields when the forest changes, which includes its spawn at map load.
fn build_fields(
    mut changed: MessageReader<CellAreaChanged>,
    forests: Query<&CellArea, With<Forest>>,
    house: Option<Res<HouseCell>>,
    mut fields: ResMut<SwarmFields>,
) {
    let changed: Vec<Entity> = changed.read().map(|m| m.area).collect();
    let Some(house) = house else {
        return;
    };
    let Some(area) = changed.iter().find_map(|e| forests.get(*e).ok()) else {
        return;
    };
    let started = std::time::Instant::now();
    let grid = area.grid();
    let solid: Vec<IVec2> = solid_cells(house.0).collect();
    let blocked = Blocked::new(grid.size(), |cell| grid.get(cell) || solid.contains(&cell));
    let targets = target_feet(house.0, CELL_SIZE);
    fields.origin = area.origin;
    fields.size = grid.size();
    fields.targets = targets.to_vec();
    let target_cells: Vec<IVec2> = targets.iter().map(|t| fields.cell_at(*t)).collect();
    fields.fields = target_cells
        .iter()
        .map(|cell| FlowField::build(&blocked, *cell))
        .collect();
    fields.builds += 1;
    debug!(
        "swarm: {} fields to cells {target_cells:?} built in {:?}",
        fields.fields.len(),
        started.elapsed()
    );
}

/// What `steer` changes on each Spinner.
type Steered = (
    Entity,
    &'static mut Transform,
    &'static DepthSort,
    &'static RaidHouse,
    &'static mut Swarmer,
    &'static mut MoveState,
    &'static mut SlideAssist,
    Has<Stunned>,
);

fn steer(
    time: Res<Time>,
    fields: Res<SwarmFields>,
    world: Res<CollisionWorld>,
    settings: Res<CollisionSettings>,
    bounds: Option<Res<CameraBounds>>,
    mut spinners: Query<Steered, (With<Enemy>, Without<Dead>)>,
) {
    if fields.fields.is_empty() {
        return;
    }
    let dt = time.delta_secs();
    let radius = SEPARATION_RADIUS * CELL_SIZE;
    let mut buckets: HashMap<IVec2, Vec<(Entity, Vec2)>> = HashMap::new();
    for (entity, transform, sort, ..) in &spinners {
        let feet = sort.feet(transform);
        buckets
            .entry((feet / radius).floor().as_ivec2())
            .or_default()
            .push((entity, feet));
    }
    for (entity, mut transform, sort, raid, mut swarmer, mut state, mut assist, stunned) in
        &mut spinners
    {
        state.walking = false;
        if stunned {
            assist.reset();
            continue;
        }
        let (Some(field), Some(&target)) = (
            fields.fields.get(raid.target),
            fields.targets.get(raid.target),
        ) else {
            continue;
        };
        swarmer.age += dt;
        let feet = sort.feet(&transform);
        let to_target = target.distance(feet);
        if to_target <= ARRIVE_DISTANCE {
            state.arrived = true;
            state.unreachable = false;
            assist.reset();
            continue;
        }
        state.arrived = false;
        // No distance: no way from here, and `raid_house` picks another target.
        let Some(distance) = fields.distance_at(field, feet) else {
            state.unreachable = true;
            assist.reset();
            continue;
        };
        state.unreachable = false;
        let focused = swarmer.progress.update(distance, dt);
        // Next to the target cell the field is flat (no direction): steer straight at the point there too.
        let sampled = field.sample(fields.cells_at(feet));
        let heading = if let (false, Some(field_direction)) =
            (to_target <= STRAIGHT_CELLS * CELL_SIZE, sampled)
        {
            let share = if focused {
                0.0
            } else {
                fade(to_target, FADE_CELLS * CELL_SIZE)
            };
            let key = (feet / radius).floor().as_ivec2();
            let others = (-1..=1)
                .flat_map(|dx| (-1..=1).map(move |dy| key + IVec2::new(dx, dy)))
                .filter_map(|k| buckets.get(&k))
                .flatten()
                .filter(|(other, _)| *other != entity)
                .map(|(_, at)| *at);
            let fallback = Vec2::from_angle((entity.to_bits() & 0xffff) as f32 * 2.4);
            let push = separation(feet, others, radius, fallback);
            let wander = swarmer.wander.direction(swarmer.age);
            let wanted =
                wanted_direction(field_direction, wander, push, share).unwrap_or(field_direction);
            match swarmer.heading {
                Some(heading) => turn_towards(heading, wanted, TURN_RATE * dt),
                None => wanted,
            }
        } else {
            (target - feet).normalize()
        };
        swarmer.heading = Some(heading);
        walk(
            &mut transform,
            sort,
            &mut swarmer,
            &mut state,
            &mut assist,
            &world,
            &settings,
            &bounds,
            heading,
            to_target,
            dt,
        );
    }
}

/// One step along `heading`, through the kit collision, kept inside the map. Within `STRAIGHT_CELLS` of the target
/// the step stops at the target point.
#[allow(clippy::too_many_arguments)]
fn walk(
    transform: &mut Transform,
    sort: &DepthSort,
    swarmer: &mut Swarmer,
    state: &mut MoveState,
    assist: &mut SlideAssist,
    world: &CollisionWorld,
    settings: &CollisionSettings,
    bounds: &Option<Res<CameraBounds>>,
    heading: Vec2,
    to_target: f32,
    dt: f32,
) {
    let old = sort.feet(transform);
    let length = (swarmer.speed * dt).min(to_target);
    let mut new = move_feet(settings, assist, old, heading * length, dt, world.edges());
    if let Some(bounds) = bounds {
        let margin = Vec2::splat(EDGE_MARGIN);
        new = new.clamp(bounds.0.min + margin, bounds.0.max - margin);
    }
    let moved = new.distance(old);
    if moved > 0.0 {
        state.walking = true;
        state.facing = (new - old) / moved;
    }
    transform.translation.x = new.x;
    transform.translation.y = new.y + sort.feet_offset;
}

/// The script command `field:<target>`.
fn pick_shown_field(mut commands: MessageReader<ScriptCommand>, mut shown: ResMut<ShownField>) {
    for command in commands.read().filter(|c| c.name == FIELD_COMMAND) {
        match command.args.as_slice() {
            [n] if n.parse::<usize>().is_ok_and(|t| t < 4) => shown.0 = n.parse().unwrap_or(0),
            _ => warn!(
                "swarm: `field:<target>` needs 0 to 3, got {:?}",
                command.args
            ),
        }
    }
}

#[derive(Component)]
struct FieldDebugRoot;

fn spawn_debug_root(mut commands: Commands) {
    commands.spawn((FieldDebugRoot, Transform::default(), Visibility::Hidden));
}

/// With the F3 grid: an arrow per cell with a direction, for the shown target. Drawn again only when something
/// changed.
fn draw_field(
    mut commands: Commands,
    settings: Res<DebugSettings>,
    fields: Res<SwarmFields>,
    shown: Res<ShownField>,
    root: Single<(Entity, &mut Visibility), With<FieldDebugRoot>>,
    mut drawn: Local<Option<(u32, usize, f32)>>,
) {
    let (root, mut visibility) = root.into_inner();
    if !settings.show_grid {
        *visibility = Visibility::Hidden;
        return;
    }
    *visibility = Visibility::Inherited;
    let scale = settings.scale();
    let key = (fields.builds, shown.0, scale);
    if *drawn == Some(key) {
        return;
    }
    *drawn = Some(key);
    let Some(field) = fields.fields.get(shown.0) else {
        return;
    };
    let size = fields.size;
    let length = DEBUG_LENGTH * CELL_SIZE;
    let thickness = scale;
    commands
        .entity(root)
        .despawn_children()
        .with_children(|parent| {
            for y in 0..size.y {
                for x in 0..size.x {
                    let cell = IVec2::new(x, y);
                    let Some(direction) = field.direction(cell) else {
                        continue;
                    };
                    let centre = fields.origin + (cell.as_vec2() + 0.5) * CELL_SIZE;
                    parent.spawn((
                        Sprite::from_color(DEBUG_COLOR, Vec2::new(length, thickness)),
                        Transform::from_translation(centre.extend(MOVEMENT_DEBUG_Z))
                            .with_rotation(Quat::from_rotation_z(direction.to_angle())),
                    ));
                    parent.spawn((
                        Sprite::from_color(DEBUG_COLOR, Vec2::splat(3.0 * thickness)),
                        Transform::from_translation(
                            (centre + direction * length / 2.0).extend(MOVEMENT_DEBUG_Z),
                        ),
                    ));
                }
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: Vec2, b: Vec2) -> bool {
        a.distance(b) < 1e-5
    }

    #[test]
    fn the_heading_turns_at_most_the_turn_limit_either_way_and_takes_a_smaller_turn_whole() {
        let limit = 0.1;
        let left = turn_towards(Vec2::X, Vec2::Y, limit);
        assert!(close(left, Vec2::from_angle(0.1)), "{left}");
        let right = turn_towards(Vec2::X, Vec2::NEG_Y, limit);
        assert!(close(right, Vec2::from_angle(-0.1)), "{right}");
        let small = Vec2::from_angle(0.05);
        assert_eq!(turn_towards(Vec2::X, small, limit), small);
    }

    #[test]
    fn separation_pushes_away_harder_when_closer_and_not_at_all_from_the_radius_on() {
        let fallback = Vec2::Y;
        assert!(close(
            separation(Vec2::ZERO, [Vec2::new(5.0, 0.0)], 10.0, fallback),
            Vec2::new(-0.5, 0.0)
        ));
        assert!(close(
            separation(Vec2::ZERO, [Vec2::new(0.0, -2.0)], 10.0, fallback),
            Vec2::new(0.0, 0.8)
        ));
        assert_eq!(
            separation(Vec2::ZERO, [Vec2::new(12.0, 0.0)], 10.0, fallback),
            Vec2::ZERO
        );
        // Two others on opposite sides at the same distance cancel out.
        let both = separation(
            Vec2::ZERO,
            [Vec2::new(4.0, 0.0), Vec2::new(-4.0, 0.0)],
            10.0,
            fallback,
        );
        assert!(close(both, Vec2::ZERO), "{both}");
    }

    #[test]
    fn two_spinners_on_the_same_point_push_along_the_fallback_not_nan() {
        let push = separation(
            Vec2::new(3.0, 3.0),
            [Vec2::new(3.0, 3.0)],
            10.0,
            Vec2::NEG_X,
        );
        assert_eq!(push, Vec2::NEG_X);
    }

    #[test]
    fn wander_and_separation_fade_out_towards_the_target() {
        assert_eq!(fade(0.0, 64.0), 0.0);
        assert_eq!(fade(16.0, 64.0), 0.25);
        assert_eq!(fade(64.0, 64.0), 1.0);
        assert_eq!(fade(500.0, 64.0), 1.0);
        // At share 0 only the field counts.
        assert_eq!(
            wanted_direction(Vec2::X, Vec2::Y, Vec2::NEG_X * 3.0, 0.0),
            Some(Vec2::X)
        );
        let full = wanted_direction(Vec2::X, Vec2::Y, Vec2::ZERO, 1.0).unwrap();
        assert!(
            close(full, Vec2::new(1.0, WANDER_WEIGHT).normalize()),
            "{full}"
        );
    }

    #[test]
    fn the_stuck_rule_focuses_after_half_a_second_without_progress_for_one_second() {
        let mut progress = Progress::default();
        // Exact in binary: 4 frames are 0.5 s, 8 frames are 1 s.
        let dt = 0.125;
        // Progress each frame: never focused.
        for step in 0..10 {
            assert!(!progress.update(20.0 - step as f32, dt));
        }
        // Stand still at the last distance: the 4th still frame reaches 0.5 s and focuses.
        let still: Vec<bool> = (0..4).map(|_| progress.update(11.0, dt)).collect();
        assert_eq!(still, [false, false, false, true]);
        // Progress again while focused: the focus ends 1 s after it started.
        let focus: Vec<bool> = (0..8)
            .map(|step| progress.update(10.0 - step as f32, dt))
            .collect();
        assert_eq!(focus, [true, true, true, true, true, true, true, false]);
        // Still stuck after a focus: it focuses again.
        let again: Vec<bool> = (0..4).map(|_| progress.update(3.0, dt)).collect();
        assert_eq!(again, [false, false, false, true]);
    }

    #[test]
    fn feet_on_the_line_of_a_wall_or_the_map_edge_read_the_free_cell_beside_it() {
        // 4 x 3 cells, column 2 blocked, the target in cell (0, 0); the origin is not at zero.
        let blocked = Blocked::new(IVec2::new(4, 3), |c| c.x == 2);
        let fields = SwarmFields {
            origin: Vec2::new(-100.0, 40.0),
            size: IVec2::new(4, 3),
            fields: vec![FlowField::build(&blocked, IVec2::ZERO)],
            targets: Vec::new(),
            builds: 1,
        };
        let field = &fields.fields[0];
        let at = |x: f32, y: f32| fields.origin + Vec2::new(x, y) * CELL_SIZE;
        // On the line between free (1, 1) and blocked (2, 1).
        assert_eq!(
            fields.distance_at(field, at(2.0, 1.5)),
            field.distance(IVec2::new(1, 1))
        );
        // On the top edge of the map, above (1, 2).
        assert_eq!(
            fields.distance_at(field, at(1.5, 3.0)),
            field.distance(IVec2::new(1, 2))
        );
        // On both at once: the top right corner of (1, 2).
        assert_eq!(
            fields.distance_at(field, at(2.0, 3.0)),
            field.distance(IVec2::new(1, 2))
        );
        // Inside a free cell: that cell, not a lower neighbour.
        assert_eq!(
            fields.distance_at(field, at(1.5, 1.5)),
            field.distance(IVec2::new(1, 1))
        );
        // Deep in the blocked column: none.
        assert_eq!(fields.distance_at(field, at(2.5, 1.5)), None);
    }

    #[test]
    fn the_wander_swings_about_its_base_angle() {
        let wander = Wander {
            base: 1.0,
            phase: 0.0,
            rate: 2.0,
        };
        assert!(close(wander.direction(0.0), Vec2::from_angle(1.0)));
        let quarter = PI / 4.0; // rate x age = π/2: the full swing.
        assert!(close(
            wander.direction(quarter),
            Vec2::from_angle(1.0 + WANDER_SWING)
        ));
    }
}
