//! Synthesized clicks and slot selections over a finalized desktop frame.

use crate::{Action, ActionButtons, ActionEvent, ActionPhase, finalized::FinalizedInput};

/// One synthesized input, dispatched after the frame's physical events.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClickStep {
    /// A press of the overlay's action, released at once.
    Click,
    /// A press of a hotbar action.
    Select(Action),
}

/// Clicks one action, retaining whether gameplay sees its physical hold as released.
#[derive(Debug)]
pub struct ClickOverlay {
    action: Action,
    withheld: bool,
}

impl ClickOverlay {
    /// Creates an idle overlay for `action`.
    pub const fn new(action: Action) -> Self {
        Self {
            action,
            withheld: false,
        }
    }

    /// Appends `steps` to an ordered frame. While `withhold` is set, every physical press
    /// becomes a click and its hold stays hidden, so a held attack never mines. Ending it hands a
    /// hold that is still down back to gameplay as a fresh press.
    pub fn apply(&mut self, input: &mut FinalizedInput, withhold: bool, steps: &[ClickStep]) {
        let withheld = std::mem::take(&mut self.withheld);
        let Some(snapshot) = input.snapshot_mut() else {
            return;
        };
        if snapshot.authority_released {
            return;
        }
        let Some(ordered) = snapshot
            .ordered
            .as_mut()
            .filter(|ordered| !ordered.overflowed())
        else {
            return;
        };
        if !withhold && !withheld && steps.is_empty() {
            return;
        }
        let physical = ordered.initial_buttons;
        let action = self.action;
        let mut output = Output {
            action,
            events: Vec::new(),
            edges: ActionPhase {
                held: physical.held(action) && !withheld,
                ..ActionPhase::default()
            },
        };
        ordered.initial_buttons = physical.with_held(action, output.edges.held);
        if withhold && output.edges.held {
            output.edge(false, false, physical);
        } else if !withhold && withheld && physical.held(action) {
            output.edge(true, true, physical);
        }
        let mut last = physical;
        for event in std::mem::take(&mut ordered.events) {
            last = event.buttons;
            if event.action != action {
                output.other(event);
            } else if !withhold {
                output.edge(event.pressed, last.held(action), last);
            } else if event.pressed {
                output.click(last);
            }
        }
        for step in steps {
            match *step {
                ClickStep::Click => {
                    let held = output.edges.held;
                    output.click(last);
                    // A click over a visible hold leaves that hold down.
                    if held {
                        output.edge(true, true, last);
                    }
                }
                ClickStep::Select(action) => {
                    for pressed in [true, false] {
                        output.other(ActionEvent {
                            action,
                            pressed,
                            buttons: last,
                        });
                    }
                }
            }
        }
        ordered.events = output.events;
        let phase = &mut snapshot.phases[action as usize];
        self.withheld = withhold && phase.held;
        *phase = output.edges;
    }
}

/// The rewritten events and the clicked action's phase they add up to.
struct Output {
    action: Action,
    events: Vec<ActionEvent>,
    edges: ActionPhase,
}

impl Output {
    fn edge(&mut self, pressed: bool, held: bool, buttons: ActionButtons) {
        self.edges.held = held;
        self.edges.pressed |= pressed;
        self.edges.released |= !pressed;
        self.events.push(ActionEvent {
            action: self.action,
            pressed,
            buttons: buttons.with_held(self.action, held),
        });
    }

    fn click(&mut self, buttons: ActionButtons) {
        self.edge(true, true, buttons);
        self.edge(false, false, buttons);
    }

    fn other(&mut self, event: ActionEvent) {
        self.events.push(ActionEvent {
            buttons: event.buttons.with_held(self.action, self.edges.held),
            ..event
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ActionSnapshot, InputMode, OrderedActions};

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

    /// The attack edges gameplay sees, as (pressed, held after).
    fn edges(input: &FinalizedInput) -> Vec<(bool, bool)> {
        let ordered = input.snapshot().unwrap().ordered.as_ref().unwrap();
        ordered
            .events()
            .iter()
            .filter(|event| event.action == Action::Attack)
            .map(|event| (event.pressed, event.buttons.held(Action::Attack)))
            .collect()
    }

    const CLICK: [(bool, bool); 2] = [(true, true), (false, false)];

    #[test]
    fn a_withheld_hold_clicks_without_mining_until_it_is_handed_back() {
        let mut overlay = ClickOverlay::new(Action::Attack);
        let mut input = frame(false, &[true]);
        overlay.apply(&mut input, true, &[]);
        assert_eq!(edges(&input), CLICK);
        assert!(!input.phase(Action::Attack).held);

        let mut input = frame(true, &[]);
        overlay.apply(&mut input, true, &[ClickStep::Click]);
        assert_eq!(edges(&input), CLICK);
        assert!(!input.phase(Action::Attack).held);

        // Aiming at a block to break it: the button is still down.
        let mut input = frame(true, &[]);
        overlay.apply(&mut input, false, &[]);
        assert_eq!(edges(&input), [(true, true)]);
        assert!(input.phase(Action::Attack).held);

        // The same hold goes on mining untouched, then returns to clicking.
        let mut input = frame(true, &[]);
        overlay.apply(&mut input, false, &[]);
        assert!(edges(&input).is_empty());
        let mut input = frame(true, &[]);
        overlay.apply(&mut input, true, &[ClickStep::Click]);
        assert_eq!(edges(&input), [(false, false), CLICK[0], CLICK[1]]);
    }

    #[test]
    fn releasing_a_withheld_hold_adds_no_edge() {
        let mut overlay = ClickOverlay::new(Action::Attack);
        overlay.apply(&mut frame(false, &[true]), true, &[]);
        let mut input = frame(true, &[false]);
        overlay.apply(&mut input, true, &[]);
        assert!(edges(&input).is_empty());
        assert!(!overlay.withheld);
    }

    #[test]
    fn slot_selections_keep_their_order_between_clicks() {
        let mut input = frame(false, &[]);
        let steps = [ClickStep::Select(Action::Hotbar7), ClickStep::Click];
        ClickOverlay::new(Action::Attack).apply(&mut input, false, &steps);
        let ordered = input.snapshot().unwrap().ordered.as_ref().unwrap();
        let order: Vec<_> = ordered
            .events()
            .iter()
            .map(|e| (e.action, e.pressed))
            .collect();
        assert_eq!(
            order,
            [
                (Action::Hotbar7, true),
                (Action::Hotbar7, false),
                (Action::Attack, true),
                (Action::Attack, false),
            ]
        );
    }

    #[test]
    fn an_idle_overlay_leaves_the_frame_unchanged() {
        let mut input = frame(true, &[false, true]);
        let before = input.snapshot().unwrap().clone();
        ClickOverlay::new(Action::Attack).apply(&mut input, false, &[]);
        assert_eq!(input.snapshot(), Some(&before));
    }
}
