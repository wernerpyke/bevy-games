//! Moves an entity to a goal. A strategy (patrol, pursue, or one a game writes) only sets `MoveGoal`. This module
//! finds a path with `NavGrid`, walks it with `collision::move_feet` (so the sliding rules of the player apply), and
//! reports in `MoveState` whether the entity is walking, which way it faces, and whether it arrived or the goal is
//! unreachable. See `dev-docs/extensions/enemy-movement.md`.
//!
//! The entity's feet are `DepthSort::feet`: its `Transform` x and y, lower by `DepthSort::feet_offset` (adr-x57).

use bevy::prelude::*;

use crate::camera::CameraBounds;
use crate::collision::{CollisionSettings, CollisionWorld, SlideAssist, move_feet};
use crate::depth::DepthSort;
use crate::nav::{NavGrid, NavSet};
use crate::outline::Edge;
use crate::solid_body::SolidBodies;

/// Systems that choose goals run in this set, before the systems that follow them.
#[derive(SystemSet, Debug, Hash, PartialEq, Eq, Clone)]
pub struct StrategySet;

/// Systems that turn goals into steps.
#[derive(SystemSet, Debug, Hash, PartialEq, Eq, Clone)]
pub struct FollowSet;

/// How often a goal that moves may start a new path search, in seconds.
const REPATH_INTERVAL: f32 = 0.3;
/// A goal that moved less than this since the last search keeps its path, in world units.
const REPATH_DISTANCE: f32 = 4.0;
/// Seconds without real progress before the path is searched again.
const STALL_TIME: f32 = 0.5;

pub struct MovementPlugin {
    /// The most path searches per frame. An entity that has to wait keeps its old path or stands for a frame.
    pub searches_per_frame: usize,
}

impl Default for MovementPlugin {
    fn default() -> Self {
        Self {
            searches_per_frame: 4,
        }
    }
}

#[derive(Resource)]
struct SearchBudget(usize);

impl Plugin for MovementPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(SearchBudget(self.searches_per_frame))
            .configure_sets(
                Update,
                (StrategySet.after(NavSet), FollowSet.after(StrategySet)),
            )
            .add_systems(Update, follow_goals.in_set(FollowSet));
    }
}

/// A stunned entity does not walk, and its sprite animation stops in its current frame (`animation.rs`), until a game
/// removes the marker. It keeps its goal and its path, so it walks on from where it stands. A game adds and removes
/// it, for example a weapon that pins an enemy.
#[derive(Component, Default, Clone, Copy, Debug, PartialEq)]
pub struct Stunned;

/// The point the entity should walk to. `None` means stand still.
#[derive(Component, Default, Clone, Copy, Debug, PartialEq)]
pub struct MoveGoal(pub Option<Vec2>);

/// Gives an entity the movement described above. It also adds `MoveGoal`, `MoveState`, `PathFollower`,
/// `SlideAssist` and `DepthSort`, which holds the feet offset.
#[derive(Component, Clone, Copy, Debug)]
#[require(MoveGoal, MoveState, PathFollower, SlideAssist, DepthSort)]
pub struct Mover {
    /// World units per second.
    pub speed: f32,
    /// The feet stay this far inside the map rectangle on each side (half the width of the feet box).
    pub edge_margin: f32,
    /// The entity has arrived when its feet are this close to the goal.
    pub arrive_distance: f32,
}

impl Mover {
    pub fn new(speed: f32) -> Self {
        Self {
            speed,
            edge_margin: 0.0,
            arrive_distance: 2.0,
        }
    }

    pub fn with_edge_margin(mut self, margin: f32) -> Self {
        self.edge_margin = margin;
        self
    }
}

/// What the mover did, for animation and for strategies.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct MoveState {
    /// True in a frame in which the feet moved.
    pub walking: bool,
    /// The last direction of movement as a unit vector. Right at the start.
    pub facing: Vec2,
    /// True when the feet are at the goal.
    pub arrived: bool,
    /// True when the last search found no way to the goal.
    pub unreachable: bool,
}

impl Default for MoveState {
    fn default() -> Self {
        Self {
            walking: false,
            facing: Vec2::X,
            arrived: false,
            unreachable: false,
        }
    }
}

/// The path to the goal and the bookkeeping for searching again.
#[derive(Component, Default, Debug)]
pub struct PathFollower {
    /// Points still to walk to, nearest first.
    path: std::collections::VecDeque<Vec2>,
    /// The goal the path was searched for.
    searched_for: Option<Vec2>,
    since_search: f32,
    stalled: f32,
}

impl PathFollower {
    /// The points still to walk to, nearest first, for the debug view.
    pub fn points(&self) -> impl Iterator<Item = Vec2> + '_ {
        self.path.iter().copied()
    }

    fn clear(&mut self) {
        self.path.clear();
        self.searched_for = None;
        self.stalled = 0.0;
    }

    /// A follower with this path, for tests of other modules.
    #[cfg(test)]
    pub(crate) fn along(points: &[Vec2]) -> Self {
        Self {
            path: points.iter().copied().collect(),
            ..default()
        }
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn follow_goals(
    time: Res<Time>,
    world: Res<CollisionWorld>,
    bodies: Option<Res<SolidBodies>>,
    settings: Res<CollisionSettings>,
    nav: Res<NavGrid>,
    bounds: Option<Res<CameraBounds>>,
    budget: Res<SearchBudget>,
    mut movers: Query<(
        Entity,
        &mut Transform,
        &Mover,
        &DepthSort,
        &MoveGoal,
        &mut MoveState,
        &mut PathFollower,
        &mut SlideAssist,
        Has<Stunned>,
    )>,
    mut searches_left: Local<usize>,
    mut others: Local<Vec<Edge>>,
) {
    let dt = time.delta_secs();
    *searches_left = budget.0;
    for (entity, mut transform, mover, sort, goal, mut state, mut follower, mut assist, stunned) in
        &mut movers
    {
        if stunned {
            state.walking = false;
            assist.reset();
            continue;
        }
        follower.since_search += dt;
        let feet = sort.feet(&transform);
        state.walking = false;
        let Some(goal) = goal.0 else {
            follower.clear();
            assist.reset();
            state.arrived = false;
            state.unreachable = false;
            continue;
        };
        if feet.distance(goal) <= mover.arrive_distance {
            follower.clear();
            assist.reset();
            state.arrived = true;
            state.unreachable = false;
            continue;
        }
        state.arrived = false;

        let goal_moved = follower
            .searched_for
            .is_none_or(|old| old.distance(goal) > REPATH_DISTANCE);
        let due = follower.path.is_empty() && !state.unreachable
            || goal_moved && follower.since_search >= REPATH_INTERVAL
            || follower.searched_for.is_none()
            || follower.stalled >= STALL_TIME
            || state.unreachable && follower.since_search >= REPATH_INTERVAL;
        if due && *searches_left > 0 {
            *searches_left -= 1;
            follower.since_search = 0.0;
            follower.stalled = 0.0;
            follower.searched_for = Some(goal);
            match nav.find_path(feet, goal) {
                Some(path) => {
                    follower.path = path.into();
                    state.unreachable = false;
                }
                None => {
                    follower.path.clear();
                    state.unreachable = true;
                }
            }
        }

        let Some(&next) = follower.path.front() else {
            assist.reset();
            continue;
        };
        let to_next = next - feet;
        let distance = to_next.length();
        let step_length = (mover.speed * dt).min(distance);
        let direction = to_next / distance.max(f32::EPSILON);
        let old = feet;
        let edges = match &bodies {
            Some(bodies) if bodies.has_body(entity) => {
                bodies.edges_except(entity, &mut others);
                others.as_slice()
            }
            Some(bodies) => bodies.edges(),
            None => world.edges(),
        };
        let mut new = move_feet(
            &settings,
            &mut assist,
            old,
            direction * step_length,
            dt,
            edges,
        );
        if let Some(bounds) = &bounds {
            let margin = Vec2::splat(mover.edge_margin);
            new = new.clamp(bounds.0.min + margin, bounds.0.max - margin);
        }
        if distance <= step_length + 1e-3 && new.distance(next) < 0.5 {
            follower.path.pop_front();
        }
        let moved = new.distance(old);
        if moved > 0.0 {
            state.walking = true;
            state.facing = (new - old) / moved;
        }
        if moved < step_length * 0.25 {
            follower.stalled += dt;
        } else {
            follower.stalled = 0.0;
        }
        transform.translation.x = new.x;
        transform.translation.y = new.y + sort.feet_offset;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::collision::SlideTuning;
    use crate::nav::NavPlugin;
    use crate::test_util::{map_rect, movement_app};

    fn app_with(blocked: &[Rect]) -> App {
        movement_app(blocked, map_rect())
    }

    fn spawn(app: &mut App, at: Vec2, goal: Option<Vec2>) -> Entity {
        app.world_mut()
            .spawn((
                Transform::from_translation(at.extend(0.0)),
                Mover::new(80.0),
                MoveGoal(goal),
            ))
            .id()
    }

    fn feet(app: &App, entity: Entity) -> Vec2 {
        app.world()
            .get::<Transform>(entity)
            .unwrap()
            .translation
            .truncate()
    }

    #[test]
    fn an_entity_walks_around_a_band_to_its_goal() {
        let band = Rect::new(100.0, 90.0, 140.0, 94.0);
        let mut app = app_with(&[band]);
        let goal = Vec2::new(120.0, 120.0);
        let entity = spawn(&mut app, Vec2::new(120.0, 60.0), Some(goal));
        for _ in 0..600 {
            app.update();
            let at = feet(&app, entity);
            let inside = at.x > 100.0 && at.x < 140.0 && at.y > 90.0 && at.y < 94.0;
            assert!(!inside, "inside the band at {at:?}");
        }
        assert!(
            feet(&app, entity).distance(goal) <= 2.5,
            "{:?}",
            feet(&app, entity)
        );
        let state = app.world().get::<MoveState>(entity).unwrap();
        assert!(state.arrived && !state.unreachable);
    }

    #[test]
    fn a_feet_offset_puts_the_feet_below_the_transform() {
        let mut app = app_with(&[]);
        let goal = Vec2::new(150.0, 40.0);
        let entity = app
            .world_mut()
            .spawn((
                Transform::from_translation(Vec3::new(30.0, 62.0, 0.0)),
                Mover::new(80.0),
                DepthSort { feet_offset: 22.0 },
                MoveGoal(Some(goal)),
            ))
            .id();
        for _ in 0..300 {
            app.update();
        }
        let at = feet(&app, entity);
        assert!(at.distance(goal + Vec2::new(0.0, 22.0)) <= 2.5, "{at:?}");
    }

    #[test]
    fn no_goal_means_standing_still() {
        let mut app = app_with(&[]);
        let entity = spawn(&mut app, Vec2::new(50.0, 50.0), None);
        for _ in 0..30 {
            app.update();
        }
        assert_eq!(feet(&app, entity), Vec2::new(50.0, 50.0));
        assert!(!app.world().get::<MoveState>(entity).unwrap().walking);
    }

    #[test]
    fn a_stunned_entity_stands_still_and_walks_on_when_the_stun_is_removed() {
        let mut app = app_with(&[]);
        let entity = spawn(
            &mut app,
            Vec2::new(30.0, 70.0),
            Some(Vec2::new(170.0, 70.0)),
        );
        for _ in 0..10 {
            app.update();
        }
        let before = feet(&app, entity);
        assert!(before.x > 30.0, "{before:?}");
        app.world_mut().entity_mut(entity).insert(Stunned);
        for _ in 0..20 {
            app.update();
        }
        assert_eq!(feet(&app, entity), before);
        assert!(!app.world().get::<MoveState>(entity).unwrap().walking);
        app.world_mut().entity_mut(entity).remove::<Stunned>();
        for _ in 0..5 {
            app.update();
        }
        assert!(feet(&app, entity).x > before.x, "{:?}", feet(&app, entity));
        assert!(app.world().get::<MoveState>(entity).unwrap().walking);
    }

    #[test]
    fn a_goal_inside_a_blocked_area_is_reported_unreachable() {
        let block = Rect::new(80.0, 80.0, 120.0, 120.0);
        let mut app = app_with(&[block]);
        let entity = spawn(
            &mut app,
            Vec2::new(20.0, 30.0),
            Some(Vec2::new(100.0, 100.0)),
        );
        for _ in 0..60 {
            app.update();
        }
        assert_eq!(feet(&app, entity), Vec2::new(20.0, 30.0));
        assert!(app.world().get::<MoveState>(entity).unwrap().unreachable);
    }

    #[test]
    fn the_entity_walks_at_its_speed_and_faces_its_direction() {
        let mut app = app_with(&[]);
        let entity = spawn(
            &mut app,
            Vec2::new(20.0, 100.0),
            Some(Vec2::new(180.0, 100.0)),
        );
        for _ in 0..61 {
            app.update();
        }
        // The first update only sets the start time, so 60 steps of 16 ms at 80 px/s are about 77 px.
        let travelled = feet(&app, entity).x - 20.0;
        assert!((travelled - 76.8).abs() < 3.0, "{travelled}");
        let state = app.world().get::<MoveState>(entity).unwrap();
        assert!(state.walking);
        assert!((state.facing - Vec2::X).length() < 1e-4);
    }

    fn follower(app: &App, entity: Entity) -> &PathFollower {
        app.world().get::<PathFollower>(entity).unwrap()
    }

    #[test]
    fn no_more_searches_start_in_a_frame_than_the_budget_allows() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(CollisionWorld::default())
            .insert_resource(CollisionSettings {
                allow_sliding: true,
                slide: SlideTuning::for_cell_size(16.0),
            })
            .insert_resource(CameraBounds(Rect::new(0.0, 0.0, 200.0, 200.0)))
            .add_plugins((
                NavPlugin { step: 4.0 },
                MovementPlugin {
                    searches_per_frame: 2,
                },
            ));
        let movers: Vec<Entity> = (0..3)
            .map(|i| {
                let y = 40.0 + 40.0 * i as f32;
                spawn(&mut app, Vec2::new(20.0, y), Some(Vec2::new(180.0, y)))
            })
            .collect();
        let searched = |app: &App| {
            movers
                .iter()
                .filter(|&&m| follower(app, m).searched_for.is_some())
                .count()
        };
        app.update();
        assert_eq!(searched(&app), 2);
        app.update();
        assert_eq!(searched(&app), 3);
    }

    #[test]
    fn a_mover_that_stalls_searches_again() {
        let mut app = app_with(&[]);
        let goal = Vec2::new(150.0, 100.0);
        let entity = spawn(&mut app, Vec2::new(195.0, 100.0), Some(goal));
        app.update();
        // A stale path that leads out of the map: the mover is held at the map edge (x 200).
        let stale = Vec2::new(250.0, 100.0);
        app.world_mut()
            .get_mut::<PathFollower>(entity)
            .unwrap()
            .path = [stale].into();
        // 0.4 s: stalled, but not for long enough.
        for _ in 0..25 {
            app.update();
        }
        assert_eq!(feet(&app, entity), Vec2::new(200.0, 100.0));
        assert_eq!(follower(&app, entity).path.front(), Some(&stale));
        for _ in 0..120 {
            app.update();
        }
        assert!(
            feet(&app, entity).distance(goal) <= 2.5,
            "{:?}",
            feet(&app, entity)
        );
    }

    #[test]
    fn an_unreachable_goal_is_searched_again_and_reached_when_the_way_opens() {
        let block = Rect::new(80.0, 80.0, 120.0, 120.0);
        let mut app = app_with(&[block]);
        let goal = Vec2::new(100.0, 100.0);
        let entity = spawn(&mut app, Vec2::new(20.0, 30.0), Some(goal));
        for _ in 0..10 {
            app.update();
        }
        assert!(app.world().get::<MoveState>(entity).unwrap().unreachable);
        app.world_mut().resource_mut::<CollisionWorld>().clear();
        for _ in 0..150 {
            app.update();
        }
        let state = app.world().get::<MoveState>(entity).unwrap();
        assert!(state.arrived && !state.unreachable, "{state:?}");
        assert!(feet(&app, entity).distance(goal) <= 2.0);
    }

    #[test]
    fn a_custom_strategy_can_drive_the_mover() {
        // A game strategy is a component and a system that writes `MoveGoal`. This one always walks to a spot.
        #[derive(Component)]
        struct GoHome(Vec2);
        fn go_home(mut query: Query<(&GoHome, &mut MoveGoal)>) {
            for (home, mut goal) in &mut query {
                goal.0 = Some(home.0);
            }
        }
        let mut app = app_with(&[]);
        app.add_systems(Update, go_home.in_set(StrategySet));
        let home = Vec2::new(150.0, 40.0);
        let entity = app
            .world_mut()
            .spawn((
                Transform::from_translation(Vec3::new(30.0, 40.0, 0.0)),
                Mover::new(80.0),
                GoHome(home),
            ))
            .id();
        for _ in 0..300 {
            app.update();
        }
        assert!(feet(&app, entity).distance(home) <= 2.5);
    }

    #[test]
    fn an_entity_never_walks_into_a_corner_contact_on_a_grid_point() {
        // Two blocks touch only at (100, 100), a grid point of the nav (step 4). The entity starts below the upper
        // block and left of the lower one, so the straight way to its goal runs through the contact.
        let contact = Vec2::new(100.0, 100.0);
        let mut app = app_with(&[
            Rect::new(84.0, 100.0, 100.0, 116.0),
            Rect::new(100.0, 84.0, 116.0, 100.0),
        ]);
        let goal = Vec2::new(180.0, 160.0);
        let entity = spawn(&mut app, Vec2::new(60.0, 84.0), Some(goal));
        for frame in 0..400 {
            app.update();
            let at = feet(&app, entity);
            assert!(
                at.distance(contact) > 0.5,
                "frame {frame}: the feet are at the contact, {at}"
            );
        }
        assert!(feet(&app, entity).distance(goal) <= 2.5);
    }

    fn app_with_bodies() -> App {
        use crate::solid_body::{SolidBodySet, collect_bodies};
        let mut app = app_with(&[]);
        app.init_resource::<SolidBodies>()
            .configure_sets(Update, SolidBodySet.before(FollowSet))
            .add_systems(Update, collect_bodies.in_set(SolidBodySet));
        app
    }

    #[test]
    fn another_body_stops_a_mover_and_its_own_body_does_not() {
        use crate::solid_body::SolidBody;
        // The nav grid does not see a body, so the path runs straight through the wall body. A face 60 long with the
        // walker in its middle is out of the slide range, so the walker stays at the face.
        let mut app = app_with_bodies();
        app.world_mut().spawn((
            SolidBody(Rect::new(-10.0, -30.0, 10.0, 30.0)),
            Transform::from_xyz(120.0, 60.0, 0.0),
        ));
        let blocked = spawn(
            &mut app,
            Vec2::new(60.0, 60.0),
            Some(Vec2::new(180.0, 60.0)),
        );
        // Its own body starts on its feet line: without skipping it, each step would stop at that edge.
        let free = spawn(
            &mut app,
            Vec2::new(60.0, 160.0),
            Some(Vec2::new(180.0, 160.0)),
        );
        app.world_mut()
            .entity_mut(free)
            .insert(SolidBody(Rect::new(0.0, -4.0, 10.0, 4.0)));
        for frame in 0..300 {
            app.update();
            let at = feet(&app, blocked);
            assert!(at.x <= 110.0 + 1e-3, "frame {frame}: past the face, {at}");
        }
        assert!(
            (feet(&app, blocked).x - 110.0).abs() < 1e-3,
            "{}",
            feet(&app, blocked)
        );
        assert!(
            feet(&app, free).distance(Vec2::new(180.0, 160.0)) <= 2.5,
            "{}",
            feet(&app, free)
        );
    }
}
