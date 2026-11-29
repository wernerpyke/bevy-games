//! The house in the centre of the field. Its lower three rows block; the top row (roof and chimney) is passable, as
//! in the Pyxel game (`SPEC.md` section 5).
//!
//! Damage is Spinner hits minus heals, 0 to 3; the 4th hit destroys the house (`SPEC.md` section 7). A gauge drawn
//! over the house shows the damage (`adr-jt19`). The house plays `Hurt` or `Heal` once and pulses on each change.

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
/// The house footprint in cells.
const SIZE: i32 = 4;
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

/// The house's damage: 0 to 3, and 4 when destroyed.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HouseDamage(u8);

/// The hit that destroys the house.
const DESTROYED: u8 = 4;

impl HouseDamage {
    pub fn level(self) -> u8 {
        self.0
    }

    #[cfg(test)]
    pub fn at(level: u8) -> Self {
        HouseDamage(level)
    }

    /// Damaged and still standing: a heal charge can be spent on it.
    pub fn can_heal(self) -> bool {
        (1..DESTROYED).contains(&self.0)
    }

    /// One hit. False when the house was already destroyed and nothing changed.
    fn hit(&mut self) -> bool {
        if self.0 >= DESTROYED {
            return false;
        }
        self.0 += 1;
        true
    }

    /// One heal. False when there was nothing to heal.
    fn heal(&mut self) -> bool {
        if !self.can_heal() {
            return false;
        }
        self.0 -= 1;
        true
    }

    /// The gauge tag for this damage, or None when the gauge is hidden.
    fn gauge_tag(self) -> Option<&'static str> {
        match self.0 {
            0 => None,
            1 => Some("Damage_1"),
            2 => Some("Damage_2"),
            _ => Some("Damage_3"),
        }
    }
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

/// The 4th hit: the house is destroyed. Sent once. Game over comes with step 6 of the port.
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
        info!("house: hit by {:?}, damage {}", hit.by, damage.level());
        changed.write(HouseChanged {
            change: Change::Hurt,
            damage: damage.level(),
            at,
        });
        if damage.level() == DESTROYED {
            info!("house: destroyed");
            destroyed.write(HouseDestroyed);
        }
    }
    for _ in heals.read() {
        if damage.heal() {
            info!("house: healed, damage {}", damage.level());
            changed.write(HouseChanged {
                change: Change::Healed,
                damage: damage.level(),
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
        match damage.gauge_tag() {
            Some(tag) => {
                gauge.animation.play_loop(tag);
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

/// The blocked area of a house whose footprint has its bottom left cell at `anchor`.
fn blocked_area(anchor: IVec2, cell_size: f32) -> Rect {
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
            tag_sprite(&server, ART, "Damage_1"),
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
    }

    #[test]
    fn each_hit_adds_one_damage_up_to_destroyed_and_a_destroyed_house_takes_no_more() {
        let mut damage = HouseDamage::default();
        let levels: Vec<(bool, u8)> = (0..5).map(|_| (damage.hit(), damage.level())).collect();
        assert_eq!(
            levels,
            [(true, 1), (true, 2), (true, 3), (true, 4), (false, 4)]
        );
    }

    #[test]
    fn a_heal_takes_one_damage_off_never_below_zero_and_never_on_a_destroyed_house() {
        assert_eq!(
            [0, 1, 2, 3, 4].map(|level| HouseDamage(level).can_heal()),
            [false, true, true, true, false]
        );
        for (level, healed, after) in [(0, false, 0), (1, true, 0), (3, true, 2), (4, false, 4)] {
            let mut damage = HouseDamage(level);
            assert_eq!((damage.heal(), damage.level()), (healed, after), "{level}");
        }
    }

    #[test]
    fn the_gauge_is_hidden_at_no_damage_and_shows_each_level() {
        assert_eq!(
            [0, 1, 2, 3, 4].map(|level| HouseDamage(level).gauge_tag()),
            [
                None,
                Some("Damage_1"),
                Some("Damage_2"),
                Some("Damage_3"),
                Some("Damage_3")
            ]
        );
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
