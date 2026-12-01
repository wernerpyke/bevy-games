//! Enemies: they come in from the field edges and raid the house (`SPEC.md` section 6). Two kinds: the Spinner and
//! the slime, a 2 x 2 cell body with 2 HP that ricochets on its first hit (`ricochet.rs`). The kit spawner places
//! them (`spawning.rs`), a flow field with steering walks them around trees (`swarm.rs`, `adr-jt22`; one set of
//! fields per body width, `adr-x67`), and the Jet strategy `RaidHouse` picks their goal. An enemy hits the house when
//! it arrives at its target point next to the house (`adr-jt17`). Rules: `docs/balance.md`.

use bevy::prelude::*;
use bevy_aseprite_ultra::prelude::{AnimationEvents, AnimationRepeat, AseAnimation};
use game_kit::animation::tag_sprite;
use game_kit::depth::DepthSort;
use game_kit::hitbox::HitBox;
use game_kit::movement::{MoveGoal, MoveState, Stunned};
use game_kit::projectile::ProjectileTarget;
use game_kit::rng::GameRng;
use game_kit::spawner::{SpawnRequest, SpawnedBy};

use crate::camera::CELL_SIZE;
use crate::house::HouseHit;
use crate::map::{HouseCell, cell_corner};
use crate::spawning::{Director, pick_kind};
use crate::swarm::{SwarmFields, SwarmSet, Swarmer};

const MOVE: &str = "Move";
const KILL: &str = "Kill";
/// Played once when the player kills the enemy.
pub const DIE: &str = "Die";
/// Loops after a hit that did not kill, on a kind that ricochets (the slime).
pub const MOVE_DAMAGED: &str = "Move_Damaged";

/// The Spinner's speed in cells per second (`adr-jt4`).
const SPINNER_CELLS_PER_SECOND: f32 = 3.75;

/// The kinds of enemy. A new kind is a new row of the tables below and its own art.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnemyKind {
    Spinner,
    Slime,
}

impl EnemyKind {
    pub const ALL: [EnemyKind; 2] = [EnemyKind::Spinner, EnemyKind::Slime];

    /// World units per second. The slime is half as fast as the Spinner (`balance.md` b7).
    pub fn speed(self) -> f32 {
        match self {
            EnemyKind::Spinner => SPINNER_CELLS_PER_SECOND * CELL_SIZE,
            EnemyKind::Slime => SPINNER_CELLS_PER_SECOND / 2.0 * CELL_SIZE,
        }
    }

    /// The body's width and height in cells. The sprite is this size, with the feet at its bottom middle.
    pub fn width(self) -> f32 {
        match self {
            EnemyKind::Spinner => 1.0,
            EnemyKind::Slime => 2.0,
        }
    }

    /// The body the attack zone and stars hit, about the sprite centre (the `Transform`): the whole sprite square.
    pub fn hit_box(self) -> HitBox {
        HitBox {
            offset: Vec2::ZERO,
            half_size: Vec2::splat(self.feet_offset()),
        }
    }

    /// How far the sprite centre is above the feet: half the body.
    pub fn feet_offset(self) -> f32 {
        self.width() * CELL_SIZE / 2.0
    }

    pub fn art(self) -> &'static str {
        match self {
            EnemyKind::Spinner => "art/spinner.aseprite",
            EnemyKind::Slime => "art/slime.aseprite",
        }
    }

    /// Hits it takes to die (`balance.md` b1, b2).
    pub fn hp(self) -> u8 {
        match self {
            EnemyKind::Spinner => 1,
            EnemyKind::Slime => 2,
        }
    }

    /// Whether a hit that does not kill launches it away (`ricochet.rs`).
    pub fn ricochets(self) -> bool {
        matches!(self, EnemyKind::Slime)
    }

    /// Whether the art faces right and is flipped while the enemy moves left (the user, 2026-12-01). The Spinner
    /// looks the same from both sides.
    pub fn flips(self) -> bool {
        matches!(self, EnemyKind::Slime)
    }

    /// The name in script commands and spawn parameters.
    pub fn name(self) -> &'static str {
        match self {
            EnemyKind::Spinner => "spinner",
            EnemyKind::Slime => "slime",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.name() == name)
    }
}

#[derive(Component)]
pub struct Enemy;

/// The hits an enemy can still take. Each hit (the player's attack zone or a star) takes 1; at 0 it dies.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct EnemyHp(pub u8);

/// What one hit did to an enemy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HitOutcome {
    /// It still has HP.
    Hurt,
    /// The hit took its last HP.
    Killed,
    /// It had none left (a second hit in the same frame as the kill): nothing happens.
    AlreadyDead,
}

impl EnemyHp {
    pub fn take_hit(&mut self) -> HitOutcome {
        match self.0 {
            0 => HitOutcome::AlreadyDead,
            1 => {
                self.0 = 0;
                HitOutcome::Killed
            }
            _ => {
                self.0 -= 1;
                HitOutcome::Hurt
            }
        }
    }
}

/// Set the moment an enemy hits the house or is killed. No check sees it again (`adr-jt11`), and it is
/// removed when its last animation ends.
#[derive(Component)]
pub struct Dead;

/// The filter for enemies that are still in play.
pub type Alive = (With<Enemy>, Without<Dead>);

/// The Jet strategy: walk to one of the target points next to the house. `target` is the index into `target_feet_for`.
#[derive(Component, Clone, Copy, Debug)]
pub struct RaidHouse {
    pub target: usize,
}

/// The enemy systems that run after the kit moved the enemies: house hits, removal. Kills run before it, so an enemy
/// killed in the frame it arrives does not also hit the house.
#[derive(SystemSet, Debug, Hash, PartialEq, Eq, Clone)]
pub struct EnemySet;

pub struct EnemyPlugin;

impl Plugin for EnemyPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, spawn_enemies)
            .add_systems(Update, raid_house.before(SwarmSet))
            .add_systems(
                Update,
                (hit_house, remove_finished, report_stuck, face_movement)
                    .chain()
                    .in_set(EnemySet),
            )
            .configure_sets(Update, EnemySet.after(SwarmSet));
    }
}

/// The feet points an enemy with a body `width` cells square walks to, next to the house whose footprint (4 x 4
/// cells) has its bottom left cell at `anchor`, so the body touches the house: beside it, the body's middle on the
/// middle of the second house row from the top; below it, the body lined up with the house's left or right wall. For
/// a one-cell body these are the cells of `SPEC.md` section 6, relative to the house's top left cell (x right, y
/// down): left (-1, +1), right (+4, +1), below left (0, +4), below right (+3, +4), with the feet at the bottom middle
/// of the cell.
pub fn target_feet_for(anchor: IVec2, cell_size: f32, width: f32) -> [Vec2; 4] {
    let half = width / 2.0;
    let side_y = 2.5 - half;
    [
        (-half, side_y),
        (4.0 + half, side_y),
        (half, -width),
        (4.0 - half, -width),
    ]
    .map(|(x, y)| cell_corner(anchor, cell_size) + Vec2::new(x, y) * cell_size)
}

/// The sideways share of a move (x of the unit direction) past which the facing changes. Below it (a move that is
/// mostly up or down) the enemy keeps facing the way it did, so a wandering path does not make it flicker.
const TURN_SHARE: f32 = 0.2;

/// Whether an enemy moving along `direction` (a unit vector) faces left, when it faced left before or not.
fn faces_left(direction: Vec2, was_left: bool) -> bool {
    if direction.x < -TURN_SHARE {
        true
    } else if direction.x > TURN_SHARE {
        false
    } else {
        was_left
    }
}

/// A kind that flips faces the way it walks (its `MoveState` facing). While it ricochets it spins and keeps its facing.
fn face_movement(
    mut enemies: Query<
        (
            &EnemyKind,
            &MoveState,
            Option<&crate::ricochet::Ricochet>,
            &mut Sprite,
        ),
        Alive,
    >,
) {
    for (kind, state, ricochet, mut sprite) in &mut enemies {
        if !kind.flips() {
            continue;
        }
        let direction = match ricochet {
            // It spins while it flies; it faces its way again when it walks.
            Some(_) => continue,
            None if state.walking => state.facing,
            None => continue,
        };
        let left = faces_left(direction, sprite.flip_x);
        if sprite.flip_x != left {
            sprite.flip_x = left;
        }
    }
}

/// A random target index other than `not`, for `count` targets.
fn other_target(roll: u64, not: usize, count: usize) -> usize {
    let pick = (roll % (count as u64 - 1)) as usize;
    if pick >= not { pick + 1 } else { pick }
}

fn spawn_enemies(
    mut commands: Commands,
    mut requests: MessageReader<SpawnRequest>,
    server: Res<AssetServer>,
    director: Res<Director>,
    fields: Res<SwarmFields>,
    mut rng: ResMut<GameRng>,
) {
    for request in requests.read() {
        // A request may name its kind and its target (the script commands `spinner` and `slime`); else the kind
        // comes from the level and the target is random.
        let named = request
            .params
            .get("kind")
            .map(|name| EnemyKind::from_name(name).unwrap_or(EnemyKind::Spinner));
        let mut kind = named.unwrap_or_else(|| pick_kind(director.level, rng.range(0.0, 1.0)));
        let target = request
            .params
            .get("target")
            .and_then(|t| t.parse::<usize>().ok())
            .filter(|t| *t < 4)
            .unwrap_or_else(|| (rng.next_u64() % 4) as usize);
        // The spawner's place is for a one-cell body. A larger body spawns at a place of its own width, from which
        // it can reach the house (`swarm::body_spawn_places`); one named by a script is fitted near its cell.
        let lift = Vec2::new(0.0, kind.feet_offset());
        let wide = if kind.width() > 1.0 {
            match named {
                Some(_) => fields.fit(kind.width(), request.position + lift),
                None => fields.spawn_place(kind.width(), &mut rng),
            }
        } else {
            None
        };
        let centre = match wide {
            Some(centre) => centre,
            None if kind.width() > 1.0 => {
                warn!(
                    "enemy: no place for a {kind:?} can reach the house; a Spinner spawns at {} instead",
                    request.position
                );
                kind = EnemyKind::Spinner;
                request.position + Vec2::new(0.0, kind.feet_offset())
            }
            None => request.position + lift,
        };
        let offset = kind.feet_offset();
        commands.spawn((
            Enemy,
            kind,
            EnemyHp(kind.hp()),
            // Stars hit it (`stars.rs`); it stops being a target when it dies.
            ProjectileTarget,
            SpawnedBy(request.spawner),
            kind.hit_box(),
            RaidHouse { target },
            DepthSort {
                feet_offset: offset,
            },
            Transform::from_translation(centre.extend(0.0)),
            Swarmer::new(kind.speed(), kind.width(), &mut rng),
            tag_sprite(&server, kind.art(), MOVE),
        ));
        debug!(
            "enemy: {kind:?} at feet {} for target {target}",
            centre - Vec2::new(0.0, offset)
        );
    }
}

/// Sets the goal to the target point. When the kit finds no path to it, picks another target, so an enemy never
/// stands still for good.
fn raid_house(
    house: Option<Res<HouseCell>>,
    mut rng: ResMut<GameRng>,
    mut enemies: Query<
        (
            Entity,
            &EnemyKind,
            &mut RaidHouse,
            &mut MoveGoal,
            &MoveState,
        ),
        Without<Dead>,
    >,
) {
    let Some(house) = house else {
        return;
    };
    for (entity, kind, mut raid, mut goal, state) in &mut enemies {
        let targets = target_feet_for(house.0, CELL_SIZE, kind.width());
        if state.unreachable && goal.0 == Some(targets[raid.target]) {
            raid.target = other_target(rng.next_u64(), raid.target, targets.len());
            debug!(
                "enemy: {entity:?} cannot reach its target, now target {}",
                raid.target
            );
        }
        let wanted = Some(targets[raid.target]);
        if goal.0 != wanted {
            goal.0 = wanted;
        }
    }
}

/// An enemy that arrived at its target hits the house: it stops, is marked dead, plays `Kill` once and sends
/// `HouseHit`.
fn hit_house(
    mut commands: Commands,
    mut enemies: Query<(Entity, &MoveState, &MoveGoal, &mut AseAnimation), Alive>,
    mut hits: MessageWriter<HouseHit>,
) {
    for (entity, state, goal, mut ase) in &mut enemies {
        if !state.arrived || goal.0.is_none() {
            continue;
        }
        commands.entity(entity).insert((Dead, Stunned));
        ase.animation.play(KILL, AnimationRepeat::Count(0));
        hits.write(HouseHit { by: entity });
    }
}

/// Seconds without moving after which a live enemy is reported as stuck.
const STUCK_SECONDS: f32 = 0.2;

/// What `report_stuck` reads of each live enemy.
type Watched = (
    Entity,
    &'static Transform,
    &'static DepthSort,
    &'static RaidHouse,
    &'static MoveState,
    &'static MoveGoal,
);

/// Debug aid: logs a live enemy that has not moved for `STUCK_SECONDS`, once per stop, with its map cell (column,
/// row from the top), target and movement state.
fn report_stuck(
    time: Res<Time>,
    map: Option<Res<crate::map::CurrentMap>>,
    enemies: Query<Watched, Alive>,
    mut still: Local<std::collections::HashMap<Entity, (Vec2, f32, bool)>>,
) {
    let Some(map) = map else {
        return;
    };
    still.retain(|entity, _| enemies.contains(*entity));
    for (entity, transform, sort, raid, state, goal) in &enemies {
        let feet = sort.feet(transform);
        let entry = still.entry(entity).or_insert((feet, 0.0, false));
        if entry.0.distance(feet) > 0.5 {
            *entry = (feet, 0.0, false);
            continue;
        }
        entry.1 += time.delta_secs();
        if entry.1 >= STUCK_SECONDS && !entry.2 {
            entry.2 = true;
            let cell = ((feet - crate::camera::MAP_ORIGIN) / CELL_SIZE)
                .floor()
                .as_ivec2();
            debug!(
                "enemy: {entity:?} stuck at feet {feet} cell ({}, {}) target {} goal {:?} walking {} arrived {} unreachable {}",
                cell.x,
                map.map.size.y - 1 - cell.y,
                raid.target,
                goal.0,
                state.walking,
                state.arrived,
                state.unreachable
            );
        }
    }
}

/// Removes a dead enemy when its last animation ends.
fn remove_finished(
    mut commands: Commands,
    mut events: MessageReader<AnimationEvents>,
    dead: Query<(), (With<Enemy>, With<Dead>)>,
) {
    for event in events.read() {
        if let AnimationEvents::Finished(entity) = event
            && dead.contains(*entity)
        {
            debug!("enemy: {entity:?} removed after its last animation");
            commands.entity(*entity).despawn();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::MAP_ORIGIN;

    #[test]
    fn a_one_cell_body_s_targets_are_the_cells_beside_and_below_the_house_at_their_bottom_middle() {
        // House footprint from cell (5, 7) to (8, 10); cells of 10. Top left cell is (5, 10).
        let feet = target_feet_for(IVec2::new(5, 7), 10.0, 1.0);
        let at = |x: f32, y: f32| MAP_ORIGIN + Vec2::new(x, y);
        assert_eq!(
            feet,
            [
                // Left of the second row from the top: cell (4, 9).
                at(45.0, 90.0),
                // Right of it: cell (9, 9).
                at(95.0, 90.0),
                // Below the bottom left cell: cell (5, 6).
                at(55.0, 60.0),
                // Below the bottom right cell: cell (8, 6).
                at(85.0, 60.0),
            ]
        );
    }

    #[test]
    fn b1_a_spinner_dies_from_one_hit() {
        let mut hp = EnemyHp(EnemyKind::Spinner.hp());
        assert_eq!(hp.take_hit(), HitOutcome::Killed);
        assert_eq!(hp.take_hit(), HitOutcome::AlreadyDead);
    }

    #[test]
    fn each_hit_takes_one_hp_and_the_one_that_takes_the_last_kills() {
        let mut hp = EnemyHp(3);
        assert_eq!(
            [hp.take_hit(), hp.take_hit(), hp.take_hit(), hp.take_hit()],
            [
                HitOutcome::Hurt,
                HitOutcome::Hurt,
                HitOutcome::Killed,
                HitOutcome::AlreadyDead
            ]
        );
        assert_eq!(hp, EnemyHp(0));
    }

    #[test]
    fn b2_a_slime_needs_exactly_two_hits() {
        let mut hp = EnemyHp(EnemyKind::Slime.hp());
        assert_eq!(
            [hp.take_hit(), hp.take_hit()],
            [HitOutcome::Hurt, HitOutcome::Killed]
        );
    }

    #[test]
    fn b7_the_slime_moves_at_half_the_spinners_speed() {
        assert_eq!(EnemyKind::Slime.speed() * 2.0, EnemyKind::Spinner.speed());
    }

    #[test]
    fn b8_the_player_is_faster_than_every_enemy() {
        for kind in EnemyKind::ALL {
            assert!(kind.speed() < crate::player::SPEED, "{kind:?}");
        }
    }

    #[test]
    fn a_body_s_hit_box_is_its_square_about_the_sprite_centre_and_its_feet_are_at_its_bottom() {
        for (kind, half) in [
            (EnemyKind::Spinner, CELL_SIZE / 2.0),
            (EnemyKind::Slime, CELL_SIZE),
        ] {
            assert_eq!(kind.hit_box().half_size, Vec2::splat(half), "{kind:?}");
            assert_eq!(kind.hit_box().offset, Vec2::ZERO, "{kind:?}");
            assert_eq!(kind.feet_offset(), half, "{kind:?}");
        }
    }

    #[test]
    fn a_two_cell_body_s_targets_put_its_body_against_the_house() {
        // House footprint from cell (5, 7) to (8, 10), cells of 8, so the house spans x 40 to 72, y 56 to 88 (from
        // the map origin); its solid rows end at y 80.
        let feet = target_feet_for(IVec2::new(5, 7), 8.0, 2.0);
        let at = |x: f32, y: f32| MAP_ORIGIN + Vec2::new(x, y);
        assert_eq!(
            feet,
            [
                // Left: the body (16 wide, x 24 to 40) touches the left wall; its middle (y 76) is the middle of
                // the second row from the top (y 72 to 80).
                at(32.0, 68.0),
                // Right: x 72 to 88.
                at(80.0, 68.0),
                // Below left: the body x 40 to 56, its top on the house bottom (y 56).
                at(48.0, 40.0),
                // Below right: x 56 to 72.
                at(64.0, 40.0),
            ]
        );
    }

    #[test]
    fn an_enemy_faces_left_while_it_moves_left_and_keeps_its_facing_on_a_move_mostly_up_or_down() {
        for was_left in [false, true] {
            assert!(faces_left(Vec2::NEG_X, was_left));
            assert!(faces_left(Vec2::new(-0.3, 0.95), was_left));
            assert!(!faces_left(Vec2::X, was_left));
            assert!(!faces_left(Vec2::new(0.3, -0.95), was_left));
            for mostly_vertical in [
                Vec2::Y,
                Vec2::NEG_Y,
                Vec2::new(-0.19, 0.98),
                Vec2::new(0.19, -0.98),
            ] {
                assert_eq!(
                    faces_left(mostly_vertical, was_left),
                    was_left,
                    "{mostly_vertical}"
                );
            }
        }
    }

    #[test]
    fn kinds_are_named_in_script_commands_and_spawn_parameters() {
        for kind in EnemyKind::ALL {
            assert_eq!(EnemyKind::from_name(kind.name()), Some(kind));
        }
        assert_eq!(EnemyKind::from_name("slime"), Some(EnemyKind::Slime));
        assert_eq!(EnemyKind::from_name("Slime"), None);
    }

    #[test]
    fn another_target_is_never_the_one_that_failed_and_each_other_one_can_come() {
        for not in 0..4 {
            let picks: Vec<usize> = (0..3).map(|roll| other_target(roll, not, 4)).collect();
            let expected: Vec<usize> = (0..4).filter(|t| *t != not).collect();
            let mut sorted = picks.clone();
            sorted.sort();
            assert_eq!(sorted, expected, "not {not}");
        }
    }
}
