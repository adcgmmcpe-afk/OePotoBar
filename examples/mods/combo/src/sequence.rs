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
/// Longest a placed block is mined.
const MINE_AT_MOST_MS: f32 = 1_500.0;
/// Longest wait for the mined block to come back before the combo gives up.
const COLLECT_MS: f32 = 4_000.0;
/// How long a server may take to announce a sale before the stick is used again.
const SALE_MS: f32 = 400.0;
/// Presses one sale may take.
const SALE_TRIES: u8 = 4;
/// Rounds without any announcement after which a server is taken not to make one.
const SILENT_ROUNDS: u8 = 3;
/// Top of a closed trapdoor in its cell. Closing it while the feet are lower locks the player out.
const TRAPDOOR_TOP: f32 = 0.1875;
/// Longest wait for a jump to carry the player over a trapdoor and back onto it.
const FLIGHT_MS: f32 = 2_500.0;

/// What the game reports this frame; `None` is unknown and never blocks for long.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Seen {
    pub on_ground: Option<bool>,
    /// Feet height in blocks.
    pub feet: Option<f32>,
    pub slot: Option<u8>,
    /// Items left in the held stack, for items a use consumes.
    pub count: Option<u16>,
    /// Items in the first slot, whatever is held.
    pub stock: Option<u16>,
    /// Whether the server announced a sale since the last frame.
    pub sold: bool,
    /// Height of the block under the crosshair.
    pub target: Option<f32>,
    /// The cell of the block under the crosshair.
    pub aimed: Option<[i32; 3]>,
    /// Trapdoors in the player's own column, from the lowest; `None` while unknown.
    pub trapdoors: Option<[Option<Trapdoor>; 4]>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Trapdoor {
    /// Bottom of its cell.
    pub y: f32,
    pub open: bool,
    /// Whether the crosshair is on it.
    pub aimed: bool,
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
    /// Places the held block under the feet, until its count drops.
    Place,
    /// Uses the held item on the placed block, until the server announces the sale or, for
    /// items a use consumes, until its count drops.
    Sell,
    /// Closes the trapdoor the jump went through, from above it, and lands on it. Without one,
    /// or with items a use consumes, it is a plain use.
    Close,
    /// Hits the placed block once.
    Click,
    /// Mines the placed block, and never another one.
    Mine,
    /// Waits until the mined block is back in the first slot, so the climb never leaves it.
    Collect,
}

/// One round. A `true` step sneaks.
const STEPS: [(Step, bool); 21] = [
    (Step::Down(300.0), false),
    (Step::Wait(53.0), false),
    (Step::Select(0), false),
    // Jump while sneaking and place the block on the way up.
    (Step::Jump, true),
    (Step::Place, true),
    (Step::Wait(120.0), true),
    (Step::Wait(87.0), false),
    (Step::Click, false),
    (Step::Wait(120.0), false),
    (Step::Select(2), false),
    (Step::Sell, false),
    (Step::Wait(240.0), false),
    (Step::Select(1), false),
    (Step::Mine, false),
    (Step::Collect, false),
    (Step::Wait(206.0), false),
    // Look back up, jump and use once more.
    (Step::Up(300.0), false),
    (Step::Wait(67.0), false),
    (Step::Jump, false),
    (Step::Close, false),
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
    /// The cell the block is placed in. The player just jumped out of it, so nothing else is
    /// there, whatever block the server makes of it.
    chest: Option<[i32; 3]>,
    /// The first slot's items before placing.
    stock: Option<u16>,
    lost: bool,
    /// Rounds in a row without an announced sale, while none was ever announced.
    silent: Option<u8>,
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
            chest: None,
            stock: None,
            lost: false,
            silent: Some(0),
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
        let on_chest = self.chest.is_some() && seen.aimed == self.chest;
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
            Step::Place => {
                if self.tries == 0 {
                    self.chest = seen.aimed.map(|[x, y, z]| [x, y + 1, z]);
                    self.stock = seen.stock;
                }
                self.item_use(seen, true, &mut held)
            }
            Step::Sell => self.sell(on_chest, seen, &mut held),
            Step::Close => self.close(seen, &mut held),
            Step::Click => {
                held.attack = on_chest;
                self.elapsed >= ATTACK_MS
            }
            Step::Mine => {
                held.attack = on_chest;
                // Broken, or never there. A tougher block gets more than the chosen time.
                (!on_chest && self.elapsed >= CONFIRM_MS)
                    || self.elapsed >= tuning.mining_ms.max(MINE_AT_MOST_MS)
            }
            Step::Collect => {
                held.attack = on_chest;
                self.lost = self.elapsed >= COLLECT_MS;
                !on_chest
                    && match (self.stock, seen.stock) {
                        (Some(before), Some(now)) => now >= before,
                        _ => self.elapsed >= CONFIRM_MS,
                    }
            }
        };
        if held.attack && self.attempt.is_none() {
            self.attempt = Some(0.0);
            self.since_attack = 0.0;
        }
        self.last_feet = seen.feet.or(self.last_feet);
        if done {
            self.jumps = if step == Step::Jump { self.jumps } else { 0 };
            if step == Step::Collect {
                self.chest = None;
            }
            self.go((self.step + 1) % STEPS.len());
        }
        (held, turn)
    }

    /// Whether this step reads the held stack, which costs the host more than the other reads.
    pub fn counts_items(&self) -> bool {
        matches!(
            STEPS[self.step].0,
            Step::Place | Step::Sell | Step::Collect | Step::Close
        )
    }

    /// Whether the placed block never came back. Going on would leave it behind.
    pub fn lost_block(&self) -> bool {
        self.lost
    }

    /// The height the current climb started from while trapdoors matter, which is from its jump on.
    pub fn climbs_from(&self) -> Option<f32> {
        (STEPS[self.step].0 == Step::Close
            || STEPS
                .get(self.step + 1)
                .is_some_and(|next| next.0 == Step::Close))
        .then_some(self.ground)
        .flatten()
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

    /// Waits until the trapdoor above the jump can close under the feet, then uses it until the
    /// game shows it closed. A jump that falls back below it is repeated.
    fn close(&mut self, seen: Seen, held: &mut Held) -> bool {
        let above = |ground: f32| {
            seen.trapdoors?
                .into_iter()
                .flatten()
                .find(|trapdoor| trapdoor.y > ground.floor())
        };
        let (Some(ground), Some(feet)) = (self.ground, seen.feet) else {
            return self.item_use(seen, false, held);
        };
        if seen.count.is_some() {
            return self.item_use(seen, false, held);
        }
        let Some(trapdoor) = above(ground) else {
            // Terrain answers a frame or two late.
            return if seen.trapdoors.is_none() && self.elapsed < CONFIRM_MS {
                false
            } else {
                self.item_use(seen, false, held)
            };
        };
        let landed = seen.on_ground == Some(true);
        if landed && feet >= trapdoor.y {
            return true;
        }
        if landed && self.elapsed > CLICK_MS {
            if self.jumps < JUMP_TRIES {
                self.jumps += 1;
                self.go(self.step - 1);
                return false;
            }
            return true;
        }
        if let Some(attempt) = self.attempt {
            held.item_use = attempt < CLICK_MS && trapdoor.open;
            if trapdoor.open && attempt >= CONFIRM_MS {
                self.attempt = None;
            }
        } else if trapdoor.open && trapdoor.aimed && feet >= trapdoor.y + TRAPDOOR_TOP {
            self.attempt = Some(0.0);
            held.item_use = true;
        }
        self.elapsed > FLIGHT_MS
    }

    /// Uses the stick on the placed block again until the server announces the sale. Anything else
    /// under the crosshair, such as a trapdoor, is never used.
    fn sell(&mut self, on_chest: bool, seen: Seen, held: &mut Held) -> bool {
        if self.tries > 0 && seen.sold {
            self.silent = None;
            return true;
        }
        let Some(attempt) = self.attempt else {
            if !on_chest {
                return self.elapsed >= PATIENCE_MS + SALE_MS * f32::from(self.tries);
            }
            if seen.count.is_some() {
                return self.item_use(seen, false, held);
            }
            if self.since_attack >= USE_AFTER_ATTACK_MS {
                self.attempt = Some(0.0);
                self.tries += 1;
                held.item_use = true;
            }
            return false;
        };
        if self.before.is_some() {
            return self.item_use(seen, false, held);
        }
        held.item_use = attempt < CLICK_MS;
        if attempt < SALE_MS {
            return false;
        }
        let silent = self.silent.is_some_and(|rounds| rounds >= SILENT_ROUNDS);
        if silent || self.tries >= SALE_TRIES {
            self.silent = self.silent.map(|rounds| rounds.saturating_add(1));
            return true;
        }
        self.attempt = None;
        false
    }

    /// Presses use until the stack shrinks, or once for items that never do. A use that was
    /// dropped until landing goes back to its jump.
    fn item_use(&mut self, seen: Seen, places_below: bool, held: &mut Held) -> bool {
        let Some(attempt) = self.attempt else {
            // On a block lower than a full one, such as a trapdoor, a block fits only later.
            let fits = !places_below
                || seen.on_ground != Some(false)
                || match (seen.feet, seen.target, self.last_feet) {
                    (Some(feet), Some(target), Some(last)) => {
                        feet >= target + 0.5 + BLOCK_RISE || feet < last - 0.001
                    }
                    _ => true,
                };
            if self.since_attack >= USE_AFTER_ATTACK_MS && fits {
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
        /// Uses that worked, by slot, and blocks mined with the time spent on the current one.
        uses: [u16; 3],
        chest: bool,
        mined: u32,
        mining: f32,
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
                stock: Some(self.counts[0]),
                sold: false,
                aimed: Some([0, self.ground as i32 - 1, 0]),
                trapdoors: None,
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
                    self.uses[usize::from(self.slot)] += 1;
                    if below {
                        assert!(!self.chest, "placed on its own block");
                        self.ground += 1.0;
                        self.chest = true;
                    }
                }
            }
            assert!(!held.attack || self.chest, "attacked the world");
            self.mining = if held.attack {
                self.mining + millis
            } else {
                0.0
            };
            if self.mining > 200.0 {
                (self.chest, self.mining) = (false, 0.0);
                self.mined += 1;
                self.counts[0] += u16::from(!self.free);
                self.ground -= 1.0;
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
                assert_eq!(game.uses, [40; 3], "lose {lose:?} at {frame_ms} ms");
                assert_eq!((game.attacks, game.mined), (80, 40));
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
        assert_eq!((game.uses, game.mined), ([10; 3], 10));
        // Three selections, two jumps and three uses a round, none repeated.
        assert_eq!(game.inputs, 80);
    }

    /// Flies one jump of the last two steps through an open trapdoor three blocks up.
    fn climb(aimed_below: f32, lose: u32) -> (u32, bool, f32) {
        let jump = STEPS.iter().rposition(|step| step.0 == Step::Jump).unwrap();
        let mut combo = Combo {
            step: jump,
            ..Combo::default()
        };
        let (mut feet, mut rise, mut open) = (64.1875_f32, 0.0_f32, true);
        let (mut presses, mut before, mut tick) = (0, false, 0.0);
        for _ in 0..1_500 {
            let floor = if !open { 67.1875 } else { 64.1875 };
            let grounded = feet <= floor && rise == 0.0;
            let trapdoor = |y, open, aimed| Some(Trapdoor { y, open, aimed });
            let aimed = open && feet < 67.0 + aimed_below;
            let seen = Seen {
                on_ground: Some(grounded),
                feet: Some(feet),
                slot: Some(1),
                trapdoors: Some([
                    trapdoor(64.0, false, !aimed),
                    trapdoor(67.0, open, aimed),
                    trapdoor(70.0, true, false),
                    None,
                ]),
                ..Seen::default()
            };
            let (held, _) = combo.frame(5.0, seen, TUNING);
            if held.item_use && !before {
                presses += 1;
                assert!(feet >= 67.1875, "pressed at {feet}");
                open &= presses <= lose;
            }
            before = held.item_use;
            if combo.step != jump && combo.step != jump + 1 {
                break;
            }
            tick += 5.0;
            if tick >= 50.0 {
                tick = 0.0;
                if grounded && held.jump {
                    rise = 0.72;
                }
                if rise != 0.0 || feet > floor {
                    feet += rise;
                    rise = (rise - 0.08) * 0.98;
                    if rise < 0.0 && feet <= floor {
                        (feet, rise) = (floor, 0.0);
                    }
                }
            }
        }
        (presses, open, feet)
    }

    #[test]
    fn the_trapdoor_closes_once_from_above_it_and_the_climb_repeats_until_it_does() {
        assert_eq!(climb(5.0, 0), (1, false, 67.1875));
        assert_eq!(climb(0.7, 0), (1, false, 67.1875));
        let (presses, open, feet) = climb(5.0, 2);
        assert_eq!((presses, open, feet), (3, false, 67.1875));
    }

    #[test]
    fn nothing_known_about_the_game_never_attacks() {
        let (mut combo, mut uses, mut before) = (Combo::default(), 0, false);
        for _ in 0..2_000 {
            let (held, _) = combo.frame(5.0, Seen::default(), TUNING);
            assert!(!held.attack);
            uses += u32::from(held.item_use && !before);
            before = held.item_use;
        }
        assert!((6..=12).contains(&uses), "{uses} uses in 10 s");
    }

    #[test]
    fn the_climb_waits_for_the_mined_block() {
        let seen = |stock| Seen {
            stock: Some(stock),
            ..Seen::default()
        };
        let step = STEPS
            .iter()
            .position(|step| step.0 == Step::Collect)
            .unwrap();
        let start = || Combo {
            step,
            stock: Some(1),
            ..Combo::default()
        };
        let mut combo = start();
        for _ in 0..200 {
            combo.frame(5.0, seen(0), TUNING);
        }
        assert!(combo.step == step && !combo.lost_block());
        combo.frame(5.0, seen(1), TUNING);
        assert!(combo.step == step + 1 && !combo.lost_block());
        let mut combo = start();
        for _ in 0..900 {
            combo.frame(5.0, seen(0), TUNING);
        }
        assert!(combo.step == step && combo.lost_block());
    }

    /// Runs one sale and returns its presses, when `sold` announces it after the last press.
    fn sale(
        combo: &mut Combo,
        sold: impl Fn(u32, f32) -> bool,
        aimed: impl Fn(f32) -> bool,
    ) -> u32 {
        let chest = [3, 70, -2];
        combo.go(STEPS.iter().position(|step| step.0 == Step::Sell).unwrap());
        combo.chest = Some(chest);
        let (step, mut presses, mut before, mut since) = (combo.step, 0, false, 0.0);
        for frame in 0..1_000 {
            let seen = Seen {
                aimed: aimed(frame as f32 * 5.0).then_some(chest),
                sold: sold(presses, since),
                ..Seen::default()
            };
            let (held, _) = combo.frame(5.0, seen, TUNING);
            assert!(!held.item_use || before || seen.aimed.is_some());
            since += 5.0;
            if held.item_use && !before {
                (presses, since) = (presses + 1, 0.0);
            }
            before = held.item_use;
            if combo.step != step {
                return presses;
            }
        }
        panic!("stuck");
    }

    #[test]
    fn the_stick_is_used_until_the_server_announces_the_sale() {
        let mut combo = Combo::default();
        let after = |nth| move |presses, since| presses == nth && since > 200.0;
        assert_eq!(sale(&mut combo, after(1), |_| true), 1);
        assert_eq!(sale(&mut combo, after(3), |_| true), 3);
        // A block the server confirms late, and an older sale's message.
        assert_eq!(sale(&mut combo, after(1), |time| time > 500.0), 1);
        assert_eq!(sale(&mut combo, |presses, _| presses == 0, |_| true), 4);
        assert_eq!(sale(&mut combo, |_, _| false, |_| false), 0);
        // Empty chests never make a server that announces sales count as silent.
        for _ in 0..6 {
            assert_eq!(sale(&mut combo, |_, _| false, |_| true), 4);
        }
    }

    #[test]
    fn a_server_without_announcements_gets_one_press() {
        let mut combo = Combo::default();
        let presses = [(); 5].map(|()| sale(&mut combo, |_, _| false, |_| true));
        assert_eq!(presses, [4, 4, 4, 1, 1]);
    }

    /// Mining stops at once when anything but the placed block comes under the crosshair.
    #[test]
    fn only_the_placed_block_is_mined() {
        let chest = [3, 70, -2];
        let others = [None, Some([3, 69, -2]), Some([4, 70, -2])];
        for other in others {
            let mut combo = Combo {
                step: STEPS.iter().position(|step| step.0 == Step::Mine).unwrap(),
                chest: Some(chest),
                ..Combo::default()
            };
            let mining = combo.step;
            let look = |aimed| Seen {
                aimed,
                ..Seen::default()
            };
            for _ in 0..100 {
                assert!(combo.frame(5.0, look(Some(chest)), TUNING).0.attack);
            }
            assert!(!combo.frame(5.0, look(other), TUNING).0.attack);
            assert_ne!(combo.step, mining);
        }
    }
}
