//! Reach Display: the distance of the player's last hit. It only reads the hit the game already
//! made; it never changes how far the player can hit.

use crate::{
    layer::Layer,
    registry::{REACH, reach},
    store::Store,
};
use mod_api::bindings::cinnabar::extension::player_state::{CombatEvent, CombatKind};

#[derive(Default)]
pub struct Reach {
    distance: Option<f32>,
    left: f32,
}

fn hit(events: &[CombatEvent]) -> Option<f32> {
    events
        .iter()
        .rev()
        .filter(|event| event.kind == CombatKind::AttackAdmitted)
        .find_map(|event| event.distance)
}

/// "3,02 blocs", as the options ask.
pub fn label(distance: f32, precise: bool, unit: bool) -> String {
    let number = if precise {
        format!("{distance:.2}")
    } else {
        format!("{distance:.1}")
    };
    let unit = if unit { " blocs" } else { "" };
    format!("{}{unit}", number.replace('.', ","))
}

impl Reach {
    /// Shows new hits for as long as the options say, or a sample while the player edits them.
    pub fn frame(
        &mut self,
        seconds: f32,
        events: &[CombatEvent],
        store: &Store,
        layer: &mut Layer,
        sample: bool,
    ) {
        let slot = store.slot(REACH);
        if let Some(distance) = hit(events) {
            self.distance = Some(distance);
            self.left = slot.values[reach::SECONDS];
        }
        self.left -= seconds;
        if self.left <= 0.0 {
            self.distance = None;
        }
        layer.show(store, REACH, sample || self.distance.is_some());
        if sample || self.distance.is_some() {
            let distance = self.distance.unwrap_or(3.0);
            let text = label(distance, slot.flag(reach::PRECISE), slot.flag(reach::UNIT));
            layer.write(store, REACH, text);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(kind: CombatKind, distance: Option<f32>) -> CombatEvent {
        CombatEvent {
            sequence: 1,
            session: 1,
            dimension: 0,
            kind,
            local: false,
            player: true,
            runtime_id: 2,
            distance,
            position: (0.0, 0.0, 0.0),
        }
    }

    #[test]
    fn only_the_players_last_hit_counts() {
        let events = [
            event(CombatKind::AttackAdmitted, Some(1.0)),
            event(CombatKind::AttackAdmitted, Some(2.5)),
            event(CombatKind::Hurt, None),
        ];
        assert_eq!(hit(&events), Some(2.5));
        assert_eq!(hit(&events[2..]), None);
    }

    #[test]
    fn distances_read_in_french() {
        assert_eq!(label(3.016, true, true), "3,02 blocs");
        assert_eq!(label(2.96, false, false), "3,0");
    }
}
