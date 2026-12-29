//! Freelook is the game's own held key, so this module only assigns or clears that key and
//! follows changes the player makes in the Controls settings. The same look at the settings finds
//! the movement and click keys Keystrokes shows.

use crate::{
    registry::{FREELOOK, KEYS},
    store::Store,
};
use mod_api::bindings::cinnabar::extension::input::{
    self, ActionBinding, BindingChange, write_binding,
};

const ACTION: &str = "freelook";
/// The actions Keystrokes shows, in the order of [`crate::registry::KEYS`], then freelook.
const ACTIONS: [&str; 8] = [
    "move-forward",
    "move-left",
    "move-backward",
    "move-right",
    "attack",
    "use",
    "jump",
    ACTION,
];
type Found = [Option<String>; ACTIONS.len()];
/// Seconds between two looks at the player's key settings.
const POLL_SECONDS: f32 = 0.5;

#[derive(Default)]
pub struct Freelook {
    /// The last complete set of bindings read.
    revision: Option<u64>,
    /// The set being read, its next page and the keys found so far.
    reading: Option<(u64, u32, Found)>,
    /// The keys of [`ACTIONS`] as last read.
    keys: Found,
    wait: f32,
}

/// Assigns the current profile's key while the module is on, or leaves the action without one.
pub fn apply(store: &Store) {
    let change = if store.slot(FREELOOK).on {
        BindingChange::Assign(store.current().key(FREELOOK).clone())
    } else {
        BindingChange::Unbind
    };
    let _ = write_binding(ACTION, &change);
}

/// Adds the keys `entries` give to actions that have none yet.
fn collect(found: &mut Found, entries: Vec<ActionBinding>) {
    for entry in entries {
        if let Some(index) = ACTIONS.iter().position(|action| *action == entry.action) {
            found[index].get_or_insert(entry.key);
        }
    }
}

impl Freelook {
    /// The keys Keystrokes shows; none for an action without one.
    pub fn shown_keys(&self) -> &[Option<String>] {
        &self.keys[..KEYS.len()]
    }

    /// Copies the game's current freelook key into the profile; true when that changed it.
    pub fn follow(&mut self, seconds: f32, store: &mut Store) -> bool {
        self.wait -= seconds;
        if self.reading.is_none() && self.wait > 0.0 {
            return false;
        }
        self.wait = POLL_SECONDS;
        let offset = self.reading.as_ref().map_or(0, |(_, offset, _)| *offset);
        let after = if self.reading.is_some() {
            None
        } else {
            self.revision
        };
        let limit = mod_api::MAX_INPUT_BINDINGS_PER_READ as u32;
        let Ok(Some(page)) = input::read_bindings(after, offset, limit) else {
            self.reading = None;
            return false;
        };
        let mut found = match self.reading.take() {
            Some((revision, _, found)) if revision == page.revision => found,
            Some(_) => return false,
            None => Found::default(),
        };
        let next = offset + page.entries.len() as u32;
        let more = next < page.total && !page.entries.is_empty();
        collect(&mut found, page.entries);
        if more {
            self.reading = Some((page.revision, next, found));
            return false;
        }
        self.revision = Some(page.revision);
        self.keys = found;
        adopt(store, self.keys[KEYS.len()].clone())
    }
}

/// Makes the profile say what the game does.
fn adopt(store: &mut Store, key: Option<String>) -> bool {
    let on = key.is_some();
    let mut changed = std::mem::replace(&mut store.slot_mut(FREELOOK).on, on) != on;
    if let Some(key) = key
        && *store.current().key(FREELOOK) != key
    {
        *store.current_mut().key_mut(FREELOOK) = key;
        changed = true;
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_profile_follows_the_game_and_keeps_the_key_while_off() {
        let mut store = Store::default();
        assert!(adopt(&mut store, Some("KeyG".into())));
        assert!(!adopt(&mut store, Some("KeyG".into())));
        assert!(adopt(&mut store, None));
        assert!(!store.slot(FREELOOK).on);
        assert_eq!(store.current().key(FREELOOK), "KeyG");
    }
}
