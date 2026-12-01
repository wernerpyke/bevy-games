//! Swarm test tools. Script commands:
//! - `swarm:<n>`: n Spinners at random free cells of the field edges.
//! - `house_hp:<n>`: sets the house max HP (up to 255), so a swarm does not end the game at once.
//!
//! With `JET_PERF=1`, logs once a second (real time): enemies, unreachable Spinners, frame time, CPU time of the
//! frame's update (`First` to `Last`), and the time of the window around `SwarmSet`. Other systems can run inside
//! that window, so it is an upper bound for the steering.

use std::time::{Duration, Instant};

use bevy::prelude::*;
use game_kit::map::Params;
use game_kit::movement::MoveState;
use game_kit::rng::GameRng;
use game_kit::script::ScriptCommand;
use game_kit::spawner::SpawnRequest;

use crate::camera::CELL_SIZE;
use crate::enemy::{Alive, EnemySet};
use crate::forest::forest_grid;
use crate::house::{House, HouseDamage};
use crate::map::{CurrentMap, SIDE_FOREST_COLUMNS, cell_corner};
use crate::spawning::{FieldSpawner, edge_cells};
use crate::swarm::SwarmSet;

pub const SWARM_COMMAND: &str = "swarm";
pub const HOUSE_HP_COMMAND: &str = "house_hp";

#[derive(Resource, Default)]
struct Clock {
    frame_start: Option<Instant>,
    swarm_start: Option<Instant>,
    window_start: Option<Instant>,
    frames: u32,
    frame: Stats,
    update: Stats,
    swarm: Stats,
}

#[derive(Default)]
struct Stats {
    total: Duration,
    max: Duration,
}

impl Stats {
    fn add(&mut self, d: Duration) {
        self.total += d;
        self.max = self.max.max(d);
    }

    fn text(&self, frames: u32) -> String {
        let mean = self.total.as_secs_f64() * 1000.0 / f64::from(frames.max(1));
        format!("{mean:.2}/{:.2}", self.max.as_secs_f64() * 1000.0)
    }
}

pub struct PerfPlugin;

impl Plugin for PerfPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (swarm, house_hp));
        if std::env::var("JET_PERF").is_ok() {
            app.init_resource::<Clock>()
                .add_systems(First, frame_start)
                .add_systems(
                    Update,
                    (
                        swarm_start.before(SwarmSet),
                        swarm_end.after(SwarmSet).before(EnemySet),
                    ),
                )
                .add_systems(Last, frame_end);
        }
    }
}

fn edge_places(map: &CurrentMap) -> Vec<Vec2> {
    let Ok(grid) = forest_grid(&map.file, &map.map) else {
        return Vec::new();
    };
    let last = grid.size().x - 1 - SIDE_FOREST_COLUMNS;
    edge_cells(&grid, SIDE_FOREST_COLUMNS, last)
        .into_iter()
        .flatten()
        .map(|cell| cell_corner(cell, CELL_SIZE) + Vec2::new(CELL_SIZE / 2.0, 0.0))
        .collect()
}

fn count(command: &ScriptCommand) -> Option<u32> {
    match command.args.as_slice() {
        [n] => n.parse().ok(),
        _ => None,
    }
}

fn swarm(
    mut commands: MessageReader<ScriptCommand>,
    map: Option<Res<CurrentMap>>,
    spawners: Query<Entity, With<FieldSpawner>>,
    mut rng: ResMut<GameRng>,
    mut requests: MessageWriter<SpawnRequest>,
) {
    for command in commands.read().filter(|c| c.name == SWARM_COMMAND) {
        let (Some(n), Some(map), Ok(spawner)) = (count(command), map.as_ref(), spawners.single())
        else {
            warn!("perf: `swarm:<n>` got {:?}", command.args);
            continue;
        };
        let places = edge_places(map);
        if places.is_empty() {
            warn!("perf: `swarm:<n>` found no free edge cells");
            continue;
        }
        for _ in 0..n {
            let position = places[(rng.next_u64() % places.len() as u64) as usize];
            requests.write(SpawnRequest {
                spawner,
                position,
                params: Params::default(),
            });
        }
        info!("perf: swarm of {n}");
    }
}

fn house_hp(
    mut commands: MessageReader<ScriptCommand>,
    mut houses: Query<&mut HouseDamage, With<House>>,
) {
    for command in commands.read().filter(|c| c.name == HOUSE_HP_COMMAND) {
        let (Some(n), Ok(mut house)) = (count(command), houses.single_mut()) else {
            warn!("perf: `house_hp:<n>` got {:?}", command.args);
            continue;
        };
        *house = HouseDamage::new(0, n.clamp(1, 254) as u8);
        info!("perf: house max HP {n}");
    }
}

fn frame_start(mut clock: ResMut<Clock>) {
    clock.frame_start = Some(Instant::now());
}

fn swarm_start(mut clock: ResMut<Clock>) {
    clock.swarm_start = Some(Instant::now());
}

fn swarm_end(mut clock: ResMut<Clock>) {
    if let Some(start) = clock.swarm_start.take() {
        clock.swarm.add(start.elapsed());
    }
}

fn frame_end(time: Res<Time<Real>>, mut clock: ResMut<Clock>, enemies: Query<&MoveState, Alive>) {
    let now = Instant::now();
    if let Some(start) = clock.frame_start.take() {
        clock.update.add(now - start);
    }
    clock.frame.add(time.delta());
    clock.frames += 1;
    let window_start = *clock.window_start.get_or_insert(now);
    if now - window_start < Duration::from_secs(1) {
        return;
    }
    let unreachable = enemies.iter().filter(|state| state.unreachable).count();
    let frames = clock.frames;
    info!(
        "perf: enemies {}, unreachable {unreachable}, frames {frames}, mean/max ms: frame {}, update {}, swarm {}",
        enemies.iter().count(),
        clock.frame.text(frames),
        clock.update.text(frames),
        clock.swarm.text(frames),
    );
    *clock = Clock {
        window_start: Some(now),
        ..default()
    };
}
