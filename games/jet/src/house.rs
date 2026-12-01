//! The house in the centre of the field. Its lower three rows block; the top row (roof and chimney) is passable, as
//! in the Pyxel game (`SPEC.md` section 5).
//!
//! Damage is enemy hits minus heals, one HP each. The house is destroyed by a hit that pushes the damage above its
//! max HP (`SPEC.md` section 7). A liquid fills the house interior from the floor: its height is the damage as a part
//! of the max HP, with a sloshing surface on top (`adr-jt25`). The house plays `Hurt` or `Heal` once and pulses on
//! each change.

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
/// The sloshing surface of the fill: 72 × 17, its bottom row solid fill colour.
const SLOSH_ART: &str = "art/house_damage.aseprite";
const SLOSH_TAG: &str = "Loop";
const SLOSH_HEIGHT: f32 = 17.0;
/// The house interior in `house.aseprite` pixels, local to the house centre (the 128 × 128 canvas): columns 28 to 99,
/// the floor under row 113, and full under row 50, where the roof begins.
const FILL_WIDTH: f32 = 72.0;
const FILL_FLOOR_Y: f32 = -50.0;
const FILL_FULL: f32 = 63.0;
/// The fill colour, the same red as the slosh's bottom row, at the slosh layer's alpha.
const FILL_COLOR: Color = Color::srgba(239.0 / 255.0, 0.0, 0.0, 0.7);
/// A change of the fill height eases out over this time.
const FILL_SECONDS: f32 = 0.3;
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

/// The solid part of the fill, a child of the house.
#[derive(Component)]
struct FillBar;

/// The sloshing surface on top of the fill, a child of the house.
#[derive(Component)]
struct Slosh;

/// The fill height shown now, in art pixels, and where it is moving.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
struct Fill {
    from: f32,
    to: f32,
    elapsed: f32,
}

impl Fill {
    fn shown(self) -> f32 {
        eased_fill(self.from, self.to, self.elapsed)
    }

    fn moving(self) -> bool {
        self.elapsed < FILL_SECONDS
    }
}

/// The fill height `elapsed` seconds after a change from `from` to `to` started: eases out (cubic), `to` from
/// `FILL_SECONDS` on.
fn eased_fill(from: f32, to: f32, elapsed: f32) -> f32 {
    let t = (elapsed / FILL_SECONDS).clamp(0.0, 1.0);
    let eased = 1.0 - (1.0 - t).powi(3);
    from + (to - from) * eased
}

/// Where the fill parts go for a fill `height` (rounded to whole art pixels), local to the house centre. The slosh's
/// bottom row is the top row of the fill, and the bar stops under it, so the two alphas never overlap.
#[derive(Clone, Copy, Debug, PartialEq)]
struct FillLayout {
    /// The bar's centre y and height. None when the slosh alone fills it (height 1) or nothing does.
    bar: Option<(f32, f32)>,
    /// The slosh's centre y. None at no fill.
    slosh: Option<f32>,
}

fn fill_layout(height: f32) -> FillLayout {
    let height = height.round();
    if height < 1.0 {
        return FillLayout {
            bar: None,
            slosh: None,
        };
    }
    let bar_height = height - 1.0;
    FillLayout {
        bar: (bar_height > 0.0).then_some((FILL_FLOOR_Y + bar_height / 2.0, bar_height)),
        slosh: Some(FILL_FLOOR_Y + bar_height + SLOSH_HEIGHT / 2.0),
    }
}

/// The house's damage in HP, from 0 up to `max_hp` (full). One more hit destroys it.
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

    /// A hit pushed the damage above the max HP.
    pub fn destroyed(self) -> bool {
        self.damage > self.max_hp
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

    /// The fill height in art pixels: the damage as a part of the max HP, of `FILL_FULL`, to the nearest pixel. Full
    /// at the max HP and above.
    fn fill_height(self) -> f32 {
        let max_hp = f32::from(self.max_hp.max(1));
        let share = f32::from(self.damage).min(max_hp) / max_hp;
        (FILL_FULL * share).round()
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

/// The hit that pushes the damage above the max HP: the house is destroyed. Sent once.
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
                (change_damage, show_damage, draw_fill, back_to_idle, pulse).chain(),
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

/// On each change: the fill starts moving to the new damage, the house plays `Hurt` or `Heal` once, and pulses.
fn show_damage(
    mut commands: Commands,
    mut changed: MessageReader<HouseChanged>,
    mut houses: Query<(Entity, &HouseDamage, &mut Fill, &mut AseAnimation), With<House>>,
) {
    let Some(last) = changed.read().last() else {
        return;
    };
    let Ok((house, damage, mut fill, mut ase)) = houses.single_mut() else {
        return;
    };
    let tag = match last.change {
        Change::Hurt => HURT,
        Change::Healed => HEAL,
    };
    ase.animation.play(tag, AnimationRepeat::Count(0));
    commands.entity(house).insert(Pulse::default());
    *fill = Fill {
        from: fill.shown(),
        to: damage.fill_height(),
        elapsed: 0.0,
    };
}

type BarParts = (
    &'static mut Sprite,
    &'static mut Transform,
    &'static mut Visibility,
);
type SloshParts = (&'static mut Transform, &'static mut Visibility);

/// While the fill moves, places the bar and the slosh at its height, in whole art pixels.
fn draw_fill(
    time: Res<Time>,
    mut houses: Query<&mut Fill, With<House>>,
    mut bars: Query<BarParts, (With<FillBar>, Without<Slosh>)>,
    mut sloshes: Query<SloshParts, (With<Slosh>, Without<FillBar>)>,
) {
    let Ok(mut fill) = houses.single_mut() else {
        return;
    };
    if !fill.moving() {
        return;
    }
    fill.elapsed += time.delta_secs();
    let layout = fill_layout(fill.shown());
    for (mut sprite, mut transform, mut visibility) in &mut bars {
        match layout.bar {
            Some((y, height)) => {
                sprite.custom_size = Some(Vec2::new(FILL_WIDTH, height));
                transform.translation.y = y;
                *visibility = Visibility::Inherited;
            }
            None => *visibility = Visibility::Hidden,
        }
    }
    for (mut transform, mut visibility) in &mut sloshes {
        match layout.slosh {
            Some(y) => {
                transform.translation.y = y;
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
        // x and y only: the fill's draw order depends on scale.z staying 1 (`DrawNextToParent`).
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
            // Done moving at no fill: the parts below stay hidden until the first hit.
            Fill {
                elapsed: FILL_SECONDS,
                ..default()
            },
            Blocker(blocked_area(house.0, CELL_SIZE)),
            SortAtBlocker,
            Transform::from_translation(centre.extend(0.0)),
            tag_sprite(&server, ART, IDLE),
        ))
        .with_children(|house| {
            // The bar and the slosh never overlap (`fill_layout`), so they share one side of the house.
            house.spawn((
                FillBar,
                DrawNextToParent::Above,
                Visibility::Hidden,
                Transform::default(),
                Sprite::from_color(FILL_COLOR, Vec2::new(FILL_WIDTH, 1.0)),
            ));
            house.spawn((
                Slosh,
                DrawNextToParent::Above,
                Visibility::Hidden,
                Transform::default(),
                tag_sprite(&server, SLOSH_ART, SLOSH_TAG),
            ));
        });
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
    fn each_hit_adds_one_damage_the_hit_after_the_max_hp_destroys_and_a_destroyed_house_takes_no_more()
     {
        for max_hp in [3, 5] {
            let mut damage = HouseDamage::new(0, max_hp);
            let hits: Vec<(bool, u8, bool)> = (0..=max_hp + 1)
                .map(|_| (damage.hit(), damage.damage(), damage.destroyed()))
                .collect();
            let mut expected: Vec<(bool, u8, bool)> =
                (1..=max_hp + 1).map(|hp| (true, hp, hp > max_hp)).collect();
            expected.push((false, max_hp + 1, true));
            assert_eq!(hits, expected, "max HP {max_hp}");
        }
    }

    #[test]
    fn the_house_starts_undamaged_at_the_start_max_hp() {
        assert_eq!(HouseDamage::default(), HouseDamage::new(0, 3));
    }

    #[test]
    fn a_heal_takes_one_damage_off_never_below_zero_and_never_on_a_destroyed_house() {
        // A full house (damage = max HP) still stands and can be healed.
        assert_eq!(
            [0, 1, 2, 3, 4].map(|damage| HouseDamage::new(damage, 3).can_heal()),
            [false, true, true, true, false]
        );
        assert_eq!(
            [0, 1, 5, 6].map(|damage| HouseDamage::new(damage, 5).can_heal()),
            [false, true, true, false]
        );
        for (damage, max_hp, healed, after) in [
            (0, 3, false, 0),
            (1, 3, true, 0),
            (3, 3, true, 2),
            (4, 3, false, 4),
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
    fn the_fill_is_the_damage_share_of_63_pixels_to_the_nearest_pixel_and_full_from_the_max_hp() {
        let heights = |max_hp: u8, damages: &[u8]| -> Vec<f32> {
            damages
                .iter()
                .map(|&damage| HouseDamage::new(damage, max_hp).fill_height())
                .collect()
        };
        assert_eq!(heights(3, &[0, 1, 2, 3, 4]), [0.0, 21.0, 42.0, 63.0, 63.0]);
        // 15.75, 31.5 (a half rounds away from zero), 47.25.
        assert_eq!(heights(4, &[1, 2, 3, 4]), [16.0, 32.0, 47.0, 63.0]);
        assert_eq!(heights(7, &[1, 6, 7]), [9.0, 54.0, 63.0]);
        // 0.25 rounds to no fill.
        assert_eq!(heights(252, &[1, 2]), [0.0, 1.0]);
    }

    #[test]
    fn the_slosh_sits_on_the_bar_with_its_bottom_row_as_the_top_row_of_the_fill() {
        let none = FillLayout {
            bar: None,
            slosh: None,
        };
        assert_eq!(fill_layout(0.0), none);
        assert_eq!(fill_layout(0.4), none);
        // One row: the slosh's bottom row alone, on the floor.
        assert_eq!(
            fill_layout(1.0),
            FillLayout {
                bar: None,
                slosh: Some(FILL_FLOOR_Y + 8.5),
            }
        );
        // 21 rows: the bar fills 20 from the floor, the slosh's bottom row is the 21st.
        assert_eq!(
            fill_layout(20.6),
            FillLayout {
                bar: Some((FILL_FLOOR_Y + 10.0, 20.0)),
                slosh: Some(FILL_FLOOR_Y + 20.0 + 8.5),
            }
        );
        // Full: the fill's top row is the row under the roof line (art row 51, local y 12 to 13).
        let full = fill_layout(FILL_FULL);
        assert_eq!(full.bar, Some((-50.0 + 31.0, 62.0)));
        assert_eq!(full.slosh.map(|y| y - SLOSH_HEIGHT / 2.0), Some(12.0));
    }

    #[test]
    fn the_fill_eases_out_from_where_it_is_to_the_new_height() {
        assert_eq!(eased_fill(10.0, 40.0, 0.0), 10.0);
        // Half the time: 1 - 0.5³ = 0.875 of the way.
        assert!((eased_fill(10.0, 40.0, FILL_SECONDS / 2.0) - 36.25).abs() < 1e-4);
        assert_eq!(eased_fill(10.0, 40.0, FILL_SECONDS), 40.0);
        assert_eq!(eased_fill(10.0, 40.0, 5.0), 40.0);
        // Down (a heal) too.
        assert!((eased_fill(40.0, 10.0, FILL_SECONDS / 2.0) - 13.75).abs() < 1e-4);
        let fill = Fill {
            from: 0.0,
            to: 21.0,
            elapsed: FILL_SECONDS - 0.01,
        };
        assert!(fill.moving());
        assert!(
            !Fill {
                elapsed: FILL_SECONDS,
                ..fill
            }
            .moving()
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
