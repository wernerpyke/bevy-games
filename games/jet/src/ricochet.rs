//! The slime's ricochet (step 8; changed after the user's play test, 2026-12-01). A hit that does not kill launches the
//! enemy like a billiard ball: along the line from the hitter's centre through its own centre, faster than the player
//! (`balance.md` b8, b9). It bounces off trees, the house and the map edge, and stops after `RICOCHET_CELLS` of travel.
//! Then it walks to its target again. It passes through other enemies. While it flies its animation is paused and the
//! sprite spins like a ball; `Move_Damaged` starts when it stops. The steering leaves it alone while it flies
//! (`swarm.rs`), and it can be hit again once it has left the attack zone (b2).
//!
//! **Move to `game-kit` when a second game needs it** (`dev-docs/extensions/ROADMAP.md` gk006): first the pure core (`fly`,
//! `leading_points`, `ricochet_direction`), then a plugin if the second game wants one.

use std::f32::consts::TAU;

use bevy::prelude::*;
use bevy_aseprite_ultra::prelude::{AnimationRepeat, AseAnimation};
use game_kit::camera::CameraBounds;
use game_kit::collision::CollisionWorld;
use game_kit::hitbox::HitBox;
use game_kit::rng::GameRng;

use crate::camera::CELL_SIZE;
use crate::combat::{EnemyHurt, HitSet};
use crate::enemy::{Alive, Dead, EnemyKind, MOVE_DAMAGED};
use crate::swarm::{SwarmSet, Swarmer};

/// World units per second: faster than the player, so a slime cannot be followed while it flies (the user,
/// 2026-12-01; `balance.md` b8, b9).
pub const RICOCHET_SPEED: f32 = 40.0 * CELL_SIZE;
/// How far a ricochet carries the slime, bounces included, in cells (the user, 2026-12-01; b9).
pub const RICOCHET_CELLS: f32 = 20.0;
/// Turns per second of the spin while it flies.
const SPIN_TURNS: f32 = 3.0;
/// The longest move between two checks of the body, in world units, so a long frame cannot pass a tree.
const STEP: f32 = 4.0;
/// The body's sides are checked at points this far apart at most, in world units.
const SAMPLE: f32 = 8.0;
/// The checked points are this far inside the body, so a body flush against a wall is not yet blocked.
const INSET: f32 = 0.5;

/// The enemy flies along `direction` (a unit vector) for `left` more world units, spinning.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct Ricochet {
    pub direction: Vec2,
    left: f32,
    /// +1 turns anticlockwise, -1 clockwise: the way it rolls, from the launch direction.
    spin: f32,
}

impl Ricochet {
    fn launch(direction: Vec2) -> Self {
        Self {
            direction,
            left: RICOCHET_CELLS * CELL_SIZE,
            spin: if direction.x < 0.0 { 1.0 } else { -1.0 },
        }
    }

    /// Counts `moved` world units of the flight. True when the flight is over: the whole distance is flown, or the
    /// body could not move at all (wedged).
    fn travel(&mut self, moved: f32) -> bool {
        self.left -= moved;
        self.left <= 1e-3 || moved <= 0.0
    }
}

pub struct RicochetPlugin;

impl Plugin for RicochetPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (
                start_ricochet.after(HitSet).before(SwarmSet),
                (fly_ricochets, end_on_death).in_set(SwarmSet),
            )
                .in_set(crate::flow::GameplaySet),
        );
    }
}

/// The way a hit launches a body at `centre` from a hitter at `from`: straight away from the hitter, like a billiard
/// ball. `fallback` when the two centres are on the same point.
pub fn ricochet_direction(centre: Vec2, from: Vec2, fallback: Vec2) -> Vec2 {
    (centre - from).try_normalize().unwrap_or(fallback)
}

/// The points on the sides of `body` that face `direction`, at most `SAMPLE` apart and `INSET` inside it. Only these
/// can run into something, so a body that already touches a wall behind it can still fly away from it.
fn leading_points(body: Rect, direction: Vec2) -> Vec<Vec2> {
    let inner = body.inflate(-INSET);
    let centre = inner.center();
    let corners = [
        inner.min,
        Vec2::new(inner.max.x, inner.min.y),
        inner.max,
        Vec2::new(inner.min.x, inner.max.y),
    ];
    let mut points = Vec::new();
    for i in 0..4 {
        let (a, b) = (corners[i], corners[(i + 1) % 4]);
        let parts = (a.distance(b) / SAMPLE).ceil().max(1.0) as usize;
        for j in 0..parts {
            points.push(a.lerp(b, j as f32 / parts as f32));
        }
    }
    points.retain(|p| (*p - centre).dot(direction) > 1e-3);
    points
}

/// The result of one frame of flight.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Flight {
    at: Vec2,
    direction: Vec2,
    /// World units actually moved.
    moved: f32,
}

/// Moves a body of `half` size from `centre` up to `distance` along `direction`, in equal steps of at most `STEP`.
/// When a step would bring a leading point into a `blocked` area or out of `map`, the body bounces like a billiard
/// ball: the part of the direction that runs into the wall turns round (both parts in a corner), and the step goes
/// the new way. A step that is blocked both ways is not moved.
fn fly(
    centre: Vec2,
    half: Vec2,
    direction: Vec2,
    distance: f32,
    blocked: impl Fn(Vec2) -> bool,
    map: Rect,
) -> Flight {
    let hits = |at: Vec2, towards: Vec2| {
        leading_points(Rect::from_center_half_size(at, half), towards)
            .into_iter()
            .any(|p| blocked(p) || !map.contains(p))
    };
    let steps = (distance / STEP).ceil().max(1.0) as usize;
    let length = distance / steps as f32;
    let mut flight = Flight {
        at: centre,
        direction,
        moved: 0.0,
    };
    for _ in 0..steps {
        let d = flight.direction;
        if !hits(flight.at + d * length, d) {
            flight.at += d * length;
            flight.moved += length;
            continue;
        }
        let x_blocked = d.x != 0.0
            && hits(
                flight.at + Vec2::new(d.x * length, 0.0),
                Vec2::new(d.x.signum(), 0.0),
            );
        let y_blocked = d.y != 0.0
            && hits(
                flight.at + Vec2::new(0.0, d.y * length),
                Vec2::new(0.0, d.y.signum()),
            );
        flight.direction = match (x_blocked, y_blocked) {
            (true, false) => Vec2::new(-d.x, d.y),
            (false, true) => Vec2::new(d.x, -d.y),
            _ => -d,
        };
        let d = flight.direction;
        if !hits(flight.at + d * length, d) {
            flight.at += d * length;
            flight.moved += length;
        }
    }
    flight
}

/// A hit that did not kill launches a kind that ricochets: its animation pauses while it flies.
fn start_ricochet(
    mut commands: Commands,
    mut hurt: MessageReader<EnemyHurt>,
    mut enemies: Query<(&EnemyKind, &Transform, &mut AseAnimation), Alive>,
    mut rng: ResMut<GameRng>,
) {
    for message in hurt.read() {
        let Ok((kind, transform, mut ase)) = enemies.get_mut(message.enemy) else {
            continue;
        };
        if !kind.ricochets() {
            continue;
        }
        let centre = transform.translation.truncate();
        let fallback = Vec2::from_angle(rng.range(0.0, TAU));
        let direction = ricochet_direction(centre, message.from, fallback);
        ase.animation.pause();
        debug!(
            "ricochet: {kind:?} {:?} from {centre} along {direction}",
            message.enemy
        );
        commands
            .entity(message.enemy)
            .insert(Ricochet::launch(direction));
    }
}

/// What `fly_ricochets` changes on each flying enemy.
type Flying = (
    Entity,
    &'static mut Transform,
    &'static HitBox,
    &'static mut Ricochet,
    &'static mut Swarmer,
    &'static mut AseAnimation,
);

fn fly_ricochets(
    mut commands: Commands,
    time: Res<Time>,
    world: Res<CollisionWorld>,
    bounds: Option<Res<CameraBounds>>,
    mut enemies: Query<Flying, Alive>,
) {
    let map = bounds.map_or(
        Rect::from_corners(Vec2::splat(-f32::MAX), Vec2::splat(f32::MAX)),
        |b| b.0,
    );
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    for (entity, mut transform, hit_box, mut ricochet, mut swarmer, mut ase) in &mut enemies {
        let centre = transform.translation.truncate() + hit_box.offset;
        let flight = fly(
            centre,
            hit_box.half_size,
            ricochet.direction,
            (RICOCHET_SPEED * dt).min(ricochet.left),
            |p| world.is_blocked(p),
            map,
        );
        transform.translation.x = flight.at.x - hit_box.offset.x;
        transform.translation.y = flight.at.y - hit_box.offset.y;
        ricochet.direction = flight.direction;
        transform.rotate_z(ricochet.spin * SPIN_TURNS * TAU * dt);
        if ricochet.travel(flight.moved) {
            debug!("ricochet: {entity:?} stopped at {}", flight.at);
            transform.rotation = Quat::IDENTITY;
            ase.animation.play(MOVE_DAMAGED, AnimationRepeat::Loop);
            commands.entity(entity).remove::<Ricochet>();
            swarmer.restart();
        }
    }
}

/// An enemy that was killed while it flies.
type KilledInFlight = (With<Ricochet>, With<Dead>);

/// A slime killed while it flies stops spinning; `Die` already plays.
fn end_on_death(mut commands: Commands, mut dead: Query<(Entity, &mut Transform), KilledInFlight>) {
    for (entity, mut transform) in &mut dead {
        transform.rotation = Quat::IDENTITY;
        commands.entity(entity).remove::<Ricochet>();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn b9_a_ricocheting_slime_is_faster_than_the_player_and_flies_at_least_20_cells() {
        const { assert!(RICOCHET_SPEED > crate::player::SPEED) };
        const { assert!(RICOCHET_CELLS >= 20.0) };
    }

    #[test]
    fn a_ricochet_ends_after_its_whole_distance_or_when_the_body_cannot_move() {
        let mut ricochet = Ricochet::launch(Vec2::X);
        let full = RICOCHET_CELLS * CELL_SIZE;
        assert!(!ricochet.travel(full - 10.0));
        assert!(!ricochet.travel(9.0));
        assert!(ricochet.travel(1.0));
        let mut wedged = Ricochet::launch(Vec2::NEG_Y);
        assert!(wedged.travel(0.0));
    }

    #[test]
    fn it_spins_the_way_it_rolls() {
        assert_eq!(Ricochet::launch(Vec2::X).spin, -1.0);
        assert_eq!(Ricochet::launch(Vec2::new(-0.6, 0.8)).spin, 1.0);
    }

    #[test]
    fn the_launch_is_along_the_line_from_the_hitter_through_the_body() {
        let centre = Vec2::new(10.0, 20.0);
        for (from, expected) in [
            (Vec2::new(10.0, 0.0), Vec2::Y),
            (Vec2::new(30.0, 20.0), Vec2::NEG_X),
            (Vec2::new(7.0, 16.0), Vec2::new(0.6, 0.8)),
        ] {
            let direction = ricochet_direction(centre, from, Vec2::X);
            assert!(direction.distance(expected) < 1e-5, "{from}: {direction}");
        }
        assert_eq!(ricochet_direction(centre, centre, Vec2::NEG_Y), Vec2::NEG_Y);
    }

    #[test]
    fn only_the_sides_facing_the_flight_are_checked() {
        let body = Rect::new(0.0, 0.0, 16.0, 16.0);
        // Right: the right side only (x = 15.5), from the bottom corner to the top corner.
        let right = leading_points(body, Vec2::X);
        assert!(right.iter().all(|p| p.x == 15.5), "{right:?}");
        assert_eq!(right.len(), 3);
        // Down: the bottom side only.
        assert!(leading_points(body, Vec2::NEG_Y).iter().all(|p| p.y == 0.5));
        // Up and to the left: the top and the left sides, not the bottom right corner.
        let diagonal = leading_points(body, Vec2::new(-1.0, 1.0).normalize());
        assert!(
            diagonal.iter().all(|p| p.x == 0.5 || p.y == 15.5),
            "{diagonal:?}"
        );
        assert!(!diagonal.contains(&Vec2::new(15.5, 0.5)));
    }

    /// A wall: x from 100 up is blocked.
    fn wall(p: Vec2) -> bool {
        p.x > 100.0
    }

    fn open_map() -> Rect {
        Rect::new(-1000.0, -1000.0, 1000.0, 1000.0)
    }

    #[test]
    fn a_flight_straight_at_a_wall_bounces_straight_back_and_uses_the_whole_distance() {
        // A body 32 wide at x 0 flies right 200 in steps of 4: 21 steps to x 84 (its right side at 100), then the
        // step into the wall bounces, and the other 29 go left.
        let flight = fly(
            Vec2::ZERO,
            Vec2::splat(16.0),
            Vec2::X,
            200.0,
            wall,
            open_map(),
        );
        assert_eq!(flight.direction, Vec2::NEG_X);
        assert_eq!(flight.at, Vec2::new(-32.0, 0.0));
        assert_eq!(flight.moved, 200.0);
    }

    #[test]
    fn a_slanted_flight_into_a_wall_turns_round_only_the_part_into_the_wall() {
        // From x 80 up and to the right (0.6, 0.8), steps of 4: the first step reaches x 82.4, the second would put
        // the right side past the wall, so x turns round and y goes on.
        let flight = fly(
            Vec2::new(80.0, 0.0),
            Vec2::splat(16.0),
            Vec2::new(0.6, 0.8),
            40.0,
            wall,
            open_map(),
        );
        assert!(flight.direction.distance(Vec2::new(-0.6, 0.8)) < 1e-6);
        assert!(
            flight.at.distance(Vec2::new(60.8, 32.0)) < 1e-3,
            "{}",
            flight.at
        );
        assert!((flight.moved - 40.0).abs() < 1e-3);
    }

    #[test]
    fn a_flight_bounces_between_the_map_edges() {
        // A body 64 high in a map 200 high: its centre moves from -68 to 68. Down 500 from 0 in steps of 4: 17 steps
        // down, 34 up, 34 down, 34 up, and the last 6 down again, to 44.
        let map = Rect::new(-200.0, -100.0, 200.0, 100.0);
        let flight = fly(
            Vec2::ZERO,
            Vec2::splat(32.0),
            Vec2::NEG_Y,
            500.0,
            |_| false,
            map,
        );
        assert_eq!(flight.direction, Vec2::NEG_Y);
        assert!(
            flight.at.distance(Vec2::new(0.0, 44.0)) < 1e-3,
            "{}",
            flight.at
        );
    }

    #[test]
    fn in_a_corner_both_parts_turn_round() {
        // Walls at x > 100 and y > 100; the body at (82, 82) flies up and to the right into the corner.
        let corner = |p: Vec2| p.x > 100.0 || p.y > 100.0;
        let d = Vec2::new(1.0, 1.0).normalize();
        // One step only: a second step would bounce again and could hide a wrong first bounce.
        let flight = fly(
            Vec2::splat(82.0),
            Vec2::splat(16.0),
            d,
            4.0,
            corner,
            open_map(),
        );
        assert!(flight.direction.distance(-d) < 1e-6, "{}", flight.direction);
    }

    #[test]
    fn a_body_touching_a_wall_behind_it_flies_away_and_a_wedged_one_does_not_move() {
        let half = Vec2::splat(16.0);
        // The right side is 10 into the wall, more than one step.
        let start = Vec2::new(94.0, 0.0);
        let away = fly(start, half, Vec2::NEG_X, 20.0, wall, open_map());
        assert_eq!((away.at, away.moved), (Vec2::new(74.0, 0.0), 20.0));
        let wedged = fly(start, half, Vec2::X, 20.0, |_| true, open_map());
        assert_eq!((wedged.at, wedged.moved), (start, 0.0));
    }
}
