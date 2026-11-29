//! Particle bursts (`SPEC.md` section 10, kit `fx`): blood on a kill, a dusting of ice off the house on damage, and a heal
//! effect on the house and the player. The looks are tags of `particles.aseprite`; the effect files in
//! `assets/effects/` set the motion, and the user tunes them.
//!
//! Each event plays several layers (emitters), back to front. A layer shows its look at the drawn size or a whole
//! multiple of it (set in its file), so nearest sampling keeps every pixel.

use bevy::prelude::*;
use game_kit::collision::Blocker;
use game_kit::depth::DepthSort;
use game_kit::fx::{EffectLibrary, Fx, FxLooks};

use crate::camera::CELL_SIZE;
use crate::combat::{EnemyKilled, PlayerHealed};
use crate::house::{Change, House, HouseChanged};

const ART: &str = "art/particles.aseprite";
const BLOOD: &str = "Blood";
const ICE: &str = "Ice";
const HEAL: &str = "Heal";

/// One emitter of an effect: its look (a tag of `ART`) and its file.
type Layer = (&'static str, &'static str);

const KILL: [Layer; 3] = [
    (BLOOD, "effects/kill_pop.particle.ron"),
    (BLOOD, "effects/kill_spray.particle.ron"),
    (BLOOD, "effects/kill_drops.particle.ron"),
];
const HOUSE_HIT: [Layer; 1] = [(ICE, "effects/house_ice.particle.ron")];
const HEALED: [Layer; 3] = [
    (HEAL, "effects/heal_pop.particle.ron"),
    (HEAL, "effects/heal_ring.particle.ron"),
    (HEAL, "effects/heal_rise.particle.ron"),
];

/// How far below what it covers an effect sorts, so it is drawn in front and never ties with it.
const IN_FRONT: f32 = 0.5;
/// Each layer of an effect sorts this much lower than the one before, so the layers keep their order.
const LAYER_STEP: f32 = 0.01;

pub struct EffectsPlugin;

impl Plugin for EffectsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, load_looks)
            .add_systems(Update, (blood, house_bursts, player_heal));
    }
}

fn load_looks(
    server: Res<AssetServer>,
    mut looks: ResMut<FxLooks>,
    mut library: ResMut<EffectLibrary>,
) {
    for tag in [BLOOD, ICE, HEAL] {
        looks.request(&server, tag, ART, tag, true);
    }
    for (_, file) in KILL.iter().chain(&HOUSE_HIT).chain(&HEALED) {
        library.keep(&server, file);
    }
}

/// Plays every layer of an effect at `at`, sorting at `feet_y` and below.
fn burst(fx: &mut Fx, looks: &FxLooks, layers: &[Layer], at: Vec2, feet_y: f32) {
    for (index, (look, file)) in layers.iter().enumerate() {
        let look = looks.get(look).cloned().unwrap_or_default();
        let emitter = fx.one_shot(
            file,
            Transform::from_translation(at.extend(0.0)),
            &look,
            false,
        );
        fx.commands.entity(emitter).insert(DepthSort {
            feet_offset: at.y - feet_y + index as f32 * LAYER_STEP,
        });
    }
}

fn blood(mut killed: MessageReader<EnemyKilled>, looks: Res<FxLooks>, mut fx: Fx) {
    for kill in killed.read() {
        // In front of the dying enemy, whose feet are half a cell below its centre.
        let feet = kill.at.y - CELL_SIZE / 2.0 - IN_FRONT;
        burst(&mut fx, &looks, &KILL, kill.at, feet);
    }
}

fn house_bursts(
    mut changed: MessageReader<HouseChanged>,
    houses: Query<&Blocker, With<House>>,
    looks: Res<FxLooks>,
    mut fx: Fx,
) {
    let Ok(blocker) = houses.single() else {
        changed.clear();
        return;
    };
    // In front of the house, which sorts at the bottom of its blocked area.
    let feet = blocker.0.min.y - IN_FRONT;
    for change in changed.read() {
        let layers: &[Layer] = match change.change {
            Change::Hurt => &HOUSE_HIT,
            Change::Healed => &HEALED,
        };
        burst(&mut fx, &looks, layers, change.at, feet);
    }
}

fn player_heal(mut healed: MessageReader<PlayerHealed>, looks: Res<FxLooks>, mut fx: Fx) {
    for heal in healed.read() {
        let feet = heal.at.y - CELL_SIZE / 2.0 - IN_FRONT;
        burst(&mut fx, &looks, &HEALED, heal.at, feet);
    }
}
