//! The HUD surface: when it exists, where each module sits on it and how it looks.

use crate::{
    patch::Patch,
    registry::{Hud, MINIMAP, MODULES, TAG_HEIGHT, minimap},
    store::{Store, size_choice},
};
use mod_api::bindings::cinnabar::extension::hud::{self, Viewport};

const SURFACE: &str = include_str!(concat!(env!("OUT_DIR"), "/hud.json"));
/// Free space around the screen's edges, in GUI units.
const MARGIN: f32 = 4.0;
/// Frames writing every place and look takes.
pub const PARTS: usize = 3;
/// How close to the middle of the screen a dragged module snaps to it.
const SNAP: f32 = 3.0;

/// The HUD modules in drawing order.
pub fn huds() -> impl DoubleEndedIterator<Item = (usize, Hud)> {
    MODULES
        .iter()
        .enumerate()
        .filter_map(|(index, module)| Some((index, module.hud?)))
}

/// What is on the HUD: how large each module is, whether it has something to show and, for a
/// line of text, that text.
pub struct Layer {
    set: bool,
    viewport: [f32; 2],
    sizes: [[f32; 2]; MODULES.len()],
    shown: [bool; MODULES.len()],
    texts: [String; MODULES.len()],
    /// Changes waiting for the end of the frame.
    pub patch: Patch,
}

impl Default for Layer {
    fn default() -> Self {
        Self {
            set: false,
            viewport: [0.0; 2],
            sizes: std::array::from_fn(|module| {
                MODULES[module].hud.map_or([0.0; 2], |hud| hud.size)
            }),
            shown: [true; MODULES.len()],
            texts: Default::default(),
            patch: Patch::default(),
        }
    }
}

/// A module's top left corner when it is drawn `size` large.
fn corner(store: &Store, module: usize, size: [f32; 2], screen: [f32; 2]) -> [f32; 2] {
    let place = store.slot(module).place;
    std::array::from_fn(|axis| {
        MARGIN + place[axis] * (screen[axis] - 2.0 * MARGIN - size[axis]).max(0.0)
    })
}

/// The place that puts a module's corner at `corner`, snapped to the screen's middle.
pub fn place(corner: [f32; 2], size: [f32; 2], screen: [f32; 2]) -> [f32; 2] {
    std::array::from_fn(|axis| {
        let free = screen[axis] - 2.0 * MARGIN - size[axis];
        if free <= 0.0 {
            return 0.0;
        }
        let from_middle = corner[axis] + size[axis] / 2.0 - screen[axis] / 2.0;
        if from_middle.abs() < SNAP {
            0.5
        } else {
            ((corner[axis] - MARGIN) / free).clamp(0.0, 1.0)
        }
    })
}

impl Layer {
    pub fn is_set(&self) -> bool {
        self.set
    }

    /// A module's size on screen.
    fn drawn(&self, store: &Store, module: usize) -> [f32; 2] {
        self.sizes[module].map(|side| side * store.scale(module))
    }

    fn corner(&self, store: &Store, module: usize) -> [f32; 2] {
        corner(store, module, self.drawn(store, module), self.viewport)
    }

    /// Follows the size of what a module shows, keeping it at its place.
    pub fn resize(&mut self, store: &Store, module: usize, size: [f32; 2]) {
        if self.sizes[module] != size {
            self.sizes[module] = size;
            self.arrange(store, module);
        }
    }

    fn arrange(&mut self, store: &Store, module: usize) {
        let Some(hud) = MODULES[module].hud else {
            return;
        };
        let (name, [width, height]) = (hud.control, self.sizes[module]);
        let corner = self.corner(store, module);
        self.patch.number(&format!("#{name}_width"), width);
        self.patch.number(&format!("#{name}_height"), height);
        self.patch.pair(&format!("#{name}_at"), corner);
    }

    /// Hides a module that is on but has nothing to show.
    pub fn show(&mut self, store: &Store, module: usize, shown: bool) {
        if std::mem::replace(&mut self.shown[module], shown) != shown
            && let Some(hud) = MODULES[module].hud
        {
            let on = shown && store.slot(module).on;
            self.patch.flag(&format!("#{}_on", hud.control), on);
        }
    }

    /// Writes the line of text a module shows.
    pub fn write(&mut self, store: &Store, module: usize, text: String) {
        if self.texts[module] != text
            && let Some(hud) = MODULES[module].hud
        {
            self.patch.text(&format!("#{}_text", hud.control), &text);
            self.resize(store, module, [crate::text::plate(&text), TAG_HEIGHT]);
            self.texts[module] = text;
        }
    }

    /// Creates the surface when `needed` and drops it otherwise; true when every value has to
    /// be written again.
    pub fn prepare(&mut self, needed: bool) -> bool {
        let fresh = needed && !self.set;
        if needed != self.set {
            let _ = hud::set_surface(if needed { SURFACE } else { "" });
            self.set = needed;
            self.patch = Patch::default();
        }
        if !needed {
            return false;
        }
        let Some(Viewport { width, height, .. }) = hud::read_viewport() else {
            return fresh;
        };
        std::mem::replace(&mut self.viewport, [width, height]) != [width, height] || fresh
    }

    /// Writes a module's place and size from the store.
    pub fn move_to(&mut self, store: &Store, module: usize) {
        self.arrange(store, module);
        if let Some(hud) = MODULES[module].hud {
            self.patch
                .number(&format!("#{}_scale", hud.control), store.scale(module));
        }
    }

    /// Writes places, sizes and looks of every [`PARTS`]th module from the store.
    pub fn restyle(&mut self, store: &Store, editing: bool, part: usize) {
        if part == 0 {
            self.patch.flag("#edit", editing);
            self.restyle_map(store);
        }
        for (module, hud) in huds().skip(part).step_by(PARTS) {
            let (name, slot) = (hud.control, store.slot(module));
            let on = slot.on && self.shown[module];
            self.patch.flag(&format!("#{name}_on"), on);
            self.move_to(store, module);
            if let Some([plate, color]) = hud.tag {
                self.patch.flag(&format!("#{name}_plate"), slot.flag(plate));
                self.patch
                    .color(&format!("#{name}_color"), slot.color(color));
                self.patch
                    .text(&format!("#{name}_text"), &self.texts[module]);
            }
        }
    }

    fn restyle_map(&mut self, store: &Store) {
        let map = store.slot(MINIMAP);
        let line = map.flag(minimap::COORDINATES);
        if let Some(hud) = MODULES[MINIMAP].hud {
            let [width, height] = hud.size;
            let height = if line { height } else { width };
            self.resize(store, MINIMAP, [width, height]);
        }
        let round = map.flag(minimap::ROUND);
        self.patch.flag("#map_round", round);
        self.patch.flag("#map_square", !round);
        self.patch.flag("#map_line", line);
    }

    /// Sends this frame's changes in one update.
    pub fn flush(&mut self) {
        if self.set && !self.patch.is_empty() {
            let _ = hud::update_surface(&self.patch.take());
        }
    }
}

/// The player dragging and resizing modules on the live HUD.
#[derive(Default)]
pub struct Editor {
    /// The held module and where in it the pointer grabbed.
    held: Option<(usize, [f32; 2])>,
}

/// One frame of pointer input in GUI units.
#[derive(Clone, Copy, Debug)]
pub struct Pointer {
    pub at: [f32; 2],
    pub pressed: bool,
    pub down: bool,
    pub wheel: f32,
}

/// The topmost shown module under `at`, with its corner.
fn under(store: &Store, at: [f32; 2], layer: &Layer) -> Option<(usize, [f32; 2])> {
    huds().rev().find_map(|(module, _)| {
        let corner = layer.corner(store, module);
        let size = layer.drawn(store, module);
        let inside = (0..2).all(|axis| (0.0..=size[axis]).contains(&(at[axis] - corner[axis])));
        (store.slot(module).on && inside).then_some((module, corner))
    })
}

impl Editor {
    /// Applies one frame of input; the module that moved or changed size.
    pub fn frame(&mut self, store: &mut Store, pointer: Pointer, layer: &Layer) -> Option<usize> {
        if pointer.pressed {
            self.held = under(store, pointer.at, layer).map(|(module, corner)| {
                let grab = std::array::from_fn(|axis| pointer.at[axis] - corner[axis]);
                (module, grab)
            });
        }
        if !pointer.down {
            self.held = None;
        }
        if pointer.wheel != 0.0 {
            let target = self
                .held
                .map(|(module, _)| module)
                .or_else(|| under(store, pointer.at, layer).map(|(module, _)| module));
            let module = target?;
            let size = size_choice(module);
            let value = store.slot(module).values[size] + pointer.wheel.signum() * 5.0;
            let changed = store.slot_mut(module).set(module, size, value);
            return changed.then_some(module);
        }
        let (module, grab) = self.held?;
        let corner = std::array::from_fn(|axis| pointer.at[axis] - grab[axis]);
        let place = place(corner, layer.drawn(store, module), layer.viewport);
        let moved = std::mem::replace(&mut store.slot_mut(module).place, place) != place;
        moved.then_some(module)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::{FPS, REACH};

    const SCREEN: [f32; 2] = [640.0, 360.0];

    fn layer() -> Layer {
        Layer {
            viewport: SCREEN,
            ..Layer::default()
        }
    }

    /// Only `module` is on, so nothing else can be under the pointer.
    fn only(module: usize) -> Store {
        let mut store = Store::default();
        for (index, slot) in store.current_mut().modules.iter_mut().enumerate() {
            slot.on = index == module;
        }
        store
    }

    fn pointer(at: [f32; 2], pressed: bool, wheel: f32) -> Pointer {
        Pointer {
            at,
            pressed,
            down: true,
            wheel,
        }
    }

    #[test]
    fn a_dragged_module_follows_the_pointer_and_stays_on_screen() {
        let (mut store, layer) = (only(MINIMAP), layer());
        let hud = MODULES[MINIMAP].hud.unwrap();
        let start = layer.corner(&store, MINIMAP);
        let mut editor = Editor::default();
        editor.frame(
            &mut store,
            pointer([start[0] + 10.0, start[1] + 10.0], true, 0.0),
            &layer,
        );
        assert!(
            editor
                .frame(&mut store, pointer([110.0, 60.0], false, 0.0), &layer)
                .is_some()
        );
        let moved = layer.corner(&store, MINIMAP);
        assert!((moved[0] - 100.0).abs() < 0.01 && (moved[1] - 50.0).abs() < 0.01);
        editor.frame(&mut store, pointer([-500.0, 9000.0], false, 0.0), &layer);
        let moved = layer.corner(&store, MINIMAP);
        assert_eq!(moved[0], MARGIN);
        assert!(moved[1] + hud.size[1] <= SCREEN[1]);
    }

    #[test]
    fn the_wheel_resizes_the_module_under_the_pointer() {
        let (mut store, layer) = (only(REACH), layer());
        let [x, y] = layer.corner(&store, REACH);
        let mut editor = Editor::default();
        assert!(
            editor
                .frame(&mut store, pointer([x + 2.0, y + 2.0], false, 1.0), &layer)
                .is_some()
        );
        assert_eq!(store.scale(REACH), 1.05);
        assert!(
            editor
                .frame(&mut store, pointer([0.0, 0.0], false, 1.0), &layer)
                .is_none()
        );
    }

    #[test]
    fn modules_that_are_off_cannot_be_grabbed() {
        let (store, layer) = (only(FPS), layer());
        let corner = layer.corner(&store, MINIMAP);
        assert!(under(&store, corner, &layer).is_none());
    }

    #[test]
    fn a_module_near_the_middle_snaps_to_it() {
        let size = [72.0, 16.0];
        let middle = (SCREEN[0] - size[0]) / 2.0;
        assert_eq!(place([middle + 2.0, 40.0], size, SCREEN)[0], 0.5);
        assert_ne!(place([middle + 5.0, 40.0], size, SCREEN)[0], 0.5);
    }

    #[test]
    fn a_line_against_the_right_edge_grows_to_the_left() {
        let mut store = only(FPS);
        store.slot_mut(FPS).place = [1.0, 0.0];
        let mut layer = layer();
        for text in ["FPS : 9", "FPS : 1000"] {
            layer.write(&store, FPS, text.into());
            let right = layer.corner(&store, FPS)[0] + layer.drawn(&store, FPS)[0];
            assert_eq!(right, SCREEN[0] - MARGIN, "{text}");
        }
    }
}
