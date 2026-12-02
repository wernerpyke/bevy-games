//! Spawning and the difficulty curve (`SPEC.md` section 8, `adr-jt18`). One kit `Spawner` puts groups of enemies on
//! free cells of the four field edges. The first enemy comes after `FIRST_SPAWN_SECONDS`; then every `LEVEL_SECONDS`
//! of game time the level goes up: the group size and the gap range change, and a new gap is drawn from the range
//! (`balance.md`, "Difficulty ramp and pace").

use bevy::prelude::*;
use game_kit::cell_area::CellGrid;
use game_kit::map::Params;
use game_kit::rng::GameRng;
use game_kit::script::ScriptCommand;
use game_kit::spawner::{SpawnPlaces, SpawnRequest, Spawner};

use crate::camera::CELL_SIZE;
use crate::enemy::EnemyKind;
use crate::forest::forest_grid;
use crate::map::{CurrentMap, SIDE_FOREST_COLUMNS, cell_corner};

/// Seconds of game time between level-ups (the user, 2026-12-02: finer levels for a faster start).
pub const LEVEL_SECONDS: f32 = 5.0;
/// Seconds from the start to the first enemy. After it, the spawns follow the level's gap.
const FIRST_SPAWN_SECONDS: f32 = 1.0;
/// The gap range of each level, in seconds (shortest, longest). Levels past the end use the last row (the user,
/// 2026-12-02; first values, tuned by play).
const GAPS: [(f32, f32); 7] = [
    (2.0, 3.4),
    (1.8, 3.2),
    (1.6, 3.2),
    (1.0, 2.0),
    (0.8, 1.4),
    (0.6, 1.0),
    (0.5, 0.85),
];
/// The script command that jumps to a level: `level:<n>`.
pub const LEVEL_COMMAND: &str = "level";
/// The script commands that spawn one enemy on a cell: `spinner:<column>:<row>[:<target>]` and the same for `slime`.
pub const SPINNER_COMMAND: &str = "spinner";
pub const SLIME_COMMAND: &str = "slime";

/// The first level at which slimes spawn, and their share of the enemies spawned from then on. First values, tuned by
/// play (the user, 2026-12-01; from 30 s, the user 2026-12-02).
const SLIME_FIRST_LEVEL: u32 = 6;
const SLIME_SHARE: f32 = 0.2;

/// The kind of one spawned enemy at `level`, from a `roll` in 0 to 1.
pub fn pick_kind(level: u32, roll: f32) -> EnemyKind {
    if level >= SLIME_FIRST_LEVEL && roll < SLIME_SHARE {
        EnemyKind::Slime
    } else {
        EnemyKind::Spinner
    }
}

/// The settings of one level. The group size is worked out in whole hundredths, so float noise cannot change it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Difficulty {
    /// Enemies per spawn: 1.0 at the start, +0.02 per level, rounded.
    pub group: u32,
    /// The gap between spawns is drawn from this range, in seconds (`GAPS`).
    pub shortest_gap: f32,
    pub longest_gap: f32,
}

impl Difficulty {
    pub fn at(level: u32) -> Self {
        let group_hundredths = 100 + 2 * level.min(100_000);
        let (shortest_gap, longest_gap) = GAPS[(level as usize).min(GAPS.len() - 1)];
        Self {
            group: (group_hundredths + 50) / 100,
            shortest_gap,
            longest_gap,
        }
    }
}

/// The level and the time towards the next level-up.
#[derive(Resource, Default)]
pub struct Director {
    pub level: u32,
    elapsed: f32,
    /// False until the first enemy has spawned; then the spawner switches from `FIRST_SPAWN_SECONDS` to the level's
    /// gap.
    started: bool,
}

/// Marks the spawner of the field edges.
#[derive(Component)]
pub struct FieldSpawner;

pub struct SpawningPlugin;

impl Plugin for SpawningPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Director>().add_systems(
            Update,
            ((jump_level, start_ramp, level_up).chain(), spawn_one),
        );
    }
}

/// The free cells of each field edge: the top row and the bottom row of the field columns, and the first and last
/// field column. The field is the columns `first` to `last` of `grid`.
pub(crate) fn edge_cells(grid: &CellGrid, first: i32, last: i32) -> [Vec<IVec2>; 4] {
    let top = grid.size().y - 1;
    let free = |cells: Vec<IVec2>| -> Vec<IVec2> {
        cells.into_iter().filter(|cell| !grid.get(*cell)).collect()
    };
    [
        free((first..=last).map(|x| IVec2::new(x, top)).collect()),
        free((first..=last).map(|x| IVec2::new(x, 0)).collect()),
        free((0..=top).map(|y| IVec2::new(first, y)).collect()),
        free((0..=top).map(|y| IVec2::new(last, y)).collect()),
    ]
}

/// The spawn feet points of a one-cell enemy, one group per field edge: the bottom middle of each free edge cell of
/// the forest `grid`.
pub(crate) fn edge_feet(grid: &CellGrid) -> [Vec<Vec2>; 4] {
    let last = grid.size().x - 1 - SIDE_FOREST_COLUMNS;
    edge_cells(grid, SIDE_FOREST_COLUMNS, last).map(|cells| {
        cells
            .into_iter()
            .map(|cell| cell_corner(cell, CELL_SIZE) + Vec2::new(CELL_SIZE / 2.0, 0.0))
            .collect()
    })
}

/// Draws a gap from the range of `difficulty`.
fn draw_gap(difficulty: &Difficulty, rng: &mut GameRng) -> f32 {
    rng.range(difficulty.shortest_gap, difficulty.longest_gap)
}

/// Spawns the field spawner, from the map's `load` hook, and starts the difficulty again.
pub fn spawn_spawner(mut commands: Commands, map: Res<CurrentMap>, mut director: ResMut<Director>) {
    let grid = match forest_grid(&map.file, &map.map) {
        Ok(grid) => grid,
        Err(error) => {
            error!("spawning: {error}");
            return;
        }
    };
    let groups = edge_feet(&grid);
    *director = Director::default();
    info!(
        "spawning: places per edge {:?}, first enemy after {FIRST_SPAWN_SECONDS} s",
        groups.each_ref().map(Vec::len)
    );
    commands.spawn((
        FieldSpawner,
        Spawner::new(FIRST_SPAWN_SECONDS, None, Params::default())
            .first_after_gap()
            .with_group(Difficulty::at(0).group)
            .with_places(SpawnPlaces {
                groups: groups.into(),
            }),
        Transform::default(),
    ));
}

fn apply_level(level: u32, spawner: &mut Spawner, rng: &mut GameRng) {
    let difficulty = Difficulty::at(level);
    let gap = draw_gap(&difficulty, rng);
    spawner.set_every(gap);
    spawner.group = difficulty.group;
    info!(
        "spawning: level {level}, group {}, gap {gap:.2} s (range {} to {})",
        difficulty.group, difficulty.shortest_gap, difficulty.longest_gap
    );
}

/// After the first enemy of the field spawner (a request without a script's `kind`), the spawner takes the level's
/// gap.
fn start_ramp(
    mut requests: MessageReader<SpawnRequest>,
    mut director: ResMut<Director>,
    mut rng: ResMut<GameRng>,
    mut spawners: Query<(Entity, &mut Spawner), With<FieldSpawner>>,
) {
    let Ok((entity, mut spawner)) = spawners.single_mut() else {
        return;
    };
    let first = requests
        .read()
        .any(|r| r.spawner == entity && r.params.get("kind").is_none());
    if first && !director.started {
        director.started = true;
        apply_level(director.level, &mut spawner, &mut rng);
    }
}

fn level_up(
    time: Res<Time>,
    mut director: ResMut<Director>,
    mut rng: ResMut<GameRng>,
    mut spawners: Query<&mut Spawner, With<FieldSpawner>>,
) {
    let Ok(mut spawner) = spawners.single_mut() else {
        return;
    };
    director.elapsed += time.delta_secs();
    while director.elapsed >= LEVEL_SECONDS {
        director.elapsed -= LEVEL_SECONDS;
        director.level += 1;
        apply_level(director.level, &mut spawner, &mut rng);
    }
}

/// The script commands `spinner:<column>:<row>[:<target>]` and `slime:...`: one enemy of that kind on a map cell (rows
/// from the top, as in the map file and the F3 grid), walking to target 0 to 3 of `enemy::target_feet_for`, or a
/// random one. A slime is moved to the nearest place where its body fits.
fn spawn_one(
    mut commands: MessageReader<ScriptCommand>,
    map: Option<Res<CurrentMap>>,
    spawners: Query<Entity, With<FieldSpawner>>,
    mut requests: MessageWriter<SpawnRequest>,
) {
    for command in commands.read() {
        let kind = match command.name.as_str() {
            SPINNER_COMMAND => EnemyKind::Spinner,
            SLIME_COMMAND => EnemyKind::Slime,
            _ => continue,
        };
        let numbers: Vec<Option<i32>> = command.args.iter().map(|a| a.parse().ok()).collect();
        let (cell, target) = match numbers.as_slice() {
            [Some(x), Some(row)] => (IVec2::new(*x, *row), None),
            [Some(x), Some(row), Some(target)] => (IVec2::new(*x, *row), Some(*target)),
            _ => (IVec2::NEG_ONE, None),
        };
        let (Some(map), Ok(spawner), true) = (map.as_ref(), spawners.single(), cell.x >= 0) else {
            warn!(
                "spawning: `{}:<column>:<row>[:<target>]` got {:?}",
                command.name, command.args
            );
            continue;
        };
        let cell = IVec2::new(cell.x, map.map.size.y - 1 - cell.y);
        let position = cell_corner(cell, CELL_SIZE) + Vec2::new(CELL_SIZE / 2.0, 0.0);
        let target = target.map(|t| t.to_string());
        let params = match &target {
            Some(t) => Params::from_pairs(&[("kind", kind.name()), ("target", t.as_str())]),
            None => Params::from_pairs(&[("kind", kind.name())]),
        };
        info!(
            "spawning: script {kind:?} at cell {:?} (feet {position}), target {target:?}",
            command.args
        );
        requests.write(SpawnRequest {
            spawner,
            position,
            params,
        });
    }
}

/// The script command `level:<n>`: jumps to level n at once.
fn jump_level(
    mut commands: MessageReader<ScriptCommand>,
    mut director: ResMut<Director>,
    mut rng: ResMut<GameRng>,
    mut spawners: Query<&mut Spawner, With<FieldSpawner>>,
) {
    for command in commands.read().filter(|c| c.name == LEVEL_COMMAND) {
        let level = match command.args.as_slice() {
            [n] => n.parse::<u32>().ok(),
            _ => None,
        };
        let (Some(level), Ok(mut spawner)) = (level, spawners.single_mut()) else {
            warn!(
                "spawning: `level:<n>` needs a whole number and a spawner, got {:?}",
                command.args
            );
            continue;
        };
        director.level = level;
        director.elapsed = 0.0;
        director.started = true;
        apply_level(level, &mut spawner, &mut rng);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_levels_follow_the_table_of_balance_md() {
        // Level n is n x 5 s of play.
        for (level, group, shortest, longest) in [
            (0, 1, 2.0, 3.4),
            (1, 1, 1.8, 3.2),
            (2, 1, 1.6, 3.2),
            (3, 1, 1.0, 2.0),
            (4, 1, 0.8, 1.4),
            (5, 1, 0.6, 1.0),
            (6, 1, 0.5, 0.85),
            (24, 1, 0.5, 0.85),
            (25, 2, 0.5, 0.85),
            (74, 2, 0.5, 0.85),
            (75, 3, 0.5, 0.85),
        ] {
            assert_eq!(
                Difficulty::at(level),
                Difficulty {
                    group,
                    shortest_gap: shortest,
                    longest_gap: longest
                },
                "level {level}"
            );
        }
    }

    #[test]
    fn slimes_spawn_from_their_first_level_at_their_share() {
        for level in [0, SLIME_FIRST_LEVEL - 1] {
            assert_eq!(pick_kind(level, 0.0), EnemyKind::Spinner, "level {level}");
        }
        for level in [SLIME_FIRST_LEVEL, SLIME_FIRST_LEVEL + 40] {
            assert_eq!(pick_kind(level, 0.0), EnemyKind::Slime, "level {level}");
            assert_eq!(
                pick_kind(level, SLIME_SHARE - 0.001),
                EnemyKind::Slime,
                "level {level}"
            );
            assert_eq!(
                pick_kind(level, SLIME_SHARE),
                EnemyKind::Spinner,
                "level {level}"
            );
            assert_eq!(pick_kind(level, 0.99), EnemyKind::Spinner, "level {level}");
        }
    }

    #[test]
    fn the_gaps_stop_at_their_floors_and_a_huge_level_does_not_overflow() {
        let late = Difficulty::at(u32::MAX);
        assert_eq!((late.shortest_gap, late.longest_gap), (0.5, 0.85));
        assert_eq!(late.group, 2001);
    }

    #[test]
    fn b10_the_pace_reaches_two_enemies_at_10_s_and_six_spinners_at_30_s() {
        // Enemies on screen = Spinner walk (about 4 s) / the middle of the gap range (`balance.md` b10).
        let on_screen = |seconds: f32| {
            let d = Difficulty::at((seconds / LEVEL_SECONDS) as u32);
            4.0 * d.group as f32 / ((d.shortest_gap + d.longest_gap) / 2.0)
        };
        assert!((1.5..2.5).contains(&on_screen(10.0)), "{}", on_screen(10.0));
        assert!((5.5..6.5).contains(&on_screen(30.0)), "{}", on_screen(30.0));
        assert_eq!(
            pick_kind((30.0 / LEVEL_SECONDS) as u32 - 1, 0.0),
            EnemyKind::Spinner
        );
        assert_eq!(
            pick_kind((30.0 / LEVEL_SECONDS) as u32, 0.0),
            EnemyKind::Slime
        );
    }

    #[test]
    fn edge_cells_are_the_free_cells_of_each_field_edge() {
        // 8 x 5 cells, field columns 2 to 5. Forest at (3, 4) on the top row, (2, 1) in the left column and (5, 0)
        // on the bottom row, which is also the right column.
        let mut grid = CellGrid::new(IVec2::new(8, 5));
        for cell in [IVec2::new(3, 4), IVec2::new(2, 1), IVec2::new(5, 0)] {
            grid.set(cell, true);
        }
        let [top, bottom, left, right] = edge_cells(&grid, 2, 5);
        let cells = |list: &[(i32, i32)]| {
            list.iter()
                .map(|&(x, y)| IVec2::new(x, y))
                .collect::<Vec<_>>()
        };
        assert_eq!(top, cells(&[(2, 4), (4, 4), (5, 4)]));
        assert_eq!(bottom, cells(&[(2, 0), (3, 0), (4, 0)]));
        assert_eq!(left, cells(&[(2, 0), (2, 2), (2, 3), (2, 4)]));
        assert_eq!(right, cells(&[(5, 1), (5, 2), (5, 3), (5, 4)]));
    }
}
