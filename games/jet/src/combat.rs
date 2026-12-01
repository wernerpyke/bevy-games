//! Combat (`SPEC.md` section 7). The moving player is the weapon: every live enemy in the attack zone is hit, once
//! per sweep. Each hit takes 1 HP (`EnemyHp`); the last one kills. A player kill gives a heal charge for 2 s, and the
//! player spends it by running into the damaged house. Rules: `docs/balance.md`.

use bevy::prelude::*;
use bevy_aseprite_ultra::prelude::{AnimationRepeat, AseAnimation};
use game_kit::animation::tag_sprite;
use game_kit::depth::DrawNextToParent;
use game_kit::hitbox::{HitBox, overlaps};
use game_kit::movement::Stunned;

use crate::camera::CELL_SIZE;
use crate::enemy::{Alive, DIE, Dead, EnemyHp, EnemyKind, EnemySet, HitOutcome};
use crate::house::{HealHouse, House, HouseDamage};
use crate::input::Dir;
use crate::player::{BlockedBy, Player, PlayerBlocked, PlayerSet, PlayerStats, Travel};

/// The attack zone is this many cells across the direction of travel (times `PlayerStats::attack_width_scale`), and
/// one cell deep, one cell ahead of the player's centre: where the shockwave is drawn.
const ZONE_WIDTH_CELLS: f32 = 3.0;
const ZONE_DEPTH_CELLS: f32 = 1.0;
/// How long a kill's heal charge lasts. Each kill starts it again.
const CHARGE_SECONDS: f32 = 2.0;

const PLAYER_ART: &str = "art/player.aseprite";
const CHARGED: &str = "Charged";

/// Kills since the start, for the HUD (step 6 of the port).
#[derive(Resource, Default, Debug)]
pub struct Kills(pub u32);

/// Who hit an enemy. A player kill gives the heal charge, a star kill does not (`balance.md` b5).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hitter {
    Player,
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "the star burst comes in step 8 part 5")
    )]
    Star,
}

/// One hit on `enemy` by `by`, whose centre was at `from`. `apply_hits` takes 1 HP for each.
#[derive(Message, Clone, Copy, Debug)]
pub struct EnemyHit {
    pub enemy: Entity,
    pub from: Vec2,
    pub by: Hitter,
}

/// A hit that did not kill: `from` is the hitter's centre, for the enemy's reaction.
#[derive(Message, Clone, Copy, Debug)]
pub struct EnemyHurt {
    pub enemy: Entity,
    pub from: Vec2,
}

/// An enemy was killed at `at` (its centre) by `by`.
#[derive(Message, Clone, Copy, Debug)]
pub struct EnemyKilled {
    pub at: Vec2,
    pub by: Hitter,
}

/// The enemy was hit by the attack zone and has not left it since, so the zone does not hit it again (`balance.md`
/// b2: one sweep never gives two hits).
#[derive(Component)]
struct InZone;

/// The hit systems: hits are sent before it and read in it. Stars send theirs before it too.
#[derive(SystemSet, Debug, Hash, PartialEq, Eq, Clone)]
pub struct HitSet;

/// The player holds a heal charge for `left` more seconds.
#[derive(Component, Debug, PartialEq)]
pub struct HealCharge {
    left: f32,
}

impl HealCharge {
    fn full() -> Self {
        HealCharge {
            left: CHARGE_SECONDS,
        }
    }

    /// Counts down `seconds`. False when the charge has run out.
    fn tick(&mut self, seconds: f32) -> bool {
        self.left -= seconds;
        self.left > 0.0
    }
}

/// The sprite over the player while a heal is charged.
#[derive(Component)]
struct ChargedOverlay;

/// The heal charge's sprite and the player's heal happened: `at` is the player's centre.
#[derive(Message, Clone, Copy, Debug)]
pub struct PlayerHealed {
    pub at: Vec2,
}

pub struct CombatPlugin;

impl Plugin for CombatPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Kills>()
            .add_message::<EnemyHit>()
            .add_message::<EnemyHurt>()
            .add_message::<EnemyKilled>()
            .add_message::<PlayerHealed>()
            .configure_sets(
                Update,
                HitSet
                    .in_set(crate::flow::GameplaySet)
                    .after(PlayerSet)
                    .before(EnemySet),
            )
            .add_systems(
                Update,
                (
                    hit_in_zone,
                    apply_hits,
                    charge_on_kill,
                    heal_at_house,
                    run_down_charge,
                )
                    .chain()
                    .in_set(HitSet),
            )
            .add_systems(Update, (show_charge, hide_charge).after(run_down_charge));
    }
}

/// The attack zone at one position of the player's centre.
fn zone_at(centre: Vec2, dir: Dir, cell: f32, width_scale: f32) -> Rect {
    let d = dir.vec();
    let across = Vec2::new(d.y.abs(), d.x.abs());
    let half = (across * ZONE_WIDTH_CELLS * width_scale + d.abs() * ZONE_DEPTH_CELLS) * cell / 2.0;
    Rect::from_center_half_size(centre + d * cell, half)
}

/// The area the attack zone swept this frame, as the player's centre went from `from` to `to` going `dir`. A long
/// frame cannot carry an enemy through the zone unhit.
fn swept_zone(from: Vec2, to: Vec2, dir: Dir, cell: f32, width_scale: f32) -> Rect {
    zone_at(from, dir, cell, width_scale).union(zone_at(to, dir, cell, width_scale))
}

/// Every live enemy in the zone the moving player swept this frame is hit, unless the zone hit it before and it has
/// not left the zone since. An enemy outside the zone (or a still player, who has no zone) can be hit again.
fn hit_in_zone(
    mut commands: Commands,
    stats: Res<PlayerStats>,
    players: Query<&Travel, With<Player>>,
    enemies: Query<(Entity, &Transform, &HitBox, Has<InZone>), Alive>,
    mut hits: MessageWriter<EnemyHit>,
) {
    let zone = players.iter().find_map(|travel| travel.0).map(|stroke| {
        let zone = swept_zone(
            stroke.from,
            stroke.to,
            stroke.dir,
            CELL_SIZE,
            stats.attack_width_scale,
        );
        (zone, stroke.to)
    });
    for (enemy, transform, hit_box, in_zone) in &enemies {
        let at = transform.translation.truncate();
        let inside = zone.filter(|(zone, _)| overlaps(*zone, hit_box.rect_at(at)));
        match (inside, in_zone) {
            (Some((_, from)), false) => {
                commands.entity(enemy).insert(InZone);
                hits.write(EnemyHit {
                    enemy,
                    from,
                    by: Hitter::Player,
                });
            }
            (None, true) => {
                commands.entity(enemy).remove::<InZone>();
            }
            _ => {}
        }
    }
}

/// Each hit takes 1 HP. The last one kills: the enemy is marked dead (no check sees it again), stops, and plays `Die`
/// once; `remove_finished` removes it after. A hit that leaves HP sends `EnemyHurt`.
fn apply_hits(
    mut commands: Commands,
    mut hits: MessageReader<EnemyHit>,
    mut enemies: Query<(&EnemyKind, &Transform, &mut EnemyHp, &mut AseAnimation), Alive>,
    mut kills: ResMut<Kills>,
    mut killed: MessageWriter<EnemyKilled>,
    mut hurt: MessageWriter<EnemyHurt>,
) {
    for hit in hits.read() {
        let Ok((kind, transform, mut hp, mut ase)) = enemies.get_mut(hit.enemy) else {
            continue;
        };
        let at = transform.translation.truncate();
        match hp.take_hit() {
            HitOutcome::Killed => {
                commands.entity(hit.enemy).insert((Dead, Stunned));
                ase.animation.play(DIE, AnimationRepeat::Count(0));
                kills.0 += 1;
                debug!(
                    "combat: {:?} killed {kind:?} {:?} at {at}, kills {}",
                    hit.by, hit.enemy, kills.0
                );
                killed.write(EnemyKilled { at, by: hit.by });
            }
            HitOutcome::Hurt => {
                debug!(
                    "combat: {:?} hurt {kind:?} {:?} at {at}, {} HP left",
                    hit.by, hit.enemy, hp.0
                );
                hurt.write(EnemyHurt {
                    enemy: hit.enemy,
                    from: hit.from,
                });
            }
            HitOutcome::AlreadyDead => {}
        }
    }
}

/// A player kill starts the heal charge, or starts it again. A star kill does not (`balance.md` b5).
fn charge_on_kill(
    mut commands: Commands,
    mut killed: MessageReader<EnemyKilled>,
    mut players: Query<(Entity, Option<&mut HealCharge>), With<Player>>,
) {
    // Count, not `any`: every message must be read this frame.
    if killed
        .read()
        .filter(|kill| kill.by == Hitter::Player)
        .count()
        == 0
    {
        return;
    }
    for (player, charge) in &mut players {
        match charge {
            Some(mut charge) => *charge = HealCharge::full(),
            None => {
                commands.entity(player).insert(HealCharge::full());
            }
        }
    }
}

/// Whether running into the house spends the charge: only when it is charged and the house can be healed. An
/// undamaged house leaves the charge.
fn spends_charge(charged: bool, house: HouseDamage) -> bool {
    charged && house.can_heal()
}

fn heal_at_house(
    mut commands: Commands,
    mut blocked: MessageReader<PlayerBlocked>,
    players: Query<(Entity, &Transform, Has<HealCharge>), With<Player>>,
    houses: Query<&HouseDamage, With<House>>,
    mut heal: MessageWriter<HealHouse>,
    mut healed: MessageWriter<PlayerHealed>,
) {
    let Ok(house) = houses.single() else {
        blocked.clear();
        return;
    };
    for message in blocked.read() {
        if message.by != BlockedBy::House {
            continue;
        }
        for (player, transform, charged) in &players {
            if !spends_charge(charged, *house) {
                continue;
            }
            debug!("combat: heal charge spent on the house");
            commands.entity(player).remove::<HealCharge>();
            heal.write(HealHouse);
            healed.write(PlayerHealed {
                at: transform.translation.truncate(),
            });
        }
    }
}

fn run_down_charge(
    mut commands: Commands,
    time: Res<Time>,
    mut players: Query<(Entity, &mut HealCharge)>,
) {
    for (player, mut charge) in &mut players {
        if !charge.tick(time.delta_secs()) {
            debug!("combat: heal charge ran out");
            commands.entity(player).remove::<HealCharge>();
        }
    }
}

/// While charged, a child of the player loops `Charged` over it, and turns with it.
fn show_charge(
    mut commands: Commands,
    server: Res<AssetServer>,
    charged: Query<Entity, Added<HealCharge>>,
) {
    for player in &charged {
        commands.entity(player).with_child((
            ChargedOverlay,
            DrawNextToParent::Above,
            Transform::default(),
            tag_sprite(&server, PLAYER_ART, CHARGED),
        ));
    }
}

fn hide_charge(
    mut commands: Commands,
    mut ended: RemovedComponents<HealCharge>,
    overlays: Query<(Entity, &ChildOf), With<ChargedOverlay>>,
) {
    for player in ended.read() {
        for (overlay, parent) in &overlays {
            if parent.parent() == player {
                commands.entity(overlay).despawn();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::Stroke;

    #[test]
    fn the_zone_is_three_cells_across_and_one_deep_one_cell_ahead_in_each_direction() {
        let centre = Vec2::new(100.0, 50.0);
        for (dir, zone) in [
            (Dir::Up, Rect::new(85.0, 55.0, 115.0, 65.0)),
            (Dir::Down, Rect::new(85.0, 35.0, 115.0, 45.0)),
            (Dir::Left, Rect::new(85.0, 35.0, 95.0, 65.0)),
            (Dir::Right, Rect::new(105.0, 35.0, 115.0, 65.0)),
        ] {
            assert_eq!(zone_at(centre, dir, 10.0, 1.0), zone, "{dir:?}");
        }
    }

    #[test]
    fn the_width_scale_widens_the_zone_across_and_never_deepens_it() {
        let centre = Vec2::new(-40.0, 20.0);
        assert_eq!(
            zone_at(centre, Dir::Up, 16.0, 2.0),
            Rect::new(-88.0, 28.0, 8.0, 44.0)
        );
        assert_eq!(
            zone_at(centre, Dir::Left, 16.0, 0.5),
            Rect::new(-64.0, 8.0, -48.0, 32.0)
        );
    }

    #[test]
    fn the_swept_zone_covers_the_whole_step() {
        // Right from x 0 to 50 with cells of 10: zones from x 5 to 15 and from 55 to 65.
        assert_eq!(
            swept_zone(Vec2::ZERO, Vec2::new(50.0, 0.0), Dir::Right, 10.0, 1.0),
            Rect::new(5.0, -15.0, 65.0, 15.0)
        );
        // Down from y 0 to -30.
        assert_eq!(
            swept_zone(Vec2::ZERO, Vec2::new(0.0, -30.0), Dir::Down, 10.0, 1.0),
            Rect::new(-15.0, -45.0, 15.0, -5.0)
        );
    }

    #[test]
    fn the_charge_lasts_two_seconds() {
        let mut charge = HealCharge::full();
        assert!(charge.tick(1.5));
        assert!(charge.tick(0.375));
        assert_eq!(charge, HealCharge { left: 0.125 });
        assert!(!charge.tick(0.125));
    }

    #[test]
    fn only_a_charged_player_at_a_damaged_standing_house_spends_the_charge() {
        assert_eq!(
            [0, 1, 2, 3, 4].map(|damage| spends_charge(true, HouseDamage::new(damage, 4))),
            [false, true, true, true, false]
        );
        assert_eq!(
            [0, 1, 2, 3, 4].map(|damage| spends_charge(false, HouseDamage::new(damage, 4))),
            [false; 5]
        );
    }

    /// The hit systems on their own: a player that moved (or not) and enemies with hit boxes.
    fn kill_app(travel: Travel) -> (App, Entity) {
        let mut app = App::new();
        app.init_resource::<PlayerStats>()
            .init_resource::<Kills>()
            .add_message::<EnemyHit>()
            .add_message::<EnemyHurt>()
            .add_message::<EnemyKilled>()
            .add_systems(Update, (hit_in_zone, apply_hits).chain());
        let player = app.world_mut().spawn((Player, travel)).id();
        (app, player)
    }

    fn spawn_enemy(app: &mut App, at: Vec2, dead: bool) -> Entity {
        spawn_with_hp(app, at, dead, 1)
    }

    fn spawn_with_hp(app: &mut App, at: Vec2, dead: bool, hp: u8) -> Entity {
        let mut enemy = app.world_mut().spawn((
            crate::enemy::Enemy,
            EnemyKind::Spinner,
            EnemyHp(hp),
            Transform::from_translation(at.extend(0.0)),
            HitBox {
                offset: Vec2::ZERO,
                half_size: Vec2::splat(CELL_SIZE / 2.0),
            },
            AseAnimation::default(),
        ));
        if dead {
            enemy.insert(Dead);
        }
        enemy.id()
    }

    #[test]
    fn the_moving_player_kills_live_enemies_in_the_zone_and_skips_dead_ones_and_those_outside() {
        let from = Vec2::new(0.0, 0.0);
        let to = Vec2::new(0.0, 2.0 * CELL_SIZE);
        let (mut app, _) = kill_app(Travel(Some(Stroke {
            from,
            to,
            dir: Dir::Up,
        })));
        // In the swept zone (one cell ahead of the start and of the end), at its side edge, dead in it, and beside it.
        let ahead = spawn_enemy(&mut app, Vec2::new(0.0, CELL_SIZE), false);
        let side = spawn_enemy(&mut app, Vec2::new(1.9 * CELL_SIZE, 3.0 * CELL_SIZE), false);
        let dead = spawn_enemy(&mut app, Vec2::new(0.0, 2.0 * CELL_SIZE), true);
        let beside = spawn_enemy(&mut app, Vec2::new(2.0 * CELL_SIZE, CELL_SIZE), false);
        app.update();
        let world = app.world_mut();
        assert!(world.get::<Dead>(ahead).is_some() && world.get::<Stunned>(ahead).is_some());
        assert!(world.get::<Dead>(side).is_some());
        assert!(world.get::<Stunned>(dead).is_none());
        assert!(world.get::<Dead>(beside).is_none());
        assert_eq!(world.resource::<Kills>().0, 2);
        let mut messages: Vec<(f32, f32)> = world
            .resource_mut::<Messages<EnemyKilled>>()
            .drain()
            .map(|killed| (killed.at.x, killed.at.y))
            .collect();
        messages.sort_by(|a, b| a.partial_cmp(b).unwrap());
        assert_eq!(
            messages,
            [(0.0, CELL_SIZE), (1.9 * CELL_SIZE, 3.0 * CELL_SIZE)]
        );
    }

    fn stroke_up(from_y: f32, to_y: f32) -> Travel {
        Travel(Some(Stroke {
            from: Vec2::new(0.0, from_y),
            to: Vec2::new(0.0, to_y),
            dir: Dir::Up,
        }))
    }

    fn drain<M: Message + Copy>(app: &mut App) -> Vec<M> {
        app.world_mut()
            .resource_mut::<Messages<M>>()
            .drain()
            .collect()
    }

    #[test]
    fn b2_one_sweep_hits_an_enemy_once_and_after_it_has_left_the_zone_it_can_be_hit_again() {
        let (mut app, player) = kill_app(stroke_up(0.0, 10.0));
        let enemy = spawn_with_hp(&mut app, Vec2::new(0.0, CELL_SIZE), false, 2);
        // Frame 1: hurt, from the player's centre at the end of the step.
        app.update();
        assert_eq!(app.world().get::<EnemyHp>(enemy), Some(&EnemyHp(1)));
        let hurt = drain::<EnemyHurt>(&mut app);
        assert_eq!(hurt.len(), 1);
        assert_eq!((hurt[0].enemy, hurt[0].from), (enemy, Vec2::new(0.0, 10.0)));
        assert!(drain::<EnemyKilled>(&mut app).is_empty());
        assert_eq!(app.world().resource::<Kills>().0, 0, "a hurt is no kill");
        // Frames 2 and 3: still in the zone of the same sweep, so no hit.
        for y in [12.0, 14.0] {
            *app.world_mut().get_mut::<Travel>(player).unwrap() = stroke_up(y - 2.0, y);
            app.update();
        }
        assert_eq!(app.world().get::<EnemyHp>(enemy), Some(&EnemyHp(1)));
        // Frame 4: the zone has moved past it (it has left the zone).
        *app.world_mut().get_mut::<Travel>(player).unwrap() = stroke_up(200.0, 210.0);
        app.update();
        // Frame 5: a new sweep over it kills it.
        *app.world_mut().get_mut::<Travel>(player).unwrap() = stroke_up(0.0, 2.0);
        app.update();
        assert!(app.world().get::<Dead>(enemy).is_some());
        assert_eq!(app.world().resource::<Kills>().0, 1);
        let killed = drain::<EnemyKilled>(&mut app);
        assert_eq!(killed.len(), 1);
        assert_eq!(killed[0].by, Hitter::Player);
    }

    #[test]
    fn a_still_player_lets_a_hit_enemy_out_of_the_zone() {
        let (mut app, player) = kill_app(stroke_up(0.0, 2.0));
        let enemy = spawn_with_hp(&mut app, Vec2::new(0.0, CELL_SIZE), false, 2);
        app.update();
        *app.world_mut().get_mut::<Travel>(player).unwrap() = Travel(None);
        app.update();
        *app.world_mut().get_mut::<Travel>(player).unwrap() = stroke_up(0.0, 2.0);
        app.update();
        assert!(app.world().get::<Dead>(enemy).is_some());
    }

    #[test]
    fn two_hits_on_the_last_hp_in_one_frame_kill_once() {
        let (mut app, _) = kill_app(Travel(None));
        let enemy = spawn_with_hp(&mut app, Vec2::new(40.0, -8.0), false, 1);
        for by in [Hitter::Star, Hitter::Player] {
            app.world_mut().write_message(EnemyHit {
                enemy,
                from: Vec2::ZERO,
                by,
            });
        }
        app.update();
        assert_eq!(app.world().resource::<Kills>().0, 1);
        let killed = drain::<EnemyKilled>(&mut app);
        assert_eq!(killed.len(), 1);
        assert_eq!(
            (killed[0].at, killed[0].by),
            (Vec2::new(40.0, -8.0), Hitter::Star)
        );
    }

    #[test]
    fn b5_a_player_kill_gives_the_heal_charge_and_a_star_kill_does_not() {
        let mut app = App::new();
        app.add_message::<EnemyKilled>()
            .add_systems(Update, charge_on_kill);
        let player = app.world_mut().spawn(Player).id();
        app.world_mut().write_message(EnemyKilled {
            at: Vec2::ZERO,
            by: Hitter::Star,
        });
        app.update();
        assert!(app.world().get::<HealCharge>(player).is_none());
        // A star kill and a player kill in one frame: charged.
        for by in [Hitter::Star, Hitter::Player] {
            app.world_mut()
                .write_message(EnemyKilled { at: Vec2::ZERO, by });
        }
        app.update();
        assert_eq!(
            app.world().get::<HealCharge>(player),
            Some(&HealCharge::full())
        );
    }

    #[test]
    fn a_player_that_did_not_move_kills_nothing() {
        let (mut app, _) = kill_app(Travel(None));
        let ahead = spawn_enemy(&mut app, Vec2::new(0.0, CELL_SIZE), false);
        app.update();
        assert!(app.world().get::<Dead>(ahead).is_none());
        assert_eq!(app.world().resource::<Kills>().0, 0);
    }
}
