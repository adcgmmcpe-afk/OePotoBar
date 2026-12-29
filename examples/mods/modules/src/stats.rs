//! FPS, Ping and Coordinates: one line of text each.

use crate::{
    layer::Layer,
    registry::{COORDINATES, FPS, PING, tag},
    store::{Slot, Store},
};
use mod_api::bindings::cinnabar::extension::player_state::{read_fps, read_ping};
use std::fmt::Display;

/// Seconds between two readings of a number that would otherwise flicker.
const POLL_SECONDS: f32 = 0.25;

/// "FPS : 412", or the value alone when the module's options leave its name out.
pub fn named(slot: &Slot, name: &str, value: impl Display) -> String {
    if slot.flag(tag::NAME) {
        format!("{name} : {value}")
    } else {
        value.to_string()
    }
}

fn position(slot: &Slot, [x, y, z]: [i32; 3]) -> String {
    if slot.flag(tag::NAME) {
        format!("X {x}  Y {y}  Z {z}")
    } else {
        format!("{x}  {y}  {z}")
    }
}

#[derive(Default)]
pub struct Stats {
    fps: Option<u32>,
    ping: Option<u32>,
    block: Option<[i32; 3]>,
    wait: f32,
    /// Ping's turn; the two never read in one frame.
    second: bool,
}

impl Stats {
    /// `active` says which modules are shown; `block` is where the player stands.
    pub fn frame(
        &mut self,
        seconds: f32,
        active: impl Fn(usize) -> bool,
        block: Option<[i32; 3]>,
        store: &Store,
        layer: &mut Layer,
        fresh: bool,
    ) {
        self.wait -= seconds;
        let mut changed = fresh || self.block != block;
        self.block = block;
        if std::mem::take(&mut self.second) {
            if active(PING) {
                self.ping = read_ping().ok().flatten();
                changed = true;
            }
        } else if self.wait <= 0.0 {
            self.wait = POLL_SECONDS;
            self.second = true;
            if active(FPS) {
                self.fps = read_fps().ok().flatten().map(|fps| fps.round() as u32);
                changed = true;
            }
        }
        if !changed {
            return;
        }
        let number = |value: Option<u32>| value.map_or("-".to_owned(), |value| value.to_string());
        if active(FPS) {
            let text = named(store.slot(FPS), "FPS", number(self.fps));
            layer.write(store, FPS, text);
        }
        if active(PING) {
            let ping = format!("{} ms", number(self.ping));
            layer.write(store, PING, named(store.slot(PING), "Ping", ping));
        }
        if active(COORDINATES) {
            let text = position(store.slot(COORDINATES), block.unwrap_or_default());
            layer.write(store, COORDINATES, text);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_can_be_left_out() {
        let mut store = Store::default();
        assert_eq!(named(store.slot(FPS), "FPS", 60), "FPS : 60");
        store.slot_mut(FPS).set(FPS, tag::NAME, 0.0);
        assert_eq!(named(store.slot(FPS), "FPS", 60), "60");
        assert_eq!(
            position(store.slot(COORDINATES), [1, 64, -3]),
            "X 1  Y 64  Z -3"
        );
    }
}
