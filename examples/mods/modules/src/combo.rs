//! Combo Counter: how many of the player's hits landed in a row before one was taken.

use crate::{
    layer::Layer,
    registry::{COMBO, tag},
    stats::named,
    store::Store,
};
use mod_api::bindings::cinnabar::extension::player_state::{CombatEvent, CombatKind};

/// Seconds after the player's hit during which the target flinching counts as that hit landing.
const LANDING_SECONDS: f32 = 1.0;

#[derive(Default)]
pub struct Combo {
    hits: u32,
    /// The actor last hit and how long ago; none once that hit landed.
    aimed: Option<(u64, f32)>,
    idle: f32,
}

impl Combo {
    fn follow(&mut self, seconds: f32, events: &[CombatEvent], pause: f32) {
        self.idle += seconds;
        if let Some((_, age)) = &mut self.aimed {
            *age += seconds;
        }
        for event in events {
            match event.kind {
                CombatKind::AttackAdmitted => self.aimed = Some((event.runtime_id, 0.0)),
                CombatKind::Hurt if event.local => *self = Self::default(),
                CombatKind::Hurt => {
                    if self.aimed.is_some_and(|(target, age)| {
                        target == event.runtime_id && age <= LANDING_SECONDS
                    }) {
                        self.aimed = None;
                        self.hits += 1;
                        self.idle = 0.0;
                    }
                }
                CombatKind::Death | CombatKind::Totem => {}
            }
        }
        if self.idle > pause {
            self.hits = 0;
        }
    }

    pub fn frame(
        &mut self,
        seconds: f32,
        events: &[CombatEvent],
        store: &Store,
        layer: &mut Layer,
        sample: bool,
    ) {
        let slot = store.slot(COMBO);
        self.follow(seconds, events, slot.values[tag::OWN]);
        let shown = sample || self.hits > 0;
        layer.show(store, COMBO, shown);
        if shown {
            let hits = if self.hits > 0 { self.hits } else { 4 };
            layer.write(store, COMBO, named(slot, "Combo", hits));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(kind: CombatKind, runtime_id: u64) -> CombatEvent {
        CombatEvent {
            sequence: 1,
            session: 1,
            dimension: 0,
            kind,
            local: runtime_id == 1,
            player: true,
            runtime_id,
            distance: None,
            position: (0.0, 0.0, 0.0),
        }
    }

    #[test]
    fn landed_hits_add_up_until_the_player_is_hit_or_pauses() {
        let mut combo = Combo::default();
        let hit = [
            event(CombatKind::AttackAdmitted, 2),
            event(CombatKind::Hurt, 2),
        ];
        combo.follow(0.1, &hit, 4.0);
        combo.follow(0.1, &hit, 4.0);
        combo.follow(0.1, &[event(CombatKind::Hurt, 2)], 4.0);
        assert_eq!(combo.hits, 2, "a hit by someone else does not count");
        combo.follow(5.0, &[], 4.0);
        assert_eq!(combo.hits, 0);
        combo.follow(0.1, &hit, 4.0);
        combo.follow(0.1, &[event(CombatKind::Hurt, 1)], 4.0);
        assert_eq!(combo.hits, 0);
    }
}
