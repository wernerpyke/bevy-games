//! Steering parts for a swarm on a flow field (`dev-docs/extensions/flow-fields.md`, adr-x66). Plain functions and
//! small state types, no systems: the game adds up the parts with its own weights, turns its heading with
//! `turn_towards` and moves through `collision::move_feet`.

use bevy::math::Vec2;

use crate::rng::Rng;

/// The heading turned towards `wanted` by at most `max_angle` radians, either way. A smaller turn is taken whole.
pub fn turn_towards(heading: Vec2, wanted: Vec2, max_angle: f32) -> Vec2 {
    let angle = heading.angle_to(wanted);
    if angle.abs() <= max_angle {
        return wanted;
    }
    Vec2::from_angle(max_angle.copysign(angle)).rotate(heading)
}

/// The push away from the `others` nearer than `radius`: each adds the unit vector away from it, scaled from 1
/// (same point) to 0 (at the radius). An other at the same point pushes along `fallback`, so two entities on one
/// point still part (give each entity its own fallback).
pub fn separation(
    me: Vec2,
    others: impl IntoIterator<Item = Vec2>,
    radius: f32,
    fallback: Vec2,
) -> Vec2 {
    let mut push = Vec2::ZERO;
    for other in others {
        let away = me - other;
        let distance = away.length();
        if distance >= radius {
            continue;
        }
        let direction = away.try_normalize().unwrap_or(fallback);
        push += direction * (1.0 - distance / radius);
    }
    push
}

/// A share that grows from 0 at `distance` 0 (a distance is never negative) to 1 at `fade_distance` and stays 1 beyond: for parts that must fade
/// out near a goal, so the entity arrives.
pub fn fade(distance: f32, fade_distance: f32) -> f32 {
    (distance / fade_distance).min(1.0)
}

/// A slow swing of a direction about a base angle: `base + swing × sin(rate × age + phase)`. Each entity gets its
/// own base, phase and rate, so each weaves its own way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wander {
    pub base: f32,
    pub phase: f32,
    /// Radians per second.
    pub rate: f32,
    /// Radians either side of the base.
    pub swing: f32,
}

impl Wander {
    /// A random base and phase, a rate from `rate` (low, high), and the given swing.
    pub fn random(rng: &mut Rng, rate: (f32, f32), swing: f32) -> Self {
        use std::f32::consts::PI;
        Self {
            base: rng.range(-PI, PI),
            phase: rng.range(-PI, PI),
            rate: rng.range(rate.0, rate.1),
            swing,
        }
    }

    /// The unit direction at `age` seconds.
    pub fn direction(self, age: f32) -> Vec2 {
        Vec2::from_angle(self.base + self.swing * (self.rate * age + self.phase).sin())
    }
}

/// The stuck rule: when the progress value (for example the flow field distance) has not dropped for `stuck_after`
/// seconds, the entity is focused for `focus_for` seconds, so the game can drop the parts that may hold it back
/// (wander, separation). Still stuck after that, it focuses again.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StuckWatch {
    pub stuck_after: f32,
    pub focus_for: f32,
    best: Option<f32>,
    still: f32,
    focus: f32,
}

impl StuckWatch {
    pub fn new(stuck_after: f32, focus_for: f32) -> Self {
        Self {
            stuck_after,
            focus_for,
            best: None,
            still: 0.0,
            focus: 0.0,
        }
    }

    /// Adds a frame of `dt` seconds at `value` (lower is better). True while focused.
    pub fn update(&mut self, value: f32, dt: f32) -> bool {
        self.focus = (self.focus - dt).max(0.0);
        if self.best.is_none_or(|best| value < best) {
            self.best = Some(value);
            self.still = 0.0;
        } else {
            self.still += dt;
        }
        if self.still >= self.stuck_after {
            self.focus = self.focus_for;
            self.still = 0.0;
            self.best = Some(value);
        }
        self.focus > 0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: Vec2, b: Vec2) -> bool {
        a.distance(b) < 1e-5
    }

    #[test]
    fn the_heading_turns_at_most_the_limit_either_way_and_takes_a_smaller_turn_whole() {
        for (heading, limit) in [(Vec2::X, 0.1), (Vec2::NEG_Y, 0.3)] {
            let left = turn_towards(heading, heading.perp(), limit);
            assert!(
                close(left, Vec2::from_angle(limit).rotate(heading)),
                "{left}"
            );
            let right = turn_towards(heading, -heading.perp(), limit);
            assert!(
                close(right, Vec2::from_angle(-limit).rotate(heading)),
                "{right}"
            );
            let small = Vec2::from_angle(limit / 2.0).rotate(heading);
            assert_eq!(turn_towards(heading, small, limit), small);
        }
    }

    #[test]
    fn separation_pushes_away_harder_when_closer_and_not_at_all_from_the_radius_on() {
        let fallback = Vec2::Y;
        let me = Vec2::new(3.0, -2.0);
        let push = |other: Vec2| separation(me, [me + other], 10.0, fallback);
        assert!(close(push(Vec2::new(5.0, 0.0)), Vec2::new(-0.5, 0.0)));
        assert!(close(push(Vec2::new(0.0, -2.0)), Vec2::new(0.0, 0.8)));
        assert_eq!(push(Vec2::new(10.0, 0.0)), Vec2::ZERO);
        assert_eq!(push(Vec2::new(0.0, 12.0)), Vec2::ZERO);
        let both = separation(
            me,
            [me + Vec2::new(4.0, 0.0), me - Vec2::new(4.0, 0.0)],
            10.0,
            fallback,
        );
        assert!(close(both, Vec2::ZERO), "{both}");
    }

    #[test]
    fn two_entities_on_the_same_point_push_along_the_fallback_not_nan() {
        let push = separation(
            Vec2::new(3.0, 3.0),
            [Vec2::new(3.0, 3.0)],
            10.0,
            Vec2::NEG_X,
        );
        assert_eq!(push, Vec2::NEG_X);
    }

    #[test]
    fn the_fade_grows_from_nothing_at_the_goal_to_whole_at_the_fade_distance() {
        assert_eq!(fade(0.0, 64.0), 0.0);
        assert_eq!(fade(16.0, 64.0), 0.25);
        assert_eq!(fade(64.0, 64.0), 1.0);
        assert_eq!(fade(500.0, 64.0), 1.0);
        assert_eq!(fade(3.0, 4.0), 0.75);
    }

    #[test]
    fn the_stuck_rule_focuses_after_the_still_time_for_the_focus_time() {
        // Exact in binary: 4 frames are 0.5 s, 8 frames are 1 s.
        let dt = 0.125;
        let mut watch = StuckWatch::new(0.5, 1.0);
        for step in 0..10 {
            assert!(!watch.update(20.0 - step as f32, dt));
        }
        let still: Vec<bool> = (0..4).map(|_| watch.update(11.0, dt)).collect();
        assert_eq!(still, [false, false, false, true]);
        // Progress again while focused: the focus ends 1 s after it started.
        let focus: Vec<bool> = (0..8)
            .map(|step| watch.update(10.0 - step as f32, dt))
            .collect();
        assert_eq!(focus, [true, true, true, true, true, true, true, false]);
        // Still stuck after a focus: it focuses again.
        let again: Vec<bool> = (0..4).map(|_| watch.update(3.0, dt)).collect();
        assert_eq!(again, [false, false, false, true]);
        // Other times: stuck after 0.25 s (2 still frames), focused for 0.375 s (3 frames), with progress during the
        // focus so it is not renewed.
        let mut short = StuckWatch::new(0.25, 0.375);
        let frames: Vec<bool> = [1.0, 1.0, 1.0, 0.5, 0.4, 0.3]
            .into_iter()
            .map(|value| short.update(value, dt))
            .collect();
        assert_eq!(frames, [false, false, true, true, true, false]);
    }

    #[test]
    fn the_wander_swings_about_its_base_angle_and_a_random_one_stays_in_its_ranges() {
        let wander = Wander {
            base: 1.0,
            phase: 0.0,
            rate: 2.0,
            swing: 0.5,
        };
        assert!(close(wander.direction(0.0), Vec2::from_angle(1.0)));
        // rate × age = π/2: the full swing.
        let quarter = std::f32::consts::PI / 4.0;
        assert!(close(wander.direction(quarter), Vec2::from_angle(1.5)));
        let mut rng = Rng::new(7);
        for _ in 0..50 {
            let w = Wander::random(&mut rng, (1.5, 3.0), 0.8);
            assert!((1.5..3.0).contains(&w.rate), "{w:?}");
            assert!(w.base.abs() <= std::f32::consts::PI && w.phase.abs() <= std::f32::consts::PI);
            assert_eq!(w.swing, 0.8);
        }
    }
}
