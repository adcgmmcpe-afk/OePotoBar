//! The combo's inputs, independent of the host. Actions the game may drop are checked against
//! what it reports and sent again, instead of trusting fixed delays.

use std::f32::consts::PI;

/// The host's bound on one frame's camera turn.
const MAX_TURN: f32 = mod_api::MAX_CAMERA_DELTA_RADIANS;
/// The game ignores a use this long after an attack press; the margin covers a tick.
const USE_AFTER_ATTACK_MS: f32 = 230.0;
/// How far the feet must rise before a block fits underneath.
const BLOCK_RISE: f32 = 1.0;
/// Shortest click the game's 20 Hz tick always sees.
const CLICK_MS: f32 = 60.0;
/// The macro's own left click.
const ATTACK_MS: f32 = 87.0;
/// Released time between two presses, so the second is a new press.
const RELEASE_MS: f32 = 30.0;
/// How long a use may take to show in the inventory before it counts as dropped.
const CONFIRM_MS: f32 = 160.0;
/// Presses one use may take.
const USE_TRIES: u8 = 3;
/// Extra jumps when a use above the ground was dropped until landing.
const JUMP_TRIES: u8 = 2;
/// A slot selection the game has not applied by then is sent again.
const SELECT_AGAIN_MS: f32 = 120.0;
/// Bounds every wait on the game, so an unexpected situation never hangs the combo.
const PATIENCE_MS: f32 = 900.0;

/// What the game reports this frame; `None` is unknown and never blocks for long.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Seen {
    pub on_ground: Option<bool>,
    /// Feet height in blocks.
    pub feet: Option<f32>,
    pub slot: Option<u8>,
    /// Items left in the held stack, for items a use consumes.
    pub count: Option<u16>,
    /// Height of the block under the crosshair.
    pub target: Option<f32>,
}

/// Inputs held for one frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Held {
    pub slot: Option<u8>,
    pub jump: bool,
    pub sneak: bool,
    pub attack: bool,
    pub item_use: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    Wait(f32),
    /// Turns the view over a time: straight down, or up by the player's chosen angle.
    Down(f32),
    Up(f32),
    /// Selects a zero-based hotbar slot and waits until the game holds it.
    Select(u8),
    /// Jumps from the ground and waits until a block fits under the feet.
    Jump,
    /// Uses the held item until its count drops.
    Use,
    Click,
    /// Mines for the player's chosen time.
    Mine,
}

/// One round. A `true` step sneaks.
const STEPS: [(Step, bool); 20] = [
    (Step::Down(300.0), false),
    (Step::Wait(53.0), false),
    (Step::Select(0), false),
    // Jump while sneaking and place the block on the way up.
    (Step::Jump, true),
    (Step::Use, true),
    (Step::Wait(120.0), true),
    (Step::Wait(87.0), false),
    (Step::Click, false),
    (Step::Wait(120.0), false),
    (Step::Select(2), false),
    (Step::Use, false),
    (Step::Wait(667.0), false),
    (Step::Select(1), false),
    (Step::Mine, false),
    (Step::Wait(206.0), false),
    // Look back up, jump and use once more.
    (Step::Up(300.0), false),
    (Step::Wait(67.0), false),
    (Step::Jump, false),
    (Step::Use, false),
    (Step::Wait(120.0), false),
];

/// The player's choices.
#[derive(Clone, Copy, Debug)]
pub struct Tuning {
    /// Divides the combo's own delays; waits on the game keep its pace.
    pub speed: f32,
    pub up_degrees: f32,
    pub mining_ms: f32,
}

/// A running combo, which repeats until dropped.
#[derive(Debug)]
pub struct Combo {
    step: usize,
    /// Milliseconds in this step.
    elapsed: f32,
    turned: f32,
    /// Milliseconds since the last attack press.
    since_attack: f32,
    /// Milliseconds since the current press or attempt began, once it has.
    attempt: Option<f32>,
    tries: u8,
    jumps: u8,
    /// Feet height the current jump started from.
    ground: Option<f32>,
    rising: bool,
    last_feet: Option<f32>,
    /// Count and target height before the current use.
    before: Option<Seen>,
    /// Uses that visibly placed a block without costing one, as in creative.
    free_items: bool,
}

impl Default for Combo {
    fn default() -> Self {
        Self {
            step: 0,
            elapsed: 0.0,
            turned: 0.0,
            since_attack: f32::INFINITY,
            attempt: None,
            tries: 0,
            jumps: 0,
            ground: None,
            rising: false,
            last_feet: None,
            before: None,
            free_items: false,
        }
    }
}

impl Combo {
    /// Advances by one frame and returns its inputs and its upward view turn in radians.
    pub fn frame(&mut self, millis: f32, seen: Seen, tuning: Tuning) -> (Held, f32) {
        self.elapsed += millis;
        self.since_attack += millis;
        if let Some(attempt) = &mut self.attempt {
            *attempt += millis;
        }
        let (step, sneak) = STEPS[self.step];
        let mut held = Held {
            sneak,
            ..Held::default()
        };
        let mut turn = 0.0;
        let done = match step {
            Step::Wait(length) => self.elapsed >= length / tuning.speed,
            Step::Down(length) => {
                turn = self.turn(-PI, length / tuning.speed);
                self.turned <= -PI + 1e-4
            }
            Step::Up(length) => {
                let total = tuning.up_degrees.to_radians();
                turn = self.turn(total, length / tuning.speed);
                self.turned >= total - 1e-4
            }
            Step::Select(slot) => self.select(slot, seen, tuning, &mut held),
            Step::Jump => self.jump(seen, &mut held),
            Step::Use => self.item_use(seen, sneak, &mut held),
            Step::Click => {
                held.attack = true;
                self.elapsed >= ATTACK_MS
            }
            Step::Mine => {
                held.attack = true;
                self.elapsed >= tuning.mining_ms
            }
        };
        if held.attack && self.attempt.is_none() {
            self.attempt = Some(0.0);
            self.since_attack = 0.0;
        }
        self.last_feet = seen.feet.or(self.last_feet);
        if done {
            self.jumps = if step == Step::Jump { self.jumps } else { 0 };
            self.go((self.step + 1) % STEPS.len());
        }
        (held, turn)
    }

    /// Whether this step reads the held stack, which costs the host more than the other reads.
    pub fn counts_items(&self) -> bool {
        STEPS[self.step].0 == Step::Use
    }

    fn go(&mut self, step: usize) {
        self.step = step;
        self.elapsed = 0.0;
        self.turned = 0.0;
        self.attempt = None;
        self.tries = 0;
        self.rising = false;
        self.before = None;
    }

    /// This frame's share of a turn of `total` radians over `length` milliseconds.
    fn turn(&mut self, total: f32, length: f32) -> f32 {
        let target = total * (self.elapsed / length).min(1.0);
        let turn = (target - self.turned).clamp(-MAX_TURN, MAX_TURN);
        self.turned += turn;
        turn
    }

    /// The host selects a slot only when it differs from the last requested one, so a lost
    /// selection needs a frame without any before asking again.
    fn select(&mut self, slot: u8, seen: Seen, tuning: Tuning, held: &mut Held) -> bool {
        let attempt = *self.attempt.get_or_insert(0.0);
        if attempt > SELECT_AGAIN_MS && seen.slot.is_some_and(|now| now != slot) {
            self.attempt = None;
        } else {
            held.slot = Some(slot);
        }
        self.elapsed >= 93.0 / tuning.speed
            && (seen.slot.is_none_or(|now| now == slot) || self.elapsed > PATIENCE_MS)
    }

    fn jump(&mut self, seen: Seen, held: &mut Held) -> bool {
        let Some(attempt) = self.attempt else {
            // The game drops a jump asked for in the air, and one before the sneak has begun.
            if self.elapsed >= CLICK_MS
                && (seen.on_ground != Some(false) || self.elapsed > PATIENCE_MS)
            {
                self.attempt = Some(0.0);
                self.ground = seen.feet;
                held.jump = true;
            }
            return false;
        };
        let (Some(ground), Some(feet)) = (self.ground, seen.feet) else {
            // Without heights, keep the timing of an ordinary jump.
            held.jump = attempt < 150.0;
            return attempt >= 210.0;
        };
        let rise = feet - ground;
        self.rising |= rise > 0.1;
        held.jump = !self.rising;
        if !self.rising && attempt > 250.0 {
            // Dropped: release for this frame, then ask again.
            held.jump = false;
            if self.elapsed > PATIENCE_MS {
                return true;
            }
            self.attempt = None;
            return false;
        }
        let falling = self.rising && self.last_feet.is_some_and(|last| feet < last - 0.001);
        rise >= BLOCK_RISE || falling || attempt > PATIENCE_MS
    }

    /// Presses use until the stack shrinks, or once for items that never do. A use that was
    /// dropped until landing goes back to its jump.
    fn item_use(&mut self, seen: Seen, places_below: bool, held: &mut Held) -> bool {
        let Some(attempt) = self.attempt else {
            if self.since_attack >= USE_AFTER_ATTACK_MS {
                self.attempt = Some(0.0);
                self.tries += 1;
                self.before.get_or_insert(seen);
                held.item_use = true;
            }
            return false;
        };
        let before = self.before.unwrap_or_default();
        let spent = match (before.count, seen.count) {
            (Some(before), Some(now)) => now < before,
            // The last item of a stack leaves nothing to count.
            (Some(_), None) => true,
            (None, _) => false,
        };
        // Looking straight down, only a new block raises the target.
        let placed = places_below
            && matches!((before.target, seen.target), (Some(before), Some(now)) if now > before + 0.5);
        held.item_use = attempt < CLICK_MS;
        if spent {
            // At least one frame of release separates it from the next press.
            held.item_use = false;
            return true;
        }
        if attempt < CONFIRM_MS {
            return false;
        }
        if placed {
            self.free_items = true;
            return true;
        }
        if before.count.is_none() || self.free_items {
            return true;
        }
        let jumped = self.step > 0 && STEPS[self.step - 1].0 == Step::Jump;
        if jumped && seen.on_ground == Some(true) {
            if self.jumps < JUMP_TRIES {
                self.jumps += 1;
                let step = self.step - 1;
                self.go(step);
                return false;
            }
            return true;
        }
        if !jumped && self.tries >= USE_TRIES {
            return true;
        }
        if attempt >= CONFIRM_MS + RELEASE_MS {
            self.attempt = None;
        }
        self.elapsed > 2.0 * PATIENCE_MS
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TUNING: Tuning = Tuning {
        speed: 2.0,
        up_degrees: 17.0,
        mining_ms: 250.0,
    };

    /// A 20 Hz game that loses inputs as the real one does.
    #[derive(Default)]
    struct Game {
        time: f32,
        ticks: u32,
        feet: f32,
        rise: f32,
        slot: u8,
        asked_slot: Option<u8>,
        before: Held,
        last_attack: f32,
        counts: [u16; 3],
        ground: f32,
        /// Uses, jumps and selections to lose: every nth.
        lose: Option<u32>,
        inputs: u32,
        attacks: u32,
        free: bool,
    }

    impl Game {
        fn new(lose: Option<u32>) -> Self {
            Self {
                counts: [500; 3],
                last_attack: -1_000.0,
                lose,
                ..Self::default()
            }
        }

        fn lost(&mut self) -> bool {
            self.inputs += 1;
            self.lose.is_some_and(|nth| self.inputs.is_multiple_of(nth))
        }

        fn seen(&self) -> Seen {
            Seen {
                on_ground: Some(self.feet <= self.ground && self.rise == 0.0),
                feet: Some(self.feet),
                slot: Some(self.slot),
                count: Some(self.counts[usize::from(self.slot)]),
                target: Some(self.ground - 0.5),
            }
        }

        fn frame(&mut self, millis: f32, held: Held) {
            if held.slot != self.asked_slot {
                self.asked_slot = held.slot;
                if let Some(slot) = held.slot
                    && !self.lost()
                {
                    self.slot = slot;
                }
            }
            if held.attack && !self.before.attack {
                self.last_attack = self.time;
                self.attacks += 1;
            }
            if held.item_use && !self.before.item_use && !self.lost() {
                let above = self.feet - self.ground >= 1.0;
                let below = self.slot == 0;
                if self.time - self.last_attack > 200.0 && (above || self.slot == 2) {
                    if !self.free {
                        self.counts[usize::from(self.slot)] -= 1;
                    }
                    self.ground += if below { 1.0 } else { 0.0 };
                }
            }
            self.before = held;
            self.time += millis;
            while self.ticks as f32 * 50.0 < self.time {
                self.ticks += 1;
                let grounded = self.feet <= self.ground && self.rise == 0.0;
                if grounded && held.jump && !self.lost() {
                    self.rise = 0.42;
                }
                if self.rise != 0.0 || self.feet > self.ground {
                    self.feet += self.rise;
                    self.rise = (self.rise - 0.08) * 0.98;
                    if self.feet <= self.ground {
                        (self.feet, self.rise) = (self.ground, 0.0);
                    }
                }
            }
        }
    }

    /// Plays whole rounds and returns the game with the time one took.
    fn play(mut game: Game, rounds: u16, frame_ms: f32) -> (Game, f32) {
        let mut combo = Combo::default();
        for _ in 0..rounds {
            loop {
                let last = combo.step + 1 == STEPS.len();
                let (held, turn) = combo.frame(frame_ms, game.seen(), TUNING);
                assert!(turn.abs() <= MAX_TURN);
                game.frame(frame_ms, held);
                if last && combo.step == 0 {
                    break;
                }
                assert!(game.time < 6_000.0 * f32::from(rounds), "stuck");
            }
        }
        let round = game.time / f32::from(rounds);
        (game, round)
    }

    #[test]
    fn every_use_happens_once_a_round_even_when_the_game_loses_inputs() {
        for frame_ms in [2.0, 7.0, 1000.0 / 60.0, 1000.0 / 30.0] {
            for lose in [None, Some(5), Some(4), Some(3)] {
                let (game, round) = play(Game::new(lose), 40, frame_ms);
                assert_eq!(game.counts, [460; 3], "lose {lose:?} at {frame_ms} ms");
                assert_eq!(game.attacks, 80);
                assert!(lose.is_some() || round < 2_700.0, "{round} ms a round");
            }
        }
    }

    #[test]
    fn free_items_are_not_used_again() {
        let mut game = Game::new(None);
        game.free = true;
        let (game, _) = play(game, 10, 5.0);
        assert_eq!(game.counts, [500; 3]);
        assert_eq!(game.ground, 10.0);
        // Three selections, two jumps and three uses a round, none repeated.
        assert_eq!(game.inputs, 80);
    }

    #[test]
    fn nothing_known_about_the_game_still_plays_the_combo() {
        let (mut combo, mut uses, mut before) = (Combo::default(), 0, false);
        for _ in 0..2_000 {
            let (held, _) = combo.frame(5.0, Seen::default(), TUNING);
            uses += u32::from(held.item_use && !before);
            before = held.item_use;
        }
        assert!((9..=15).contains(&uses), "{uses} uses in 10 s");
    }

    #[test]
    fn mining_lasts_the_chosen_time() {
        for mining_ms in [50.0, 250.0, 1_500.0] {
            let mut combo = Combo {
                step: STEPS.iter().position(|step| step.0 == Step::Mine).unwrap(),
                ..Combo::default()
            };
            let (mining, mut elapsed) = (combo.step, 0.0);
            let tuning = Tuning {
                mining_ms,
                ..TUNING
            };
            while combo.step == mining {
                assert!(combo.frame(5.0, Seen::default(), tuning).0.attack);
                elapsed += 5.0;
            }
            assert_eq!(elapsed, mining_ms);
            assert!(!combo.frame(5.0, Seen::default(), tuning).0.attack);
        }
    }
}
