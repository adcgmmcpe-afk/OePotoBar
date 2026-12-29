//! OePotoBar's modules: one menu that turns features on, sets their options and places them on
//! screen. A module that is off does no work at all.

mod combat;
mod combo;
mod freelook;
mod hitbox;
mod keys;
mod layer;
mod lists;
mod menu;
mod minimap;
mod patch;
mod reach;
#[allow(
    dead_code,
    reason = "The build script and the mod each read part of the shared list."
)]
mod registry;
mod stats;
mod store;
mod text;
mod view;

use layer::{Editor, Layer, PARTS, Pointer};
use menu::{Changes, Menu, Page};
use mod_api::bindings::{
    Guest,
    cinnabar::extension::{input, player_state, settings},
};
use registry::{COMBO, COORDINATES, CPS, HITBOX, KEYSTROKES, MINIMAP, REACH, ZOOM};
use std::cell::RefCell;
use store::Store;

/// Seconds after the last change before the choices are saved.
const SAVE_SECONDS: f32 = 0.5;
/// Steps in which every value on the HUD is written again, one a frame.
const STEPS: usize = STEP_PLACES + PARTS;
const STEP_KEYS: usize = 0;
const STEP_LINES: usize = 1;
const STEP_LISTS: usize = 2;
const STEP_PLACES: usize = 3;
/// The key name the host sends when the pause screen's Mods button opens the menu.
const REQUEST: &str = "OpenModules";
/// Frames the host may take to report the panel this mod just opened.
const OPENING_FRAMES: u8 = 3;

/// What the HUD still shows with values the store no longer has.
#[derive(Default)]
struct Restyle {
    pending: [bool; STEPS],
    last: usize,
}

impl Restyle {
    fn all(&mut self) {
        self.pending = [true; STEPS];
    }

    /// The next step in turn, so changes that keep coming never hold one back.
    fn take(&mut self) -> Option<usize> {
        let step = (1..=STEPS)
            .map(|ahead| (self.last + ahead) % STEPS)
            .find(|step| self.pending[*step])?;
        self.pending[step] = false;
        self.last = step;
        Some(step)
    }
}

#[derive(Default)]
struct State {
    store: Store,
    menu: Menu,
    layer: Layer,
    editor: Editor,
    freelook: freelook::Freelook,
    combat: combat::Combat,
    reach: reach::Reach,
    combo: combo::Combo,
    keys: keys::Keys,
    stats: stats::Stats,
    lists: lists::Lists,
    view: view::View,
    hitboxes: hitbox::Hitboxes,
    minimap: minimap::Minimap,
    /// Whether outlines may still be drawn although the module is off.
    outlined: bool,
    /// Seconds until unsaved choices are written.
    save: Option<f32>,
    opening: u8,
    restyle: Restyle,
    /// Whether the last frame wrote the menu; the HUD goes first in the next one.
    menu_wrote: bool,
    /// The keys the game leaves to this mod.
    reserved: Vec<String>,
}

/// The player's dimension and block.
fn standing() -> Option<(i32, [i32; 3])> {
    let world = player_state::read_world().ok().flatten()?;
    let (x, y, z) = world.position;
    Some((world.dimension, [x, y, z].map(|axis| axis.floor() as i32)))
}

impl State {
    fn changed(&mut self, changes: Changes) {
        if changes.store {
            self.save = Some(SAVE_SECONDS);
            self.restyle.all();
            self.minimap.remark();
        }
        if changes.freelook {
            freelook::apply(&self.store);
        }
    }

    /// Follows the menu key, the open page's controls and the placement page's pointer.
    fn menu(&mut self, controls: &input::Controls) {
        if !self.menu.is_open() {
            // The host reports no pressed key while a screen of the game owns them.
            let asked = |key: &String| *key == self.store.open_key || key == REQUEST;
            if controls.focused && controls.keys_pressed.iter().any(asked) {
                self.menu.show(Page::Modules);
                self.opening = OPENING_FRAMES;
            }
            return;
        }
        if controls.panel_open {
            self.opening = 0;
        } else if self.opening > 0 {
            self.opening -= 1;
        } else {
            self.menu.closed();
            self.restyle.all();
            return;
        }
        let page = self.menu.page;
        if self.menu.capturing() {
            let changes = self.menu.assign(&controls.keys_pressed, &mut self.store);
            self.changed(changes);
        } else if controls.keys_pressed.contains(&self.store.open_key)
            && !input::read_native_editing().unwrap_or(false)
        {
            self.menu.show(Page::Closed);
            self.restyle.all();
            return;
        } else {
            for event in input::read_field_events().unwrap_or_default() {
                if let input::FieldEvent::Change(edit) | input::FieldEvent::Submit(edit) = event {
                    let changes = self.menu.typed(&edit.id, &edit.value, &mut self.store);
                    self.changed(changes);
                }
            }
            for event in &controls.events {
                let here = (event.id == "mark").then(standing).flatten();
                let changes = self
                    .menu
                    .event(&event.id, event.value, &mut self.store, here);
                self.changed(changes);
            }
        }
        self.menu.scroll(controls.wheel, &self.store);
        if page != self.menu.page {
            self.editor = Editor::default();
            self.restyle.all();
        } else if page == Page::Place
            && controls.events.is_empty()
            && let Some((x, y)) = controls.pointer
        {
            let left = |keys: &[String]| keys.iter().any(|key| key == "MouseLeft");
            let pointer = Pointer {
                at: [x, y],
                pressed: left(&controls.keys_pressed),
                down: left(&controls.keys_held),
                wheel: controls.wheel,
            };
            if let Some(module) = self.editor.frame(&mut self.store, pointer, &self.layer) {
                self.save = Some(SAVE_SECONDS);
                self.layer.move_to(&self.store, module);
            }
        }
    }

    /// Reserves the menu key and the zoom key, so the game does not act on them as well.
    fn reserve(&mut self) {
        let mut keys = vec![self.store.open_key.clone()];
        let zoom = self.store.current().key(ZOOM);
        if self.store.slot(ZOOM).on && !keys.contains(zoom) {
            keys.push(zoom.clone());
        }
        if keys != self.reserved && input::reserve_keys(&keys).is_ok() {
            self.reserved = keys;
        }
    }

    fn modules(&mut self, controls: &input::Controls) {
        let seconds = controls.seconds;
        let (store, page) = (&self.store, self.menu.page);
        // While the player places modules or sets one's options, it shows a sample.
        let sample = |module: usize| page == Page::Place || page == Page::Choices(module);
        let on = |module: usize| store.slot(module).on;
        let active = |module: usize| on(module) || page == Page::Choices(module);
        let had = self.layer.is_set();
        if self
            .layer
            .prepare(layer::huds().any(|(module, _)| active(module)) || page == Page::Place)
        {
            self.restyle.all();
            self.minimap.remark();
        }
        // Creating the surface, writing the menu and each step share out over the frames.
        let step = if had && (self.menu_wrote || !self.menu.waits()) {
            self.restyle.take()
        } else {
            None
        };
        self.menu_wrote = step.is_none();
        let fresh = |part: usize| step == Some(part);
        let hitbox = on(HITBOX);
        let world = if [MINIMAP, COORDINATES, HITBOX].into_iter().any(active) {
            player_state::read_world().ok().flatten()
        } else {
            None
        };
        if self.layer.is_set() {
            if let Some(part) = step.and_then(|step| step.checked_sub(STEP_PLACES)) {
                self.layer.restyle(store, page == Page::Place, part);
            }
            let layer = &mut self.layer;
            if active(REACH) || active(COMBO) {
                let events = self.combat.read();
                self.reach
                    .frame(seconds, &events, store, layer, sample(REACH));
                self.combo
                    .frame(seconds, &events, store, layer, sample(COMBO));
            } else {
                self.combat.stop();
            }
            if active(CPS) || active(KEYSTROKES) {
                let bound = self.freelook.shown_keys();
                self.keys
                    .frame(controls, bound, active, store, layer, fresh(STEP_KEYS));
            }
            let block = world.as_ref().map(|world| {
                let (x, y, z) = world.position;
                [x, y, z].map(|axis| axis.floor() as i32)
            });
            self.stats
                .frame(seconds, active, block, store, layer, fresh(STEP_LINES));
            self.lists
                .frame(seconds, active, sample, store, layer, fresh(STEP_LISTS));
        }
        self.lists.hide_vanilla(store);
        if active(MINIMAP)
            && let Some(world) = &world
        {
            let work = step.is_none() && !self.menu.waits();
            self.minimap
                .frame(seconds, world, store, &mut self.layer.patch, work);
        } else {
            self.minimap.stop();
        }
        if hitbox {
            if let Some(world) = &world {
                self.outlined = true;
                let session = (world.session, world.dimension);
                self.hitboxes.frame(seconds, session, store);
            }
        } else if self.outlined {
            self.outlined = !self.hitboxes.stop();
        }
        self.view.frame(controls, store);
        self.layer.flush();
    }

    /// What this frame needs of the player's input, so the host copies nothing else.
    fn selection(&self) -> input::Selection {
        if self.menu.is_open() {
            return input::Selection {
                keys_pressed: None,
                keys_held: Some(vec!["MouseLeft".into()]),
                keys_admitted: Some(Vec::new()),
                events: true,
            };
        }
        let on = |module: usize| self.store.slot(module).on;
        let mut pressed = vec![self.store.open_key.clone(), REQUEST.into()];
        let mut held = Vec::new();
        let bound = self.freelook.shown_keys();
        let add = |keys: &mut Vec<String>, key: &String| {
            if !keys.contains(key) {
                keys.push(key.clone());
            }
        };
        if on(CPS) || on(KEYSTROKES) {
            for key in bound[keys::CLICKS].iter().flatten() {
                add(&mut pressed, key);
            }
        }
        if on(KEYSTROKES) {
            for key in bound.iter().flatten() {
                add(&mut held, key);
            }
        }
        if on(ZOOM) {
            add(&mut held, self.store.current().key(ZOOM));
        }
        input::Selection {
            keys_pressed: Some(pressed),
            keys_held: Some(held),
            keys_admitted: Some(Vec::new()),
            events: false,
        }
    }

    fn frame(&mut self) {
        let selection = self.selection();
        let Ok(controls) = input::read_selected_controls(&selection) else {
            return;
        };
        let seconds = controls.seconds;
        self.menu(&controls);
        if self.freelook.follow(seconds, &mut self.store) {
            self.save = Some(SAVE_SECONDS);
            self.menu.refresh();
        }
        self.reserve();
        self.modules(&controls);
        if self.menu_wrote {
            self.menu.flush(&self.store);
        }
        if let Some(left) = &mut self.save {
            *left -= seconds;
            if *left <= 0.0 || !self.menu.is_open() {
                self.save = None;
                let _ = settings::save(&self.store.to_json());
            }
        }
    }
}

thread_local! { static STATE: RefCell<State> = RefCell::default(); }

struct Modules;

impl Guest for Modules {
    fn init() {
        STATE.with_borrow_mut(|state| {
            state.store = Store::parse(&settings::load().unwrap_or_default());
            state.restyle.all();
            state.reserve();
        });
    }

    fn frame() {
        STATE.with_borrow_mut(State::frame);
    }
}

mod_api::bindings::export!(Modules with_types_in mod_api::bindings);
