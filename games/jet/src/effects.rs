//! Particle bursts (`SPEC.md` section 10, kit `fx`): blood on a kill, debris at the house on damage, and a heal
//! effect on the house and the player. The looks are tags of `particles.aseprite`; the effect files in
//! `assets/effects/` set the motion, and the user tunes them.

use bevy::prelude::*;
use game_kit::collision::Blocker;
use game_kit::depth::DepthSort;
use game_kit::fx::{EffectLibrary, Fx, FxLooks};

use crate::camera::CELL_SIZE;
use crate::combat::{EnemyKilled, PlayerHealed};
use crate::house::{Change, House, HouseChanged};

const ART: &str = "art/particles.aseprite";
const BLOOD: &str = "Blood";
const DEBRIS: &str = "Debris";
const HEAL: &str = "Heal";
const BLOOD_FILE: &str = "effects/blood.particle.ron";
const DEBRIS_FILE: &str = "effects/debris.particle.ron";
const HEAL_FILE: &str = "effects/heal.particle.ron";

/// How far below what it covers a burst sorts, so it is drawn in front and never ties with it.
const IN_FRONT: f32 = 0.5;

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
    for tag in [BLOOD, DEBRIS, HEAL] {
        looks.request(&server, tag, ART, tag, true);
    }
    for file in [BLOOD_FILE, DEBRIS_FILE, HEAL_FILE] {
        library.keep(&server, file);
    }
}

/// A burst at `at` that sorts at `feet_y`.
fn burst(fx: &mut Fx, looks: &FxLooks, look: &str, file: &str, at: Vec2, feet_y: f32) {
    let look = looks.get(look).cloned().unwrap_or_default();
    let emitter = fx.one_shot(
        file,
        Transform::from_translation(at.extend(0.0)),
        &look,
        false,
    );
    fx.commands.entity(emitter).insert(DepthSort {
        feet_offset: at.y - feet_y,
    });
}

fn blood(mut killed: MessageReader<EnemyKilled>, looks: Res<FxLooks>, mut fx: Fx) {
    for kill in killed.read() {
        // In front of the dying enemy, whose feet are half a cell below its centre.
        let feet = kill.at.y - CELL_SIZE / 2.0 - IN_FRONT;
        burst(&mut fx, &looks, BLOOD, BLOOD_FILE, kill.at, feet);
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
        let (look, file) = match change.change {
            Change::Hurt => (DEBRIS, DEBRIS_FILE),
            Change::Healed => (HEAL, HEAL_FILE),
        };
        burst(&mut fx, &looks, look, file, change.at, feet);
    }
}

fn player_heal(mut healed: MessageReader<PlayerHealed>, looks: Res<FxLooks>, mut fx: Fx) {
    for heal in healed.read() {
        let feet = heal.at.y - CELL_SIZE / 2.0 - IN_FRONT;
        burst(&mut fx, &looks, HEAL, HEAL_FILE, heal.at, feet);
    }
}
