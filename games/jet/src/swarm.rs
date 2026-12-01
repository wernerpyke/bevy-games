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
use game_kit::cell_area::{CellArea, CellAreaChanged, CellAreaSet, CellGrid};
use game_kit::collision::{CollisionSettings, CollisionWorld, SlideAssist, move_feet};
use game_kit::debug::DebugSettings;
use game_kit::depth::DepthSort;
use game_kit::flow_field::{FlowField, FlowTuning, blocked_for_body};
use game_kit::layers::MOVEMENT_DEBUG_Z;
use game_kit::movement::{MoveGoal, MoveState, Stunned};
use game_kit::rng::GameRng;
use game_kit::script::ScriptCommand;
use game_kit::spawner::SpawnPlaces;
use game_kit::steering::{StuckWatch, Wander, fade, separation, turn_towards};

use crate::camera::CELL_SIZE;
use crate::enemy::{Dead, Enemy, EnemyKind, RaidHouse, target_feet_for};
use crate::forest::Forest;
use crate::house::solid_cells;
use crate::map::HouseCell;
use crate::ricochet::Ricochet;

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

/// Moves an enemy by the flow field of its `RaidHouse` target, for its body `width` in cells.
#[derive(Component, Clone, Debug)]
#[require(MoveGoal, MoveState, SlideAssist)]
pub struct Swarmer {
    speed: f32,
    width: f32,
    heading: Option<Vec2>,
    age: f32,
    wander: Wander,
    stuck: StuckWatch,
}

impl Swarmer {
    pub fn new(speed: f32, width: f32, rng: &mut GameRng) -> Self {
        Self {
            speed,
            width,
            heading: None,
            age: 0.0,
            wander: Wander::random(rng, WANDER_RATE, WANDER_SWING),
            stuck: StuckWatch::new(STUCK_SECONDS, FOCUS_SECONDS),
        }
    }

    /// After something else moved it (a ricochet): it turns at once to the field, and the stuck rule starts again.
    pub fn restart(&mut self) {
        self.heading = None;
        self.stuck = StuckWatch::new(STUCK_SECONDS, FOCUS_SECONDS);
    }
}

/// The nearest cell to `cell` for which `ok` holds, within `reach` cells (a square), by straight-line distance.
/// `cell` itself when `ok` holds for it.
fn nearest_where(cell: IVec2, reach: i32, ok: impl Fn(IVec2) -> bool) -> Option<IVec2> {
    (0..=reach).find_map(|ring| {
        (-ring..=ring)
            .flat_map(|dy| (-ring..=ring).map(move |dx| IVec2::new(dx, dy)))
            .filter(|d| d.x.abs().max(d.y.abs()) == ring)
            .map(|d| cell + d)
            .filter(|c| ok(*c))
            .min_by_key(|c| ((*c - cell).length_squared(), c.y, c.x))
    })
}

/// The nearest cell to `cell` that is free in `grid` (inside it and not filled), within `reach` cells.
fn nearest_free(grid: &CellGrid, cell: IVec2, reach: i32) -> Option<IVec2> {
    let inside = |c: IVec2| c.cmpge(IVec2::ZERO).all() && c.cmplt(grid.size()).all();
    nearest_where(cell, reach, |c| inside(c) && !grid.get(c))
}

/// How far above its feet a body reads the field: at its feet for a one-cell body (the Spinner, as tuned in step 7),
/// at its centre for a larger one (`flow-fields.md` rule 9).
fn field_lift(width: f32) -> f32 {
    if width > 1.0 {
        width * CELL_SIZE / 2.0
    } else {
        0.0
    }
}

/// The separation radius of two bodies: the Spinners' radius scaled by their mean width.
fn pair_radius(a: f32, b: f32) -> f32 {
    SEPARATION_RADIUS * CELL_SIZE * (a + b) / 2.0
}

/// The wanted direction from its parts: the field, plus the wander and the push scaled by `share` (0 near the
/// target or while focused). `None` when they cancel out.
fn wanted_direction(field: Vec2, wander: Vec2, push: Vec2, share: f32) -> Option<Vec2> {
    (field * FIELD_WEIGHT + (wander * WANDER_WEIGHT + push * SEPARATION_WEIGHT) * share)
        .try_normalize()
}

/// The fields of one body width, a field per house target, built over the cells where such a body fits
/// (`flow_field::blocked_for_body`).
struct WidthFields {
    width: f32,
    /// One per target, in the order of `enemy::target_feet_for`.
    fields: Vec<FlowField>,
    /// The target feet points.
    targets: Vec<Vec2>,
    /// For a body wider than a cell: the body centres where it may spawn, one group per field edge
    /// (`body_spawn_places`). Empty for a one-cell body, which spawns where the spawner puts it.
    spawn_places: SpawnPlaces,
}

/// How far an edge place may be moved in so a large body fits there, in cells.
const SPAWN_REACH: i32 = 2;

/// The spawn places of a body `width` cells wide, from the one-cell spawn feet points `edges` (a group per field edge):
/// each point's body centre, moved to the nearest cell within `SPAWN_REACH` that has a distance in `field`, so the
/// body fits there and can reach the house. A point with no such cell is left out; so is a group with none.
fn body_spawn_places(edges: &[Vec<Vec2>], field: &FlowField, width: f32) -> SpawnPlaces {
    let lift = Vec2::new(0.0, field_lift(width));
    let groups = edges
        .iter()
        .map(|group| {
            let mut places: Vec<Vec2> = group
                .iter()
                .filter_map(|feet| {
                    let centre = *feet + lift;
                    let cell = field.cell_at(centre);
                    let free = nearest_where(cell, SPAWN_REACH, |c| field.distance(c).is_some())?;
                    Some(if free == cell {
                        centre
                    } else {
                        field.cell_centre(free)
                    })
                })
                .collect();
            places.dedup();
            places
        })
        .filter(|group| !group.is_empty())
        .collect();
    SpawnPlaces { groups }
}

/// The fields of the four house targets, for each body width of `EnemyKind::ALL`.
#[derive(Resource, Default)]
pub struct SwarmFields {
    widths: Vec<WidthFields>,
    /// Counts the builds, so the debug view knows when to redraw.
    builds: u32,
}

/// How far a large body may be moved from its spawn point, or a target cell from the target, in cells.
const FIT_REACH: i32 = 8;

impl SwarmFields {
    fn of(&self, width: f32) -> Option<&WidthFields> {
        self.widths.iter().find(|w| w.width == width)
    }

    /// A random spawn place (the body centre) for a body `width` cells wide, each field edge with the same chance.
    /// `None` for a one-cell body, before the fields are built, or when no edge place can reach the house.
    pub fn spawn_place(&self, width: f32, rng: &mut GameRng) -> Option<Vec2> {
        self.of(width)?.spawn_places.pick(rng, |_| true)
    }

    /// Where a body `width` cells wide with its centre at `centre` fits and can reach the house: `centre` when its
    /// cell has a distance in the body's field, else the centre of the nearest cell that has one. A cell where the
    /// body fits, but which only a gap too narrow for it joins to the field, has none. `None` for a one-cell body,
    /// before the fields are built, or when no such cell is near.
    pub fn fit(&self, width: f32, centre: Vec2) -> Option<Vec2> {
        if width <= 1.0 {
            return None;
        }
        let field = self.of(width)?.fields.first()?;
        let cell = field.cell_at(centre);
        let free = nearest_where(cell, FIT_REACH, |c| field.distance(c).is_some())?;
        Some(if free == cell {
            centre
        } else {
            field.cell_centre(free)
        })
    }
}

/// The Spinners move here. Their goal (`raid_house`) is set before it, and the house hits (`EnemySet`) run after it.
#[derive(SystemSet, Debug, Hash, PartialEq, Eq, Clone)]
pub struct SwarmSet;

/// The target and the body width whose field the F3 view shows.
#[derive(Resource)]
struct ShownField {
    target: usize,
    width: f32,
}

impl Default for ShownField {
    fn default() -> Self {
        Self {
            target: 0,
            width: 1.0,
        }
    }
}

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
    let cell_of = |at: Vec2| ((at - area.origin) / area.cell_size).floor().as_ivec2();
    let mut widths: Vec<f32> = EnemyKind::ALL.iter().map(|k| k.width()).collect();
    widths.sort_by(f32::total_cmp);
    widths.dedup();
    let edges = crate::spawning::edge_feet(area.grid());
    fields.widths = widths
        .into_iter()
        .map(|width| {
            let grown = blocked_for_body(&blocked, width);
            let targets = target_feet_for(house.0, CELL_SIZE, width);
            // The field leads to the free cell nearest the body's centre at the target; the last bit is straight.
            let target_cells = targets.map(|t| {
                let cell = cell_of(t + Vec2::new(0.0, field_lift(width)));
                nearest_free(&grown, cell, FIT_REACH).unwrap_or(cell)
            });
            let built: Vec<FlowField> = target_cells
                .iter()
                .map(|cell| {
                    FlowField::build(&grown, *cell, area.origin, area.cell_size, FIELD_TUNING)
                })
                .collect();
            let spawn_places = match built.first() {
                Some(field) if width > 1.0 => body_spawn_places(&edges, field, width),
                _ => SpawnPlaces::default(),
            };
            debug!(
                "swarm: width {width} target cells {target_cells:?}, spawn places per edge {:?}",
                spawn_places.groups.iter().map(Vec::len).collect::<Vec<_>>()
            );
            if width > 1.0 && spawn_places.groups.is_empty() {
                warn!(
                    "swarm: no field edge place can reach the house for a body {width} cells wide"
                );
            }
            WidthFields {
                width,
                fields: built,
                targets: targets.to_vec(),
                spawn_places,
            }
        })
        .collect();
    fields.builds += 1;
    debug!(
        "swarm: fields for widths {:?} built in {:?}",
        fields.widths.iter().map(|w| w.width).collect::<Vec<_>>(),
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
    Has<Ricochet>,
);

fn steer(
    time: Res<Time>,
    fields: Res<SwarmFields>,
    world: Res<CollisionWorld>,
    settings: Res<CollisionSettings>,
    bounds: Option<Res<CameraBounds>>,
    mut spinners: Query<Steered, (With<Enemy>, Without<Dead>)>,
) {
    if fields.widths.is_empty() {
        return;
    }
    let dt = time.delta_secs();
    // Buckets as large as the widest pair's radius, so the 3 x 3 buckets round a body hold every body near it.
    let widest = EnemyKind::ALL.iter().map(|k| k.width()).fold(1.0, f32::max);
    let bucket = pair_radius(widest, widest);
    let mut buckets: HashMap<IVec2, Vec<(Entity, Vec2, f32)>> = HashMap::new();
    for (entity, transform, _, _, swarmer, ..) in &spinners {
        let centre = transform.translation.truncate();
        buckets
            .entry((centre / bucket).floor().as_ivec2())
            .or_default()
            .push((entity, centre, swarmer.width));
    }
    for (
        entity,
        mut transform,
        sort,
        raid,
        mut swarmer,
        mut state,
        mut assist,
        stunned,
        ricochet,
    ) in &mut spinners
    {
        state.walking = false;
        if stunned || ricochet {
            assist.reset();
            continue;
        }
        let Some(of) = fields.of(swarmer.width) else {
            continue;
        };
        let (Some(field), Some(&target)) =
            (of.fields.get(raid.target), of.targets.get(raid.target))
        else {
            continue;
        };
        swarmer.age += dt;
        let feet = sort.feet(&transform);
        let read = feet + Vec2::new(0.0, field_lift(swarmer.width));
        let to_target = target.distance(feet);
        if to_target <= ARRIVE_DISTANCE {
            state.arrived = true;
            state.unreachable = false;
            assist.reset();
            continue;
        }
        state.arrived = false;
        // No distance: no way from here, and `raid_house` picks another target.
        let Some(distance) = field.distance_at(read) else {
            state.unreachable = true;
            assist.reset();
            continue;
        };
        state.unreachable = false;
        let focused = swarmer.stuck.update(distance, dt);
        // Next to the target point, and in the target cell (where the field is flat), steer straight at the point.
        let straight = to_target <= STRAIGHT_CELLS * CELL_SIZE || distance == 0.0;
        let heading = if let (false, Some(field_direction)) = (straight, field.sample(read)) {
            let share = if focused {
                0.0
            } else {
                fade(to_target, FADE_CELLS * CELL_SIZE)
            };
            let centre = transform.translation.truncate();
            let key = (centre / bucket).floor().as_ivec2();
            let fallback = Vec2::from_angle((entity.to_bits() & 0xffff) as f32 * 2.4);
            let width = swarmer.width;
            let push: Vec2 = (-1..=1)
                .flat_map(|dx| (-1..=1).map(move |dy| key + IVec2::new(dx, dy)))
                .filter_map(|k| buckets.get(&k))
                .flatten()
                .filter(|(other, ..)| *other != entity)
                .map(|(_, at, other_width)| {
                    separation(
                        centre,
                        std::iter::once(*at),
                        pair_radius(width, *other_width),
                        fallback,
                    )
                })
                .sum();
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

/// The script command `field:<target>[:<width>]`: the target 0 to 3, and the body width in cells (1 by default).
fn pick_shown_field(mut commands: MessageReader<ScriptCommand>, mut shown: ResMut<ShownField>) {
    for command in commands.read().filter(|c| c.name == FIELD_COMMAND) {
        let target = command
            .args
            .first()
            .and_then(|n| n.parse::<usize>().ok())
            .filter(|t| *t < 4);
        let width = match command.args.get(1) {
            Some(w) => w.parse::<f32>().ok(),
            None => Some(1.0),
        };
        match (target, width, command.args.len()) {
            (Some(target), Some(width), 1 | 2) => *shown = ShownField { target, width },
            _ => warn!(
                "swarm: `field:<target>[:<width>]` needs 0 to 3 and a width, got {:?}",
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
    mut drawn: Local<Option<(u32, usize, f32, f32)>>,
) {
    let (root, mut visibility) = root.into_inner();
    if !settings.show_grid {
        *visibility = Visibility::Hidden;
        return;
    }
    *visibility = Visibility::Inherited;
    let scale = settings.scale();
    let key = (fields.builds, shown.target, shown.width, scale);
    if *drawn == Some(key) {
        return;
    }
    *drawn = Some(key);
    let Some(field) = fields
        .of(shown.width)
        .and_then(|of| of.fields.get(shown.target))
    else {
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
    use crate::camera::MAP_ORIGIN;

    fn grid(size: IVec2, blocked: impl Fn(IVec2) -> bool) -> CellGrid {
        let mut grid = CellGrid::new(size);
        for y in 0..size.y {
            for x in 0..size.x {
                grid.set(IVec2::new(x, y), blocked(IVec2::new(x, y)));
            }
        }
        grid
    }

    #[test]
    fn the_nearest_free_cell_is_the_cell_itself_or_the_closest_within_reach() {
        // 7 x 5, columns 0 to 3 blocked.
        let g = grid(IVec2::new(7, 5), |c| c.x <= 3);
        assert_eq!(
            nearest_free(&g, IVec2::new(5, 2), 2),
            Some(IVec2::new(5, 2))
        );
        // From (2, 2): (4, 2) is 2 away straight; (4, 1) and (4, 3) are further.
        assert_eq!(
            nearest_free(&g, IVec2::new(2, 2), 2),
            Some(IVec2::new(4, 2))
        );
        // From (3, 4): (4, 4) beside it.
        assert_eq!(
            nearest_free(&g, IVec2::new(3, 4), 1),
            Some(IVec2::new(4, 4))
        );
        // Out of reach.
        assert_eq!(nearest_free(&g, IVec2::new(0, 2), 3), None);
        assert_eq!(
            nearest_free(&g, IVec2::new(0, 2), 4),
            Some(IVec2::new(4, 2))
        );
        // Outside the grid is never free: from (9, 2) the nearest free cell is 3 away.
        assert_eq!(nearest_free(&g, IVec2::new(9, 2), 2), None);
        assert_eq!(
            nearest_free(&g, IVec2::new(9, 2), 3),
            Some(IVec2::new(6, 2))
        );
    }

    #[test]
    fn spinners_keep_their_separation_and_larger_bodies_keep_further_apart() {
        let cell = CELL_SIZE;
        assert_eq!(pair_radius(1.0, 1.0), SEPARATION_RADIUS * cell);
        assert_eq!(pair_radius(2.0, 2.0), 2.0 * SEPARATION_RADIUS * cell);
        assert_eq!(pair_radius(1.0, 2.0), 1.5 * SEPARATION_RADIUS * cell);
    }

    #[test]
    fn a_spinner_reads_the_field_at_its_feet_and_a_larger_body_at_its_centre() {
        assert_eq!(field_lift(1.0), 0.0);
        assert_eq!(field_lift(2.0), CELL_SIZE);
        assert_eq!(field_lift(3.0), 1.5 * CELL_SIZE);
    }

    #[test]
    fn a_large_body_is_fitted_to_the_nearest_cell_where_it_fits_and_a_spinner_is_not_moved() {
        // 8 x 6 cells, nothing blocked but the border for width 2: the free cells are x 1 to 6, y 1 to 4.
        let blocked = CellGrid::new(IVec2::new(8, 6));
        let grown = blocked_for_body(&blocked, 2.0);
        let field = FlowField::build(
            &grown,
            IVec2::new(3, 2),
            MAP_ORIGIN,
            CELL_SIZE,
            FIELD_TUNING,
        );
        let fields = SwarmFields {
            widths: vec![WidthFields {
                width: 2.0,
                fields: vec![field],
                targets: vec![Vec2::ZERO],
                spawn_places: SpawnPlaces::default(),
            }],
            builds: 1,
        };
        let at = |x: f32, y: f32| MAP_ORIGIN + Vec2::new(x, y) * CELL_SIZE;
        // In a free cell: not moved.
        assert_eq!(fields.fit(2.0, at(3.3, 2.7)), Some(at(3.3, 2.7)));
        // On the top row (y 5): moved to the centre of the cell below.
        assert_eq!(fields.fit(2.0, at(2.5, 5.0)), Some(at(2.5, 4.5)));
        // In the left column: moved right.
        assert_eq!(fields.fit(2.0, at(0.5, 3.5)), Some(at(1.5, 3.5)));
        assert_eq!(fields.fit(1.0, at(0.5, 3.5)), None);
        assert_eq!(fields.fit(3.0, at(0.5, 3.5)), None, "no fields for width 3");
    }

    #[test]
    fn a_large_body_spawns_only_at_edge_places_it_can_reach_the_house_from_moved_in_so_it_fits() {
        // 14 x 7, a wall at x 5 with a gap of 2 cells (y 2 and 3), too narrow for a body of 2: the left of it is a
        // pocket. The target is on the right.
        let mut blocked = CellGrid::new(IVec2::new(14, 7));
        for y in [0, 1, 4, 5, 6] {
            blocked.set(IVec2::new(5, y), true);
        }
        let field = FlowField::build(
            &blocked_for_body(&blocked, 2.0),
            IVec2::new(10, 3),
            MAP_ORIGIN,
            CELL_SIZE,
            FIELD_TUNING,
        );
        let at = |x: f32, y: f32| MAP_ORIGIN + Vec2::new(x, y) * CELL_SIZE;
        let edges = vec![
            // The top row (feet on the bottom of row 6): one in the pocket, one on the right.
            vec![at(2.5, 6.0), at(9.5, 6.0)],
            // The left column: in the pocket only.
            vec![at(0.5, 3.0)],
            // The right column.
            vec![at(13.5, 3.0)],
        ];
        let places = body_spawn_places(&edges, &field, 2.0);
        // The top place moves down 2 cells off the top border, the right one 1 cell in from the right border; the
        // pocket places and the group with only a pocket place are left out.
        assert_eq!(places.groups, vec![vec![at(9.5, 5.5)], vec![at(12.5, 4.5)]]);
    }

    #[test]
    fn a_large_body_is_not_fitted_into_a_pocket_its_field_cannot_reach() {
        // 14 x 7, a wall at x 5 with a gap of 2 cells (y 2 and 3): the body fits on both sides, but the gap is too
        // narrow for it, so the left side has no distance to the target on the right.
        let blocked = {
            let mut g = CellGrid::new(IVec2::new(14, 7));
            for y in [0, 1, 4, 5, 6] {
                g.set(IVec2::new(5, y), true);
            }
            g
        };
        let field = FlowField::build(
            &blocked_for_body(&blocked, 2.0),
            IVec2::new(10, 3),
            MAP_ORIGIN,
            CELL_SIZE,
            FIELD_TUNING,
        );
        let fields = SwarmFields {
            widths: vec![WidthFields {
                width: 2.0,
                fields: vec![field],
                targets: vec![Vec2::ZERO],
                spawn_places: SpawnPlaces::default(),
            }],
            builds: 1,
        };
        let at = |x: f32, y: f32| MAP_ORIGIN + Vec2::new(x, y) * CELL_SIZE;
        // Cell (2, 3) fits the body but is cut off: the nearest reachable cell is (7, 3), across the wall.
        assert_eq!(fields.fit(2.0, at(2.5, 3.5)), Some(at(7.5, 3.5)));
    }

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
