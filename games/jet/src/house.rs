//! The house in the centre of the field. Its lower three rows block; the top row (roof and chimney) is passable, as
//! in the Pyxel game (`SPEC.md` section 5).
//!
//! Damage is Spinner hits minus heals, one HP each. The house is destroyed when the damage reaches its max HP
//! (`SPEC.md` section 7). A gauge drawn over the house shows the damage as a part of the max HP in ten levels
//! (`adr-jt19`, `adr-jt21`). The house plays `Hurt` or `Heal` once and pulses on each change.

use bevy::prelude::*;
use bevy_aseprite_ultra::prelude::{AnimationEvents, AnimationRepeat, AseAnimation};
use game_kit::animation::tag_sprite;
use game_kit::collision::Blocker;
use game_kit::depth::{DrawNextToParent, SortAtBlocker};

use crate::camera::CELL_SIZE;
use crate::map::{HouseCell, cell_corner};

const ART: &str = "art/house.aseprite";
const IDLE: &str = "Idle";
const HURT: &str = "Hurt";
const HEAL: &str = "Heal";
/// The gauge over the house: tags `Damage_1` to `Damage_<GAUGE_LEVELS>`.
const GAUGE_ART: &str = "art/house_damage.aseprite";
const GAUGE_LEVELS: u32 = 10;
/// The house's max HP at the start. A power-up may raise it later.
const START_MAX_HP: u8 = 3;
/// The house footprint in cells.
pub const SIZE: i32 = 4;
/// Rows of the footprint that block, counted from the bottom.
const SOLID_ROWS: i32 = 3;
/// The pulse on each damage and heal: 1.0 → `PULSE_SCALE` → 1.0 over `PULSE_SECONDS`.
const PULSE_SECONDS: f32 = 0.1;
const PULSE_SCALE: f32 = 1.2;

#[derive(Component)]
pub struct House;

/// The sprite over the house that shows the damage.
#[derive(Component)]
struct Gauge;

/// The house's damage in HP, from 0 up to `max_hp`, where it is destroyed.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct HouseDamage {
    damage: u8,
    max_hp: u8,
}

impl Default for HouseDamage {
    fn default() -> Self {
        HouseDamage {
            damage: 0,
            max_hp: START_MAX_HP,
        }
    }
}

impl HouseDamage {
    pub fn damage(self) -> u8 {
        self.damage
    }

    pub fn new(damage: u8, max_hp: u8) -> Self {
        HouseDamage { damage, max_hp }
    }

    pub fn destroyed(self) -> bool {
        self.damage >= self.max_hp
    }

    /// Damaged and still standing: a heal charge can be spent on it.
    pub fn can_heal(self) -> bool {
        self.damage > 0 && !self.destroyed()
    }

    /// One hit. False when the house was already destroyed and nothing changed.
    fn hit(&mut self) -> bool {
        if self.destroyed() {
            return false;
        }
        self.damage += 1;
        true
    }

    /// One heal. False when there was nothing to heal.
    fn heal(&mut self) -> bool {
        if !self.can_heal() {
            return false;
        }
        self.damage -= 1;
        true
    }

    /// The gauge level, 1 to `GAUGE_LEVELS`: the damage as a part of the max HP, to the nearest level, and at least 1
    /// when damaged. None (the gauge hidden) at no damage.
    fn gauge_level(self) -> Option<u32> {
        if self.damage == 0 {
            return None;
        }
        let (damage, max_hp) = (u32::from(self.damage), u32::from(self.max_hp.max(1)));
        let nearest = (2 * GAUGE_LEVELS * damage + max_hp) / (2 * max_hp);
        Some(nearest.clamp(1, GAUGE_LEVELS))
    }
}

fn gauge_tag(level: u32) -> String {
    format!("Damage_{level}")
}

/// An enemy hit the house.
#[derive(Message, Clone, Copy, Debug)]
pub struct HouseHit {
    pub by: Entity,
}

/// The player spent a heal charge on the house. Send it only when `HouseDamage::can_heal`.
#[derive(Message, Clone, Copy, Debug)]
pub struct HealHouse;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    Hurt,
    Healed,
}

/// The house's damage changed. `at` is the house centre.
#[derive(Message, Clone, Copy, Debug, PartialEq)]
pub struct HouseChanged {
    pub change: Change,
    pub damage: u8,
    pub at: Vec2,
}

/// The hit that takes the last HP: the house is destroyed. Sent once.
#[derive(Message, Clone, Copy, Debug)]
pub struct HouseDestroyed;

/// The house grows and shrinks once about its centre.
#[derive(Component, Default)]
struct Pulse {
    elapsed: f32,
}

/// The scale of the pulse `elapsed` seconds after it started: up to `PULSE_SCALE` at half the time, back to 1 at the
/// end and after.
fn pulse_scale(elapsed: f32) -> f32 {
    let half = PULSE_SECONDS / 2.0;
    let up = 1.0 - ((elapsed - half).abs() / half).min(1.0);
    1.0 + (PULSE_SCALE - 1.0) * up
}

pub struct HousePlugin;

impl Plugin for HousePlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<HouseHit>()
            .add_message::<HealHouse>()
            .add_message::<HouseChanged>()
            .add_message::<HouseDestroyed>()
            .add_systems(
                Update,
                (change_damage, show_damage, back_to_idle, pulse).chain(),
            );
    }
}

fn change_damage(
    mut hits: MessageReader<HouseHit>,
    mut heals: MessageReader<HealHouse>,
    mut houses: Query<(&mut HouseDamage, &Transform), With<House>>,
    mut changed: MessageWriter<HouseChanged>,
    mut destroyed: MessageWriter<HouseDestroyed>,
) {
    let Ok((mut damage, transform)) = houses.single_mut() else {
        hits.clear();
        heals.clear();
        return;
    };
    let at = transform.translation.truncate();
    for hit in hits.read() {
        if !damage.hit() {
            continue;
        }
        info!("house: hit by {:?}, damage {}", hit.by, damage.damage());
        changed.write(HouseChanged {
            change: Change::Hurt,
            damage: damage.damage(),
            at,
        });
        if damage.destroyed() {
            info!("house: destroyed");
            destroyed.write(HouseDestroyed);
        }
    }
    for _ in heals.read() {
        if damage.heal() {
            info!("house: healed, damage {}", damage.damage());
            changed.write(HouseChanged {
                change: Change::Healed,
                damage: damage.damage(),
                at,
            });
        }
    }
}

/// What `show_damage` changes on the gauge.
type GaugeParts = (&'static mut AseAnimation, &'static mut Visibility);

/// On each change: the gauge shows the new damage, the house plays `Hurt` or `Heal` once, and pulses.
fn show_damage(
    mut commands: Commands,
    mut changed: MessageReader<HouseChanged>,
    mut houses: Query<(Entity, &HouseDamage, &mut AseAnimation), With<House>>,
    mut gauges: Query<GaugeParts, (With<Gauge>, Without<House>)>,
) {
    let Some(last) = changed.read().last() else {
        return;
    };
    let Ok((house, damage, mut ase)) = houses.single_mut() else {
        return;
    };
    let tag = match last.change {
        Change::Hurt => HURT,
        Change::Healed => HEAL,
    };
    ase.animation.play(tag, AnimationRepeat::Count(0));
    commands.entity(house).insert(Pulse::default());
    for (mut gauge, mut visibility) in &mut gauges {
        match damage.gauge_level() {
            Some(level) => {
                gauge.animation.play_loop(gauge_tag(level));
                *visibility = Visibility::Inherited;
            }
            None => *visibility = Visibility::Hidden,
        }
    }
}

/// `Hurt` and `Heal` play once, then the house loops `Idle` again.
fn back_to_idle(
    mut events: MessageReader<AnimationEvents>,
    mut houses: Query<&mut AseAnimation, With<House>>,
) {
    for event in events.read() {
        if let AnimationEvents::Finished(entity) = event
            && let Ok(mut ase) = houses.get_mut(*entity)
        {
            ase.animation.play_loop(IDLE);
        }
    }
}

fn pulse(
    mut commands: Commands,
    time: Res<Time>,
    mut houses: Query<(Entity, &mut Pulse, &mut Transform), With<House>>,
) {
    for (entity, mut pulse, mut transform) in &mut houses {
        pulse.elapsed += time.delta_secs();
        let scale = pulse_scale(pulse.elapsed);
        // x and y only: the gauge's draw order depends on scale.z staying 1 (`DrawNextToParent`).
        transform.scale = Vec3::new(scale, scale, 1.0);
        if pulse.elapsed >= PULSE_SECONDS {
            commands.entity(entity).remove::<Pulse>();
        }
    }
}

/// The cells of the blocked area of a house whose footprint has its bottom left cell at `anchor`.
pub fn solid_cells(anchor: IVec2) -> impl Iterator<Item = IVec2> {
    (0..SOLID_ROWS).flat_map(move |y| (0..SIZE).map(move |x| anchor + IVec2::new(x, y)))
}

/// The blocked area of a house whose footprint has its bottom left cell at `anchor`.
pub(crate) fn blocked_area(anchor: IVec2, cell_size: f32) -> Rect {
    let min = cell_corner(anchor, cell_size);
    Rect::from_corners(
        min,
        min + Vec2::new(SIZE as f32, SOLID_ROWS as f32) * cell_size,
    )
}

pub fn spawn_house(mut commands: Commands, server: Res<AssetServer>, house: Res<HouseCell>) {
    let corner = cell_corner(house.0, CELL_SIZE);
    let centre = corner + Vec2::splat(SIZE as f32 * CELL_SIZE / 2.0);
    commands
        .spawn((
            House,
            HouseDamage::default(),
            Blocker(blocked_area(house.0, CELL_SIZE)),
            SortAtBlocker,
            Transform::from_translation(centre.extend(0.0)),
            tag_sprite(&server, ART, IDLE),
        ))
        .with_child((
            Gauge,
            DrawNextToParent::Above,
            Visibility::Hidden,
            Transform::default(),
            tag_sprite(&server, GAUGE_ART, gauge_tag(1)),
        ));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::MAP_ORIGIN;

    #[test]
    fn the_house_blocks_its_lower_three_rows_only() {
        let area = blocked_area(IVec2::new(3, 2), 10.0);
        assert_eq!(
            area,
            Rect::from_corners(
                MAP_ORIGIN + Vec2::new(30.0, 20.0),
                MAP_ORIGIN + Vec2::new(70.0, 50.0)
            )
        );
        // The flow field's blocked cells are the same: columns 3 to 6, rows 2 to 4.
        let cells: Vec<IVec2> = solid_cells(IVec2::new(3, 2)).collect();
        let expected: Vec<IVec2> = (2..5)
            .flat_map(|y| (3..7).map(move |x| IVec2::new(x, y)))
            .collect();
        assert_eq!(cells, expected);
    }

    #[test]
    fn each_hit_adds_one_damage_up_to_the_max_hp_and_a_destroyed_house_takes_no_more() {
        for max_hp in [3, 5] {
            let mut damage = HouseDamage::new(0, max_hp);
            let hits: Vec<(bool, u8, bool)> = (0..=max_hp)
                .map(|_| (damage.hit(), damage.damage(), damage.destroyed()))
                .collect();
            let mut expected: Vec<(bool, u8, bool)> =
                (1..=max_hp).map(|hp| (true, hp, hp == max_hp)).collect();
            expected.push((false, max_hp, true));
            assert_eq!(hits, expected, "max HP {max_hp}");
        }
    }

    #[test]
    fn the_house_starts_undamaged_at_the_start_max_hp() {
        assert_eq!(HouseDamage::default(), HouseDamage::new(0, 3));
    }

    #[test]
    fn a_heal_takes_one_damage_off_never_below_zero_and_never_on_a_destroyed_house() {
        assert_eq!(
            [0, 1, 2, 3, 4].map(|damage| HouseDamage::new(damage, 3).can_heal()),
            [false, true, true, false, false]
        );
        assert_eq!(
            [0, 1, 4, 5].map(|damage| HouseDamage::new(damage, 5).can_heal()),
            [false, true, true, false]
        );
        for (damage, max_hp, healed, after) in [
            (0, 3, false, 0),
            (1, 3, true, 0),
            (2, 3, true, 1),
            (3, 3, false, 3),
            (4, 5, true, 3),
        ] {
            let mut house = HouseDamage::new(damage, max_hp);
            assert_eq!(
                (house.heal(), house.damage()),
                (healed, after),
                "{damage} of {max_hp}"
            );
        }
    }

    #[test]
    fn the_gauge_shows_the_nearest_tenth_of_the_max_hp_and_is_hidden_at_no_damage() {
        let levels = |max_hp: u8, damages: &[u8]| -> Vec<Option<u32>> {
            damages
                .iter()
                .map(|&damage| HouseDamage::new(damage, max_hp).gauge_level())
                .collect()
        };
        assert_eq!(levels(3, &[0, 1, 2, 3]), [None, Some(3), Some(7), Some(10)]);
        // A half rounds up: 1 of 4 is 2.5, 3 of 4 is 7.5.
        assert_eq!(
            levels(4, &[1, 2, 3, 4]),
            [Some(3), Some(5), Some(8), Some(10)]
        );
        // Less than half a level still shows the first level.
        assert_eq!(
            levels(30, &[1, 2, 4, 5, 30]),
            [Some(1), Some(1), Some(1), Some(2), Some(10)]
        );
        assert_eq!(gauge_tag(7), "Damage_7");
    }

    #[test]
    fn the_pulse_grows_to_its_top_at_half_time_and_is_back_to_one_at_the_end() {
        assert_eq!(pulse_scale(0.0), 1.0);
        assert!((pulse_scale(0.025) - 1.1).abs() < 1e-5);
        assert!((pulse_scale(0.05) - 1.2).abs() < 1e-6);
        assert!((pulse_scale(0.075) - 1.1).abs() < 1e-5);
        assert_eq!(pulse_scale(0.1), 1.0);
        assert_eq!(pulse_scale(0.3), 1.0);
    }
}
