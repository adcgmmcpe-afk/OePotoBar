//! Synthesized attack, use and hotbar input over a finalized frame.

use crate::{
    Action, ActionButtons, ActionEvent, ActionSnapshot, HOTBAR_DIGIT_ACTIONS,
    finalized::FinalizedInput,
};

/// The actions the overlay holds, in the order of its `held` argument.
const HELD_ACTIONS: [Action; 2] = [Action::Attack, Action::Use];

/// Holds attack and use as if their bindings were held, and selects hotbar slots.
#[derive(Debug, Default)]
pub struct HoldOverlay {
    held: [bool; 2],
    slot: Option<u8>,
}

impl HoldOverlay {
    /// Merges `held` with the physical buttons: gameplay sees one press when either starts and
    /// one release when both have ended. A `slot` that differs from the previous frame's is
    /// selected before the buttons change. Losing the frame or its authority drops the holds.
    pub fn apply(&mut self, input: &mut FinalizedInput, held: [bool; 2], slot: Option<u8>) {
        let previous = std::mem::take(self);
        let Some(snapshot) = input
            .snapshot_mut()
            .filter(|snapshot| !snapshot.authority_released)
        else {
            return;
        };
        *self = Self { held, slot };
        if let Some(slot) = slot.filter(|_| slot != previous.slot)
            && let Some(&action) = HOTBAR_DIGIT_ACTIONS.get(usize::from(slot))
        {
            for pressed in [true, false] {
                push(snapshot, action, pressed);
            }
            let phase = &mut snapshot.phases[action as usize];
            phase.pressed = true;
            phase.released = true;
        }
        for (index, action) in HELD_ACTIONS.into_iter().enumerate() {
            hold(snapshot, action, previous.held[index], held[index]);
        }
    }
}

/// Continues or changes one hold from `before` to `after` over the frame's physical input.
fn hold(snapshot: &mut ActionSnapshot, action: Action, before: bool, after: bool) {
    let physical = snapshot.phases[action as usize].held;
    if before {
        // The button is already down, so its physical edges change nothing.
        if let Some(ordered) = &mut snapshot.ordered {
            ordered.initial_buttons = ordered.initial_buttons.with_held(action, true);
            ordered.events.retain(|event| event.action != action);
            for event in &mut ordered.events {
                event.buttons = event.buttons.with_held(action, true);
            }
        }
        let phase = &mut snapshot.phases[action as usize];
        phase.pressed = false;
        phase.released = false;
    }
    let (was, is) = (physical || before, physical || after);
    snapshot.phases[action as usize].held = is;
    // A neutral sample would end the held mining or placement.
    if after && let Some(ordered) = &mut snapshot.ordered {
        ordered.set_neutral(false);
    }
    if was != is {
        push(snapshot, action, is);
        let phase = &mut snapshot.phases[action as usize];
        phase.pressed |= is;
        phase.released |= !is;
    }
}

/// Appends one edge after the frame's own events, unless their order is unknown.
fn push(snapshot: &mut ActionSnapshot, action: Action, pressed: bool) {
    let Some(ordered) = snapshot
        .ordered
        .as_mut()
        .filter(|ordered| !ordered.overflowed())
    else {
        return;
    };
    let buttons: ActionButtons = ordered
        .events
        .last()
        .map_or(ordered.initial_buttons, |event| event.buttons);
    ordered.events.push(ActionEvent {
        action,
        pressed,
        buttons: buttons.with_held(action, pressed),
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ActionPhase, InputMode, OrderedActions};

    /// A desktop frame that starts with the attack button `start` and sees `edges`.
    fn frame(start: bool, edges: &[bool]) -> FinalizedInput {
        let buttons = |held| ActionButtons::default().with_held(Action::Attack, held);
        let mut ordered = OrderedActions::default();
        ordered.set_initial_buttons(buttons(start));
        for &pressed in edges {
            ordered.push(ActionEvent {
                action: Action::Attack,
                pressed,
                buttons: buttons(pressed),
            });
        }
        let mut phases = [ActionPhase::default(); Action::COUNT];
        phases[Action::Attack as usize] = ActionPhase {
            held: edges.last().copied().unwrap_or(start),
            pressed: edges.contains(&true),
            released: edges.contains(&false),
        };
        FinalizedInput::from_finalized(ActionSnapshot {
            ordered: Some(ordered),
            admitted_desktop: Vec::new(),
            frame_sequence: crate::identity::InputSequence::new(1),
            authority_generation: crate::identity::InputAuthorityGeneration::INITIAL,
            movement: [0.0; 2],
            raw_movement: [0.0; 2],
            analogue_movement: [0.0; 2],
            movement_buttons: Default::default(),
            touch_steering: false,
            look_delta: [0.0; 2],
            input_mode: InputMode::KeyboardMouse,
            phases,
            release_reasons: [None; Action::COUNT],
            authority_released: false,
        })
    }

    /// Applies one frame and returns its events and the attack hold gameplay sees.
    fn apply(
        overlay: &mut HoldOverlay,
        mut input: FinalizedInput,
        attack: bool,
        slot: Option<u8>,
    ) -> (Vec<(Action, bool)>, bool) {
        overlay.apply(&mut input, [attack, false], slot);
        let ordered = input.snapshot().unwrap().ordered.as_ref().unwrap();
        let events = ordered.events().iter().map(|e| (e.action, e.pressed));
        (events.collect(), input.phase(Action::Attack).held)
    }

    #[test]
    fn a_hold_presses_once_and_releases_once() {
        let mut overlay = HoldOverlay::default();
        let mut step = |held| apply(&mut overlay, frame(false, &[]), held, None);
        assert_eq!(step(true), (vec![(Action::Attack, true)], true));
        assert_eq!(step(true), (vec![], true));
        assert_eq!(step(false), (vec![(Action::Attack, false)], false));
        assert_eq!(step(false), (vec![], false));
    }

    #[test]
    fn a_hold_is_not_a_neutral_sample() {
        let mut overlay = HoldOverlay::default();
        let mut neutral = |held| {
            let mut input = frame(false, &[]);
            let ordered = input.snapshot_mut().unwrap().ordered.as_mut().unwrap();
            ordered.set_neutral(true);
            overlay.apply(&mut input, [held, false], None);
            input
                .snapshot()
                .unwrap()
                .ordered
                .as_ref()
                .unwrap()
                .neutral()
        };
        assert_eq!([true, true, false].map(&mut neutral), [false, false, true]);
    }

    #[test]
    fn a_physical_hold_and_a_synthesized_one_are_a_single_hold() {
        let mut overlay = HoldOverlay::default();
        assert!(apply(&mut overlay, frame(false, &[]), true, None).1);
        let pressed = apply(&mut overlay, frame(false, &[true]), true, None);
        assert_eq!(pressed, (vec![], true));
        // The synthesized hold ends while the player still holds the button.
        assert_eq!(
            apply(&mut overlay, frame(true, &[]), false, None),
            (vec![], true)
        );
        let released = apply(&mut overlay, frame(true, &[false]), false, None);
        assert_eq!(released, (vec![(Action::Attack, false)], false));
    }

    #[test]
    fn a_slot_is_selected_once_before_the_buttons() {
        let mut overlay = HoldOverlay::default();
        let first = apply(&mut overlay, frame(false, &[]), true, Some(2));
        let expected = [
            (Action::Hotbar3, true),
            (Action::Hotbar3, false),
            (Action::Attack, true),
        ];
        assert_eq!(first.0, expected);
        assert!(
            apply(&mut overlay, frame(false, &[]), true, Some(2))
                .0
                .is_empty()
        );
        assert!(
            apply(&mut overlay, frame(false, &[]), true, Some(9))
                .0
                .is_empty()
        );
    }

    #[test]
    fn losing_input_authority_drops_the_hold() {
        let mut overlay = HoldOverlay::default();
        apply(&mut overlay, frame(false, &[]), true, None);
        let mut lost = frame(false, &[]);
        lost.snapshot_mut().unwrap().authority_released = true;
        overlay.apply(&mut lost, [true, false], None);
        assert!(!lost.phase(Action::Attack).held);
        assert_eq!(
            apply(&mut overlay, frame(false, &[]), false, None),
            (vec![], false)
        );
    }

    #[test]
    fn an_idle_overlay_leaves_the_frame_unchanged() {
        let mut input = frame(true, &[false, true]);
        let before = input.snapshot().unwrap().clone();
        HoldOverlay::default().apply(&mut input, [false; 2], None);
        assert_eq!(input.snapshot(), Some(&before));
    }
}
