//! The player's auto clicker and Double CC macro, turned into ordered attack input.

use std::time::Duration;

use bevy::{
    ecs::system::SystemParam,
    input::{ButtonState, keyboard::KeyboardInput, mouse::MouseButtonInput},
    prelude::{
        ButtonInput, DetectChangesMut, KeyCode, Local, MessageReader, MouseButton, Query, Real,
        Res, ResMut, Resource, Time, With,
    },
    window::{CursorOptions, PrimaryWindow, Window},
};
use client_shell::menu::{
    MenuRuntime,
    settings_options::control_bindings::{binding_key, binding_mouse_button},
};
use launcher::menu::settings_options::BindingId;
use semantic_input::{
    Action, HOTBAR_DIGIT_ACTIONS,
    click_overlay::{ClickOverlay, ClickStep},
};
use ui::{AutoClickSettings, AutoClickTrigger, DoubleCcSettings};

/// The gap between the two clicks that priming starts with.
const PRIMING_GAP: Duration = Duration::from_millis(20);

/// The macro's inputs, each with the time before the next one.
const DOUBLE_CC: [(MacroStep, Duration); 5] = [
    (MacroStep::SwitchSlot, Duration::from_millis(30)),
    (MacroStep::Click, Duration::from_millis(40)),
    (MacroStep::Click, Duration::from_millis(40)),
    (MacroStep::WeaponSlot, Duration::from_millis(30)),
    (MacroStep::Click, Duration::from_millis(40)),
];

#[derive(Clone, Copy)]
enum MacroStep {
    SwitchSlot,
    WeaponSlot,
    Click,
}

/// What the player holds and aims at in one gameplay frame.
#[derive(Clone, Copy, Default)]
struct Frame {
    now: Duration,
    /// The physical attack and use buttons.
    attack: bool,
    use_item: bool,
    /// The crosshair is on a block in reach.
    block: bool,
    click_key: bool,
    macro_key: bool,
}

impl Frame {
    /// Whether the mouse button the auto clicker clicks is down.
    const fn button(self, click: AutoClickSettings) -> bool {
        if click.right_button {
            self.use_item
        } else {
            self.attack
        }
    }
}

/// Left and right mouse edges for the open container screen, taken by its next input frame.
#[derive(Debug, Default, PartialEq, Resource)]
pub(crate) struct InventoryClicks {
    pub(crate) pressed: [bool; 2],
    pub(crate) released: [bool; 2],
}

/// Buttons held according to raw edges, as an open screen clears the shared button state.
#[derive(Default)]
pub(crate) struct RawButtons {
    keys: Vec<KeyCode>,
    mouse: Vec<MouseButton>,
}

impl RawButtons {
    fn observe<T: PartialEq>(held: &mut Vec<T>, button: T, state: ButtonState) {
        held.retain(|other| *other != button);
        if state == ButtonState::Pressed {
            held.push(button);
        }
    }
}

/// The clicks one frame adds.
#[derive(Debug, PartialEq)]
struct Plan {
    /// The clicked button.
    action: Action,
    /// Gameplay sees that button as released between clicks.
    withhold: bool,
    steps: Vec<ClickStep>,
}

/// Click timing kept between frames.
#[derive(Default)]
pub(crate) struct Clicker {
    toggled: bool,
    /// When the next automatic click is due; absent while not clicking.
    next_click: Option<Duration>,
    /// The macro's next step and when it is due.
    double_cc: Option<(usize, Duration)>,
    /// The inventory press to release on the next frame.
    inventory_release: [bool; 2],
    previous: Frame,
    random: u64,
}

impl Clicker {
    /// Stops every running click while gameplay does not own input, keeping the toggle.
    fn pause(&mut self) {
        self.next_click = None;
        self.double_cc = None;
    }

    /// Clicks the open container: each press, the player's own first one included, is released on
    /// the next frame, so a held button never drags.
    fn plan_inventory(&mut self, click: AutoClickSettings, frame: Frame) -> InventoryClicks {
        let index = usize::from(click.right_button);
        let pressed = frame.button(click) && !self.previous.button(click);
        let plan = self.plan(
            click,
            DoubleCcSettings::default(),
            Frame {
                block: false,
                ..frame
            },
        );
        let mut clicks = InventoryClicks {
            released: std::mem::take(&mut self.inventory_release),
            ..InventoryClicks::default()
        };
        clicks.pressed[index] = !plan.steps.is_empty();
        self.inventory_release[index] = clicks.pressed[index] || (pressed && plan.withhold);
        clicks
    }

    /// Decides this frame's clicks.
    fn plan(
        &mut self,
        click: AutoClickSettings,
        double_cc: DoubleCcSettings,
        frame: Frame,
    ) -> Plan {
        let previous = std::mem::replace(&mut self.previous, frame);
        let mut steps = Vec::new();
        let toggle = click.enabled && click.trigger == AutoClickTrigger::KeyToggle;
        self.toggled = toggle && (self.toggled ^ (frame.click_key && !previous.click_key));
        if self.run_macro(double_cc, frame, previous, &mut steps) {
            self.next_click = None;
            return Plan {
                action: Action::Attack,
                withhold: true,
                steps,
            };
        }
        let action = if click.right_button {
            Action::Use
        } else {
            Action::Attack
        };
        let button = frame.button(click);
        let clicking = click.enabled
            && match click.trigger {
                AutoClickTrigger::Button => button,
                AutoClickTrigger::KeyToggle => self.toggled,
                AutoClickTrigger::KeyHold => frame.click_key,
            };
        let mining = click.break_block && !click.right_button && frame.attack && frame.block;
        if !clicking || mining {
            self.next_click = None;
            return Plan {
                action,
                withhold: false,
                steps,
            };
        }
        // The player's own press is already the first click of a held button.
        let pressed = button && !previous.button(click);
        let started = match click.trigger {
            AutoClickTrigger::Button => pressed,
            AutoClickTrigger::KeyToggle | AutoClickTrigger::KeyHold => {
                frame.click_key && !previous.click_key
            }
        };
        let due = self.next_click.unwrap_or(frame.now);
        if pressed || frame.now >= due {
            if !pressed {
                steps.push(ClickStep::Click);
            }
            let interval = if click.priming && started {
                PRIMING_GAP
            } else {
                self.interval(click.cps)
            };
            // Keep the pace between frames, without a burst after a long one.
            let next = due + interval;
            self.next_click = Some(if pressed || next <= frame.now {
                frame.now + interval
            } else {
                next
            });
        }
        Plan {
            action,
            withhold: true,
            steps,
        }
    }

    /// Advances the macro and reports whether it owns this frame. A started round always ends on
    /// the weapon.
    fn run_macro(
        &mut self,
        settings: DoubleCcSettings,
        frame: Frame,
        previous: Frame,
        steps: &mut Vec<ClickStep>,
    ) -> bool {
        if !settings.enabled {
            self.double_cc = None;
            return false;
        }
        if self.double_cc.is_none() && frame.macro_key && !previous.macro_key {
            self.double_cc = Some((0, frame.now));
        }
        let Some((step, due)) = self.double_cc else {
            return false;
        };
        if frame.now < due {
            return true;
        }
        if step == DOUBLE_CC.len() && !(settings.repeat && frame.macro_key) {
            self.double_cc = None;
            return false;
        }
        let step = step % DOUBLE_CC.len();
        let (input, wait) = DOUBLE_CC[step];
        let slot = |slot: u8| ClickStep::Select(HOTBAR_DIGIT_ACTIONS[usize::from(slot.min(8))]);
        steps.push(match input {
            MacroStep::SwitchSlot => slot(settings.switch_slot),
            MacroStep::WeaponSlot => slot(settings.weapon_slot),
            MacroStep::Click => ClickStep::Click,
        });
        self.double_cc = Some((step + 1, frame.now + wait));
        true
    }

    /// The time to the next click, at a speed picked within the range.
    fn interval(&mut self, cps: [u8; 2]) -> Duration {
        let [low, high] = [cps[0].min(cps[1]), cps[0].max(cps[1])].map(|cps| f64::from(cps.max(1)));
        // SplitMix64: a varied pace needs no stronger source.
        self.random = self.random.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut value = self.random;
        value = (value ^ (value >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        value = (value ^ (value >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        let fraction = f64::from((value >> 32) as u32) / f64::from(u32::MAX);
        Duration::from_secs_f64(1.0 / (low + fraction * (high - low)))
    }
}

/// The devices, screens and settings that decide whether and how to click.
#[derive(SystemParam)]
pub(crate) struct Sources<'w, 's> {
    keys: Res<'w, ButtonInput<KeyCode>>,
    mouse: Res<'w, ButtonInput<MouseButton>>,
    menu: Option<Res<'w, MenuRuntime>>,
    settings: Option<Res<'w, client_state::RuntimeSettings>>,
    screen: Option<Res<'w, client_state::ScreenFocus>>,
    focus: Option<Res<'w, client_state::CursorFocus>>,
    driven: Option<Res<'w, client_state::DrivenInput>>,
    windows: Query<'w, 's, (&'static Window, &'static CursorOptions), With<PrimaryWindow>>,
    target: Option<Res<'w, crate::melee::MeleeTarget>>,
    time: Res<'w, Time<Real>>,
    ui: Option<Res<'w, client_shell::ui_resources::UiRuntimeResource>>,
}

impl Sources<'_, '_> {
    /// Whether the player is controlling the world rather than a screen or another window.
    fn playing(&self) -> bool {
        self.screen.as_deref().is_some_and(|screen| {
            !screen.menu_visible && !screen.ui_focused && !screen.absorbs_input
        }) && self.windows.single().is_ok_and(|(window, cursor)| {
            window.focused
                && crate::camera::mouse_input_active(
                    window,
                    cursor,
                    self.focus.as_deref(),
                    self.driven.is_some(),
                )
        })
    }

    /// Whether a container screen is open in front of the world in the focused window.
    fn in_inventory(&self) -> bool {
        self.ui.as_deref().is_some_and(|ui| ui.inventory_open())
            && self
                .screen
                .as_deref()
                .is_some_and(|screen| !screen.menu_visible)
            && self
                .windows
                .single()
                .is_ok_and(|(window, _)| window.focused)
    }

    fn raw_held(&self, raw: &RawButtons, binding: BindingId) -> bool {
        let menu = self.menu.as_deref();
        raw.keys.iter().any(|key| binding_key(menu, binding, *key))
            || raw
                .mouse
                .iter()
                .any(|button| binding_mouse_button(menu, binding, *button))
    }

    fn held(&self, binding: BindingId) -> bool {
        let menu = self.menu.as_deref();
        self.keys
            .get_pressed()
            .any(|key| binding_key(menu, binding, *key))
            || self
                .mouse
                .get_pressed()
                .any(|button| binding_mouse_button(menu, binding, *button))
    }
}

/// One overlay per clicked button.
pub(crate) struct Overlays([(Action, ClickOverlay); 2]);

impl Default for Overlays {
    fn default() -> Self {
        Self([Action::Attack, Action::Use].map(|action| (action, ClickOverlay::new(action))))
    }
}

/// Adds this frame's automatic clicks to the finalized input.
pub(crate) fn drive(
    sources: Sources,
    input: Option<ResMut<client_state::SemanticInputSnapshot>>,
    mut clicker: Local<Clicker>,
    mut overlays: Local<Overlays>,
    mut raw: Local<RawButtons>,
    keyboard: Option<MessageReader<KeyboardInput>>,
    mouse: Option<MessageReader<MouseButtonInput>>,
    mut inventory: ResMut<InventoryClicks>,
) {
    for event in keyboard
        .into_iter()
        .flat_map(|mut events| events.read().cloned().collect::<Vec<_>>())
    {
        RawButtons::observe(&mut raw.keys, event.key_code, event.state);
    }
    for event in mouse
        .into_iter()
        .flat_map(|mut events| events.read().copied().collect::<Vec<_>>())
    {
        RawButtons::observe(&mut raw.mouse, event.button, event.state);
    }
    // A release outside the window is never reported.
    if !sources
        .windows
        .single()
        .is_ok_and(|(window, _)| window.focused)
    {
        *raw = RawButtons::default();
    }
    inventory.set_if_neq(InventoryClicks::default());
    let (Some(mut input), Some(settings)) = (input, sources.settings.as_deref()) else {
        return;
    };
    let gameplay = settings.user_settings_update().1.gameplay;
    let frame = Frame {
        now: sources.time.elapsed(),
        attack: input.phase(Action::Attack).held,
        use_item: input.phase(Action::Use).held,
        block: sources
            .target
            .as_deref()
            .is_some_and(|target| target.crosshair == Some(gameplay::melee::Crosshair::Block)),
        click_key: gameplay.auto_click.enabled && sources.held(BindingId::AutoClicker),
        macro_key: gameplay.double_cc.enabled && sources.held(BindingId::DoubleCc),
    };
    let plan = if sources.playing() {
        clicker.inventory_release = [false; 2];
        Some(clicker.plan(gameplay.auto_click, gameplay.double_cc, frame))
    } else if gameplay.auto_click.in_inventory && sources.in_inventory() {
        let frame = Frame {
            attack: raw.mouse.contains(&MouseButton::Left),
            use_item: raw.mouse.contains(&MouseButton::Right),
            click_key: gameplay.auto_click.enabled
                && sources.raw_held(&raw, BindingId::AutoClicker),
            ..frame
        };
        inventory.set_if_neq(clicker.plan_inventory(gameplay.auto_click, frame));
        None
    } else {
        clicker.pause();
        clicker.inventory_release = [false; 2];
        clicker.previous = frame;
        None
    };
    for (action, overlay) in &mut overlays.0 {
        let (withhold, steps) = plan
            .as_ref()
            .filter(|plan| plan.action == *action)
            .map_or((false, &[][..]), |plan| (plan.withhold, &plan.steps));
        overlay.apply(&mut input.0, withhold, steps);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLICK: AutoClickSettings = AutoClickSettings {
        enabled: true,
        trigger: AutoClickTrigger::Button,
        cps: [10, 10],
        break_block: true,
        right_button: false,
        priming: false,
        in_inventory: true,
    };
    const MACRO: DoubleCcSettings = DoubleCcSettings {
        enabled: true,
        repeat: true,
        weapon_slot: 0,
        switch_slot: 6,
    };

    /// Runs 5 ms frames and returns each added step with its time in milliseconds.
    fn run(
        clicker: &mut Clicker,
        click: AutoClickSettings,
        millis: std::ops::Range<u64>,
        frame: Frame,
    ) -> Vec<(u64, ClickStep)> {
        let mut added = Vec::new();
        for now in millis.step_by(5) {
            let frame = Frame {
                now: Duration::from_millis(now),
                ..frame
            };
            let plan = clicker.plan(click, MACRO, frame);
            added.extend(plan.steps.into_iter().map(|step| (now, step)));
        }
        added
    }

    #[test]
    fn a_held_left_click_repeats_at_the_chosen_speed() {
        let held = Frame {
            attack: true,
            ..Frame::default()
        };
        let clicks = run(&mut Clicker::default(), CLICK, 0..1_000, held);
        // The player's own press is the first of the ten.
        assert_eq!(clicks.len(), 9);
        assert_eq!(clicks[0].0, 100);
        let released = run(&mut Clicker::default(), CLICK, 0..1_000, Frame::default());
        assert!(released.is_empty());
    }

    #[test]
    fn a_speed_range_stays_within_its_ends_in_either_order() {
        let mut clicker = Clicker::default();
        for _ in 0..1_000 {
            let seconds = clicker.interval([15, 5]).as_secs_f64();
            assert!((1.0 / 15.001..=1.0 / 4.999).contains(&seconds), "{seconds}");
        }
    }

    #[test]
    fn break_block_leaves_a_hold_on_a_block_to_mining() {
        let on_block = Frame {
            attack: true,
            block: true,
            ..Frame::default()
        };
        let plan = |click| Clicker::default().plan(click, MACRO, on_block).withhold;
        assert!(!plan(CLICK));
        assert!(plan(AutoClickSettings {
            break_block: false,
            ..CLICK
        }));
    }

    #[test]
    fn priming_doubles_only_the_first_click_of_a_press() {
        let held = Frame {
            attack: true,
            ..Frame::default()
        };
        let primed = AutoClickSettings {
            priming: true,
            ..CLICK
        };
        let mut clicker = Clicker::default();
        let times = |clicks: Vec<(u64, ClickStep)>| -> Vec<u64> {
            clicks.into_iter().map(|(time, _)| time).collect()
        };
        assert_eq!(
            times(run(&mut clicker, primed, 0..300, held)),
            [20, 120, 220]
        );
        run(&mut clicker, primed, 300..400, Frame::default());
        assert_eq!(times(run(&mut clicker, primed, 400..500, held)), [420]);
    }

    #[test]
    fn the_right_button_clicks_use_and_leaves_the_left_one_alone() {
        let right = AutoClickSettings {
            right_button: true,
            ..CLICK
        };
        let plan = |attack, use_item| {
            let frame = Frame {
                attack,
                use_item,
                block: true,
                ..Frame::default()
            };
            let plan = Clicker::default().plan(right, MACRO, frame);
            (plan.action, plan.withhold)
        };
        assert_eq!(plan(false, true), (Action::Use, true));
        assert_eq!(plan(true, false), (Action::Use, false));
    }

    #[test]
    fn inventory_clicks_release_on_the_frame_after_each_press() {
        let mut clicker = Clicker::default();
        let mut edges = Vec::new();
        for now in (0..250).step_by(5) {
            let frame = Frame {
                now: Duration::from_millis(now),
                attack: true,
                // A block behind the screen must not stop the clicks.
                block: true,
                ..Frame::default()
            };
            let clicks = clicker.plan_inventory(CLICK, frame);
            assert!(!clicks.pressed[1] && !clicks.released[1]);
            if clicks.pressed[0] || clicks.released[0] {
                edges.push((now, clicks.pressed[0]));
            }
        }
        // The player's own press at 0 only needs its release.
        let expected = [
            (5, false),
            (100, true),
            (105, false),
            (200, true),
            (205, false),
        ];
        assert_eq!(edges, expected);
    }

    #[test]
    fn the_key_toggles_or_is_held() {
        let key = Frame {
            click_key: true,
            ..Frame::default()
        };
        let toggle = AutoClickSettings {
            trigger: AutoClickTrigger::KeyToggle,
            ..CLICK
        };
        let mut clicker = Clicker::default();
        assert!(!run(&mut clicker, toggle, 0..200, key).is_empty());
        assert!(!run(&mut clicker, toggle, 200..400, Frame::default()).is_empty());
        assert!(run(&mut clicker, toggle, 400..600, key).is_empty());

        let hold = AutoClickSettings {
            trigger: AutoClickTrigger::KeyHold,
            ..CLICK
        };
        let mut clicker = Clicker::default();
        assert!(!run(&mut clicker, hold, 0..200, key).is_empty());
        assert!(run(&mut clicker, hold, 200..400, Frame::default()).is_empty());
    }

    #[test]
    fn double_cc_hits_twice_with_slot_two_then_once_with_the_weapon() {
        let key = Frame {
            macro_key: true,
            ..Frame::default()
        };
        let round = [
            (0, ClickStep::Select(Action::Hotbar7)),
            (30, ClickStep::Click),
            (70, ClickStep::Click),
            (110, ClickStep::Select(Action::Hotbar1)),
            (140, ClickStep::Click),
        ];
        let mut clicker = Clicker::default();
        assert_eq!(run(&mut clicker, CLICK, 0..180, key), round);
        // Still held: the next round starts, then finishes after the release.
        assert_eq!(run(&mut clicker, CLICK, 180..185, key).len(), 1);
        assert_eq!(
            run(&mut clicker, CLICK, 185..600, Frame::default()).len(),
            4
        );
    }
}
