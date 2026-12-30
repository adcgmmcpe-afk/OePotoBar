//! The combo's timed inputs, independent of the host.

use std::f32::consts::PI;

/// Longest overrun carried into the next step, so a stutter never skips inputs.
const MAX_CARRY_MS: f32 = 50.0;
/// The host's bound on one frame's camera turn.
const MAX_TURN: f32 = mod_api::MAX_CAMERA_DELTA_RADIANS;

/// How the view turns over a step.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Look {
    Still,
    /// To straight down from any pitch.
    Down,
    /// Up by the player's chosen angle.
    Up,
}

/// Inputs held for one step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Held {
    pub slot: Option<u8>,
    pub jump: bool,
    pub sneak: bool,
    pub attack: bool,
    pub item_use: bool,
}

const NOTHING: Held = Held {
    slot: None,
    jump: false,
    sneak: false,
    attack: false,
    item_use: false,
};
const SNEAK: Held = Held {
    sneak: true,
    ..NOTHING
};
const JUMP: Held = Held {
    jump: true,
    ..NOTHING
};
const ATTACK: Held = Held {
    attack: true,
    ..NOTHING
};
const USE: Held = Held {
    item_use: true,
    ..NOTHING
};

/// Selects a zero-based hotbar slot.
const fn slot(slot: u8) -> Held {
    Held {
        slot: Some(slot),
        ..NOTHING
    }
}

/// One round in milliseconds. It includes the 20 ms the macro waited after every key and click.
const STEPS: [(f32, Held, Look); 23] = [
    (300.0, NOTHING, Look::Down),
    (53.0, NOTHING, Look::Still),
    (93.0, slot(0), Look::Still),
    // Jump while sneaking and place the block on the way up.
    (20.0, SNEAK, Look::Still),
    (
        87.0,
        Held {
            jump: true,
            ..SNEAK
        },
        Look::Still,
    ),
    (153.0, SNEAK, Look::Still),
    (
        87.0,
        Held {
            item_use: true,
            ..SNEAK
        },
        Look::Still,
    ),
    (120.0, SNEAK, Look::Still),
    (87.0, NOTHING, Look::Still),
    (87.0, ATTACK, Look::Still),
    (120.0, NOTHING, Look::Still),
    (93.0, slot(2), Look::Still),
    (20.0, USE, Look::Still),
    (687.0, NOTHING, Look::Still),
    (93.0, slot(1), Look::Still),
    (253.0, ATTACK, Look::Still),
    (206.0, NOTHING, Look::Still),
    // Look back up, jump and use once more.
    (300.0, NOTHING, Look::Up),
    (67.0, NOTHING, Look::Still),
    (87.0, JUMP, Look::Still),
    (87.0, NOTHING, Look::Still),
    (87.0, USE, Look::Still),
    (220.0, NOTHING, Look::Still),
];

/// Real milliseconds a step keeps at any speed: a jump rises and lands at the game's own pace, and
/// the game ignores a use within 200 ms of an attack press.
const fn shortest(step: usize) -> f32 {
    match step {
        // Hold each jump so a late landing still takes it, then use above a full block.
        4 | 19 => 150.0,
        5 | 20 => 110.0,
        6 | 21 => 120.0,
        // From the attack press to the next use.
        9 | 12 => 60.0,
        10 => 90.0,
        11 => 70.0,
        // Fall where the mined block was before the last jump.
        16 => 170.0,
        // Land before the next round's jump.
        22 => 160.0,
        _ => 0.0,
    }
}

/// The step that mines for the player's chosen time instead of its own.
const MINING: usize = 15;

/// A running combo, which repeats until dropped.
#[derive(Debug, Default)]
pub struct Combo {
    step: usize,
    elapsed: f32,
    turned: f32,
}

impl Combo {
    /// Advances by one frame and returns its inputs and its upward view turn in radians. Every
    /// step lasts at least one frame, and a turn is always finished before the next step. The
    /// mining step lasts `mining_ms`, whether or not its block broke; `speed` divides the others,
    /// down to [`shortest`].
    pub fn frame(
        &mut self,
        millis: f32,
        speed: f32,
        up_degrees: f32,
        mining_ms: f32,
    ) -> (Held, f32) {
        let (length, held, look) = STEPS[self.step];
        let length = if self.step == MINING {
            mining_ms
        } else {
            (length / speed).max(shortest(self.step))
        };
        self.elapsed += millis;
        let total = match look {
            Look::Still => 0.0,
            Look::Down => -PI,
            Look::Up => up_degrees.to_radians(),
        };
        let target = total * (self.elapsed / length).min(1.0);
        let turn = (target - self.turned).clamp(-MAX_TURN, MAX_TURN);
        self.turned += turn;
        if self.elapsed >= length && (self.turned - total).abs() < 1e-4 {
            let step = (self.step + 1) % STEPS.len();
            *self = Self {
                step,
                // An overrun must not eat into time the game needs.
                elapsed: (self.elapsed - length)
                    .min(MAX_CARRY_MS)
                    .min(if shortest(step) > 0.0 {
                        (STEPS[step].0 / speed - shortest(step)).max(0.0)
                    } else {
                        MAX_CARRY_MS
                    }),
                turned: 0.0,
            };
        }
        (held, turn)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs one round and returns each change of input with its time, and both view turns.
    fn round(frame_ms: f32) -> (Vec<(f32, Held)>, [f32; 2]) {
        let mut combo = Combo::default();
        let (mut changes, mut turns) = (vec![(0.0, NOTHING)], [0.0; 2]);
        for frame in 0.. {
            let last = combo.step + 1 == STEPS.len();
            let (held, turn) = combo.frame(frame_ms, 1.0, 17.0, 253.0);
            turns[usize::from(turn > 0.0)] += turn;
            if changes.last().unwrap().1 != held {
                changes.push((frame as f32 * frame_ms, held));
            }
            if last && combo.step == 0 {
                return (changes, turns);
            }
        }
        unreachable!()
    }

    #[test]
    fn a_round_sends_the_macro_inputs_in_order_at_any_frame_rate() {
        let expected = [
            NOTHING,
            slot(0),
            SNEAK,
            Held {
                jump: true,
                ..SNEAK
            },
            SNEAK,
            Held {
                item_use: true,
                ..SNEAK
            },
            SNEAK,
            NOTHING,
            ATTACK,
            NOTHING,
            slot(2),
            USE,
            NOTHING,
            slot(1),
            ATTACK,
            NOTHING,
            JUMP,
            NOTHING,
            USE,
            NOTHING,
        ];
        let length: f32 = (0..STEPS.len())
            .map(|step| STEPS[step].0.max(shortest(step)))
            .sum();
        for frame_ms in [2.0, 1000.0 / 60.0, 1000.0 / 30.0] {
            let (changes, turns) = round(frame_ms);
            let inputs: Vec<_> = changes.iter().map(|change| change.1).collect();
            assert_eq!(inputs, expected, "{frame_ms} ms frames");
            assert!((turns[0] + PI).abs() < 1e-3, "looks fully down");
            assert!((turns[1] - 17f32.to_radians()).abs() < 1e-3);
            let end = changes.last().unwrap().0;
            assert!(
                (end - (length - 220.0)).abs() < 100.0 + 5.0 * frame_ms,
                "{end} of {length}"
            );
        }
    }

    #[test]
    fn a_long_stutter_does_not_skip_inputs() {
        let mut combo = Combo::default();
        combo.frame(5_000.0, 1.0, 17.0, 253.0);
        assert_eq!(combo.step, 0, "the turn is not finished yet");
        while combo.step == 0 {
            assert!(combo.frame(5.0, 2.0, 17.0, 253.0).1.abs() <= MAX_TURN);
        }
        combo.frame(5_000.0, 1.0, 17.0, 253.0);
        assert_eq!(combo.step, 2);
        assert_eq!(combo.frame(5.0, 2.0, 17.0, 253.0).0, slot(0));
    }

    #[test]
    fn mining_lasts_the_chosen_time() {
        for mining_ms in [50.0, 250.0, 1_500.0] {
            let mut combo = Combo {
                step: MINING,
                ..Combo::default()
            };
            let mut elapsed = 0.0;
            while combo.step == MINING {
                assert_eq!(combo.frame(5.0, 2.0, 17.0, mining_ms).0, ATTACK);
                elapsed += 5.0;
            }
            assert_eq!(elapsed, mining_ms);
            assert!(!combo.frame(5.0, 2.0, 17.0, mining_ms).0.attack);
        }
    }

    #[test]
    fn full_speed_leaves_the_game_time_for_jumps_and_uses() {
        for (speed, frame_ms) in [(1.5, 2.0), (2.0, 2.0), (2.0, 1000.0 / 30.0)] {
            let mut combo = Combo::default();
            let mut presses: Vec<(f32, &str)> = Vec::new();
            let (mut before, mut elapsed, mut rounds) = (NOTHING, 0.0, 0);
            while rounds < 2 {
                let last = combo.step + 1 == STEPS.len();
                let (held, _) = combo.frame(frame_ms, speed, 17.0, 250.0);
                for (is, was, name) in [
                    (held.jump, before.jump, "jump"),
                    (held.attack, before.attack, "attack"),
                    (held.item_use, before.item_use, "use"),
                ] {
                    if is && !was {
                        presses.push((elapsed, name));
                    }
                }
                before = held;
                elapsed += frame_ms;
                rounds += u32::from(last && combo.step == 0);
            }
            let names: Vec<_> = presses.iter().map(|press| press.1).collect();
            let round = ["jump", "use", "attack", "use", "attack", "jump", "use"];
            assert_eq!(names, [round, round].concat());
            let gap = |from: usize, to: usize| presses[to].0 - presses[from].0;
            // A frame, and float rounding, may shift either press.
            let frame_ms = frame_ms + 0.1;
            assert!(gap(0, 1) >= 260.0 - frame_ms, "places above the block");
            assert!(gap(5, 6) >= 260.0 - frame_ms, "uses above the block");
            assert!(gap(2, 3) > 200.0, "uses after the attack hold-off");
            assert!(gap(5, 7) >= 640.0 - frame_ms, "lands before jumping");
        }
    }
}
