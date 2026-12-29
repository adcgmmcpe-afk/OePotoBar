//! The open page of the menu and what its controls do.

use crate::{
    patch::{self, Patch},
    registry::{
        BAR, BAR_THUMB, CARD_COLUMNS, CARD_ROWS, CARD_STEP, CARDS, COLORS, FILTERS, FREELOOK,
        KEYED, Kind, MAX_PROFILES, MAX_WAYPOINTS, MODULES, SLIDER_THUMB, SLIDER_WIDTH,
    },
    store::{Store, allowed_key},
};
use mod_api::bindings::cinnabar::extension::panel;

const MODULES_PAGE: &str = include_str!(concat!(env!("OUT_DIR"), "/menu.json"));
const SETTINGS_PAGE: &str = include_str!(concat!(env!("OUT_DIR"), "/settings.json"));
const WAYPOINTS_PAGE: &str = include_str!(concat!(env!("OUT_DIR"), "/waypoints.json"));
const PLACE_PAGE: &str = include_str!(concat!(env!("OUT_DIR"), "/place.json"));
const CHOICES_PAGES: [&str; MODULES.len()] = include!(concat!(env!("OUT_DIR"), "/choices.rs"));

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Page {
    #[default]
    Closed,
    Modules,
    Choices(usize),
    Settings,
    Waypoints,
    Place,
}

/// The key a press now assigns.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Capture {
    Open,
    /// The key of one module.
    Module(usize),
}

/// What a control asks for, by its id.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Ask {
    Switch(usize),
    Page(Page),
    Profile(usize),
    NewProfile,
    RemoveProfile,
    Filter(usize),
    Blur,
    Azerty,
    Mark,
    MarkColor(usize),
    MarkRemove(usize),
    /// A text field, which reports through [`Menu::typed`].
    Field,
    Choice(usize),
    ResetChoices,
    ResetPlaces,
    Capture(Capture),
}

/// What an event changed.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Changes {
    /// The store needs saving and the HUD redrawing.
    pub store: bool,
    /// The game's freelook key needs assigning.
    pub freelook: bool,
}

#[derive(Default)]
pub struct Menu {
    pub page: Page,
    capture: Option<Capture>,
    filter: usize,
    search: String,
    /// The first row of cards on screen.
    row: usize,
    /// The page was just shown, so its text fields still hold nothing.
    fresh: bool,
    /// The page shows values the store no longer has.
    stale: bool,
}

/// Reads a control id on `page`.
/// The control values of one panel update, as the items of a JSON list.
#[derive(Default)]
struct Controls(String);

impl Controls {
    fn id(&mut self, id: &str, field: &str) {
        self.0.push_str(if self.0.is_empty() {
            "{\"id\":\""
        } else {
            ",{\"id\":\""
        });
        self.0.push_str(id);
        self.0.push_str("\",\"");
        self.0.push_str(field);
        self.0.push_str("\":");
    }

    fn toggle(&mut self, id: &str, on: bool) {
        self.id(id, "value");
        self.0.push_str(if on { "true}" } else { "false}" });
    }

    fn number(&mut self, id: &str, value: f32) {
        self.id(id, "value");
        patch::number(&mut self.0, value);
        self.0.push('}');
    }

    fn text(&mut self, id: &str, value: &str) {
        self.id(id, "value");
        patch::quoted(&mut self.0, value);
        self.0.push('}');
    }

    fn key(&mut self, id: &str, key: &str, capturing: bool) {
        self.id(id, "key");
        patch::quoted(&mut self.0, key);
        self.0.push_str(",\"capturing\":");
        self.0.push_str(if capturing { "true}" } else { "false}" });
    }
}

fn ask(page: Page, id: &str) -> Option<Ask> {
    let (name, index) = match id.split_once('.') {
        Some((name, index)) => (name, index.parse().ok()?),
        None => (id, 0),
    };
    Some(match (name, page) {
        ("on", Page::Choices(module)) => Ask::Switch(module),
        ("on", _) => Ask::Switch(index),
        ("choices", _) => Ask::Page(Page::Choices(index)),
        ("back" | "modules", _) => Ask::Page(Page::Modules),
        ("settings", _) => Ask::Page(Page::Settings),
        ("waypoints", _) => Ask::Page(Page::Waypoints),
        ("new", _) => Ask::NewProfile,
        ("remove", _) => Ask::RemoveProfile,
        ("filter", _) => Ask::Filter(index),
        ("blur", _) => Ask::Blur,
        ("azerty", _) => Ask::Azerty,
        ("mark", _) => Ask::Mark,
        ("mark_color", _) => Ask::MarkColor(index),
        ("mark_remove", _) => Ask::MarkRemove(index),
        ("search" | "name" | "mark_name", _) => Ask::Field,
        ("place", _) => Ask::Page(Page::Place),
        ("done", _) => Ask::Page(Page::Closed),
        ("profile", _) => Ask::Profile(index),
        ("choice", Page::Choices(module))
            if MODULES[module]
                .choices
                .get(index)
                .is_some_and(|choice| matches!(choice.kind, Kind::Key(_))) =>
        {
            Ask::Capture(Capture::Module(module))
        }
        ("choice", _) => Ask::Choice(index),
        ("reset", _) => Ask::ResetChoices,
        ("home", _) => Ask::ResetPlaces,
        ("open", _) => Ask::Capture(Capture::Open),
        _ => return None,
    })
}

/// Lowercase without accents, so a search finds a name however it is typed.
fn folded(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .map(|character| match character {
            'à' | 'â' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' => 'i',
            'ô' | 'ö' => 'o',
            'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            other => other,
        })
        .collect()
}

/// A slider's value as the options page writes it.
fn written(value: f32, unit: &str) -> String {
    format!("{}{unit}", value.round())
}

impl Menu {
    pub fn is_open(&self) -> bool {
        self.page != Page::Closed
    }

    pub fn capturing(&self) -> bool {
        self.capture.is_some()
    }

    pub fn show(&mut self, page: Page) {
        let document = match page {
            Page::Closed => {
                if self.is_open() {
                    let _ = panel::close();
                }
                *self = Self::default();
                return;
            }
            Page::Modules => MODULES_PAGE,
            Page::Choices(module) => CHOICES_PAGES[module],
            Page::Settings => SETTINGS_PAGE,
            Page::Waypoints => WAYPOINTS_PAGE,
            Page::Place => PLACE_PAGE,
        };
        let opening = !self.is_open();
        *self = Self {
            page,
            capture: None,
            stale: true,
            fresh: true,
            filter: self.filter,
            row: self.row,
            search: std::mem::take(&mut self.search),
        };
        if panel::set_content(document).is_err() || (opening && panel::open().is_err()) {
            self.page = Page::Closed;
        }
    }

    /// The host closed the panel itself, with Escape or the close box.
    pub fn closed(&mut self) {
        *self = Self::default();
    }

    /// Whether the filter and the search leave `module` on the page.
    fn lists(&self, module: usize, store: &Store) -> bool {
        let entry = &MODULES[module];
        let kept = match self.filter {
            0 => true,
            filter if filter == FILTERS.len() - 1 => store.slot(module).on,
            filter => entry.filters.contains(&filter),
        };
        let search = folded(self.search.trim());
        kept && (folded(entry.name).contains(&search) || folded(entry.summary).contains(&search))
    }

    /// Rows of cards the wheel can still go down.
    fn hidden_rows(&self, store: &Store) -> usize {
        let listed = (0..MODULES.len())
            .filter(|module| self.lists(*module, store))
            .count();
        listed.div_ceil(CARD_COLUMNS).saturating_sub(CARD_ROWS)
    }

    /// Moves through the cards, `wheel` notches up.
    pub fn scroll(&mut self, wheel: f32, store: &Store) {
        if self.page == Page::Modules && wheel != 0.0 {
            let row = if wheel > 0.0 {
                self.row.saturating_sub(1)
            } else {
                (self.row + 1).min(self.hidden_rows(store))
            };
            self.stale |= std::mem::replace(&mut self.row, row) != row;
        }
    }

    /// Applies one edit of a text field.
    pub fn typed(&mut self, id: &str, text: &str, store: &mut Store) -> Changes {
        self.stale = true;
        let store = match (id, id.strip_prefix("mark_name.").map(str::parse)) {
            ("search", _) => {
                text.clone_into(&mut self.search);
                self.row = 0;
                false
            }
            ("name", _) => store.rename_profile(text),
            (_, Some(Ok(index))) => store.rename_waypoint(index, text),
            _ => false,
        };
        Changes {
            store,
            freelook: false,
        }
    }

    /// Applies one control event to the store; `here` is the player's dimension and block.
    pub fn event(
        &mut self,
        id: &str,
        value: f32,
        store: &mut Store,
        here: Option<(i32, [i32; 3])>,
    ) -> Changes {
        let Some(ask) = ask(self.page, id) else {
            return Changes::default();
        };
        let mut changes = Changes {
            store: true,
            freelook: false,
        };
        match ask {
            Ask::Switch(module) if module < MODULES.len() => {
                store.slot_mut(module).on = value != 0.0;
                changes.freelook = module == FREELOOK;
            }
            Ask::Profile(profile) if profile < store.profiles.len() => {
                store.profile = profile;
                changes.freelook = true;
                self.fresh = true;
            }
            Ask::NewProfile => changes.store = store.add_profile(),
            Ask::RemoveProfile => {
                changes.store = store.remove_profile();
                changes.freelook = changes.store;
                self.fresh = true;
            }
            Ask::Filter(filter) if filter < FILTERS.len() => {
                self.filter = filter;
                self.row = 0;
                changes.store = false;
            }
            Ask::Blur => store.blur = value != 0.0,
            Ask::Azerty => store.azerty = value != 0.0,
            Ask::Mark => {
                changes.store =
                    here.is_some_and(|(dimension, block)| store.add_waypoint(dimension, block));
                self.fresh = true;
            }
            Ask::MarkColor(index) => match store.waypoints.get_mut(index) {
                Some(mark) => mark.color = (mark.color + 1) % COLORS.len(),
                None => return Changes::default(),
            },
            Ask::MarkRemove(index) if index < store.waypoints.len() => {
                store.waypoints.remove(index);
                self.fresh = true;
            }
            Ask::Choice(choice) => {
                let Page::Choices(module) = self.page else {
                    return Changes::default();
                };
                let color = MODULES[module]
                    .choices
                    .get(choice)
                    .is_some_and(|choice| matches!(choice.kind, Kind::Color(_)));
                let slot = store.slot_mut(module);
                let value = if color {
                    slot.values[choice] + 1.0
                } else {
                    value
                };
                changes.store = slot.set(module, choice, value);
            }
            Ask::ResetChoices => {
                let Page::Choices(module) = self.page else {
                    return Changes::default();
                };
                if KEYED.contains(&module) {
                    let default = crate::store::Profile::default().key(module).clone();
                    *store.current_mut().key_mut(module) = default;
                    changes.freelook = module == FREELOOK;
                }
                store.slot_mut(module).reset_values(module);
            }
            Ask::ResetPlaces => {
                for (module, hud) in crate::layer::huds() {
                    let size = crate::store::size_choice(module);
                    let slot = store.slot_mut(module);
                    slot.place = hud.place;
                    slot.set(module, size, 100.0);
                }
            }
            Ask::Page(page) => {
                self.show(page);
                changes.store = false;
            }
            Ask::Capture(capture) => {
                self.capture = Some(capture);
                changes.store = false;
            }
            Ask::Switch(_) | Ask::Profile(_) | Ask::Filter(_) | Ask::MarkRemove(_) | Ask::Field => {
                return Changes::default();
            }
        }
        self.stale = true;
        changes
    }

    /// Gives the first usable pressed key to what waits for one; Escape keeps the old key.
    pub fn assign(&mut self, keys: &[String], store: &mut Store) -> Changes {
        let Some(capture) = self.capture else {
            return Changes::default();
        };
        if keys.iter().any(|key| key == "Escape") {
            self.capture = None;
            self.stale = true;
            return Changes::default();
        }
        let Some(key) = keys.iter().find(|key| allowed_key(key)) else {
            return Changes::default();
        };
        self.capture = None;
        self.stale = true;
        match capture {
            Capture::Open => store.open_key.clone_from(key),
            Capture::Module(module) => {
                store.current_mut().key_mut(module).clone_from(key);
                store.slot_mut(module).on = true;
            }
        }
        Changes {
            store: true,
            freelook: capture == Capture::Module(FREELOOK),
        }
    }

    /// Asks for the open page to be written again.
    pub fn refresh(&mut self) {
        self.stale = true;
    }

    /// Whether the open page waits to be written.
    pub fn waits(&self) -> bool {
        self.is_open() && self.stale
    }

    /// Writes the store's values into the open page once they differ.
    pub fn flush(&mut self, store: &Store) {
        if self.is_open() && std::mem::take(&mut self.stale) {
            let _ = panel::update_content(&self.update(store));
            self.fresh = false;
        }
    }

    /// The panel update that shows the store's values on the open page.
    fn update(&self, store: &Store) -> String {
        let mut controls = Controls::default();
        let mut patch = Patch::default();
        match self.page {
            Page::Closed => {}
            Page::Modules => {
                for (index, slot) in store.current().modules.iter().enumerate() {
                    controls.toggle(&format!("on.{index}"), slot.on);
                }
                let hidden = self.hidden_rows(store);
                let first = self.row.min(hidden);
                let mut shown = 0;
                for module in 0..MODULES.len() {
                    let listed = self.lists(module, store);
                    let row = shown / CARD_COLUMNS;
                    let visible = listed && (first..first + CARD_ROWS).contains(&row);
                    patch.flag(&format!("#card_{module}"), visible);
                    if visible {
                        let cell = [shown % CARD_COLUMNS, row - first];
                        let place = std::array::from_fn(|axis| {
                            CARDS[axis] + cell[axis] as f32 * CARD_STEP[axis]
                        });
                        patch.pair(&format!("#card_at_{module}"), place);
                    }
                    shown += usize::from(listed);
                }
                let along = first as f32 / hidden.max(1) as f32 * (BAR[2] - BAR_THUMB);
                patch.flag("#bar", hidden > 0);
                patch.pair("#bar_at", [BAR[0], BAR[1] + along]);
                for filter in 0..FILTERS.len() {
                    patch.flag(&format!("#filter_{filter}"), filter == self.filter);
                }
                patch.flag("#none", shown == 0);
                patch.flag("#search_empty", self.search.is_empty());
                if self.fresh {
                    controls.text("search", &self.search);
                }
            }
            Page::Settings => {
                let waits = self.capture == Some(Capture::Open);
                controls.key("open", &store.open_key, waits);
                controls.toggle("blur", store.blur);
                controls.toggle("azerty", store.azerty);
                patch.flag("#profile_removable", store.profiles.len() > 1);
                if self.fresh {
                    controls.text("name", &store.current().name);
                }
            }
            Page::Waypoints => {
                for index in 0..MAX_WAYPOINTS {
                    let mark = store.waypoints.get(index);
                    patch.flag(&format!("#mark_{index}"), mark.is_some());
                    let Some(mark) = mark else { continue };
                    let [x, y, z] = mark.block;
                    let dimension = match mark.dimension {
                        0 => "Monde normal",
                        1 => "Nether",
                        2 => "End",
                        _ => "Autre dimension",
                    };
                    let place = format!("{dimension}   X {x}   Y {y}   Z {z}");
                    patch.text(&format!("#mark_text_{index}"), &place);
                    patch.color(&format!("#mark_color_{index}"), COLORS[mark.color]);
                    if self.fresh {
                        controls.text(&format!("mark_name.{index}"), &mark.name);
                    }
                }
                patch.flag("#mark_none", store.waypoints.is_empty());
                patch.flag("#mark_free", store.waypoints.len() < MAX_WAYPOINTS);
            }
            Page::Choices(module) => {
                let slot = store.slot(module);
                controls.toggle("on", slot.on);
                for (index, choice) in MODULES[module].choices.iter().enumerate() {
                    let id = format!("choice.{index}");
                    let value = slot.values[index];
                    match choice.kind {
                        Kind::Toggle(_) => controls.toggle(&id, value != 0.0),
                        Kind::Color(_) => {
                            patch.color(&format!("#color_{index}"), slot.color(index))
                        }
                        Kind::Key(_) => {
                            let waits = self.capture == Some(Capture::Module(module));
                            controls.key(&id, store.current().key(module), waits);
                        }
                        Kind::Slider { min, max, unit, .. } => {
                            controls.number(&id, value);
                            let filled = (value - min) / (max - min);
                            let thumb = filled * (SLIDER_WIDTH - SLIDER_THUMB);
                            patch.pair(&format!("#fill_{index}"), [filled, 1.0]);
                            patch.pair(&format!("#thumb_{index}"), [thumb, 2.5]);
                            patch.text(&format!("#value_{index}"), &written(value, unit));
                        }
                    }
                }
            }
            Page::Place => {
                let any = crate::layer::huds().any(|(module, _)| store.slot(module).on);
                let hint = if any {
                    "Glisse un module pour le déplacer, molette pour changer sa taille"
                } else {
                    "Active d'abord un module d'affichage, comme FPS ou Minimap"
                };
                patch.text("#hint", hint);
            }
        }
        if self.page != Page::Place {
            for index in 0..MAX_PROFILES {
                let profile = store.profiles.get(index);
                patch.flag(&format!("#profile_on_{index}"), profile.is_some());
                patch.flag(&format!("#profile_{index}"), index == store.profile);
                if let Some(profile) = profile {
                    patch.text(&format!("#profile_name_{index}"), &profile.name);
                }
            }
            patch.flag("#profile_free", store.profiles.len() < MAX_PROFILES);
            patch.number("#world_blur", if store.blur { 8.0 } else { 0.0 });
        }
        let mut update = patch.open();
        update.push_str(",\"controls\":[");
        update.push_str(&controls.0);
        update.push_str("],\"capture_key\":");
        update.push_str(if self.capturing() { "true}" } else { "false}" });
        update
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn values(menu: &Menu, store: &Store) -> Value {
        serde_json::from_str(&menu.update(store)).unwrap()
    }
    use crate::registry::{COMBO, CPS, HITBOX, REACH, ZOOM, hitbox, reach};

    fn on(page: Page) -> Menu {
        Menu {
            page,
            ..Menu::default()
        }
    }

    /// Every declared control does something on its page, and every value written has a home.
    #[test]
    fn pages_and_the_mod_agree_on_every_control_and_binding() {
        let mut store = Store::default();
        while store.add_waypoint(0, [1, 2, 3]) {}
        while store.add_profile() {}
        let mut pages = vec![
            (Page::Modules, MODULES_PAGE),
            (Page::Settings, SETTINGS_PAGE),
            (Page::Waypoints, WAYPOINTS_PAGE),
            (Page::Place, PLACE_PAGE),
        ];
        pages.extend((0..MODULES.len()).map(|index| (Page::Choices(index), CHOICES_PAGES[index])));
        for (page, document) in pages {
            let panel: Value = serde_json::from_str(document).unwrap();
            let declared: Vec<&str> = panel["controls"]
                .as_array()
                .unwrap()
                .iter()
                .map(|control| control["id"].as_str().unwrap())
                .collect();
            for id in &declared {
                assert!(ask(page, id).is_some(), "{page:?} {id}");
            }
            let menu = Menu {
                fresh: true,
                ..on(page)
            };
            let values = values(&menu, &store);
            for control in values["controls"].as_array().unwrap() {
                assert!(
                    declared.contains(&control["id"].as_str().unwrap()),
                    "{control}"
                );
            }
            let layout = panel["surface"]["document"].as_str().unwrap();
            let written = values["binding_changes"].as_object().unwrap();
            for name in written.keys().filter(|name| !name.starts_with("#world_")) {
                assert!(layout.contains(&format!("\"{name}\"")), "{page:?} {name}");
            }
        }
    }

    #[test]
    fn a_colour_click_takes_the_next_colour_and_wraps() {
        let mut store = Store::default();
        let mut menu = on(Page::Choices(HITBOX));
        let id = format!("choice.{}", hitbox::COLOR);
        for _ in 0..crate::registry::COLORS.len() {
            assert!(menu.event(&id, 1.0, &mut store, None).store);
        }
        assert_eq!(store.slot(HITBOX).values[hitbox::COLOR], 0.0);
    }

    #[test]
    fn a_captured_key_is_assigned_unless_escape_cancels() {
        let mut store = Store::default();
        let mut menu = on(Page::Choices(FREELOOK));
        menu.event("choice.0", 1.0, &mut store, None);
        assert_eq!(
            menu.assign(&["Escape".into()], &mut store),
            Changes::default()
        );
        assert!(!menu.capturing());
        menu.event("choice.0", 1.0, &mut store, None);
        let changes = menu.assign(&["MouseLeft".into(), "KeyC".into()], &mut store);
        assert!(changes.store && changes.freelook);
        assert_eq!(store.current().key(FREELOOK), "KeyC");
        let mut menu = on(Page::Choices(ZOOM));
        menu.event("choice.0", 1.0, &mut store, None);
        assert!(!menu.assign(&["KeyX".into()], &mut store).freelook);
        assert_eq!(store.current().key(ZOOM), "KeyX");
        assert_eq!(store.current().key(FREELOOK), "KeyC");
    }

    #[test]
    fn the_wheel_moves_through_the_cards_and_stops_at_the_ends() {
        let mut store = Store::default();
        let mut menu = on(Page::Modules);
        menu.scroll(1.0, &store);
        assert_eq!(menu.row, 0);
        for _ in 0..9 {
            menu.scroll(-1.0, &store);
        }
        assert_eq!(menu.row, MODULES.len().div_ceil(CARD_COLUMNS) - CARD_ROWS);
        let cards = |menu: &Menu| {
            let values = values(menu, &store);
            (0..MODULES.len())
                .filter(|card| values["binding_changes"][format!("#card_{card}")] == true)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            cards(&menu),
            (CARD_COLUMNS..MODULES.len()).collect::<Vec<_>>()
        );
        menu.typed("search", "ping", &mut store.clone());
        assert_eq!(cards(&menu), [crate::registry::PING]);
        store.azerty = false;
    }

    #[test]
    fn resetting_a_module_keeps_it_on() {
        let mut store = Store::default();
        let mut menu = on(Page::Choices(REACH));
        menu.event("on", 1.0, &mut store, None);
        menu.event(&format!("choice.{}", reach::SECONDS), 9.0, &mut store, None);
        menu.event("reset", 1.0, &mut store, None);
        assert!(store.slot(REACH).on);
        assert_eq!(store.slot(REACH).values[reach::SECONDS], 3.0);
    }

    #[test]
    fn filters_and_the_search_choose_the_listed_modules() {
        let mut store = Store::default();
        let mut menu = on(Page::Modules);
        let listed = |menu: &Menu, store: &Store| -> Vec<usize> {
            (0..MODULES.len())
                .filter(|module| menu.lists(*module, store))
                .collect()
        };
        assert_eq!(listed(&menu, &store).len(), MODULES.len());
        menu.event("filter.2", 1.0, &mut store, None);
        let pvp = listed(&menu, &store);
        assert!(
            [CPS, COMBO, REACH, HITBOX]
                .iter()
                .all(|module| pvp.contains(module))
        );
        assert!(!pvp.contains(&FREELOOK));
        menu.typed("search", " CREATURES", &mut store);
        assert_eq!(listed(&menu, &store), [HITBOX], "accents do not matter");
        menu.typed("search", "", &mut store);
        menu.event("filter.5", 1.0, &mut store, None);
        store.slot_mut(HITBOX).on = false;
        let active = listed(&menu, &store);
        assert!(active.contains(&FREELOOK) && !active.contains(&HITBOX));
    }

    #[test]
    fn a_waypoint_marks_where_the_player_is() {
        let mut store = Store::default();
        let mut menu = on(Page::Waypoints);
        assert!(!menu.event("mark", 1.0, &mut store, None).store);
        let changes = menu.event("mark", 1.0, &mut store, Some((1, [4, 70, -9])));
        assert!(changes.store);
        assert_eq!(
            (store.waypoints[0].dimension, store.waypoints[0].block),
            (1, [4, 70, -9])
        );
        assert!(menu.typed("mark_name.0", "Base", &mut store).store);
        assert!(menu.event("mark_remove.0", 1.0, &mut store, None).store);
        assert!(store.waypoints.is_empty());
    }

    #[test]
    fn unknown_controls_change_nothing() {
        let mut store = Store::default();
        let mut menu = on(Page::Modules);
        for id in ["", "on.99", "profile.7", "nope", "on.x"] {
            assert_eq!(
                menu.event(id, 1.0, &mut store, None),
                Changes::default(),
                "{id}"
            );
        }
        assert_eq!(store, Store::default());
    }
}
