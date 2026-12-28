//! The combo's timed inputs, independent of the host.

use std::f32::consts::PI;

/// Longest overrun carried into the next step, so a stutter never skips inputs.
const MAX_CARRY_MS: f32 = 50.0;
/// The host's bound on one frame's camera turn.
const MAX_TURN: f32 = mod_api::MAX_CAMERA_DELTA_RADIANS;

/// Longest the mining step waits for its block to break.
const MAX_MINING_MS: f32 = 4_000.0;
/// How long the mining step lasts when the mod may not see its block.
const BLIND_MINING_MS: f32 = 600.0;

/// The center of the block under the crosshair, or none when it is on no block.
pub type Block = Option<[f32; 3]>;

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

/// The step that holds attack until the block it started on is gone.
const MINING: usize = 15;

/// A running combo, which repeats until dropped.
#[derive(Debug, Default)]
pub struct Combo {
    step: usize,
    elapsed: f32,
    turned: f32,
    /// The block the mining step started on.
    mined: Option<Block>,
}

impl Combo {
    /// Whether this frame's crosshair block matters.
    pub fn mining(&self) -> bool {
        self.step == MINING
    }

    /// The current step's length, given the crosshair block or that it cannot be read. Mining
    /// lasts until its block breaks, within [`MAX_MINING_MS`].
    fn length(&mut self, block: Result<Block, ()>) -> f32 {
        let length = STEPS[self.step].0;
        if !self.mining() {
            return length;
        }
        let Ok(block) = block else {
            return BLIND_MINING_MS;
        };
        let start = *self.mined.get_or_insert(block);
        if start.is_some() && start == block {
            MAX_MINING_MS
        } else {
            length
        }
    }

    /// Advances by one frame and returns its inputs and its upward view turn in radians. Every
    /// step lasts at least one frame, and a turn is always finished before the next step.
    pub fn frame(&mut self, millis: f32, up_degrees: f32, block: Result<Block, ()>) -> (Held, f32) {
        let (_, held, look) = STEPS[self.step];
        let length = self.length(block);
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
            *self = Self {
                step: (self.step + 1) % STEPS.len(),
                elapsed: (self.elapsed - length).min(MAX_CARRY_MS),
                turned: 0.0,
                mined: None,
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
            let (held, turn) = combo.frame(frame_ms, 17.0, Ok(None));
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
        let length: f32 = STEPS.iter().map(|step| step.0).sum();
        for frame_ms in [2.0, 1000.0 / 60.0, 1000.0 / 30.0] {
            let (changes, turns) = round(frame_ms);
            let inputs: Vec<_> = changes.iter().map(|change| change.1).collect();
            assert_eq!(inputs, expected, "{frame_ms} ms frames");
            assert!((turns[0] + PI).abs() < 1e-3, "looks fully down");
            assert!((turns[1] - 17f32.to_radians()).abs() < 1e-3);
            let end = changes.last().unwrap().0;
            assert!((end - (length - 220.0)).abs() < 150.0, "{end} of {length}");
        }
    }

    #[test]
    fn a_long_stutter_does_not_skip_inputs() {
        let mut combo = Combo::default();
        combo.frame(5_000.0, 17.0, Ok(None));
        assert_eq!(combo.step, 0, "the turn is not finished yet");
        while combo.step == 0 {
            assert!(combo.frame(5.0, 17.0, Ok(None)).1.abs() <= MAX_TURN);
        }
        combo.frame(5_000.0, 17.0, Ok(None));
        assert_eq!(combo.step, 2);
        assert_eq!(combo.frame(5.0, 17.0, Ok(None)).0, slot(0));
    }

    /// Milliseconds attack stays held when the block breaks after `breaks`.
    fn mined_for(breaks: f32, block: impl Fn(bool) -> Result<Block, ()>) -> f32 {
        let mut combo = Combo {
            step: MINING,
            ..Combo::default()
        };
        let mut elapsed = 0.0;
        while combo.mining() {
            let (held, _) = combo.frame(5.0, 17.0, block(elapsed >= breaks));
            assert_eq!(held, ATTACK);
            elapsed += 5.0;
        }
        elapsed
    }

    #[test]
    fn mining_holds_attack_until_the_block_breaks() {
        let below = |broken| Ok(Some([0.5, if broken { 62.5 } else { 63.5 }, 0.5]));
        assert_eq!(mined_for(1_500.0, below), 1_505.0);
        // A quick break still keeps the macro's own hold.
        assert_eq!(mined_for(50.0, below), 255.0);
        assert_eq!(mined_for(1_500.0, |_| Ok(None)), 255.0);
        assert_eq!(mined_for(f32::MAX, below), MAX_MINING_MS);
        assert_eq!(mined_for(1_500.0, |_| Err(())), BLIND_MINING_MS);
    }
}
