//! The game's combat events since the last frame, read once for every module that follows them.

use mod_api::bindings::cinnabar::extension::player_state::{CombatEvent, read_combat};

/// Events one read returns.
const READ: u32 = 4;

#[derive(Default)]
pub struct Combat {
    after: u64,
    /// Events older than the first module's start are skipped, not counted.
    following: bool,
}

impl Combat {
    pub fn stop(&mut self) {
        self.following = false;
    }

    /// The events since the last call, oldest first.
    pub fn read(&mut self) -> Vec<CombatEvent> {
        let events = read_combat(self.after, READ).unwrap_or_default();
        if let Some(last) = events.last() {
            self.after = last.sequence;
        }
        if self.following {
            return events;
        }
        self.following = events.len() < READ as usize;
        Vec::new()
    }
}
