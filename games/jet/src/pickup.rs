//! Pickups and power-ups (step 8, the user 2026-12-01). One spawn pool for all of them: the first at the start of level
//! `FIRST_PICKUP_LEVEL`, then every `PICKUP_GAP` seconds of game time, a kind is drawn (each with its weight) and put on a random free field cell at least `PICKUP_MIN_CELLS`
//! from the house. A pickup can be collected by the player's attack zone for `PICKUP_SECONDS`, then it goes.
//!
//! - `Star`: the house launches a burst of stars (`stars.rs`).
//! - `Shockwave`: the attack zone is 1 cell wider for 30 s (`balance.md` b6). Each one has its own 30 s, and they
//!   stack: the width is 3 plus 1 per running power-up. `PlayerStats` is the one place the width lives.

use bevy::prelude::*;
use game_kit::animation::tag_sprite;
use game_kit::cell_area::{CellArea, CellGrid};
use game_kit::depth::DepthSort;
use game_kit::hitbox::{HitBox, overlaps};
use game_kit::map_transition::OnCurrentMap;
use game_kit::rng::GameRng;
use game_kit::script::ScriptCommand;

use crate::camera::CELL_SIZE;
use crate::combat::swept_zone;
use crate::forest::Forest;
use crate::map::{CurrentMap, HouseCell, SIDE_FOREST_COLUMNS, cell_corner};
use crate::player::{BASE_ATTACK_WIDTH, Player, PlayerSet, PlayerStats, Travel};
use crate::spawning::LEVEL_SECONDS;

/// Seconds of game time between two pickups, about 10.7 (tuned by play). It was 12 s with 50/50 weights; the user
/// asked for stars 25% more often (2026-12-02), so the gap shrinks by the star weight's extra 0.125 of the pool and
/// shockwaves keep their old rate.
const PICKUP_GAP: f32 = 12.0 / 1.125;
/// The first pickup comes when this level starts: about 4 enemies on screen, 20 s (the user, 2026-12-02;
/// `balance.md`, "Difficulty ramp and pace").
const FIRST_PICKUP_LEVEL: u32 = 4;
/// A pickup lies at least this many cells from the house footprint (first value, tuned by play).
const PICKUP_MIN_CELLS: i32 = 6;
/// Seconds of game time a pickup can be collected before it goes (the user, 2026-12-01).
const PICKUP_SECONDS: f32 = 10.0;
/// How long one shockwave power-up lasts, and how many cells it adds to the attack zone (the user, 2026-12-01).
const SHOCKWAVE_SECONDS: f32 = 30.0;
const SHOCKWAVE_EXTRA_CELLS: f32 = 1.0;
/// The tag every pickup loops while it lies on the field (ping-pong in the file).
const LOOP: &str = "Loop";
/// The script command `pickup:<kind>:<column>:<row>` (rows from the top, as on the F3 grid).
pub const PICKUP_COMMAND: &str = "pickup";

/// The kinds of pickup. A new kind is a new row of the tables below and its own art.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub enum PickupKind {
    Star,
    Shockwave,
}

impl PickupKind {
    pub const ALL: [PickupKind; 2] = [PickupKind::Star, PickupKind::Shockwave];

    fn art(self) -> &'static str {
        match self {
            PickupKind::Star => "art/pickup_star.aseprite",
            PickupKind::Shockwave => "art/power_shockwave.aseprite",
        }
    }

    /// The share of the spawn pool (first values 50/50, the user 2026-12-01; stars 25% more often, the user
    /// 2026-12-02, with `PICKUP_GAP`).
    fn weight(self) -> f32 {
        match self {
            PickupKind::Star => 1.25,
            PickupKind::Shockwave => 1.0,
        }
    }

    fn name(self) -> &'static str {
        match self {
            PickupKind::Star => "star",
            PickupKind::Shockwave => "shockwave",
        }
    }

    fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.name() == name)
    }

    /// The kind for a `roll` in 0 to 1, each with its share of the total weight.
    fn pick(roll: f32) -> Self {
        let total: f32 = Self::ALL.iter().map(|k| k.weight()).sum();
        let mut left = roll * total;
        for kind in Self::ALL {
            if left < kind.weight() {
                return kind;
            }
            left -= kind.weight();
        }
        Self::ALL[Self::ALL.len() - 1]
    }
}

/// A pickup on the field, with the seconds of game time it stays. Spawned during play, so the kit removes it with
/// its map (F1, a restart).
#[derive(Component, Debug, PartialEq)]
#[require(OnCurrentMap)]
pub struct Pickup {
    left: f32,
}

impl Pickup {
    fn new() -> Self {
        Self {
            left: PICKUP_SECONDS,
        }
    }

    /// Counts down `seconds`. False when the pickup's time is over.
    fn tick(&mut self, seconds: f32) -> bool {
        self.left -= seconds;
        self.left > 0.0
    }
}

/// The player's attack zone swept over a pickup of `kind`.
#[derive(Message, Clone, Copy, Debug)]
pub struct PickupCollected {
    pub kind: PickupKind,
}

/// Seconds of game time to the next pickup.
#[derive(Resource, Debug)]
pub struct PickupDirector {
    until_next: f32,
}

impl Default for PickupDirector {
    fn default() -> Self {
        Self {
            until_next: FIRST_PICKUP_LEVEL as f32 * LEVEL_SECONDS,
        }
    }
}

/// The running power-ups: the seconds left of each shockwave power-up.
#[derive(Resource, Default, Debug, PartialEq)]
pub struct PowerUps {
    shockwaves: Vec<f32>,
}

impl PowerUps {
    /// Counts down `seconds` and drops the power-ups that have run out.
    fn tick(&mut self, seconds: f32) {
        for left in &mut self.shockwaves {
            *left -= seconds;
        }
        self.shockwaves.retain(|left| *left > 0.0);
    }

    /// The attack zone width with these power-ups running (`balance.md` b6).
    fn attack_width(&self) -> f32 {
        BASE_ATTACK_WIDTH + self.shockwaves.len() as f32 * SHOCKWAVE_EXTRA_CELLS
    }
}

pub struct PickupPlugin;

impl Plugin for PickupPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PickupDirector>()
            .init_resource::<PowerUps>()
            .add_message::<PickupCollected>()
            .add_systems(
                Update,
                (
                    (
                        place_pickups,
                        collect,
                        expire_pickups,
                        power_up,
                        run_down_power_ups,
                    )
                        .chain()
                        .after(PlayerSet),
                    script_pickup,
                )
                    .in_set(crate::flow::GameplaySet),
            );
    }
}

/// The new run's pickup timer and power-ups. Called with the other counts from the map's `load` hook.
pub fn reset(world: &mut World) {
    world.insert_resource(PickupDirector::default());
    world.insert_resource(PowerUps::default());
    world.insert_resource(PlayerStats::default());
}

/// The cells where a pickup may be put: free field cells (not forest, not the side forest columns, not the house
/// footprint) at least `min` cells (8 neighbours, a square) from the house footprint, and not `taken`.
fn free_cells(forest: &CellGrid, house: IVec2, min: i32, taken: &[IVec2]) -> Vec<IVec2> {
    let size = forest.size();
    let house_max = house + IVec2::splat(crate::house::SIZE - 1);
    let mut cells = Vec::new();
    for y in 0..size.y {
        for x in SIDE_FOREST_COLUMNS..size.x - SIDE_FOREST_COLUMNS {
            let cell = IVec2::new(x, y);
            let gap = (house - cell).max(cell - house_max).max(IVec2::ZERO);
            let in_house = gap == IVec2::ZERO;
            if forest.get(cell) || in_house || gap.x.max(gap.y) < min || taken.contains(&cell) {
                continue;
            }
            cells.push(cell);
        }
    }
    cells
}

fn spawn_pickup(commands: &mut Commands, server: &AssetServer, kind: PickupKind, cell: IVec2) {
    let half = CELL_SIZE / 2.0;
    let centre = cell_corner(cell, CELL_SIZE) + Vec2::splat(half);
    debug!("pickup: {kind:?} at cell {cell} ({centre})");
    commands.spawn((
        Pickup::new(),
        kind,
        HitBox {
            offset: Vec2::ZERO,
            half_size: Vec2::splat(half),
        },
        DepthSort { feet_offset: half },
        Transform::from_translation(centre.extend(0.0)),
        tag_sprite(server, kind.art(), LOOP),
    ));
}

/// Every `PICKUP_GAP` seconds of game time, a pickup of a random kind on a random free cell.
#[allow(clippy::too_many_arguments)]
fn place_pickups(
    mut commands: Commands,
    server: Res<AssetServer>,
    time: Res<Time>,
    mut director: ResMut<PickupDirector>,
    mut rng: ResMut<GameRng>,
    house: Option<Res<HouseCell>>,
    forests: Query<&CellArea, With<Forest>>,
    pickups: Query<&Transform, With<Pickup>>,
) {
    director.until_next -= time.delta_secs();
    if director.until_next > 0.0 {
        return;
    }
    director.until_next += PICKUP_GAP;
    let (Some(house), Ok(forest)) = (house, forests.single()) else {
        return;
    };
    let taken: Vec<IVec2> = pickups
        .iter()
        .map(|t| forest.cell_at(t.translation.truncate()))
        .collect();
    let cells = free_cells(forest.grid(), house.0, PICKUP_MIN_CELLS, &taken);
    if cells.is_empty() {
        warn!("pickup: no free cell for a pickup");
        return;
    }
    let cell = cells[(rng.next_u64() % cells.len() as u64) as usize];
    let kind = PickupKind::pick(rng.range(0.0, 1.0));
    spawn_pickup(&mut commands, &server, kind, cell);
}

/// A pickup that the attack zone the moving player swept this frame overlaps is collected.
fn collect(
    mut commands: Commands,
    stats: Res<PlayerStats>,
    players: Query<&Travel, With<Player>>,
    pickups: Query<(Entity, &PickupKind, &Transform, &HitBox), With<Pickup>>,
    mut collected: MessageWriter<PickupCollected>,
) {
    let Some(stroke) = players.iter().find_map(|travel| travel.0) else {
        return;
    };
    let zone = swept_zone(
        stroke.from,
        stroke.to,
        stroke.dir,
        CELL_SIZE,
        stats.attack_width,
    );
    for (entity, kind, transform, hit_box) in &pickups {
        let at = transform.translation.truncate();
        if overlaps(zone, hit_box.rect_at(at)) {
            debug!("pickup: collected {kind:?} at {at}");
            commands.entity(entity).despawn();
            collected.write(PickupCollected { kind: *kind });
        }
    }
}

/// A pickup that was not collected in time goes (after `collect`, so one swept in its last frame still counts).
fn expire_pickups(
    mut commands: Commands,
    time: Res<Time>,
    mut pickups: Query<(Entity, &PickupKind, &mut Pickup)>,
) {
    for (entity, kind, mut pickup) in &mut pickups {
        if !pickup.tick(time.delta_secs()) {
            debug!("pickup: {kind:?} {entity:?} expired");
            commands.entity(entity).despawn();
        }
    }
}

/// A shockwave pickup starts a power-up of its own.
fn power_up(mut collected: MessageReader<PickupCollected>, mut power_ups: ResMut<PowerUps>) {
    for message in collected.read() {
        if message.kind == PickupKind::Shockwave {
            power_ups.shockwaves.push(SHOCKWAVE_SECONDS);
            info!(
                "pickup: shockwave power-up, {} running",
                power_ups.shockwaves.len()
            );
        }
    }
}

/// Counts the power-ups down in game time and keeps `PlayerStats` in step. Stats change only when the width does, so
/// the shockwave sprite is fitted only then.
fn run_down_power_ups(
    time: Res<Time>,
    mut power_ups: ResMut<PowerUps>,
    mut stats: ResMut<PlayerStats>,
) {
    power_ups.tick(time.delta_secs());
    let width = power_ups.attack_width();
    if stats.attack_width != width {
        debug!("pickup: attack width {} cells", width);
        stats.attack_width = width;
    }
}

/// The script command `pickup:<kind>:<column>:<row>`: one pickup on a map cell (rows from the top).
fn script_pickup(
    mut commands: Commands,
    mut script: MessageReader<ScriptCommand>,
    server: Res<AssetServer>,
    map: Option<Res<CurrentMap>>,
    house: Option<Res<HouseCell>>,
    forests: Query<&CellArea, With<Forest>>,
) {
    for command in script.read().filter(|c| c.name == PICKUP_COMMAND) {
        let parsed = match (command.args.as_slice(), map.as_ref()) {
            ([kind, x, row], Some(map)) => PickupKind::from_name(kind)
                .zip(x.parse::<i32>().ok())
                .zip(row.parse::<i32>().ok())
                .map(|((kind, x), row)| (kind, IVec2::new(x, map.map.size.y - 1 - row))),
            _ => None,
        };
        // Any free field cell, also near the house, but never on the forest or the house.
        let free = |cell: IVec2| match (house.as_ref(), forests.single()) {
            (Some(house), Ok(forest)) => free_cells(forest.grid(), house.0, 0, &[]).contains(&cell),
            _ => false,
        };
        match parsed {
            Some((kind, cell)) if free(cell) => spawn_pickup(&mut commands, &server, kind, cell),
            Some((_, cell)) => warn!(
                "pickup: cell {cell} (from the bottom) is not a free field cell, {:?} skipped",
                command.args
            ),
            None => warn!(
                "pickup: `pickup:<star|shockwave>:<column>:<row>` got {:?}",
                command.args
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn b6_each_shockwave_power_up_adds_one_cell_for_its_own_30_seconds() {
        let mut power_ups = PowerUps::default();
        assert_eq!(power_ups.attack_width(), 3.0);
        power_ups.shockwaves.push(SHOCKWAVE_SECONDS);
        assert_eq!(power_ups.attack_width(), 4.0);
        power_ups.tick(20.0);
        power_ups.shockwaves.push(SHOCKWAVE_SECONDS);
        assert_eq!(power_ups.attack_width(), 5.0, "they stack");
        // The first ends at 30 s, the second runs on to 50 s.
        power_ups.tick(9.5);
        assert_eq!(power_ups.attack_width(), 5.0);
        power_ups.tick(0.5);
        assert_eq!(power_ups.attack_width(), 4.0);
        power_ups.tick(19.75);
        assert_eq!(power_ups.attack_width(), 4.0);
        power_ups.tick(0.25);
        assert_eq!(power_ups, PowerUps::default());
    }

    #[test]
    fn a_pickup_can_be_collected_for_ten_seconds() {
        let mut pickup = Pickup::new();
        assert!(pickup.tick(9.5));
        assert!(pickup.tick(0.25));
        assert_eq!(pickup, Pickup { left: 0.25 });
        assert!(!pickup.tick(0.25));
    }

    #[test]
    fn the_kinds_share_the_pool_by_weight() {
        assert_eq!(PickupKind::pick(0.0), PickupKind::Star);
        assert_eq!(PickupKind::pick(0.555), PickupKind::Star);
        assert_eq!(PickupKind::pick(0.556), PickupKind::Shockwave);
        assert_eq!(PickupKind::pick(0.999), PickupKind::Shockwave);
        assert_eq!(PickupKind::pick(1.0), PickupKind::Shockwave);
    }

    #[test]
    fn stars_come_25_percent_more_often_than_before_and_shockwaves_as_often() {
        // Before 2026-12-02: one pickup every 12 s, 50/50, so each kind once per 24 s.
        let total: f32 = PickupKind::ALL.iter().map(|k| k.weight()).sum();
        let per_second = |kind: PickupKind| kind.weight() / total / PICKUP_GAP;
        let before = 0.5 / 12.0;
        assert!((per_second(PickupKind::Star) / before - 1.25).abs() < 1e-4);
        assert!((per_second(PickupKind::Shockwave) / before - 1.0).abs() < 1e-4);
    }

    #[test]
    fn kinds_are_named_in_the_script_command() {
        for kind in PickupKind::ALL {
            assert_eq!(PickupKind::from_name(kind.name()), Some(kind));
        }
        assert_eq!(PickupKind::from_name("diamond"), None);
    }

    #[test]
    fn a_pickup_goes_on_a_free_field_cell_far_enough_from_the_house_and_not_on_another() {
        // 30 x 14 cells: the side forest is columns 0 to 9 and 20 to 29, the field columns 10 to 19. The house
        // footprint is cells (14, 5) to (17, 8). Forest at (11, 1).
        let mut forest = CellGrid::new(IVec2::new(30, 14));
        forest.set(IVec2::new(11, 1), true);
        let cells = free_cells(&forest, IVec2::new(14, 5), 4, &[IVec2::new(10, 13)]);
        // Field columns only.
        assert!(cells.iter().all(|c| (10..20).contains(&c.x)));
        // 4 or more from the footprint on one axis: below y 2 (5 - 4 + 1), above y 11, left of x 11.
        for cell in [
            IVec2::new(10, 5),
            IVec2::new(19, 0),
            IVec2::new(15, 12),
            IVec2::new(13, 1),
        ] {
            assert!(cells.contains(&cell), "{cell}");
        }
        for cell in [
            IVec2::new(11, 5),
            IVec2::new(15, 2),
            IVec2::new(19, 11),
            IVec2::new(11, 1),
            IVec2::new(10, 13),
        ] {
            assert!(!cells.contains(&cell), "{cell}");
        }
        // Field 10 x 14 = 140 cells; within 3 of the footprint: x 11 to 19 (9) by y 2 to 11 (10) = 90; minus the
        // forest cell and the taken cell.
        assert_eq!(cells.len(), 140 - 90 - 2);
        // At distance 0 (the script command): every field cell but the forest and the 4 x 4 house footprint.
        let near = free_cells(&forest, IVec2::new(14, 5), 0, &[]);
        assert_eq!(near.len(), 140 - 1 - 16);
        assert!(near.contains(&IVec2::new(13, 5)) && near.contains(&IVec2::new(18, 8)));
        assert!(!near.contains(&IVec2::new(14, 5)) && !near.contains(&IVec2::new(17, 8)));
    }
}
