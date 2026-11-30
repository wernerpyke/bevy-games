//! Spinner movement by flow field and steering (`adr-jt22`). Each house target has a kit `FlowField`
//! (`game_kit::flow_field`, adr-x66). Each frame a Spinner wants the sum of the field direction, a slow wander of its
//! own and a push away from close Spinners; its heading turns towards that at a limited rate, so the paths curve.
//! Near the target the wander and the push fade out and it steers straight at the point, so it arrives
//! (`adr-jt17`). The steering parts are the kit's (`game_kit::steering`); Jet adds them up with its own weights.
//!
//! The steering writes the kit `MoveState` (`raid_house` and `hit_house` read it).
//!
//! **Move to `game-kit` when a second game needs a swarm** (`dev-docs/extensions/flow-fields.md`, "Limits"). Only
//! the pure core is in the kit now. These parts of this file are general and should follow, with their tests:
//! - `steer` and `walk` as a kit follower, like `movement::Mover`: the neighbour buckets for separation, the step
//!   through `move_feet` with `SlideAssist`, the edge margin, arrival, `Stunned`, and writing `MoveState`. The kit
//!   version needs a way to name an entity's field (Jet uses `RaidHouse::target`), for example one field per goal
//!   point, and a tuning struct for the values below.
//! - `wanted_direction` (the weighted sum of field, wander and push, and the fade near the goal) and the "straight
//!   at the point within `STRAIGHT_CELLS`" rule.
//! - `SwarmFields` and `build_fields` as a kit plugin that keeps the fields and rebuilds them when the blocked cells
//!   change. Decide then where the blocked grid comes from: Jet joins its forest `CellArea` and the house cells; a kit
//!   plugin could read every `CellArea` and `Blocker`, or the `CollisionWorld`, as `NavPlugin` does.
//! - The F3 arrow view (`draw_field`) and its script command (`field:<n>`), next to `movement_debug.rs`.
//!
//! These stay in Jet: the four house targets, `RaidHouse` and its random switch of target, the values below, and the
//! Spinner's speed (`EnemyKind`).

use std::collections::HashMap;
use std::f32::consts::PI;

use bevy::prelude::*;
use game_kit::camera::CameraBounds;
use game_kit::cell_area::{CellArea, CellAreaChanged, CellAreaSet};
use game_kit::collision::{CollisionSettings, CollisionWorld, SlideAssist, move_feet};
use game_kit::debug::DebugSettings;
use game_kit::depth::DepthSort;
use game_kit::flow_field::{FlowField, FlowTuning};
use game_kit::layers::MOVEMENT_DEBUG_Z;
use game_kit::movement::{MoveGoal, MoveState, Stunned};
use game_kit::rng::GameRng;
use game_kit::script::ScriptCommand;
use game_kit::steering::{StuckWatch, Wander, fade, separation, turn_towards};

use crate::camera::CELL_SIZE;
use crate::enemy::{Dead, Enemy, RaidHouse, target_feet};
use crate::forest::Forest;
use crate::house::solid_cells;
use crate::map::HouseCell;

/// The script command that picks the target whose field the F3 view shows: `field:<target>`.
pub const FIELD_COMMAND: &str = "field";

/// How the fields are built: a cell next to a tree costs half a step more, so lanes keep off tree corners.
const FIELD_TUNING: FlowTuning = FlowTuning {
    clearance_cost: 0.5,
    wall_lift: 1.0,
};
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
    stuck: StuckWatch,
}

impl Swarmer {
    pub fn new(speed: f32, rng: &mut GameRng) -> Self {
        Self {
            speed,
            heading: None,
            age: 0.0,
            wander: Wander::random(rng, WANDER_RATE, WANDER_SWING),
            stuck: StuckWatch::new(STUCK_SECONDS, FOCUS_SECONDS),
        }
    }
}

/// The wanted direction from its parts: the field, plus the wander and the push scaled by `share` (0 near the
/// target or while focused). `None` when they cancel out.
fn wanted_direction(field: Vec2, wander: Vec2, push: Vec2, share: f32) -> Option<Vec2> {
    (field * FIELD_WEIGHT + (wander * WANDER_WEIGHT + push * SEPARATION_WEIGHT) * share)
        .try_normalize()
}

/// The fields of the four house targets, in the order of `enemy::target_feet`.
#[derive(Resource, Default)]
pub struct SwarmFields {
    fields: Vec<FlowField>,
    targets: Vec<Vec2>,
    /// Counts the builds, so the debug view knows when to redraw.
    builds: u32,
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

/// Builds the fields when the forest changes, which includes its spawn at map load. The blocked cells are the
/// forest and the house's solid rows.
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
    let mut blocked = area.grid().clone();
    for cell in solid_cells(house.0) {
        blocked.set(cell, true);
    }
    let targets = target_feet(house.0, CELL_SIZE);
    let cell_of = |at: Vec2| ((at - area.origin) / area.cell_size).floor().as_ivec2();
    fields.fields = targets
        .iter()
        .map(|t| {
            FlowField::build(
                &blocked,
                cell_of(*t),
                area.origin,
                area.cell_size,
                FIELD_TUNING,
            )
        })
        .collect();
    fields.targets = targets.to_vec();
    fields.builds += 1;
    debug!(
        "swarm: {} fields to cells {:?} built in {:?}",
        fields.fields.len(),
        targets.map(cell_of),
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
        let Some(distance) = field.distance_at(feet) else {
            state.unreachable = true;
            assist.reset();
            continue;
        };
        state.unreachable = false;
        let focused = swarmer.stuck.update(distance, dt);
        // Next to the target cell the field is flat (no direction): steer straight at the point there too.
        let heading = if let (false, Some(field_direction)) =
            (to_target <= STRAIGHT_CELLS * CELL_SIZE, field.sample(feet))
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
    let size = field.size();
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
                    let centre = field.cell_centre(cell);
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

    #[test]
    fn near_the_target_and_while_focused_only_the_field_counts() {
        // Share 0: the wander and the push are left out.
        assert_eq!(
            wanted_direction(Vec2::X, Vec2::Y, Vec2::NEG_X * 3.0, 0.0),
            Some(Vec2::X)
        );
        // Share 1: the weights of the table.
        let full = wanted_direction(Vec2::X, Vec2::Y, Vec2::new(0.0, -0.2), 1.0).unwrap();
        let expected = (Vec2::X * FIELD_WEIGHT
            + Vec2::Y * WANDER_WEIGHT
            + Vec2::new(0.0, -0.2) * SEPARATION_WEIGHT)
            .normalize();
        assert!(full.distance(expected) < 1e-5, "{full}");
        // Parts that cancel out give none, so the caller keeps the field direction.
        assert_eq!(
            wanted_direction(Vec2::X, Vec2::ZERO, Vec2::NEG_X * 1.0, 1.0),
            None
        );
    }
}
