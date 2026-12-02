//! The star burst (step 8, the user 2026-12-01). A collected star pickup makes the house launch `HouseStats::stars`
//! stars outward in a circle, evenly spaced from a random start angle, at the player's speed. Each star is a kit
//! projectile (`projectiles.md`) and shows one random still frame of `pickup_star.aseprite`. A star that hits an enemy
//! gives the same hit as the player (`balance.md` b3) and is gone; one that hits a tree or the map edge is gone. A star
//! kill counts in the HUD but gives no heal charge (b5).

use std::f32::consts::TAU;

use bevy::prelude::*;
use game_kit::animation::{RandomStaticFrame, all_frames_sprite};
use game_kit::map_transition::OnCurrentMap;
use game_kit::projectile::{HitCause, Projectile, ProjectileHit, ProjectileSet, ProjectileTarget};
use game_kit::rng::GameRng;

use crate::camera::CELL_SIZE;
use crate::combat::{EnemyHit, HitSet, Hitter};
use crate::enemy::Dead;
use crate::house::blocked_area;
use crate::map::HouseCell;
use crate::pickup::{PickupCollected, PickupKind};
use crate::player::SPEED;

/// Stars per burst at the start; a later power-up raises it (the user, 2026-12-01; 16 for more reliable hits, 2026-12-02).
const START_STARS: u32 = 16;
/// The art: each star shows one frame of it.
const ART: &str = "art/pickup_star.aseprite";

/// The house's values that power-ups change.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct HouseStats {
    /// Stars in one burst.
    pub stars: u32,
}

impl Default for HouseStats {
    fn default() -> Self {
        Self { stars: START_STARS }
    }
}

/// A star of the burst. Spawned during play, so the kit removes it with its map (F1, a restart).
#[derive(Component)]
#[require(OnCurrentMap)]
pub struct Star;

pub struct StarsPlugin;

impl Plugin for StarsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<HouseStats>()
            .add_observer(no_target_when_dead)
            .add_systems(
                Update,
                (
                    launch_stars.in_set(crate::flow::GameplaySet),
                    star_hits.after(ProjectileSet).before(HitSet),
                ),
            );
    }
}

/// The new run's house values. Called with the other counts from the map's `load` hook.
pub fn reset(world: &mut World) {
    world.insert_resource(HouseStats::default());
}

/// The directions of a burst of `count` stars: evenly round the circle, the first at `start` radians.
fn burst_directions(count: u32, start: f32) -> Vec<Vec2> {
    (0..count)
        .map(|i| Vec2::from_angle(start + TAU * i as f32 / count as f32))
        .collect()
}

/// A collected star pickup launches a burst from the middle of the house's solid rows.
fn launch_stars(
    mut commands: Commands,
    mut collected: MessageReader<PickupCollected>,
    server: Res<AssetServer>,
    stats: Res<HouseStats>,
    house: Option<Res<HouseCell>>,
    mut rng: ResMut<GameRng>,
) {
    for message in collected.read() {
        if message.kind != PickupKind::Star {
            continue;
        }
        let Some(house) = house.as_ref() else {
            continue;
        };
        let body = blocked_area(house.0, CELL_SIZE);
        let directions = burst_directions(stats.stars, rng.range(0.0, TAU));
        info!(
            "stars: a burst of {} from {}",
            directions.len(),
            body.center()
        );
        for direction in directions {
            commands.spawn((
                Star,
                // Out through the house's own walls; every other blocked area stops it.
                Projectile::new(direction, SPEED).ignoring(body),
                Transform::from_translation(body.center().extend(0.0)),
                Visibility::default(),
                children![(
                    all_frames_sprite(&server, ART),
                    RandomStaticFrame {
                        seed: rng.next_u64(),
                    },
                    Transform::default(),
                )],
            ));
        }
    }
}

/// A star that reached an enemy hits it, from the star's point, as the player's zone would.
fn star_hits(
    mut hits: MessageReader<ProjectileHit>,
    stars: Query<(), With<Star>>,
    mut enemy_hits: MessageWriter<EnemyHit>,
) {
    for hit in hits.read() {
        if let (HitCause::Target(enemy), true) = (hit.cause, stars.contains(hit.projectile)) {
            debug!("stars: a star hit {enemy:?} at {}", hit.position);
            enemy_hits.write(EnemyHit {
                enemy,
                from: hit.position,
                by: Hitter::Star,
            });
        }
    }
}

/// A dead enemy is no longer a target, so a star is not used up on one that is dying.
fn no_target_when_dead(add: On<Add<Dead>>, mut commands: Commands) {
    commands.entity(add.entity).try_remove::<ProjectileTarget>();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_burst_is_spread_evenly_round_the_circle_from_its_start_angle() {
        let directions = burst_directions(4, 0.5);
        assert_eq!(directions.len(), 4);
        for (i, direction) in directions.iter().enumerate() {
            let expected = Vec2::from_angle(0.5 + TAU / 4.0 * i as f32);
            assert!(direction.distance(expected) < 1e-6, "{i}: {direction}");
        }
        assert_eq!(burst_directions(START_STARS, 0.0).len(), 16);
        // Any count: 7 stars are a seventh of a turn apart.
        let seven = burst_directions(7, 1.0);
        assert!((seven[0].angle_to(seven[1]) - TAU / 7.0).abs() < 1e-5);
    }

    /// `star_hits` on its own, with one star and one other projectile.
    fn hit_app() -> (App, Entity, Entity) {
        let mut app = App::new();
        app.add_message::<ProjectileHit>()
            .add_message::<EnemyHit>()
            .add_systems(Update, star_hits);
        let star = app.world_mut().spawn(Star).id();
        let other = app.world_mut().spawn_empty().id();
        (app, star, other)
    }

    #[test]
    fn b3_a_star_that_reaches_an_enemy_hits_it_as_the_player_would() {
        let (mut app, star, other) = hit_app();
        let enemy = app.world_mut().spawn_empty().id();
        for (projectile, cause) in [
            (star, HitCause::Target(enemy)),
            (other, HitCause::Target(enemy)),
            (star, HitCause::Blocked),
            (star, HitCause::MapEdge),
        ] {
            app.world_mut().write_message(ProjectileHit {
                projectile,
                position: Vec2::new(12.0, -7.0),
                cause,
            });
        }
        app.update();
        let hits: Vec<EnemyHit> = app
            .world_mut()
            .resource_mut::<Messages<EnemyHit>>()
            .drain()
            .collect();
        assert_eq!(hits.len(), 1, "only the star that reached an enemy");
        assert_eq!(
            (hits[0].enemy, hits[0].from, hits[0].by),
            (enemy, Vec2::new(12.0, -7.0), Hitter::Star)
        );
    }

    #[test]
    fn a_dead_enemy_is_no_longer_a_target() {
        let mut app = App::new();
        app.add_observer(no_target_when_dead);
        let enemy = app.world_mut().spawn(ProjectileTarget).id();
        let alive = app.world_mut().spawn(ProjectileTarget).id();
        app.world_mut().entity_mut(enemy).insert(Dead);
        app.update();
        assert!(app.world().get::<ProjectileTarget>(enemy).is_none());
        assert!(app.world().get::<ProjectileTarget>(alive).is_some());
    }
}
