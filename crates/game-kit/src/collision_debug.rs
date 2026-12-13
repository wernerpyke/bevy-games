//! The collision debug overlay, drawn as sprites on the feature debug layers (`layers.rs`), not as gizmos, which
//! are always on top. It follows the F3 grid switch (`DebugSettings::show_grid`). It shows:
//! - yellow: every outline edge the actor collides with, with a tick on the blocked side
//! - cyan: the blocked area of every interior rock, which has no outline edge of its own
//! - white: the area of every `SolidBody` (`solid_body.rs`), round its feet, as grown for the walker
//! - green: the feet of every depth-sorted entity

use bevy::prelude::*;

use crate::collision::CollisionWorld;
use crate::debug::DebugSettings;
use crate::depth::DepthSort;
use crate::layers::{
    FEATURE_DEBUG_BODY_Z, FEATURE_DEBUG_FEET_Z, FEATURE_DEBUG_INTERIOR_Z, FEATURE_DEBUG_Z,
};
use crate::outline::{Edge, Orientation};
use crate::solid_body::SolidBody;

const OUTLINE_COLOR: Color = Color::srgb(1.0, 0.8, 0.1);
const INTERIOR_COLOR: Color = Color::srgb(0.2, 0.9, 1.0);
const BODY_COLOR: Color = Color::WHITE;
const FEET_COLOR: Color = Color::srgb(0.1, 1.0, 0.1);
/// Length of the ticks that point to the blocked side.
// Sizes in world units, tuned for a cell size of 64. `DebugSettings::scale` scales them to the game.
const TICK_LENGTH: f32 = 12.0;
/// Line thickness of the outline sprites, the same as the grid lines.
const LINE_THICKNESS: f32 = 2.0;
/// Side of the square that marks a pair of feet.
const FEET_MARKER_SIZE: f32 = 8.0;

/// The collision overlay. The draw order of its four sprite groups defaults to the kit layers (adr-x14).
pub struct CollisionDebugPlugin {
    /// Outline edges.
    pub outline_z: f32,
    /// Blocked areas of interior shapes.
    pub interior_z: f32,
    /// Solid bodies.
    pub body_z: f32,
    /// Feet markers.
    pub feet_z: f32,
}

impl Default for CollisionDebugPlugin {
    fn default() -> Self {
        CollisionDebugPlugin {
            outline_z: FEATURE_DEBUG_Z,
            interior_z: FEATURE_DEBUG_INTERIOR_Z,
            body_z: FEATURE_DEBUG_BODY_Z,
            feet_z: FEATURE_DEBUG_FEET_Z,
        }
    }
}

#[derive(Resource)]
struct OverlayLayers {
    outline_z: f32,
    interior_z: f32,
    body_z: f32,
    feet_z: f32,
}

impl Plugin for CollisionDebugPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(OverlayLayers {
            outline_z: self.outline_z,
            interior_z: self.interior_z,
            body_z: self.body_z,
            feet_z: self.feet_z,
        })
        .add_systems(Startup, spawn_overlay_root)
        .add_systems(
            Update,
            (
                draw_outline.run_if(resource_changed::<CollisionWorld>),
                add_feet_markers,
                move_feet_markers,
                add_body_outlines,
                move_body_outlines,
                show_overlay,
            )
                .chain(),
        );
    }
}

/// Parent of every overlay sprite, so they show and hide together.
#[derive(Component)]
struct OverlayRoot;

/// An outline or interior line. They are replaced when the collision world changes.
#[derive(Component)]
struct OutlineSprite;

/// A green square that follows the feet of `0`.
#[derive(Component)]
struct FeetMarker(Entity);

/// The border of the `SolidBody` of `0`, which follows its feet. Its four lines are children.
#[derive(Component)]
struct BodyOutline(Entity);

fn spawn_overlay_root(mut commands: Commands) {
    commands.spawn((OverlayRoot, Transform::default(), Visibility::default()));
}

/// Draws the outline of the collision world. Runs when it changes: after the blocked areas are registered at
/// startup, and after a map reload.
fn draw_outline(
    mut commands: Commands,
    old: Query<Entity, With<OutlineSprite>>,
    root: Single<Entity, With<OverlayRoot>>,
    world: Res<CollisionWorld>,
    layers: Res<OverlayLayers>,
    settings: Res<DebugSettings>,
) {
    let scale = settings.scale();
    let clusters = world.clusters();
    info!(
        "collision: {} clusters with {} outline edges",
        clusters.len(),
        clusters.iter().map(|c| c.edges.len()).sum::<usize>(),
    );
    for cluster in clusters {
        debug!(
            "collision: cluster of {} areas, bounds {:?}, {} edges",
            cluster.members.len(),
            cluster.bounds,
            cluster.edges.len()
        );
    }
    for entity in &old {
        commands.entity(entity).despawn();
    }
    commands.entity(*root).with_children(|parent| {
        for edge in clusters.iter().flat_map(|c| &c.edges) {
            for (centre, size) in edge_boxes(edge, scale) {
                parent.spawn((
                    OutlineSprite,
                    line(OUTLINE_COLOR, layers.outline_z, centre, size),
                ));
            }
        }
        for area in world.interior_areas() {
            for (centre, size) in rect_boxes(area, scale) {
                parent.spawn((
                    OutlineSprite,
                    line(INTERIOR_COLOR, layers.interior_z, centre, size),
                ));
            }
        }
    });
}

fn line(color: Color, z: f32, centre: Vec2, size: Vec2) -> (Sprite, Transform) {
    (
        Sprite::from_color(color, size),
        Transform::from_translation(centre.extend(z)),
    )
}

/// The boxes (centre and size) that draw an edge: the line, then the tick on its blocked side.
fn edge_boxes(edge: &Edge, scale: f32) -> [(Vec2, Vec2); 2] {
    let thickness = LINE_THICKNESS * scale;
    let tick = TICK_LENGTH * scale;
    let side = if edge.blocked_positive { 1.0 } else { -1.0 };
    let length = edge.to - edge.from;
    let middle = (edge.from + edge.to) / 2.0;
    match edge.orientation {
        Orientation::Vertical => [
            (Vec2::new(edge.at, middle), Vec2::new(thickness, length)),
            (
                Vec2::new(edge.at + side * tick / 2.0, middle),
                Vec2::new(tick, thickness),
            ),
        ],
        Orientation::Horizontal => [
            (Vec2::new(middle, edge.at), Vec2::new(length, thickness)),
            (
                Vec2::new(middle, edge.at + side * tick / 2.0),
                Vec2::new(thickness, tick),
            ),
        ],
    }
}

/// The four boxes (centre and size) that draw the border of a rectangle.
fn rect_boxes(rect: Rect, scale: f32) -> [(Vec2, Vec2); 4] {
    let thickness = LINE_THICKNESS * scale;
    let (centre, size) = (rect.center(), rect.size());
    [
        (
            Vec2::new(centre.x, rect.min.y),
            Vec2::new(size.x, thickness),
        ),
        (
            Vec2::new(centre.x, rect.max.y),
            Vec2::new(size.x, thickness),
        ),
        (
            Vec2::new(rect.min.x, centre.y),
            Vec2::new(thickness, size.y),
        ),
        (
            Vec2::new(rect.max.x, centre.y),
            Vec2::new(thickness, size.y),
        ),
    ]
}

fn add_feet_markers(
    mut commands: Commands,
    layers: Res<OverlayLayers>,
    settings: Res<DebugSettings>,
    new: Query<Entity, Added<DepthSort>>,
    root: Single<Entity, With<OverlayRoot>>,
) {
    for target in &new {
        commands.entity(*root).with_child((
            FeetMarker(target),
            Sprite::from_color(FEET_COLOR, Vec2::splat(FEET_MARKER_SIZE * settings.scale())),
            Transform::from_xyz(0.0, 0.0, layers.feet_z),
        ));
    }
}

fn move_feet_markers(
    mut commands: Commands,
    mut markers: Query<(Entity, &FeetMarker, &mut Transform)>,
    targets: Query<(&Transform, &DepthSort), Without<FeetMarker>>,
) {
    for (marker, FeetMarker(target), mut transform) in &mut markers {
        match targets.get(*target) {
            Ok((target, sort)) => {
                transform.translation.x = target.translation.x;
                transform.translation.y = sort.feet_y(target.translation.y);
            }
            Err(_) => commands.entity(marker).despawn(),
        }
    }
}

/// Draws the border of each new or changed body, in place of its old one.
fn add_body_outlines(
    mut commands: Commands,
    layers: Res<OverlayLayers>,
    settings: Res<DebugSettings>,
    bodies: Query<(Entity, &SolidBody), Changed<SolidBody>>,
    old: Query<(Entity, &BodyOutline)>,
    root: Single<Entity, With<OverlayRoot>>,
) {
    for (target, body) in &bodies {
        for (outline, BodyOutline(of)) in &old {
            if *of == target {
                commands.entity(outline).despawn();
            }
        }
        let boxes = rect_boxes(body.0, settings.scale());
        commands.entity(*root).with_children(|parent| {
            parent
                .spawn((
                    BodyOutline(target),
                    Transform::from_xyz(0.0, 0.0, layers.body_z),
                    Visibility::default(),
                ))
                .with_children(|lines| {
                    for (centre, size) in boxes {
                        lines.spawn(line(BODY_COLOR, 0.0, centre, size));
                    }
                });
        });
    }
}

/// Puts each body border at its body's feet, and removes it when the body or its entity goes.
fn move_body_outlines(
    mut commands: Commands,
    mut outlines: Query<(Entity, &BodyOutline, &mut Transform)>,
    targets: Query<(&Transform, &DepthSort, &SolidBody), Without<BodyOutline>>,
) {
    for (outline, BodyOutline(target), mut transform) in &mut outlines {
        match targets.get(*target) {
            Ok((target, sort, _)) => {
                let feet = sort.feet(target);
                transform.translation.x = feet.x;
                transform.translation.y = feet.y;
            }
            Err(_) => commands.entity(outline).despawn(),
        }
    }
}

fn show_overlay(
    settings: Res<DebugSettings>,
    mut root: Single<&mut Visibility, With<OverlayRoot>>,
) {
    let wanted = if settings.show_grid {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    if **root != wanted {
        **root = wanted;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_edge_is_drawn_as_a_line_and_a_tick_on_its_blocked_side() {
        let edge = |orientation, blocked_positive| Edge {
            orientation,
            at: 10.0,
            from: 20.0,
            to: 60.0,
            blocked_positive,
            from_concave: false,
            to_concave: false,
        };
        let [line, tick] = edge_boxes(&edge(Orientation::Vertical, true), 1.0);
        assert_eq!(
            line,
            (Vec2::new(10.0, 40.0), Vec2::new(LINE_THICKNESS, 40.0))
        );
        assert_eq!(tick.0, Vec2::new(10.0 + TICK_LENGTH / 2.0, 40.0));
        let [_, tick] = edge_boxes(&edge(Orientation::Vertical, false), 1.0);
        assert_eq!(tick.0, Vec2::new(10.0 - TICK_LENGTH / 2.0, 40.0));
        let [line, tick] = edge_boxes(&edge(Orientation::Horizontal, true), 1.0);
        assert_eq!(
            line,
            (Vec2::new(40.0, 10.0), Vec2::new(40.0, LINE_THICKNESS))
        );
        assert_eq!(tick.0, Vec2::new(40.0, 10.0 + TICK_LENGTH / 2.0));
        let [_, tick] = edge_boxes(&edge(Orientation::Horizontal, false), 1.0);
        assert_eq!(tick.0, Vec2::new(40.0, 10.0 - TICK_LENGTH / 2.0));
    }

    #[test]
    fn the_sizes_scale_with_the_cell_size() {
        let edge = Edge {
            orientation: Orientation::Vertical,
            at: 10.0,
            from: 20.0,
            to: 60.0,
            blocked_positive: true,
            from_concave: false,
            to_concave: false,
        };
        let [line, tick] = edge_boxes(&edge, 0.25);
        assert_eq!(line.1, Vec2::new(LINE_THICKNESS / 4.0, 40.0));
        assert_eq!(tick.1, Vec2::new(TICK_LENGTH / 4.0, LINE_THICKNESS / 4.0));
    }

    #[test]
    fn a_rectangle_is_drawn_as_four_lines_on_its_border() {
        let boxes = rect_boxes(Rect::new(0.0, 10.0, 40.0, 30.0), 1.0);
        assert!(boxes.contains(&(Vec2::new(20.0, 10.0), Vec2::new(40.0, LINE_THICKNESS))));
        assert!(boxes.contains(&(Vec2::new(20.0, 30.0), Vec2::new(40.0, LINE_THICKNESS))));
        assert!(boxes.contains(&(Vec2::new(0.0, 20.0), Vec2::new(LINE_THICKNESS, 20.0))));
        assert!(boxes.contains(&(Vec2::new(40.0, 20.0), Vec2::new(LINE_THICKNESS, 20.0))));
    }

    const OUTLINE_Z: f32 = 1.0;
    const INTERIOR_Z: f32 = 2.0;
    const BODY_Z: f32 = 2.5;
    const FEET_Z: f32 = 3.0;

    fn overlay_app() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<CollisionWorld>()
            .insert_resource(DebugSettings {
                cell_size: 64.0,
                grid_color: Color::WHITE,
                grid_origin: crate::debug::GridOrigin::Center,
                target_name: "t",
                grid_z: 0.0,
                hud_z_index: 0,
                rows_from_top: None,
                show_grid: true,
                show_info: true,
            })
            .add_plugins(CollisionDebugPlugin {
                outline_z: OUTLINE_Z,
                interior_z: INTERIOR_Z,
                body_z: BODY_Z,
                feet_z: FEET_Z,
            });
        app.update();
        app
    }

    /// The colour and draw order of every outline sprite.
    fn outline_sprites(app: &mut App) -> Vec<(Color, f32)> {
        let world = app.world_mut();
        world
            .query_filtered::<(&Sprite, &Transform), With<OutlineSprite>>()
            .iter(world)
            .map(|(sprite, t)| (sprite.color, t.translation.z))
            .collect()
    }

    fn markers(app: &mut App) -> Vec<Vec3> {
        let world = app.world_mut();
        world
            .query_filtered::<&Transform, With<FeetMarker>>()
            .iter(world)
            .map(|t| t.translation)
            .collect()
    }

    #[test]
    fn the_outline_and_the_interior_areas_are_drawn_and_replaced_when_the_world_changes() {
        let mut app = overlay_app();
        // A block of 3 by 3 cells: the centre cell touches no empty space.
        let cells: Vec<Rect> = (0..9)
            .map(|i| {
                let min = Vec2::new((i % 3) as f32, (i / 3) as f32) * 64.0;
                Rect::from_corners(min, min + 64.0)
            })
            .collect();
        let mut world = app.world_mut().resource_mut::<CollisionWorld>();
        world.add_blocked(&cells);
        let edges = world.edges().len();
        assert_eq!(world.interior_areas().count(), 1);
        app.update();
        let sprites = outline_sprites(&mut app);
        let outline = sprites
            .iter()
            .filter(|s| **s == (OUTLINE_COLOR, OUTLINE_Z))
            .count();
        let interior = sprites
            .iter()
            .filter(|s| **s == (INTERIOR_COLOR, INTERIOR_Z))
            .count();
        assert_eq!(
            (outline, interior, sprites.len()),
            (2 * edges, 4, 2 * edges + 4)
        );

        let mut world = app.world_mut().resource_mut::<CollisionWorld>();
        world.clear();
        world.add_blocked(&[Rect::new(0.0, 0.0, 64.0, 64.0)]);
        app.update();
        assert_eq!(
            outline_sprites(&mut app),
            vec![(OUTLINE_COLOR, OUTLINE_Z); 8]
        );
    }

    #[test]
    fn a_feet_marker_follows_the_feet_and_goes_with_its_entity() {
        let mut app = overlay_app();
        let target = app
            .world_mut()
            .spawn((
                Transform::from_xyz(30.0, 50.0, 0.0),
                DepthSort { feet_offset: 10.0 },
            ))
            .id();
        app.update();
        assert_eq!(markers(&mut app), [Vec3::new(30.0, 40.0, FEET_Z)]);
        app.world_mut()
            .get_mut::<Transform>(target)
            .unwrap()
            .translation = Vec3::new(-20.0, 5.0, 0.0);
        app.update();
        assert_eq!(markers(&mut app), [Vec3::new(-20.0, -5.0, FEET_Z)]);
        app.world_mut().despawn(target);
        app.update();
        assert_eq!(markers(&mut app), []);
    }

    /// Every line of every body border: its world centre (z included), size and colour, sorted.
    fn body_lines(app: &mut App) -> Vec<(Vec3, Vec2, Color)> {
        let world = app.world_mut();
        let outlines: Vec<(Vec3, Vec<Entity>)> = world
            .query_filtered::<(&Transform, &Children), With<BodyOutline>>()
            .iter(world)
            .map(|(t, children)| (t.translation, children.to_vec()))
            .collect();
        let mut lines = Vec::new();
        for (at, children) in outlines {
            for child in children {
                let (sprite, t) = world
                    .query::<(&Sprite, &Transform)>()
                    .get(world, child)
                    .unwrap();
                lines.push((
                    at + t.translation,
                    sprite.custom_size.unwrap(),
                    sprite.color,
                ));
            }
        }
        sorted(lines)
    }

    fn sorted(mut lines: Vec<(Vec3, Vec2, Color)>) -> Vec<(Vec3, Vec2, Color)> {
        lines.sort_by(|a, b| {
            (a.0.x, a.0.y, a.1.x)
                .partial_cmp(&(b.0.x, b.0.y, b.1.x))
                .unwrap()
        });
        lines
    }

    /// The four lines of a body border round `area`, in world units, sorted as `body_lines`.
    fn border(area: Rect) -> Vec<(Vec3, Vec2, Color)> {
        sorted(
            rect_boxes(area, 1.0)
                .into_iter()
                .map(|(centre, size)| (centre.extend(BODY_Z), size, BODY_COLOR))
                .collect(),
        )
    }

    #[test]
    fn a_body_border_follows_the_feet_is_redrawn_when_the_body_changes_and_goes_with_the_body() {
        let mut app = overlay_app();
        let target = app
            .world_mut()
            .spawn((
                SolidBody(Rect::new(-20.0, -4.0, 20.0, 12.0)),
                DepthSort { feet_offset: 10.0 },
                Transform::from_xyz(30.0, 50.0, 0.0),
            ))
            .id();
        app.update();
        // The feet are at (30, 40).
        assert_eq!(
            body_lines(&mut app),
            border(Rect::new(10.0, 36.0, 50.0, 52.0))
        );

        app.world_mut()
            .get_mut::<Transform>(target)
            .unwrap()
            .translation = Vec3::new(-100.0, 7.0, 0.0);
        app.update();
        assert_eq!(
            body_lines(&mut app),
            border(Rect::new(-120.0, -7.0, -80.0, 9.0))
        );

        app.world_mut().get_mut::<SolidBody>(target).unwrap().0 = Rect::new(-6.0, -2.0, 6.0, 2.0);
        app.update();
        assert_eq!(
            body_lines(&mut app),
            border(Rect::new(-106.0, -5.0, -94.0, -1.0))
        );

        app.world_mut().entity_mut(target).remove::<SolidBody>();
        app.update();
        assert_eq!(body_lines(&mut app), []);

        let other = app
            .world_mut()
            .spawn((
                SolidBody(Rect::new(-1.0, -1.0, 1.0, 1.0)),
                Transform::default(),
            ))
            .id();
        app.update();
        assert_eq!(
            body_lines(&mut app),
            border(Rect::new(-1.0, -1.0, 1.0, 1.0))
        );
        app.world_mut().despawn(other);
        app.update();
        assert_eq!(body_lines(&mut app), []);
    }

    #[test]
    fn the_overlay_follows_the_grid_switch() {
        let mut app = overlay_app();
        let visibility = |app: &mut App| {
            let world = app.world_mut();
            *world
                .query_filtered::<&Visibility, With<OverlayRoot>>()
                .single(world)
                .unwrap()
        };
        assert_eq!(visibility(&mut app), Visibility::Inherited);
        app.world_mut().resource_mut::<DebugSettings>().show_grid = false;
        app.update();
        assert_eq!(visibility(&mut app), Visibility::Hidden);
        app.world_mut().resource_mut::<DebugSettings>().show_grid = true;
        app.update();
        assert_eq!(visibility(&mut app), Visibility::Inherited);
    }
}
