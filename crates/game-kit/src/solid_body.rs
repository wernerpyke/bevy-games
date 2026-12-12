//! Solid bodies that move: a character the player cannot walk through (`dev-docs/extensions/collision.md`, "Moving
//! solid bodies", adr-x68).
//!
//! - A body gets `SolidBody(rect)`: the area round its feet that another feet point may not enter, grown by the
//!   walker's half width like a `Blocker` (`collision::grow_sideways`). It needs `DepthSort` for its feet.
//! - Each frame `collect_bodies` (in `SolidBodySet`, before `FollowSet`) puts the edges of the collision world and the
//!   four edges of each body into `SolidBodies`. The `CollisionWorld` and the nav grid do not change, so a body costs
//!   no rebuild.
//! - A walker passes `SolidBodies::edges` to `move_feet` in place of `CollisionWorld::edges`, in a system after
//!   `SolidBodySet`. The kit `Mover` does this, and skips its own body (`edges_except`).
//! - A path is searched without the bodies. A mover that a body stops is stalled and searches again.
//! - A body that moves onto a walker leaves the walker inside it: the walker can walk out but not further in.

use bevy::prelude::*;

use crate::collision::CollisionWorld;
use crate::depth::DepthSort;
use crate::outline::{Edge, Orientation};

/// The area round the feet that other feet may not enter, relative to the feet. Grow it by the walker's half width.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
#[require(DepthSort)]
pub struct SolidBody(pub Rect);

/// `collect_bodies` runs in this set, before `FollowSet`. A walker that reads `SolidBodies` runs after it.
#[derive(SystemSet, Debug, Hash, PartialEq, Eq, Clone)]
pub struct SolidBodySet;

/// The edges of the collision world and of every `SolidBody`, as they were when `collect_bodies` ran this frame.
#[derive(Resource, Default)]
pub struct SolidBodies {
    edges: Vec<Edge>,
    /// Where the world edges end in `edges`, then four edges per body in the order of `bodies`.
    world_edges: usize,
    bodies: Vec<Entity>,
}

impl SolidBodies {
    /// Every edge: the world and all bodies.
    pub fn edges(&self) -> &[Edge] {
        &self.edges
    }

    /// Every edge except the four of `entity`'s own body, written into `out` (cleared first). An entity without a
    /// body gets every edge.
    pub fn edges_except(&self, entity: Entity, out: &mut Vec<Edge>) {
        out.clear();
        match self.bodies.iter().position(|&body| body == entity) {
            Some(index) => {
                let own = self.world_edges + index * 4;
                out.extend_from_slice(&self.edges[..own]);
                out.extend_from_slice(&self.edges[own + 4..]);
            }
            None => out.extend_from_slice(&self.edges),
        }
    }

    /// True when `entity` has a body in this frame's list.
    pub fn has_body(&self, entity: Entity) -> bool {
        self.bodies.contains(&entity)
    }
}

/// The four edges of a lone rectangle, blocked on the inside. Its corners are convex, so a feet point on the line
/// of a side can walk past a corner, as at the corner of a cluster.
pub fn rect_edges(area: Rect) -> [Edge; 4] {
    let edge = |orientation, at, from, to, blocked_positive| Edge {
        orientation,
        at,
        from,
        to,
        blocked_positive,
        from_concave: false,
        to_concave: false,
    };
    [
        edge(
            Orientation::Vertical,
            area.min.x,
            area.min.y,
            area.max.y,
            true,
        ),
        edge(
            Orientation::Vertical,
            area.max.x,
            area.min.y,
            area.max.y,
            false,
        ),
        edge(
            Orientation::Horizontal,
            area.min.y,
            area.min.x,
            area.max.x,
            true,
        ),
        edge(
            Orientation::Horizontal,
            area.max.y,
            area.min.x,
            area.max.x,
            false,
        ),
    ]
}

/// Fills `SolidBodies` from the collision world and the bodies where they stand now.
pub fn collect_bodies(
    world: Res<CollisionWorld>,
    bodies: Query<(Entity, &SolidBody, &Transform, &DepthSort)>,
    mut solid: ResMut<SolidBodies>,
) {
    let solid = &mut *solid;
    solid.edges.clear();
    solid.bodies.clear();
    solid.edges.extend_from_slice(world.edges());
    solid.world_edges = solid.edges.len();
    for (entity, body, transform, sort) in &bodies {
        let feet = sort.feet(transform);
        let area = Rect::from_corners(body.0.min + feet, body.0.max + feet);
        solid.edges.extend_from_slice(&rect_edges(area));
        solid.bodies.push(entity);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::collision::resolve;

    fn body() -> Rect {
        Rect::new(40.0, 30.0, 70.0, 42.0)
    }

    #[test]
    fn a_body_stops_a_move_into_it_from_each_side_at_that_side() {
        let edges = rect_edges(body());
        let cases = [
            (
                "from the left",
                Vec2::new(20.0, 36.0),
                Vec2::new(60.0, 36.0),
                Vec2::new(40.0, 36.0),
            ),
            (
                "from the right",
                Vec2::new(90.0, 36.0),
                Vec2::new(50.0, 36.0),
                Vec2::new(70.0, 36.0),
            ),
            (
                "from below",
                Vec2::new(55.0, 10.0),
                Vec2::new(55.0, 35.0),
                Vec2::new(55.0, 30.0),
            ),
            (
                "from above",
                Vec2::new(55.0, 60.0),
                Vec2::new(55.0, 38.0),
                Vec2::new(55.0, 42.0),
            ),
        ];
        for (name, from, to, stop) in cases {
            assert_eq!(resolve(from, to, &edges).feet, stop, "{name}");
        }
    }

    #[test]
    fn feet_inside_a_body_walk_out_on_every_side() {
        let edges = rect_edges(body());
        let inside = Vec2::new(55.0, 36.0);
        for to in [
            Vec2::new(20.0, 36.0),
            Vec2::new(90.0, 36.0),
            Vec2::new(55.0, 10.0),
            Vec2::new(55.0, 60.0),
        ] {
            assert_eq!(resolve(inside, to, &edges).feet, to);
        }
    }

    fn app() -> App {
        let mut app = App::new();
        let mut world = CollisionWorld::default();
        world.add_blocked(&[Rect::new(0.0, 0.0, 10.0, 10.0)]);
        app.insert_resource(world)
            .init_resource::<SolidBodies>()
            .add_systems(Update, collect_bodies);
        app
    }

    #[test]
    fn the_edges_follow_the_body_and_keep_the_world_edges() {
        let mut app = app();
        let entity = app
            .world_mut()
            .spawn((
                SolidBody(Rect::new(-5.0, -2.0, 5.0, 3.0)),
                Transform::from_xyz(100.0, 58.0, 0.0),
                DepthSort { feet_offset: 8.0 },
            ))
            .id();
        app.update();
        let world_edges = app.world().resource::<CollisionWorld>().edges().to_vec();
        let solid = app.world().resource::<SolidBodies>();
        assert_eq!(solid.edges()[..world_edges.len()], world_edges[..]);
        assert_eq!(
            solid.edges()[world_edges.len()..],
            rect_edges(Rect::new(95.0, 48.0, 105.0, 53.0))[..]
        );

        app.world_mut()
            .get_mut::<Transform>(entity)
            .unwrap()
            .translation
            .x = 130.0;
        app.update();
        let solid = app.world().resource::<SolidBodies>();
        assert_eq!(
            solid.edges()[world_edges.len()..],
            rect_edges(Rect::new(125.0, 48.0, 135.0, 53.0))[..]
        );
    }

    #[test]
    fn edges_except_drops_only_the_own_body_in_any_place_of_the_list() {
        let mut app = app();
        let areas = [
            Rect::new(-1.0, -1.0, 1.0, 1.0),
            Rect::new(-2.0, -2.0, 2.0, 2.0),
            Rect::new(-3.0, -3.0, 3.0, 3.0),
        ];
        let entities: Vec<Entity> = areas
            .iter()
            .enumerate()
            .map(|(i, &area)| {
                app.world_mut()
                    .spawn((
                        SolidBody(area),
                        Transform::from_xyz(50.0 * i as f32, 0.0, 0.0),
                    ))
                    .id()
            })
            .collect();
        let without_body = app.world_mut().spawn_empty().id();
        app.update();
        let solid = app.world().resource::<SolidBodies>();
        let all = solid.edges().to_vec();
        let mut out = vec![];
        for (i, &entity) in entities.iter().enumerate() {
            let at = Vec2::new(50.0 * i as f32, 0.0);
            let own = rect_edges(Rect::from_corners(areas[i].min + at, areas[i].max + at));
            let others: Vec<Edge> = all.iter().filter(|e| !own.contains(e)).copied().collect();
            assert_eq!(others.len(), all.len() - 4);
            solid.edges_except(entity, &mut out);
            assert_eq!(out, others);
        }
        solid.edges_except(without_body, &mut out);
        assert_eq!(out, all);
        assert!(solid.has_body(entities[1]) && !solid.has_body(without_body));
    }
}
