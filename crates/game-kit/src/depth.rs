//! Draw order inside the world layer: each sprite's z comes from its feet, so lower feet are drawn in front
//! (`dev-docs/extensions/draw-order.md`, adr-x2). Every other z is a named constant in `layers.rs`.
//!
//! - A character or other moving sprite gets `DepthSort { feet_offset }`, the distance from its centre down to its
//!   feet. `DepthSort` owns the feet offset (adr-x57): find the feet with `DepthSort::feet` or `feet_of`. Use the
//!   real feet offset, or it is not drawn behind objects it walks behind.
//! - An object that blocks gets `Blocker` and `SortAtBlocker`, and no `feet_offset`. The kit sorts it at the bottom of
//!   its blocked area plus a small private bias, so a character standing at it is drawn in front (adr-x53). An object
//!   that does not block (a pickup) gets `SortAtArea(ground rect)` for the same rule. Debug builds log a `depth:`
//!   warning for a blocker that sorts by hand at or below that line, and for `SortAtBlocker` without a `Blocker`.
//! - A sprite not anchored at the middle of its footprint adds `TieBreakX`, or neighbours in a row can swap order.
//! - A child overlay, gauge or shadow that must draw just above or below its parent gets `DrawNextToParent`
//!   (adr-x65), never a bare local z.

use bevy::prelude::*;
use bevy::transform::TransformSystems;

use crate::collision::Blocker;
use crate::layers::WORLD_HALF_BAND;

/// Z distance between one world unit of y and the draw order. Small enough to stay inside the camera range.
const Z_PER_Y: f32 = 0.001;
/// Z distance between one world unit of x, used only to break ties. Two sprites with the same feet y and an
/// equal z have no guaranteed draw order, so overlapping neighbours in a row would flicker. This is far below
/// `Z_PER_Y` even at x = 5000, so it never overrides a difference in y.
const Z_PER_X: f32 = 0.000_000_01;

// The world layer holds feet from y -99000 to 99000 (`layers.rs`).
const _: () = assert!(Z_PER_Y * 99_000.0 < WORLD_HALF_BAND);

/// Local z of a `DrawNextToParent` child. Larger than any x tie break (`Z_PER_X` over 10000 units), so the child
/// stays on its side of the parent and of a neighbour that ties with it, and smaller than half of `Z_PER_Y`, so it
/// never passes a sprite whose feet are one unit lower or higher than the parent's.
const CHILD_Z: f32 = Z_PER_Y / 4.0;
const _: () = assert!(CHILD_Z > Z_PER_X * 10_000.0 && CHILD_Z < Z_PER_Y / 2.0);

/// Sorts every `DepthSort` entity by its feet each frame.
pub struct DepthPlugin {
    /// The world layer spans z from `-world_half_band` to `world_half_band` (`layers.rs`). Feet outside it trip a
    /// debug assertion. A game that changes its layers passes its own band.
    pub world_half_band: f32,
}

impl Default for DepthPlugin {
    fn default() -> Self {
        DepthPlugin {
            world_half_band: WORLD_HALF_BAND,
        }
    }
}

impl Plugin for DepthPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(DepthSettings {
            world_half_band: self.world_half_band,
        })
        .configure_sets(PostUpdate, DepthSet.before(TransformSystems::Propagate))
        .add_systems(
            PostUpdate,
            (
                ((sort_at_blocker, sort_at_area), sort_by_feet).chain(),
                draw_next_to_parent,
            )
                .in_set(DepthSet),
        );
        #[cfg(debug_assertions)]
        app.add_systems(
            PostUpdate,
            (
                warn_sort_below_blocker,
                warn_sort_at_blocker_without_blocker,
                warn_draw_next_to_parent,
            )
                .in_set(DepthSet),
        );
    }
}

/// The depth sort. It runs in `PostUpdate`, after everything in `Update` has moved and spawned, and before the
/// transforms are propagated, so z is never a frame old. A `PostUpdate` system that moves a sorted sprite runs
/// `.before(DepthSet)`.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct DepthSet;

/// How far above the bottom of its area an object sorts. A character's feet stop exactly on that bottom, so without
/// the bias the two would tie and the character could be drawn behind the object it stands in front of. Private: a
/// game uses `SortAtBlocker` or `SortAtArea` and never adds it by hand (adr-x56).
const SORT_BIAS: f32 = 1.0;

/// Sorts a static object at the bottom of its `Blocker` plus a small bias, so a character standing at it is drawn in
/// front and one whose feet are above that line is drawn behind (`adr-x2`). The kit keeps its `DepthSort` in step with
/// the blocker; the game sets no `feet_offset`.
#[derive(Component, Clone, Copy, Debug, Default)]
#[require(DepthSort)]
pub struct SortAtBlocker;

/// Sorts a static object that does not block, such as a pickup, like `SortAtBlocker`: at the bottom of this world
/// rectangle (where the object meets the ground) plus a small bias, so a character standing on that line is drawn in
/// front of it.
#[derive(Component, Clone, Copy, Debug)]
#[require(DepthSort)]
pub struct SortAtArea(pub Rect);

/// The draw line of an object whose ground area is `area`.
fn sort_line(area: Rect) -> f32 {
    area.min.y + SORT_BIAS
}

/// Keeps `sort` on the draw line of `area` for an entity at `transform`.
fn sort_on_line(transform: &Transform, area: Rect, sort: &mut Mut<DepthSort>) {
    let feet_offset = transform.translation.y - sort_line(area);
    if sort.feet_offset != feet_offset {
        sort.feet_offset = feet_offset;
    }
}

/// A static object whose position or blocked area changed, or that just got `SortAtBlocker`.
type BlockerMoved = (
    With<SortAtBlocker>,
    Or<(Changed<Transform>, Changed<Blocker>, Added<SortAtBlocker>)>,
);

fn sort_at_blocker(mut query: Query<(&Transform, &Blocker, &mut DepthSort), BlockerMoved>) {
    for (transform, blocker, mut sort) in &mut query {
        sort_on_line(transform, blocker.0, &mut sort);
    }
}

/// A static object whose position or ground area changed (a new `SortAtArea` counts as changed).
type AreaMoved = Or<(Changed<Transform>, Changed<SortAtArea>)>;

fn sort_at_area(mut query: Query<(&Transform, &SortAtArea, &mut DepthSort), AreaMoved>) {
    for (transform, area, mut sort) in &mut query {
        sort_on_line(transform, area.0, &mut sort);
    }
}

/// Debug builds only: reports, once, a new object with `SortAtBlocker` and no `Blocker`. It would sort at its
/// `Transform`, and nothing else would say why.
#[cfg(debug_assertions)]
fn warn_sort_at_blocker_without_blocker(
    new: Query<Entity, (Added<SortAtBlocker>, Without<Blocker>)>,
) {
    for entity in &new {
        warn!("depth: {entity:?} has SortAtBlocker but no Blocker, so it sorts at its Transform");
    }
}

/// The warning for an object that sorts by hand at `feet_y` with the blocked area `blocked`, when a character standing
/// at its bottom would not be drawn in front of it. `None` when the sort line is above that bottom.
fn sort_below_blocker(feet_y: f32, blocked: Rect) -> Option<String> {
    (feet_y <= blocked.min.y).then(|| {
        format!(
            "sorts at y {feet_y}, at or below the bottom of its blocked area (y {}), so a character standing there can be drawn behind it: use SortAtBlocker",
            blocked.min.y
        )
    })
}

/// An object that has just got a hand-set sort or a blocker.
#[cfg(debug_assertions)]
type NewHandSort = (
    Without<SortAtBlocker>,
    Or<(Added<DepthSort>, Added<Blocker>)>,
);

/// Debug builds only: reports, once, a new object with a `Blocker` and a hand-set `DepthSort` that sorts at or below
/// the bottom of its blocked area.
#[cfg(debug_assertions)]
fn warn_sort_below_blocker(new: Query<(Entity, &Transform, &DepthSort, &Blocker), NewHandSort>) {
    for (entity, transform, sort, blocker) in &new {
        if let Some(message) = sort_below_blocker(sort.feet_y(transform.translation.y), blocker.0) {
            warn!("depth: {entity:?} {message}");
        }
    }
}

#[derive(Resource)]
struct DepthSettings {
    world_half_band: f32,
}

/// Sorts an entity by its feet so it draws behind things whose feet are lower on the screen.
/// `feet_offset` is the distance from the entity's centre down to its feet. An object that blocks uses
/// `SortAtBlocker` instead of setting it.
#[derive(Component, Default)]
pub struct DepthSort {
    pub feet_offset: f32,
}

impl DepthSort {
    pub fn feet_y(&self, centre_y: f32) -> f32 {
        centre_y - self.feet_offset
    }

    /// The feet of an entity with this `Transform`.
    pub fn feet(&self, transform: &Transform) -> Vec2 {
        Vec2::new(
            transform.translation.x,
            self.feet_y(transform.translation.y),
        )
    }
}

/// The feet of an entity: `DepthSort` owns the feet offset (adr-x57). Without one the `Transform` is the feet. Every
/// system that walks, aims, looks or touches from an entity's feet uses this or `DepthSort::feet`.
pub fn feet_of(transform: &Transform, sort: Option<&DepthSort>) -> Vec2 {
    sort.map_or(transform.translation.truncate(), |sort| {
        sort.feet(transform)
    })
}

/// Moves the x that breaks a tie between equal feet (`depth_z`) this many world units away from the entity's x. A
/// sprite whose `Transform` is not at the middle of its footprint (one anchored at a corner) uses it, so ties break at
/// the footprint centre like those of a centred sprite, and two objects never tie only because of their anchors.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct TieBreakX(pub f32);

fn sort_by_feet(
    settings: Res<DepthSettings>,
    mut query: Query<(&mut Transform, &DepthSort, Option<&TieBreakX>)>,
) {
    for (mut transform, sort, tie) in &mut query {
        let feet_y = sort.feet_y(transform.translation.y);
        let tie_x = transform.translation.x + tie.map_or(0.0, |tie| tie.0);
        let z = depth_z(tie_x, feet_y);
        debug_assert!(
            z.abs() < settings.world_half_band,
            "feet at y {feet_y} are outside the world layer, see layers.rs"
        );
        // Writing only on a change keeps static sprites out of the transform propagation.
        if transform.translation.z != z {
            transform.translation.z = z;
        }
    }
}

/// Draws a child sprite just above or just below its parent, such as an overlay on a character or a shadow under it.
/// The kit sets the child's local z, so the game writes no z number (adr-x9). The child sorts with its parent: a
/// sprite whose feet are lower than the parent's is still in front of both. Do not add `DepthSort` to the child, and
/// keep the parent's `scale.z` at 1 (a pulse scales x and y), because the local z is multiplied by it.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub enum DrawNextToParent {
    Above,
    Below,
}

impl DrawNextToParent {
    fn z(self) -> f32 {
        match self {
            DrawNextToParent::Above => CHILD_Z,
            DrawNextToParent::Below => -CHILD_Z,
        }
    }
}

/// A child that just got `DrawNextToParent`, or whose `Transform` the game wrote.
type ChildMoved = Or<(Added<DrawNextToParent>, Changed<Transform>)>;

fn draw_next_to_parent(mut query: Query<(&mut Transform, &DrawNextToParent), ChildMoved>) {
    for (mut transform, side) in &mut query {
        let z = side.z();
        if transform.translation.z != z {
            transform.translation.z = z;
        }
    }
}

/// Debug builds only: reports, once, a new `DrawNextToParent` that has no parent or also sorts by its feet.
#[cfg(debug_assertions)]
fn warn_draw_next_to_parent(
    new: Query<(Entity, Has<ChildOf>, Has<DepthSort>), Added<DrawNextToParent>>,
) {
    for (entity, has_parent, sorts) in &new {
        if let Some(message) = draw_next_to_parent_problem(has_parent, sorts) {
            warn!("depth: {entity:?} {message}");
        }
    }
}

fn draw_next_to_parent_problem(has_parent: bool, sorts: bool) -> Option<&'static str> {
    match (has_parent, sorts) {
        (_, true) => Some(
            "has DrawNextToParent and DepthSort: the two fight over its z, remove DepthSort from the child",
        ),
        (false, false) => Some(
            "has DrawNextToParent but no parent, so its z is next to the world origin: spawn it as a child",
        ),
        (true, false) => None,
    }
}

/// Draw order from the feet. Lower feet are in front. At the same feet y, the sprite further right is in front,
/// so the order is fixed and never flickers.
fn depth_z(x: f32, feet_y: f32) -> f32 {
    -feet_y * Z_PER_Y + x * Z_PER_X
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_feet_y_gives_different_z_by_x() {
        assert!(depth_z(64.0, 50.0) > depth_z(0.0, 50.0));
        // Neighbouring rocks 64 apart must differ by more than f32 rounding at this z.
        let z = depth_z(0.0, 50.0);
        assert!(depth_z(64.0, 50.0) - z > z.abs() * f32::EPSILON * 4.0);
    }

    #[test]
    fn a_tie_break_offset_moves_the_x_that_breaks_a_tie_of_feet() {
        let mut app = App::new();
        app.add_plugins(DepthPlugin::default());
        // Three sprites at the same place: the offset alone decides their order.
        let at = Transform::from_xyz(-640.0, -256.0, 0.0);
        let sort = || DepthSort { feet_offset: 63.0 };
        let plain = app.world_mut().spawn((at, sort())).id();
        let right = app.world_mut().spawn((at, sort(), TieBreakX(64.0))).id();
        let left = app.world_mut().spawn((at, sort(), TieBreakX(-32.0))).id();
        app.update();
        let z = |entity| app.world().get::<Transform>(entity).unwrap().translation.z;
        assert_eq!(z(plain), depth_z(-640.0, -319.0));
        assert_eq!(z(right), depth_z(-576.0, -319.0));
        assert_eq!(z(left), depth_z(-672.0, -319.0));
        assert!(z(left) < z(plain) && z(plain) < z(right));
    }

    #[test]
    fn an_object_sorts_just_above_its_blocked_bottom_so_a_character_standing_there_left_of_it_is_in_front()
     {
        let mut app = App::new();
        app.add_plugins(DepthPlugin::default());
        // The object's centre is not on its blocked area, so the line comes from the blocker alone.
        let object = app
            .world_mut()
            .spawn((
                SortAtBlocker,
                Blocker(Rect::new(-70.0, 12.5, 30.0, 40.0)),
                Transform::from_xyz(-20.0, 90.0, 0.0),
            ))
            .id();
        // A character's feet stop on the blocked bottom, left of the object, where a tie would put it behind.
        let character = app
            .world_mut()
            .spawn((
                DepthSort { feet_offset: 25.0 },
                Transform::from_xyz(-60.0, 37.5, 0.0),
            ))
            .id();
        app.update();
        let z = |app: &App, entity| app.world().get::<Transform>(entity).unwrap().translation.z;
        assert_eq!(z(&app, object), depth_z(-20.0, 13.5));
        assert!(z(&app, character) > z(&app, object));
        // A new blocker moves the line with it.
        app.world_mut()
            .entity_mut(object)
            .insert(Blocker(Rect::new(-70.0, -8.0, 30.0, 40.0)));
        app.update();
        assert_eq!(z(&app, object), depth_z(-20.0, -7.0));
    }

    #[test]
    fn an_object_that_does_not_block_sorts_just_above_the_bottom_of_its_area() {
        let mut app = App::new();
        app.add_plugins(DepthPlugin::default());
        let pickup = app
            .world_mut()
            .spawn((
                SortAtArea(Rect::new(100.0, -64.0, 116.0, -40.0)),
                Transform::from_xyz(108.0, -52.0, 0.0),
            ))
            .id();
        // A character whose feet are on the bottom of the area, right of the pickup's x.
        let character = app
            .world_mut()
            .spawn((
                DepthSort { feet_offset: 8.0 },
                Transform::from_xyz(112.0, -56.0, 0.0),
            ))
            .id();
        app.update();
        let z = |app: &App, entity| app.world().get::<Transform>(entity).unwrap().translation.z;
        assert_eq!(z(&app, pickup), depth_z(108.0, -63.0));
        assert!(z(&app, character) > z(&app, pickup));
        // A new area moves the line with it.
        app.world_mut()
            .entity_mut(pickup)
            .insert(SortAtArea(Rect::new(100.0, -30.0, 116.0, -10.0)));
        app.update();
        assert_eq!(z(&app, pickup), depth_z(108.0, -29.0));
    }

    #[test]
    fn a_hand_set_sort_at_or_below_the_blocked_bottom_is_reported_and_one_above_it_is_not() {
        let blocked = Rect::new(0.0, -16.0, 48.0, 8.0);
        assert_eq!(
            sort_below_blocker(-16.0, blocked).as_deref(),
            Some(
                "sorts at y -16, at or below the bottom of its blocked area (y -16), so a character standing there can be drawn behind it: use SortAtBlocker"
            )
        );
        assert!(
            sort_below_blocker(-20.0, blocked).is_some_and(|m| m.starts_with("sorts at y -20,"))
        );
        assert_eq!(sort_below_blocker(-15.5, blocked), None);
    }

    #[derive(Component)]
    struct Walks;

    fn walk_and_spawn(mut commands: Commands, mut walkers: Query<&mut Transform, With<Walks>>) {
        for mut transform in &mut walkers {
            transform.translation.y -= 40.0;
        }
        commands.spawn((
            DepthSort { feet_offset: 6.0 },
            Transform::from_xyz(30.0, 70.0, 0.0),
        ));
    }

    #[test]
    fn a_sprite_moved_or_spawned_in_update_is_drawn_at_its_new_depth_in_the_same_frame() {
        let mut app = App::new();
        app.add_plugins((TransformPlugin, DepthPlugin::default()))
            .add_systems(Update, walk_and_spawn);
        let walker = app
            .world_mut()
            .spawn((
                Walks,
                DepthSort { feet_offset: 10.0 },
                Transform::from_xyz(-15.0, 25.0, 0.0),
            ))
            .id();
        app.update();
        let drawn_z = |app: &mut App, entity| {
            app.world()
                .get::<GlobalTransform>(entity)
                .unwrap()
                .translation()
                .z
        };
        // Moved 40 down in Update: drawn at the new feet (y -25), not the old ones (y 15).
        assert_eq!(drawn_z(&mut app, walker), depth_z(-15.0, -25.0));
        let spawned = app
            .world_mut()
            .query_filtered::<Entity, (With<DepthSort>, Without<Walks>)>()
            .single(app.world())
            .unwrap();
        // Spawned by a command in Update: sorted in its first frame, not left at z 0.
        assert_eq!(drawn_z(&mut app, spawned), depth_z(30.0, 64.0));
    }

    #[test]
    fn a_sprite_that_does_not_move_is_not_marked_changed_again() {
        let mut app = App::new();
        app.add_plugins(DepthPlugin::default());
        let still = app
            .world_mut()
            .spawn((
                DepthSort { feet_offset: 8.0 },
                Transform::from_xyz(5.0, -12.0, 0.0),
            ))
            .id();
        let object = app
            .world_mut()
            .spawn((
                SortAtBlocker,
                Blocker(Rect::new(-30.0, -50.0, 10.0, -20.0)),
                Transform::from_xyz(-10.0, -18.0, 0.0),
            ))
            .id();
        app.update();
        let changed = |app: &App| {
            let world = app.world();
            (
                world
                    .entity(still)
                    .get_ref::<Transform>()
                    .unwrap()
                    .last_changed(),
                world
                    .entity(object)
                    .get_ref::<Transform>()
                    .unwrap()
                    .last_changed(),
                world
                    .entity(object)
                    .get_ref::<DepthSort>()
                    .unwrap()
                    .last_changed(),
            )
        };
        let after_first = changed(&app);
        app.update();
        app.update();
        assert_eq!(changed(&app), after_first);
        assert_eq!(
            app.world().get::<Transform>(object).unwrap().translation.z,
            depth_z(-10.0, -49.0)
        );
    }

    #[derive(Component)]
    struct Resets;

    fn reset_children(mut children: Query<&mut Transform, With<Resets>>) {
        for mut transform in &mut children {
            *transform = Transform::from_xyz(3.0, -7.0, 0.0);
        }
    }

    #[test]
    fn a_child_next_to_its_parent_draws_on_its_side_and_never_passes_a_sprite_one_unit_higher_or_lower()
     {
        let mut app = App::new();
        app.add_plugins((TransformPlugin, DepthPlugin::default()));
        let sort = || DepthSort { feet_offset: 12.0 };
        let parent = app
            .world_mut()
            .spawn((sort(), Transform::from_xyz(200.0, -40.0, 0.0)))
            .id();
        let above = app
            .world_mut()
            .spawn((
                DrawNextToParent::Above,
                Transform::default(),
                ChildOf(parent),
            ))
            .id();
        let below = app
            .world_mut()
            .spawn((
                DrawNextToParent::Below,
                Transform::from_xyz(0.0, 16.0, 5.0),
                ChildOf(parent),
            ))
            .id();
        // Feet one unit lower (in front), one unit higher (behind), and level but far to the right (a tie).
        let lower = app
            .world_mut()
            .spawn((sort(), Transform::from_xyz(200.0, -41.0, 0.0)))
            .id();
        let higher = app
            .world_mut()
            .spawn((sort(), Transform::from_xyz(200.0, -39.0, 0.0)))
            .id();
        let tie = app
            .world_mut()
            .spawn((sort(), Transform::from_xyz(4200.0, -40.0, 0.0)))
            .id();
        app.update();
        let z = |entity| {
            app.world()
                .get::<GlobalTransform>(entity)
                .unwrap()
                .translation()
                .z
        };
        let parent_z = depth_z(200.0, -52.0);
        assert_eq!(z(parent), parent_z);
        assert_eq!(z(above), parent_z + CHILD_Z);
        assert_eq!(z(below), parent_z - CHILD_Z);
        assert!(z(higher) < z(below) && z(below) < z(parent));
        assert!(z(parent) < z(tie) && z(tie) < z(above) && z(above) < z(lower));
    }

    #[test]
    fn a_child_whose_transform_the_game_writes_is_put_back_next_to_its_parent_in_the_same_frame() {
        let mut app = App::new();
        app.add_plugins((TransformPlugin, DepthPlugin::default()))
            .add_systems(Update, reset_children);
        let parent = app
            .world_mut()
            .spawn((
                DepthSort { feet_offset: 4.0 },
                Transform::from_xyz(-30.0, 60.0, 0.0),
            ))
            .id();
        let child = app
            .world_mut()
            .spawn((
                DrawNextToParent::Above,
                Transform::default(),
                ChildOf(parent),
            ))
            .id();
        app.update();
        app.world_mut().entity_mut(child).insert(Resets);
        app.update();
        let drawn = app
            .world()
            .get::<GlobalTransform>(child)
            .unwrap()
            .translation();
        assert_eq!(
            drawn,
            Vec3::new(-27.0, 53.0, depth_z(-30.0, 56.0) + CHILD_Z)
        );
    }

    #[test]
    fn a_child_next_to_its_parent_with_no_parent_or_its_own_sort_is_reported() {
        assert_eq!(
            draw_next_to_parent_problem(true, true),
            Some(
                "has DrawNextToParent and DepthSort: the two fight over its z, remove DepthSort from the child"
            )
        );
        assert_eq!(
            draw_next_to_parent_problem(false, true),
            draw_next_to_parent_problem(true, true)
        );
        assert_eq!(
            draw_next_to_parent_problem(false, false),
            Some(
                "has DrawNextToParent but no parent, so its z is next to the world origin: spawn it as a child"
            )
        );
        assert_eq!(draw_next_to_parent_problem(true, false), None);
    }

    #[test]
    fn x_never_beats_a_difference_in_y() {
        // One unit of y lower is in front, even with 5000 units of x against it.
        assert!(depth_z(-5000.0, 49.0) > depth_z(5000.0, 50.0));
    }
}
