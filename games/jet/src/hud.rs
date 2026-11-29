//! Jet's HUD in the top bar, at the left: the survival time as a stopwatch, then the kill count, each after its icon
//! (`hud.aseprite`, `art-tags.md`). The numbers use the DSEG7 font, the words the DSEG14 font (OFL,
//! `assets/fonts/OFL.txt`).

use std::time::Duration;

use bevy::prelude::*;
use game_kit::animation::tag_animation;
use game_kit::hud::{Hud, label};

use crate::camera::HUD_BAR_HEIGHT;
use crate::combat::Kills;
use crate::flow::GameplaySet;

/// A seven-segment LCD font, for numbers.
pub const DIGITS_FONT: &str = "fonts/DSEG7Classic-Bold.ttf";
/// A fourteen-segment LCD font with the same look, for words.
pub const LETTERS_FONT: &str = "fonts/DSEG14Classic-Bold.ttf";
pub const ICONS: &str = "art/hud.aseprite";
pub const CLOCK: &str = "Clock";
pub const SKULL: &str = "Skull";
pub const ICON_SIZE: f32 = 48.0;
/// The HUD text: black, like the line art (palette index 1).
pub const TEXT_COLOR: Color = Color::BLACK;

/// Size of the HUD numbers in art pixels.
const NUMBER_SIZE: f32 = 32.0;
/// Space between the window edge and the HUD row, between an icon and its number, and between the time and the kills.
const EDGE: f32 = 16.0;
const ICON_GAP: f32 = 12.0;
const GROUP_GAP: f32 = 48.0;

/// The longest time the stopwatch shows: 99:59.99.
const MAX_HUNDREDTHS: u128 = 99 * 6000 + 59 * 100 + 99;

/// Game time since the start of the run. It stops while paused and after game over.
#[derive(Resource, Default, Debug)]
pub struct SurvivalTime(pub Duration);

/// `time` as a stopwatch, `MM:SS.tt` in hundredths of a second, cut (not rounded) and fixed width. It stays at
/// 99:59.99 after that.
pub fn stopwatch(time: Duration) -> String {
    let hundredths = (time.as_millis() / 10).min(MAX_HUNDREDTHS);
    format!(
        "{:02}:{:02}.{:02}",
        hundredths / 6000,
        hundredths / 100 % 60,
        hundredths % 100
    )
}

#[derive(Component)]
struct TimeText;

#[derive(Component)]
struct KillsText;

pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SurvivalTime>()
            .add_systems(PostStartup, spawn_hud_content)
            .add_systems(Update, tick.in_set(GameplaySet))
            .add_systems(Update, (show_time, show_kills));
    }
}

/// A group of an icon of `hud.aseprite` and a number after it, centred on one line. `marker` goes on the number.
pub fn icon_and_number(
    parent: &mut ChildSpawnerCommands,
    server: &AssetServer,
    tag: &'static str,
    text: String,
    size: f32,
    marker: impl Bundle,
) {
    parent
        .spawn(Node {
            align_items: AlignItems::Center,
            column_gap: px(ICON_GAP),
            ..default()
        })
        .with_children(|group| {
            group.spawn((
                Node {
                    width: px(ICON_SIZE),
                    height: px(ICON_SIZE),
                    ..default()
                },
                tag_animation(server, ICONS, tag),
                ImageNode::default(),
            ));
            group.spawn((
                label(
                    text,
                    TextFont::from_font_size(size).with_font(server.load(DIGITS_FONT)),
                    TEXT_COLOR,
                ),
                marker,
            ));
        });
}

/// The row of the bar, at its left edge and centred in its height.
fn bar_row() -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: px(EDGE),
        top: px((HUD_BAR_HEIGHT - ICON_SIZE) / 2.0),
        height: px(ICON_SIZE),
        align_items: AlignItems::Center,
        column_gap: px(GROUP_GAP),
        ..default()
    }
}

fn spawn_hud_content(
    mut commands: Commands,
    hud: Single<Entity, With<Hud>>,
    server: Res<AssetServer>,
) {
    commands.entity(*hud).with_children(|hud| {
        hud.spawn(bar_row()).with_children(|row| {
            icon_and_number(
                row,
                &server,
                CLOCK,
                stopwatch(Duration::ZERO),
                NUMBER_SIZE,
                TimeText,
            );
            icon_and_number(row, &server, SKULL, "0".into(), NUMBER_SIZE, KillsText);
        });
    });
}

fn tick(time: Res<Time>, mut survived: ResMut<SurvivalTime>) {
    survived.0 += time.delta();
}

fn show_time(survived: Res<SurvivalTime>, mut texts: Query<&mut Text, With<TimeText>>) {
    if survived.is_changed() {
        for mut text in &mut texts {
            text.0 = stopwatch(survived.0);
        }
    }
}

fn show_kills(kills: Res<Kills>, mut texts: Query<&mut Text, With<KillsText>>) {
    if kills.is_changed() {
        for mut text in &mut texts {
            text.0 = kills.0.to_string();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stopwatch_shows_minutes_seconds_and_cut_hundredths_and_stops_at_its_widest() {
        let ms = Duration::from_millis;
        for (time, shown) in [
            (ms(0), "00:00.00"),
            (ms(9), "00:00.00"),
            (ms(10), "00:00.01"),
            (ms(1_999), "00:01.99"),
            (ms(59_990), "00:59.99"),
            (ms(60_000), "01:00.00"),
            (ms(83_456), "01:23.45"),
            (ms(5_999_999), "99:59.99"),
            (ms(6_000_000), "99:59.99"),
            (Duration::from_secs(100_000), "99:59.99"),
        ] {
            assert_eq!(stopwatch(time), shown, "{time:?}");
        }
    }
}
