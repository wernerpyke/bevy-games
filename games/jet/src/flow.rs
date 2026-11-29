//! Jet's app flow (`SPEC.md`): the game starts in `AppState::Playing` (no title), the kit pause key pauses it, and the
//! house's destruction ends it. The game over screen shows the survival time and the kills over the frozen field, and
//! the restart key starts a new run: the map is loaded again, as on F1, which also resets the counts.

use bevy::prelude::*;
use game_kit::app_state::{AppState, PauseDialog, PlayState, state_root};
use game_kit::hud::label;

use crate::combat::Kills;
use crate::enemy::EnemySet;
use crate::house::HouseDestroyed;
use crate::hud::{
    CLOCK, LETTERS_FONT, SKULL, SurvivalTime, TEXT_COLOR, icon_and_number, stopwatch,
};
use crate::player::PlayerSet;

/// The key that starts a new run on the game over screen.
pub const RESTART_KEY: KeyCode = KeyCode::Enter;

/// Snow (palette index 14), most of the way opaque, so the frozen field shows through the game over screen.
const GAME_OVER_BACKGROUND: Color = Color::srgba(
    0xf4 as f32 / 255.0,
    0xf8 as f32 / 255.0,
    0xfb as f32 / 255.0,
    0.8,
);
/// DSEG fonts draw `!` as a full-width blank (their space is narrow), so words are separated with it.
/// The pause word, white (palette index 24) on the kit's dimmed game.
const PAUSE_COLOR: Color = Color::WHITE;

const TITLE_SIZE: f32 = 64.0;
const NUMBER_SIZE: f32 = 48.0;
const PROMPT_SIZE: f32 = 32.0;

/// Jet systems that change the game: they run only while playing and not paused. Kit systems run on game time, which
/// stops while paused and after game over.
#[derive(SystemSet, Debug, Hash, PartialEq, Eq, Clone)]
pub struct GameplaySet;

pub struct FlowPlugin;

impl Plugin for FlowPlugin {
    fn build(&self, app: &mut App) {
        let running = in_state(PlayState::Running);
        app.configure_sets(Update, GameplaySet.run_if(running.clone()))
            .configure_sets(Update, PlayerSet.run_if(running.clone()))
            .configure_sets(Update, EnemySet.run_if(running))
            .add_systems(Update, end_game.run_if(in_state(AppState::Playing)))
            .add_systems(Update, restart.run_if(in_state(AppState::GameOver)))
            .add_systems(Update, fill_pause_dialog)
            .add_systems(OnEnter(AppState::GameOver), (freeze_time, spawn_game_over))
            .add_systems(
                OnExit(AppState::GameOver),
                (thaw_time, crate::map::reload_map).chain(),
            );
    }
}

/// The new run's counts. The map's `load` hook calls it, so F1 and a restart both start from zero.
pub fn reset_counts(world: &mut World) {
    world.insert_resource(Kills::default());
    world.insert_resource(SurvivalTime::default());
}

fn end_game(mut destroyed: MessageReader<HouseDestroyed>, mut next: ResMut<NextState<AppState>>) {
    if destroyed.read().next().is_some() {
        next.set(AppState::GameOver);
    }
}

fn restart(keys: Res<ButtonInput<KeyCode>>, mut next: ResMut<NextState<AppState>>) {
    if keys.just_pressed(RESTART_KEY) {
        info!("flow: restart");
        next.set(AppState::Playing);
    }
}

/// The field stays as it was when the house fell, behind the game over screen.
fn freeze_time(mut time: ResMut<Time<Virtual>>, survived: Res<SurvivalTime>, kills: Res<Kills>) {
    info!(
        "flow: game over, survived {}, kills {}",
        stopwatch(survived.0),
        kills.0
    );
    time.pause();
}

fn thaw_time(mut time: ResMut<Time<Virtual>>) {
    time.unpause();
}

fn letters(server: &AssetServer, text: &str, size: f32, colour: Color) -> impl Bundle {
    label(
        text,
        TextFont::from_font_size(size).with_font(server.load(LETTERS_FONT)),
        colour,
    )
}

fn spawn_game_over(
    mut commands: Commands,
    server: Res<AssetServer>,
    survived: Res<SurvivalTime>,
    kills: Res<Kills>,
) {
    commands
        .spawn(state_root(AppState::GameOver, GAME_OVER_BACKGROUND))
        .with_children(|root| {
            root.spawn(Node {
                width: percent(100),
                height: percent(100),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                row_gap: px(32),
                ..default()
            })
            .with_children(|column| {
                column.spawn(letters(&server, "HOUSE!DESTROYED", TITLE_SIZE, TEXT_COLOR));
                icon_and_number(
                    column,
                    &server,
                    CLOCK,
                    stopwatch(survived.0),
                    NUMBER_SIZE,
                    (),
                );
                icon_and_number(column, &server, SKULL, kills.0.to_string(), NUMBER_SIZE, ());
                column.spawn(letters(&server, "PRESS!ENTER", PROMPT_SIZE, TEXT_COLOR));
            });
        });
}

/// The kit's pause dialog is empty: Jet puts one word in it.
fn fill_pause_dialog(
    mut commands: Commands,
    dialogs: Query<Entity, Added<PauseDialog>>,
    server: Res<AssetServer>,
) {
    for dialog in &dialogs {
        commands
            .entity(dialog)
            .with_child(letters(&server, "PAUSED", TITLE_SIZE, PAUSE_COLOR));
    }
}
