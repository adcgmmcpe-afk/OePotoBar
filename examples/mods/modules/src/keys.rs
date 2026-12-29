//! CPS and Keystrokes: the player's own keys and clicks, only while they play.

use crate::{
    layer::Layer,
    registry::{CPS, KEYS, KEYSTROKES, keystrokes as option, tag},
    stats::named,
    store::Store,
};
use mod_api::bindings::cinnabar::extension::input::Controls;
use std::collections::VecDeque;

/// Where the two clicks and jump are in [`KEYS`].
pub const CLICKS: std::ops::Range<usize> = LEFT..JUMP;
const LEFT: usize = 4;
const RIGHT: usize = 5;
const JUMP: usize = 6;
/// Ink on a key lit in a pale colour.
const DARK: [u8; 3] = [14, 15, 19];
/// Seconds one turn through the rainbow takes, and its colours.
const RAINBOW_SECONDS: f32 = 4.0;
const RAINBOW_STEPS: f32 = 48.0;

/// Times of one button's clicks over the last second.
#[derive(Default)]
struct Clicks(VecDeque<f32>);

impl Clicks {
    /// Ages the clicks by `seconds` and adds one when the button was just pressed.
    fn follow(&mut self, seconds: f32, pressed: bool) -> usize {
        for age in &mut self.0 {
            *age += seconds;
        }
        while self.0.front().is_some_and(|age| *age >= 1.0) {
            self.0.pop_front();
        }
        if pressed {
            self.0.push_back(0.0);
        }
        self.0.len()
    }
}

/// What one key shows.
#[derive(Clone, Default, PartialEq)]
struct Face {
    text: String,
    down: bool,
    ink: [u8; 3],
}

#[derive(Default)]
pub struct Keys {
    clicks: [Clicks; 2],
    faces: [Face; KEYS.len()],
    clock: f32,
}

/// A key's name on its cap, where `azerty` keyboards print other letters than the physical
/// names say.
fn cap(key: Option<&str>, azerty: bool) -> String {
    let Some(key) = key else {
        return "-".into();
    };
    let name = match key {
        "Space" => "\u{2014}",
        "ArrowUp" => "Haut",
        "ArrowDown" => "Bas",
        "ArrowLeft" => "Gau",
        "ArrowRight" => "Dro",
        "ShiftLeft" | "ShiftRight" => "Maj",
        "ControlLeft" | "ControlRight" => "Ctrl",
        "Semicolon" if azerty => "M",
        "KeyQ" if azerty => "A",
        "KeyA" if azerty => "Q",
        "KeyW" if azerty => "Z",
        "KeyZ" if azerty => "W",
        other => other
            .strip_prefix("Key")
            .or_else(|| other.strip_prefix("Digit"))
            .or_else(|| other.strip_prefix("Mouse"))
            .unwrap_or(other),
    };
    name.chars().take(4).collect()
}

/// A bright colour `turn` of the way round the colour wheel.
fn hue(turn: f32) -> [u8; 3] {
    [0.0, 2.0 / 3.0, 1.0 / 3.0].map(|shift| {
        let away = ((turn + shift).fract() * 6.0 - 3.0).abs() - 1.0;
        (90.0 + away.clamp(0.0, 1.0) * 165.0) as u8
    })
}

/// Whether dark ink reads better than light ink on `color`.
fn pale([r, g, b]: [u8; 3]) -> bool {
    u32::from(r) * 3 + u32::from(g) * 6 + u32::from(b) > 1300
}

/// The height of the keys and where jump sits, without the rows the options leave out.
fn rows(clicks: bool, space: bool) -> (f32, f32) {
    let top = if clicks { KEYS[JUMP][1] } else { KEYS[LEFT][1] };
    let height = if space {
        top + KEYS[JUMP][3]
    } else {
        top - 2.0
    };
    (height, top)
}

impl Keys {
    /// Follows the clicks and draws what `active` modules show. `bound` are the keys of
    /// [`KEYS`]; `fresh` writes everything again.
    pub fn frame(
        &mut self,
        controls: &Controls,
        bound: &[Option<String>],
        active: impl Fn(usize) -> bool,
        store: &Store,
        layer: &mut Layer,
        fresh: bool,
    ) {
        let seconds = controls.seconds;
        let has = |keys: &[String], index: usize| {
            controls.gameplay
                && bound
                    .get(index)
                    .and_then(Option::as_ref)
                    .is_some_and(|key| keys.contains(key))
        };
        let counts: [usize; 2] = std::array::from_fn(|button| {
            let pressed = has(&controls.keys_pressed, LEFT + button);
            self.clicks[button].follow(seconds, pressed)
        });
        if active(CPS) {
            let slot = store.slot(CPS);
            let count = if slot.flag(tag::OWN) {
                format!("{} | {}", counts[0], counts[1])
            } else {
                counts[0].to_string()
            };
            layer.write(store, CPS, named(slot, "CPS", count));
        }
        if !active(KEYSTROKES) {
            return;
        }
        let slot = store.slot(KEYSTROKES);
        if fresh {
            self.faces = Default::default();
            let (clicks, space) = (slot.flag(option::CLICKS), slot.flag(option::SPACE));
            let (height, top) = rows(clicks, space);
            layer.resize(store, KEYSTROKES, [70.0, height]);
            let patch = &mut layer.patch;
            patch.flag("#keys_clicks", clicks);
            patch.flag("#keys_space", space);
            patch.pair("#keys_space_at", [0.0, top]);
            let opacity = slot.values[option::OPACITY] / 100.0;
            patch.tint("#keys_fill", slot.color(option::FILL), opacity);
            patch.tint("#keys_lit", slot.color(option::LIT), 0.88);
        }
        self.clock = (self.clock + seconds) % RAINBOW_SECONDS;
        let turn = (self.clock / RAINBOW_SECONDS * RAINBOW_STEPS).floor() / RAINBOW_STEPS;
        let pressed_ink = if pale(slot.color(option::LIT)) {
            DARK
        } else {
            [240, 242, 246]
        };
        for (index, area) in KEYS.iter().enumerate() {
            let down = has(&controls.keys_held, index);
            let ink = if down {
                pressed_ink
            } else if slot.flag(option::RAINBOW) {
                hue(turn + (area[0] + area[1]) / 200.0)
            } else {
                slot.color(option::INK)
            };
            let text = match index {
                LEFT | RIGHT => counts[index - LEFT].to_string(),
                _ => cap(bound.get(index).and_then(Option::as_deref), store.azerty),
            };
            let face = Face { text, down, ink };
            let old = &mut self.faces[index];
            let patch = &mut layer.patch;
            if fresh || old.down != face.down {
                patch.flag(&format!("#key_down_{index}"), down);
                let rests = !down && slot.flag(option::PLATE);
                patch.flag(&format!("#key_up_{index}"), rests);
            }
            if fresh || old.ink != face.ink {
                patch.color(&format!("#key_ink_{index}"), ink);
            }
            if fresh || old.text != face.text {
                patch.text(&format!("#key_text_{index}"), &face.text);
            }
            *old = face;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clicks_count_for_one_second() {
        let mut clicks = Clicks::default();
        for _ in 0..5 {
            clicks.follow(0.1, true);
        }
        assert_eq!(clicks.follow(0.0, false), 5);
        assert_eq!(clicks.follow(0.75, false), 3);
        assert_eq!(clicks.follow(2.0, false), 0);
    }

    #[test]
    fn caps_follow_the_keyboard() {
        let name = |key, azerty| cap(Some(key), azerty);
        assert_eq!([name("KeyW", true), name("KeyA", true)], ["Z", "Q"]);
        assert_eq!([name("KeyW", false), name("KeyA", false)], ["W", "A"]);
        assert_eq!(name("Digit4", true), "4");
        assert_eq!(cap(None, true), "-");
    }

    #[test]
    fn hidden_rows_take_no_room() {
        assert_eq!(rows(true, true), (85.0, 72.0));
        assert_eq!(rows(true, false), (70.0, 72.0));
        assert_eq!(rows(false, true), (61.0, 48.0));
        assert_eq!(rows(false, false), (46.0, 48.0));
    }

    #[test]
    fn the_rainbow_starts_red() {
        assert_eq!(hue(0.0), [255, 90, 90]);
    }
}
