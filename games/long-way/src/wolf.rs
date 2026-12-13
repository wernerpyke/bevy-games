//! The wolf (`adr-lw46`): a slow enemy whose beam covers a whole row or column of its map. A `spawn_wolf` marker (legend
//! entry such as `"&": spawn_wolf radius=384`) puts one wolf with its feet at the middle of its cell when the map loads.
//! Art: `characters/wolf.aseprite` (tags `Emerge`, `Idle`, `Attack`, `Move_left`, `Move_right`, `Move_up`,
//! `Move_down`, `Hurt`, `Die`; durations set in the file to fit the phases, `adr-a6`). Only the layer `art` is drawn.
//!
//! **Phases.** `Emerge` plays once. Then the wolf loops: `Idle` for 1 s (the only warning), a beam for 2 s while
//! `Attack` plays, then a walk to a random reachable place within `radius` of where it stands (kit `Mover`,
//! `pick_target`), then `Idle` again.
//!
//! **Beam.** Horizontal or vertical at random, through the middle of the body, across the wolf's whole map, one cell
//! thick. It passes through everything and lies on the ground under every world sprite (`GROUND_EFFECT_Z`). It is
//! drawn as stacked stripes that grow, pulse and shrink. Its outer stripe is the area that hurts: 1 HP, once per beam.
//!
//! **Body.** The feet area blocks the player, also while the wolf walks (kit `SolidBody`, `adr-x68`). Touching the wolf
//! does not hurt.
//!
//! **Weapons** (`REACTIONS`). Every energy damages it and none pushes it. A damaging hit plays `Hurt` once in place of
//! the current tag. The phase goes on: a hit never delays or ends the beam. At 0 HP it plays `Die` and is removed.

use std::f32::consts::TAU;

use bevy::prelude::*;
use bevy_aseprite_ultra::prelude::*;
use game_kit::Controlled;
use game_kit::animation::play_if_changed;
use game_kit::collision::grow_sideways;
use game_kit::depth::DepthSort;
use game_kit::hitbox::{HitBox, overlaps};
use game_kit::layers::{GROUND_EFFECT_PART_STEP, GROUND_EFFECT_Z};
use game_kit::map::Map;
use game_kit::map_transition::{MapId, MapLoad};
use game_kit::movement::{FollowSet, MoveGoal, MoveState, Mover};
use game_kit::nav::NavGrid;
use game_kit::rng::{GameRng, Rng};
use game_kit::solid_body::SolidBody;
use game_kit::strategies::pick_target;

use crate::collision::{BODY_BASE_ABOVE, BODY_BASE_BELOW, ENEMY_HALF_WIDTH, PLAYER_HALF_WIDTH};
use crate::enemy_hp::{EnemyDied, EnemyHp, EnemyHurt, HurtFrames};
use crate::hp::DamagePlayer;
use crate::map::Kind;
use crate::player::WALK_SPEED;
use crate::reactions::{Hit, Reaction, Reactions};

const ART: &str = "art/characters/wolf.aseprite";
/// The layers drawn in the game. The file also has `background`, a backdrop for drawing that is never drawn.
const LAYERS: [&str; 1] = ["art"];
/// The canvas is 40 by 56 and the lowest row of the body is 2 rows above the bottom, so the feet are 26 px below the
/// centre. Drawn at 1x, the player's size.
const FEET_BELOW_CENTRE: f32 = 26.0;
/// The middle of the body, above the feet: the body is about 50 px tall. The beam runs through it.
const BODY_CENTRE: f32 = 25.0;
/// Walk speed as a share of the player's: 60 px/s, slower than the ghost (0.3) (play testing, 2026-12-13).
const SPEED_SHARE: f32 = 0.2;
const SPEED: f32 = WALK_SPEED * SPEED_SHARE;
/// The feet stay this far inside the map edge, as the ghost's.
const EDGE_MARGIN: f32 = 12.0;
/// How far the wolf may walk from where it stands, when the legend entry does not say: 6 cells (the user, 2026-12-12).
const DEFAULT_RADIUS: f32 = 6.0 * 64.0;
/// Tries per pick of a place to walk to.
const PICK_TRIES: usize = 8;
/// A walk that has not arrived after this long ends, so a wolf held back by another body does not stand still for good.
const WALK_MAX_SECS: f32 = 12.0;
/// Seconds of `Idle` before each beam, and seconds the beam is on (the user, 2026-12-12). The durations of `Idle` and
/// `Attack` in the art file fit these: change them together.
const IDLE_SECS: f32 = 1.0;
const BEAM_SECS: f32 = 2.0;
/// The base of the body, which the player may not walk into: 24 px wide (the body is about 31), from the shared base
/// rows. It is grown by the player's half width at the spawn (`grow_sideways`). The player walks behind the upper body.
const BODY_BASE: Rect = Rect {
    min: Vec2::new(-ENEMY_HALF_WIDTH, -BODY_BASE_BELOW),
    max: Vec2::new(ENEMY_HALF_WIDTH, BODY_BASE_ABOVE),
};
/// The body as drawn, which weapons hit: 26 by 48 px, standing on the feet.
const HIT_BOX: HitBox = HitBox {
    offset: Vec2::new(0.0, 24.0),
    half_size: Vec2::new(13.0, 24.0),
};
/// Balance rule b18 (`docs/balance.md`, play testing 2026-12-13): a wolf that stands in the burn band dies from the
/// third fire ring, and one direct fireball hit kills it.
pub(crate) const HIT_POINTS: f32 = 1500.0;
/// Every energy damages the wolf in full and none pushes it (the user, 2026-12-12), except blue: half damage and 0.3 of the
/// push (play testing, 2026-12-13).
pub(crate) const REACTIONS: Reactions = {
    const HIT: Reaction = Reaction::Hit(Hit {
        damage: 1.0,
        push: 0.0,
        interrupt: false,
    });
    Reactions {
        blue: Reaction::Hit(Hit {
            damage: 0.5,
            push: 0.3,
            interrupt: false,
        }),
        red: HIT,
        violet: HIT,
        black: HIT,
    }
};
/// Damage to the player from one beam.
const BEAM_DAMAGE: u32 = 1;
/// The full thickness of the beam: half a cell (play testing, 2026-12-13).
const BEAM_THICKNESS: f32 = 32.0;
/// The beam grows to its full thickness in this time at the start, and shrinks to nothing in this time at the end.
const BEAM_GROW_SECS: f32 = 0.05;
/// The stripes of the beam from the outside in, each a share of the thickness, in the colours of the beam art of the
/// asset library (`beam_*.png`). The outer one is see-through.
const STRIPES: [(f32, Color); 4] = [
    (
        1.0,
        Color::srgba(
            254.0 / 255.0,
            17.0 / 255.0,
            123.0 / 255.0,
            0xb3 as f32 / 255.0,
        ),
    ),
    (0.8, Color::srgb(250.0 / 255.0, 20.0 / 255.0, 116.0 / 255.0)),
    (0.6, Color::srgb(244.0 / 255.0, 28.0 / 255.0, 102.0 / 255.0)),
    (0.3, Color::srgb(225.0 / 255.0, 55.0 / 255.0, 55.0 / 255.0)),
];
/// The inner stripes swell and narrow by this share of their thickness, this many times a second. The outer stripe,
/// the area that hurts, does not pulse.
const PULSE_SHARE: f32 = 0.25;
const PULSE_HZ: f32 = 8.0;

pub struct WolfPlugin;

impl Plugin for WolfPlugin {
    fn build(&self, app: &mut App) {
        // After the movers, so a walk sees this frame's arrival.
        app.add_systems(
            Update,
            (
                advance_phases,
                play_hurt,
                die_when_killed,
                finish_animations,
                animate,
                draw_beams,
                beam_hits_player,
            )
                .chain()
                .after(FollowSet),
        );
    }
}

/// The root of a wolf. Its `Transform` x and y are its feet.
#[derive(Component, Debug)]
pub struct Wolf {
    phase: Phase,
    /// How far it may walk from where it stands.
    radius: f32,
    /// Its map, which the beam crosses and the walk stays in.
    area: Rect,
    /// The beam root while a beam is on.
    beam: Option<Entity>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    Emerging,
    Idle {
        elapsed: f32,
    },
    Beam {
        elapsed: f32,
        axis: Axis,
        landed: bool,
    },
    Walking {
        elapsed: f32,
    },
    Dying,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Axis {
    Horizontal,
    Vertical,
}

impl Axis {
    fn random(rng: &mut Rng) -> Axis {
        if rng.f32() < 0.5 {
            Axis::Horizontal
        } else {
            Axis::Vertical
        }
    }
}

/// The phase after `dt` more seconds. `walk_done` is true when the walk arrived or cannot go on, and `axis` chooses a
/// new beam's direction. A phase that runs over its time carries the rest into the next, so the loop keeps its rhythm.
/// `Emerging` ends on its animation and `Dying` never ends, so both stay.
fn next_phase(phase: Phase, dt: f32, walk_done: bool, axis: impl FnOnce() -> Axis) -> Phase {
    match phase {
        Phase::Idle { elapsed } if elapsed + dt >= IDLE_SECS => Phase::Beam {
            elapsed: elapsed + dt - IDLE_SECS,
            axis: axis(),
            landed: false,
        },
        Phase::Idle { elapsed } => Phase::Idle {
            elapsed: elapsed + dt,
        },
        Phase::Beam { elapsed, .. } if elapsed + dt >= BEAM_SECS => Phase::Walking { elapsed: 0.0 },
        Phase::Beam {
            elapsed,
            axis,
            landed,
        } => Phase::Beam {
            elapsed: elapsed + dt,
            axis,
            landed,
        },
        Phase::Walking { elapsed } if walk_done || elapsed + dt >= WALK_MAX_SECS => {
            Phase::Idle { elapsed: 0.0 }
        }
        Phase::Walking { elapsed } => Phase::Walking {
            elapsed: elapsed + dt,
        },
        Phase::Emerging | Phase::Dying => phase,
    }
}

/// The thickness of the beam `elapsed` seconds after it started: it grows at the start and shrinks at the end.
fn beam_thickness(elapsed: f32) -> f32 {
    let grown = (elapsed / BEAM_GROW_SECS).min(1.0);
    let left = ((BEAM_SECS - elapsed) / BEAM_GROW_SECS).min(1.0);
    BEAM_THICKNESS * grown.min(left).max(0.0)
}

/// The area of a beam of `thickness` through `centre`, across `area` (the wolf's map).
fn beam_rect(axis: Axis, centre: Vec2, thickness: f32, area: Rect) -> Rect {
    let half = thickness / 2.0;
    match axis {
        Axis::Horizontal => Rect::new(area.min.x, centre.y - half, area.max.x, centre.y + half),
        Axis::Vertical => Rect::new(centre.x - half, area.min.y, centre.x + half, area.max.y),
    }
}

/// Reads `radius` from the legend entry: a number above 0, `DEFAULT_RADIUS` when it is missing.
fn radius_of(params: &game_kit::map::Params) -> Result<f32, String> {
    match params.f32("radius")? {
        Some(radius) if radius > 0.0 => Ok(radius),
        Some(radius) => Err(format!(
            "parameter `radius` must be above 0, found {radius}"
        )),
        None => Ok(DEFAULT_RADIUS),
    }
}

/// On the sprite child of a wolf that plays `Hurt`. The phase's tag comes back when it ends.
#[derive(Component)]
struct Hurting;

/// The root of a beam: its stripes are its children. It carries its wolf's map id, so it goes with the map.
#[derive(Component)]
struct WolfBeam;

/// A stripe of a beam, by its index in `STRIPES`.
#[derive(Component)]
struct Stripe(usize);

/// Spawns the wolves of one map. They carry the map id, so the kit removes them with the map. A marker with a bad
/// radius is reported and skipped.
pub fn spawn_wolves(commands: &mut Commands, server: &AssetServer, map: &Map, load: &MapLoad) {
    let area = Rect::from_corners(
        load.origin,
        load.origin + map.size.as_vec2() * map.cell_size,
    );
    for object in &map.objects {
        if Kind::of(object) != Kind::SpawnWolf {
            continue;
        }
        let radius = match radius_of(&object.params) {
            Ok(radius) => radius,
            Err(message) => {
                error!("wolf: {}:{}: {message}", map.name, object.params.line());
                continue;
            }
        };
        // Whole pixels, so the art pixels line up with the screen pixels.
        let feet =
            (load.origin + (object.cell.as_vec2() + Vec2::splat(0.5)) * map.cell_size).round();
        commands
            .spawn((
                Wolf {
                    phase: Phase::Emerging,
                    radius,
                    area,
                    beam: None,
                },
                Mover::new(SPEED).with_edge_margin(EDGE_MARGIN),
                SolidBody(grow_sideways(BODY_BASE, PLAYER_HALF_WIDTH)),
                HIT_BOX,
                EnemyHp::full(HIT_POINTS),
                REACTIONS,
                HurtFrames,
                DepthSort { feet_offset: 0.0 },
                Transform::from_translation(feet.extend(0.0)),
                Visibility::default(),
            ))
            .with_child((
                AseAnimation {
                    aseprite: server
                        .load_builder()
                        .with_settings::<AsepriteLoaderSettings>(|settings| {
                            settings.layer_selection =
                                LayerSelectionSetting::Mask(LAYERS.map(String::from).to_vec());
                        })
                        .load(ART),
                    animation: Animation::tag("Emerge").with_repeat(AnimationRepeat::Count(0)),
                },
                Sprite::default(),
                Transform::from_xyz(0.0, FEET_BELOW_CENTRE, 0.0),
            ));
        debug!("wolf: placed at {feet:?} in map {}", load.id);
    }
}

/// Moves each wolf through its phases. Starting a beam spawns its stripes; ending it removes them. Starting a walk picks
/// a reachable place within the radius, or goes back to `Idle` when there is none.
#[allow(clippy::type_complexity)]
fn advance_phases(
    mut commands: Commands,
    time: Res<Time>,
    nav: Res<NavGrid>,
    rng: Option<ResMut<GameRng>>,
    mut wolves: Query<(
        &mut Wolf,
        &Transform,
        &MoveState,
        &mut MoveGoal,
        Option<&MapId>,
    )>,
) {
    let Some(mut rng) = rng else {
        return;
    };
    let dt = time.delta_secs();
    for (mut wolf, transform, state, mut goal, map_id) in &mut wolves {
        let feet = transform.translation.truncate();
        let walk_done = state.arrived || state.unreachable;
        let before = wolf.phase;
        let mut phase = next_phase(before, dt, walk_done, || Axis::random(&mut rng));
        match (before, phase) {
            (Phase::Idle { .. }, Phase::Beam { axis, .. }) => {
                info!("wolf: beam {axis:?} from {feet:?}");
                let mut beam = commands.spawn((
                    WolfBeam,
                    Transform::from_translation(feet.extend(GROUND_EFFECT_Z)),
                    Visibility::default(),
                ));
                if let Some(id) = map_id {
                    beam.insert(id.clone());
                }
                for (index, (_, colour)) in STRIPES.iter().enumerate() {
                    beam.with_child((
                        Stripe(index),
                        Sprite::from_color(*colour, Vec2::ZERO),
                        Transform::from_xyz(0.0, 0.0, index as f32 * GROUND_EFFECT_PART_STEP),
                    ));
                }
                wolf.beam = Some(beam.id());
            }
            (Phase::Beam { .. }, Phase::Walking { .. }) => {
                if let Some(beam) = wolf.beam.take() {
                    commands.entity(beam).despawn();
                }
                let area = Rect::from_corners(
                    wolf.area.min + Vec2::splat(EDGE_MARGIN),
                    wolf.area.max - Vec2::splat(EDGE_MARGIN),
                );
                let target = pick_target(
                    &mut rng,
                    feet,
                    wolf.radius,
                    Some(area),
                    PICK_TRIES,
                    |point| nav.find_path(feet, point).is_some(),
                );
                match target {
                    Some(point) => {
                        info!("wolf: walks from {feet:?} to {point:?}");
                        goal.0 = Some(point);
                    }
                    None => {
                        info!("wolf: no place to walk to from {feet:?}, stays");
                        phase = Phase::Idle { elapsed: 0.0 };
                    }
                }
            }
            (Phase::Walking { .. }, Phase::Idle { .. }) => {
                goal.0 = None;
            }
            _ => {}
        }
        wolf.phase = phase;
    }
}

/// A wolf that survives a hit plays `Hurt` once. Its phase goes on. A wolf that emerges or dies does not play it.
fn play_hurt(
    mut commands: Commands,
    mut hurt: MessageReader<EnemyHurt>,
    wolves: Query<(&Wolf, &Children)>,
    mut sprites: Query<&mut AseAnimation>,
) {
    for EnemyHurt(entity) in hurt.read() {
        let Ok((wolf, children)) = wolves.get(*entity) else {
            continue;
        };
        if matches!(wolf.phase, Phase::Emerging | Phase::Dying) {
            continue;
        }
        for child in children {
            if let Ok(mut ase) = sprites.get_mut(*child) {
                info!("wolf: {entity:?} hurt, plays Hurt");
                commands.entity(*child).insert(Hurting);
                ase.animation.play("Hurt", AnimationRepeat::Count(0));
            }
        }
    }
}

/// A wolf whose hit points reached 0 stops, loses its beam, its body and its hit box, and plays `Die`.
fn die_when_killed(
    mut commands: Commands,
    mut died: MessageReader<EnemyDied>,
    mut wolves: Query<(&mut Wolf, &Children)>,
    mut sprites: Query<&mut AseAnimation>,
) {
    for EnemyDied(entity) in died.read() {
        let Ok((mut wolf, children)) = wolves.get_mut(*entity) else {
            continue;
        };
        wolf.phase = Phase::Dying;
        if let Some(beam) = wolf.beam.take() {
            commands.entity(beam).despawn();
        }
        commands
            .entity(*entity)
            .remove::<(Mover, SolidBody, HitBox)>();
        for child in children {
            commands.entity(*child).remove::<Hurting>();
            if let Ok(mut ase) = sprites.get_mut(*child) {
                ase.animation.play("Die", AnimationRepeat::Count(0));
            }
        }
        info!("wolf: {entity:?} was killed, plays Die");
    }
}

/// `Emerge` ends in `Idle`, `Hurt` gives the phase's tag back, and a dead wolf is removed when `Die` ends.
fn finish_animations(
    mut commands: Commands,
    mut events: MessageReader<AnimationEvents>,
    sprites: Query<(&ChildOf, Has<Hurting>)>,
    mut wolves: Query<&mut Wolf>,
) {
    for event in events.read() {
        let AnimationEvents::Finished(entity) = event else {
            continue;
        };
        let Ok((parent, hurting)) = sprites.get(*entity) else {
            continue;
        };
        let Ok(mut wolf) = wolves.get_mut(parent.parent()) else {
            continue;
        };
        if hurting {
            commands.entity(*entity).remove::<Hurting>();
        } else if wolf.phase == Phase::Emerging {
            wolf.phase = Phase::Idle { elapsed: 0.0 };
        } else if wolf.phase == Phase::Dying {
            info!("wolf: {:?} removed after Die", parent.parent());
            commands.entity(parent.parent()).despawn();
        }
    }
}

/// The looping tag of a phase: `Idle`, `Attack` during the beam, and a `Move_*` tag by the way the wolf faces. `None`
/// for the phases whose animation plays once (`Emerge`, `Die`).
fn phase_tag(phase: Phase, facing: Vec2) -> Option<&'static str> {
    match phase {
        Phase::Idle { .. } => Some("Idle"),
        Phase::Beam { .. } => Some("Attack"),
        Phase::Walking { .. } if facing.x.abs() >= facing.y.abs() => Some(if facing.x > 0.0 {
            "Move_right"
        } else {
            "Move_left"
        }),
        Phase::Walking { .. } => Some(if facing.y > 0.0 {
            "Move_up"
        } else {
            "Move_down"
        }),
        Phase::Emerging | Phase::Dying => None,
    }
}

/// Plays the tag of each wolf's phase on its sprite, unless `Hurt` plays.
fn animate(
    wolves: Query<(&Wolf, &MoveState, &Children)>,
    mut sprites: Query<&mut AseAnimation, Without<Hurting>>,
) {
    for (wolf, state, children) in &wolves {
        let Some(tag) = phase_tag(wolf.phase, state.facing) else {
            continue;
        };
        for child in children {
            if let Ok(mut ase) = sprites.get_mut(*child) {
                play_if_changed(&mut ase, tag, 1.0);
            }
        }
    }
}

/// Sizes and places the stripes of each beam for the time it has been on.
fn draw_beams(
    wolves: Query<(&Wolf, &Transform), Without<WolfBeam>>,
    mut beams: Query<(&mut Transform, &Children), With<WolfBeam>>,
    mut stripes: Query<(&Stripe, &mut Sprite)>,
) {
    for (wolf, transform) in &wolves {
        let (Phase::Beam { elapsed, axis, .. }, Some(beam)) = (wolf.phase, wolf.beam) else {
            continue;
        };
        let Ok((mut beam_transform, children)) = beams.get_mut(beam) else {
            continue;
        };
        let centre = transform.translation.truncate() + Vec2::Y * BODY_CENTRE;
        let outer = beam_rect(axis, centre, beam_thickness(elapsed), wolf.area);
        beam_transform.translation.x = outer.center().x;
        beam_transform.translation.y = outer.center().y;
        let pulse = 1.0 + PULSE_SHARE * (TAU * PULSE_HZ * elapsed).sin();
        for child in children {
            let Ok((stripe, mut sprite)) = stripes.get_mut(*child) else {
                continue;
            };
            let share = STRIPES[stripe.0].0;
            let share = if stripe.0 == 0 {
                share
            } else {
                (share * pulse).min(1.0)
            };
            let thickness = outer.height().min(outer.width()) * share;
            sprite.custom_size = Some(match axis {
                Axis::Horizontal => Vec2::new(outer.width(), thickness),
                Axis::Vertical => Vec2::new(thickness, outer.height()),
            });
        }
    }
}

/// A beam that overlaps the player's body takes `BEAM_DAMAGE` once, however long the touch lasts.
fn beam_hits_player(
    mut wolves: Query<(&mut Wolf, &Transform)>,
    players: Query<(&Transform, &HitBox), With<Controlled>>,
    mut damage: MessageWriter<DamagePlayer>,
) {
    for (mut wolf, transform) in &mut wolves {
        let Phase::Beam {
            elapsed,
            axis,
            landed: false,
        } = wolf.phase
        else {
            continue;
        };
        let centre = transform.translation.truncate() + Vec2::Y * BODY_CENTRE;
        let beam = beam_rect(axis, centre, beam_thickness(elapsed), wolf.area);
        let hit = players.iter().any(|(player, hit_box)| {
            overlaps(beam, hit_box.rect_at(player.translation.truncate()))
        });
        if hit {
            info!("wolf: beam hits the player, who loses {BEAM_DAMAGE}");
            damage.write(DamagePlayer {
                amount: BEAM_DAMAGE,
            });
            wolf.phase = Phase::Beam {
                elapsed,
                axis,
                landed: true,
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::{asset_app, map, messages, object, spawn_with};

    const H: Axis = Axis::Horizontal;

    #[test]
    fn idle_turns_into_a_beam_at_one_second_and_carries_the_rest() {
        let mut asked = 0;
        let stays = next_phase(Phase::Idle { elapsed: 0.9 }, 0.09, false, || {
            asked += 1;
            H
        });
        assert!(matches!(stays, Phase::Idle { elapsed } if (elapsed - 0.99).abs() < 1e-6));
        assert_eq!(asked, 0, "no axis is drawn while the wolf idles");
        let beam = next_phase(Phase::Idle { elapsed: 0.95 }, 0.1, false, || Axis::Vertical);
        let Phase::Beam {
            elapsed,
            axis,
            landed,
        } = beam
        else {
            panic!("{beam:?}");
        };
        // f32 sums: within a millionth of the 0.05 s carried over.
        assert!((elapsed - 0.05).abs() < 1e-6, "{elapsed}");
        assert_eq!((axis, landed), (Axis::Vertical, false));
        // Exactly at the limit (0.5 + 0.5 is exact in f32) the beam starts.
        assert!(matches!(
            next_phase(Phase::Idle { elapsed: 0.5 }, 0.5, false, || H),
            Phase::Beam {
                elapsed: 0.0,
                axis: H,
                landed: false
            }
        ));
    }

    #[test]
    fn a_beam_keeps_its_axis_and_hit_until_two_seconds_then_the_wolf_walks() {
        let on = Phase::Beam {
            elapsed: 1.9,
            axis: H,
            landed: true,
        };
        let still = next_phase(on, 0.09, false, || unreachable!());
        assert!(
            matches!(still, Phase::Beam { elapsed, axis: H, landed: true } if (elapsed - 1.99).abs() < 1e-6)
        );
        assert_eq!(
            next_phase(on, 0.1, false, || unreachable!()),
            Phase::Walking { elapsed: 0.0 }
        );
        // Exactly at the limit (1.5 + 0.5 is exact in f32) the walk starts.
        let exact = Phase::Beam {
            elapsed: 1.5,
            axis: H,
            landed: false,
        };
        assert_eq!(
            next_phase(exact, 0.5, false, || unreachable!()),
            Phase::Walking { elapsed: 0.0 }
        );
    }

    #[test]
    fn a_walk_ends_when_it_is_done_or_after_its_longest_time() {
        let walking = Phase::Walking { elapsed: 1.0 };
        assert_eq!(
            next_phase(walking, 0.1, true, || H),
            Phase::Idle { elapsed: 0.0 }
        );
        assert!(
            matches!(next_phase(walking, 0.1, false, || H), Phase::Walking { elapsed } if (elapsed - 1.1).abs() < 1e-6)
        );
        let late = Phase::Walking {
            elapsed: WALK_MAX_SECS - 0.05,
        };
        assert_eq!(
            next_phase(late, 0.1, false, || H),
            Phase::Idle { elapsed: 0.0 }
        );
        assert!(matches!(
            next_phase(late, 0.01, false, || H),
            Phase::Walking { .. }
        ));
        // Exactly at the limit (11.5 + 0.5 is exact in f32) the walk ends.
        let exact = Phase::Walking {
            elapsed: WALK_MAX_SECS - 0.5,
        };
        assert_eq!(
            next_phase(exact, 0.5, false, || H),
            Phase::Idle { elapsed: 0.0 }
        );
    }

    #[test]
    fn emerging_and_dying_do_not_end_by_time_or_arrival() {
        for phase in [Phase::Emerging, Phase::Dying] {
            assert_eq!(next_phase(phase, 10.0, true, || H), phase);
        }
    }

    #[test]
    fn the_beam_grows_at_the_start_and_shrinks_at_the_end() {
        let cases = [
            (0.0, 0.0),
            (BEAM_GROW_SECS / 2.0, BEAM_THICKNESS / 2.0),
            (BEAM_GROW_SECS, BEAM_THICKNESS),
            (1.0, BEAM_THICKNESS),
            (BEAM_SECS - BEAM_GROW_SECS / 4.0, BEAM_THICKNESS / 4.0),
            (BEAM_SECS, 0.0),
        ];
        for (elapsed, thickness) in cases {
            // f32 division: a thousandth of a pixel.
            assert!(
                (beam_thickness(elapsed) - thickness).abs() < 1e-3,
                "{elapsed}: {}",
                beam_thickness(elapsed)
            );
        }
    }

    #[test]
    fn a_beam_crosses_the_whole_map_through_the_centre_on_its_axis() {
        let area = Rect::new(-100.0, 20.0, 540.0, 500.0);
        let centre = Vec2::new(130.0, 250.0);
        assert_eq!(
            beam_rect(Axis::Horizontal, centre, 40.0, area),
            Rect::new(-100.0, 230.0, 540.0, 270.0)
        );
        assert_eq!(
            beam_rect(Axis::Vertical, centre, 40.0, area),
            Rect::new(110.0, 20.0, 150.0, 500.0)
        );
    }

    #[test]
    fn each_phase_plays_its_tag_and_the_walk_faces_the_larger_part_of_its_direction() {
        let walk = Phase::Walking { elapsed: 0.0 };
        let cases = [
            (Phase::Idle { elapsed: 0.0 }, Vec2::X, Some("Idle")),
            (
                Phase::Beam {
                    elapsed: 0.0,
                    axis: H,
                    landed: false,
                },
                Vec2::X,
                Some("Attack"),
            ),
            (walk, Vec2::new(1.0, 0.5), Some("Move_right")),
            (walk, Vec2::new(-1.0, 0.5), Some("Move_left")),
            (walk, Vec2::new(0.4, 1.0), Some("Move_up")),
            (walk, Vec2::new(0.4, -1.0), Some("Move_down")),
            // A tie goes sideways, as the player.
            (walk, Vec2::new(-1.0, 1.0), Some("Move_left")),
            (Phase::Emerging, Vec2::X, None),
            (Phase::Dying, Vec2::X, None),
        ];
        for (phase, facing, tag) in cases {
            assert_eq!(phase_tag(phase, facing), tag, "{phase:?} {facing}");
        }
    }

    #[test]
    fn a_marker_puts_a_wolf_on_the_middle_of_its_cell_with_its_radius_and_a_bad_radius_is_skipped()
    {
        let mut app = asset_app(16);
        let map = map(
            48.0,
            vec![
                object("spawn_wolf", 2, 3, &[("radius", "200")]),
                object("spawn_wolf", 5, 1, &[]),
                object("spawn_wolf", 6, 6, &[("radius", "0")]),
                object("spawn_wolf", 7, 6, &[("radius", "far")]),
            ],
        );
        let load = crate::test_util::map_load(Vec2::new(10.4, 20.0));
        spawn_with(&mut app, move |commands, server| {
            spawn_wolves(commands, server, &map, &load);
        });
        let mut wolves: Vec<(Vec2, f32, Rect, Rect)> = app
            .world_mut()
            .query::<(&Wolf, &Transform, &SolidBody)>()
            .iter(app.world())
            .map(|(wolf, transform, body)| {
                (
                    transform.translation.truncate(),
                    wolf.radius,
                    wolf.area,
                    body.0,
                )
            })
            .collect();
        wolves.sort_by(|a, b| a.0.x.total_cmp(&b.0.x));
        // Feet at the middle of the cell, rounded: 10.4 + 2.5 * 48 = 130.4 and 20 + 3.5 * 48 = 188. The map is 8 cells
        // of 48 from the origin. The body base, 12 each side, grown by the player's half width 14.
        let area = Rect::new(10.4, 20.0, 10.4 + 384.0, 20.0 + 384.0);
        let body = Rect::new(-26.0, -2.0, 26.0, 10.0);
        assert_eq!(
            wolves,
            vec![
                (Vec2::new(130.0, 188.0), 200.0, area, body),
                (Vec2::new(274.0, 92.0), DEFAULT_RADIUS, area, body),
            ]
        );
        assert_eq!(
            radius_of(&game_kit::map::Params::from_pairs(&[("radius", "0")])),
            Err("parameter `radius` must be above 0, found 0".to_string())
        );
        assert_eq!(
            radius_of(&game_kit::map::Params::from_pairs(&[("radius", "far")])),
            Err("parameter `radius` must be a number, found `far`".to_string())
        );
    }

    /// An app that runs `beam_hits_player`, a wolf whose beam is on, and the player's body `player_at` (its ground point).
    fn beam_app(axis: Axis, player_at: Vec2) -> (App, Entity) {
        let mut app = App::new();
        app.add_message::<DamagePlayer>()
            .add_systems(Update, beam_hits_player);
        let wolf = app
            .world_mut()
            .spawn((
                Wolf {
                    phase: Phase::Beam {
                        elapsed: 0.5,
                        axis,
                        landed: false,
                    },
                    radius: DEFAULT_RADIUS,
                    area: Rect::new(0.0, 0.0, 640.0, 640.0),
                    beam: None,
                },
                Transform::from_xyz(300.0, 200.0, 0.0),
            ))
            .id();
        app.world_mut().spawn((
            Controlled,
            HitBox {
                offset: Vec2::ZERO,
                half_size: Vec2::new(10.0, 10.0),
            },
            Transform::from_translation(player_at.extend(0.0)),
        ));
        (app, wolf)
    }

    #[test]
    fn a_beam_hurts_a_player_in_it_once_and_misses_one_beside_it() {
        // The beam runs through y 225 (feet 200 plus the body centre 25), 32 thick: y 209 to 241. The body, y 240 to 260,
        // overlaps it by 1 px.
        let (mut app, wolf) = beam_app(Axis::Horizontal, Vec2::new(40.0, 250.0));
        let mut hits = 0;
        for _ in 0..5 {
            app.update();
            hits += messages::<DamagePlayer>(&app).len();
        }
        assert_eq!(hits, 1);
        assert!(matches!(
            app.world().get::<Wolf>(wolf).unwrap().phase,
            Phase::Beam { landed: true, .. }
        ));

        // A player whose body ends 1 px before the vertical beam (x 284 to 316) is not hit.
        let (mut app, _) = beam_app(Axis::Vertical, Vec2::new(273.0, 225.0));
        app.update();
        assert_eq!(messages::<DamagePlayer>(&app).len(), 0);
    }
}
