//! Zoom, Toggle Sprint and Fullbright: settings of the game's own, held while a module is on.

use crate::{
    registry::{FULLBRIGHT, SPRINT, ZOOM, sprint, zoom},
    store::Store,
};
use mod_api::bindings::cinnabar::extension::{
    camera, environment,
    gameplay::{self, ControlModes},
    input::{self, Controls},
};

/// The nearest zoom, as the host bounds it.
const MOST: f32 = 10.0;
const LEAST: f32 = 1.5;
/// How fast a smooth zoom closes in on its goal, per second.
const SPEED: f32 = 14.0;
/// One wheel notch in pixels, for touch pads that report those.
const NOTCH_PIXELS: f32 = 40.0;

pub struct View {
    /// How many times nearer things look now.
    factor: f32,
    /// The wheel's own zoom until the key is released.
    wheel: Option<f32>,
    scrolling: bool,
    bright: bool,
}

impl Default for View {
    fn default() -> Self {
        Self {
            factor: 1.0,
            wheel: None,
            scrolling: false,
            bright: false,
        }
    }
}

/// `factor` one frame nearer to `goal`.
fn approach(factor: f32, goal: f32, seconds: f32, smooth: bool) -> f32 {
    let next = factor + (goal - factor) * (seconds * SPEED).min(1.0);
    if !smooth || (next - goal).abs() < 0.01 {
        goal
    } else {
        next
    }
}

impl View {
    pub fn frame(&mut self, controls: &Controls, store: &Store) {
        let playing = controls.gameplay && controls.focused;
        let slot = store.slot(SPRINT);
        if slot.on && playing {
            let always = slot.flag(sprint::ALWAYS);
            let _ = gameplay::set_control_modes(Some(ControlModes {
                toggle_sprint: !always,
                toggle_sneak: slot.flag(sprint::SNEAK),
                always_sprint: always,
            }));
        }
        let bright = store.slot(FULLBRIGHT).on;
        if bright != self.bright && environment::set_fullbright(bright).is_ok() {
            self.bright = bright;
        }
        self.zoom(controls, playing, store);
    }

    fn zoom(&mut self, controls: &Controls, playing: bool, store: &Store) {
        let slot = store.slot(ZOOM);
        let key = store.current().key(ZOOM);
        let held = slot.on && playing && controls.keys_held.contains(key);
        let scrolling = held && slot.flag(zoom::WHEEL);
        if scrolling != self.scrolling {
            let keys = if scrolling {
                std::slice::from_ref(key)
            } else {
                &[]
            };
            if input::reserve_scroll(keys).is_ok() {
                self.scrolling = scrolling;
            }
        }
        if !held {
            self.wheel = None;
        } else if scrolling && let Ok(scroll) = input::read_scroll() {
            let notches = scroll.line_y + scroll.pixel_y / NOTCH_PIXELS;
            if notches != 0.0 {
                let from = self.wheel.unwrap_or(slot.values[zoom::FACTOR]);
                self.wheel = Some((from * 1.15_f32.powf(notches)).clamp(LEAST, MOST));
            }
        }
        if !playing {
            self.factor = 1.0;
            return;
        }
        let goal = if held {
            self.wheel.unwrap_or(slot.values[zoom::FACTOR])
        } else {
            1.0
        };
        let smooth = slot.on && slot.flag(zoom::SMOOTH);
        self.factor = approach(self.factor, goal, controls.seconds, smooth);
        if self.factor > 1.0 {
            let scale = (1.0 / self.factor).clamp(mod_api::MIN_VIEW_FOV_SCALE, 1.0);
            let look = if slot.flag(zoom::SLOW) { scale } else { 1.0 };
            let _ = camera::set_view_scale(scale, look);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_smooth_zoom_arrives_and_a_plain_one_is_already_there() {
        assert_eq!(approach(1.0, 4.0, 0.01, false), 4.0);
        let mut factor = 1.0;
        for _ in 0..60 {
            let next = approach(factor, 4.0, 1.0 / 60.0, true);
            assert!(next >= factor && next <= 4.0);
            factor = next;
        }
        assert_eq!(factor, 4.0);
        assert_eq!(approach(4.0, 1.0, 10.0, true), 1.0);
    }
}
