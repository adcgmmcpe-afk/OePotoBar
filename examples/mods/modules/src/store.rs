//! What the player chose: which modules are on, their options and places, per profile.

use crate::patch::{number, quoted};
use crate::registry::{
    COLORS, Choice, KEYED, Kind, MAX_CHOICES, MAX_NAME, MAX_PROFILES, MAX_WAYPOINTS, MODULES,
    PROFILES,
};
use serde_json::Value;
use std::fmt::Write;

pub const DEFAULT_OPEN_KEY: &str = "ShiftRight";
/// Keys the menu itself or the game's pause needs.
const REFUSED_KEYS: [&str; 4] = ["Escape", "MouseLeft", "MouseRight", "Enter"];

/// Whether `key` can open the menu or drive a module.
pub fn allowed_key(key: &str) -> bool {
    !key.is_empty() && key.len() <= mod_api::MAX_CONTROL_KEY_BYTES && !REFUSED_KEYS.contains(&key)
}

/// One module's state. Every option is a number: a toggle is 0 or 1, a colour its index.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slot {
    pub on: bool,
    pub place: [f32; 2],
    pub values: [f32; MAX_CHOICES],
}

#[derive(Clone, Debug, PartialEq)]
pub struct Profile {
    pub name: String,
    pub modules: [Slot; MODULES.len()],
    /// The key of each module in [`KEYED`].
    pub keys: [String; KEYED.len()],
}

#[derive(Clone, Debug, PartialEq)]
pub struct Store {
    pub open_key: String,
    /// Whether the world behind the menu is blurred.
    pub blur: bool,
    /// Whether HUD key names follow a French keyboard.
    pub azerty: bool,
    pub profile: usize,
    /// At least one and at most [`MAX_PROFILES`].
    pub profiles: Vec<Profile>,
    pub waypoints: Vec<Waypoint>,
}

/// A place the player marked.
#[derive(Clone, Debug, PartialEq)]
pub struct Waypoint {
    pub name: String,
    pub color: usize,
    pub dimension: i32,
    pub block: [i32; 3],
}

/// `name` as the store can hold it; none when nothing is left of it.
fn admitted_name(name: &str) -> Option<String> {
    let name: String = name
        .trim()
        .chars()
        .filter(|character| !character.is_control())
        .take(MAX_NAME)
        .collect();
    (!name.is_empty()).then_some(name)
}

fn default_value(choice: &Choice) -> f32 {
    match choice.kind {
        Kind::Toggle(on) => f32::from(u8::from(on)),
        Kind::Slider { value, .. } => value,
        Kind::Color(index) => index as f32,
        Kind::Key(_) => 0.0,
    }
}

/// `value` as `choice` can hold it; none when it cannot.
fn admitted(choice: &Choice, value: f32) -> Option<f32> {
    if !value.is_finite() {
        return None;
    }
    match choice.kind {
        Kind::Toggle(_) => Some(f32::from(u8::from(value != 0.0))),
        Kind::Slider { min, max, .. } => Some(value.clamp(min, max)),
        Kind::Color(_) => Some(value.rem_euclid(COLORS.len() as f32).floor()),
        Kind::Key(_) => None,
    }
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            name: PROFILES[0].into(),
            modules: std::array::from_fn(Slot::of),
            keys: KEYED.map(|module| {
                MODULES[module]
                    .choices
                    .iter()
                    .find_map(|choice| match choice.kind {
                        Kind::Key(key) => Some(key.to_owned()),
                        _ => None,
                    })
                    .unwrap_or_default()
            }),
        }
    }
}

/// Where `module`'s key is in a profile; the first when it has none.
fn keyed(module: usize) -> usize {
    KEYED
        .iter()
        .position(|keyed| *keyed == module)
        .unwrap_or_default()
}

impl Profile {
    pub fn key(&self, module: usize) -> &String {
        &self.keys[keyed(module)]
    }

    pub fn key_mut(&mut self, module: usize) -> &mut String {
        &mut self.keys[keyed(module)]
    }
}

impl Slot {
    /// `module` as a new player has it.
    fn of(module: usize) -> Self {
        let mut slot = Self {
            on: MODULES[module].on,
            place: MODULES[module].hud.map_or([0.0; 2], |hud| hud.place),
            values: [0.0; MAX_CHOICES],
        };
        slot.reset_values(module);
        slot
    }

    pub fn reset_values(&mut self, module: usize) {
        for (value, choice) in self.values.iter_mut().zip(MODULES[module].choices) {
            *value = default_value(choice);
        }
    }

    pub fn flag(&self, choice: usize) -> bool {
        self.values[choice] != 0.0
    }

    pub fn color(&self, choice: usize) -> [u8; 3] {
        COLORS[(self.values[choice] as usize).min(COLORS.len() - 1)]
    }

    /// Changes one option; false when it stays as it was.
    pub fn set(&mut self, module: usize, choice: usize, value: f32) -> bool {
        let Some(value) = MODULES[module]
            .choices
            .get(choice)
            .and_then(|choice| admitted(choice, value))
        else {
            return false;
        };
        std::mem::replace(&mut self.values[choice], value) != value
    }
}

/// The scale option every HUD module has.
pub fn size_choice(module: usize) -> usize {
    MODULES[module]
        .choices
        .iter()
        .position(|choice| choice.id == "size")
        .unwrap_or_default()
}

impl Default for Store {
    fn default() -> Self {
        Self {
            open_key: DEFAULT_OPEN_KEY.into(),
            blur: true,
            azerty: true,
            profile: 0,
            profiles: PROFILES
                .iter()
                .map(|name| Profile {
                    name: (*name).into(),
                    ..Profile::default()
                })
                .collect(),
            waypoints: Vec::new(),
        }
    }
}

impl Store {
    pub fn current(&self) -> &Profile {
        &self.profiles[self.profile]
    }

    pub fn current_mut(&mut self) -> &mut Profile {
        &mut self.profiles[self.profile]
    }

    /// Adds a copy of the current profile and selects it.
    pub fn add_profile(&mut self) -> bool {
        if self.profiles.len() >= MAX_PROFILES {
            return false;
        }
        let profile = Profile {
            name: format!("Profil {}", self.profiles.len() + 1),
            ..self.current().clone()
        };
        self.profile = self.profiles.len();
        self.profiles.push(profile);
        true
    }

    /// Removes the current profile, unless it is the last one.
    pub fn remove_profile(&mut self) -> bool {
        if self.profiles.len() < 2 {
            return false;
        }
        self.profiles.remove(self.profile);
        self.profile = self.profile.min(self.profiles.len() - 1);
        true
    }

    pub fn rename_profile(&mut self, name: &str) -> bool {
        admitted_name(name).is_some_and(|name| {
            std::mem::replace(&mut self.current_mut().name, name.clone()) != name
        })
    }

    pub fn add_waypoint(&mut self, dimension: i32, block: [i32; 3]) -> bool {
        if self.waypoints.len() >= MAX_WAYPOINTS {
            return false;
        }
        let index = self.waypoints.len();
        self.waypoints.push(Waypoint {
            name: format!("Repère {}", index + 1),
            // The first colour is white, which snow and the player's arrow also are.
            color: 1 + index % (COLORS.len() - 2),
            dimension,
            block,
        });
        true
    }

    pub fn rename_waypoint(&mut self, index: usize, name: &str) -> bool {
        match (self.waypoints.get_mut(index), admitted_name(name)) {
            (Some(waypoint), Some(name)) => {
                std::mem::replace(&mut waypoint.name, name.clone()) != name
            }
            _ => false,
        }
    }

    pub fn slot(&self, module: usize) -> &Slot {
        &self.current().modules[module]
    }

    pub fn slot_mut(&mut self, module: usize) -> &mut Slot {
        &mut self.current_mut().modules[module]
    }

    pub fn scale(&self, module: usize) -> f32 {
        self.slot(module).values[size_choice(module)] / 100.0
    }

    /// Reads the saved file; anything missing or invalid keeps its default.
    pub fn parse(json: &str) -> Self {
        let saved: Value = serde_json::from_str(json).unwrap_or_default();
        let mut store = Self::default();
        if let Some(key) = saved["open"].as_str().filter(|key| allowed_key(key)) {
            store.open_key = key.into();
        }
        if let Some(blur) = saved["blur"].as_bool() {
            store.blur = blur;
        }
        if let Some(azerty) = saved["azerty"].as_bool() {
            store.azerty = azerty;
        }
        if let Some(count) = saved["profiles"].as_array().map(Vec::len) {
            store
                .profiles
                .resize_with(count.clamp(1, MAX_PROFILES), Profile::default);
        }
        if let Some(profile) = saved["profile"].as_u64() {
            store.profile = (profile as usize).min(store.profiles.len() - 1);
        }
        for saved in saved["marks"].as_array().into_iter().flatten() {
            let block = [0, 1, 2].map(|axis| saved["at"][axis].as_i64());
            if store.waypoints.len() < MAX_WAYPOINTS
                && let Some(name) = saved["name"].as_str().and_then(admitted_name)
                && let [Some(x), Some(y), Some(z)] = block
            {
                store.waypoints.push(Waypoint {
                    name,
                    color: saved["color"].as_u64().unwrap_or(0) as usize % COLORS.len(),
                    dimension: saved["dimension"].as_i64().unwrap_or(0) as i32,
                    block: [x, y, z].map(|axis| axis as i32),
                });
            }
        }
        for (profile, saved) in store
            .profiles
            .iter_mut()
            .zip(saved["profiles"].as_array().into_iter().flatten())
        {
            if let Some(name) = saved["name"].as_str().and_then(admitted_name) {
                profile.name = name;
            }
            for (slot, module) in profile.keys.iter_mut().zip(KEYED) {
                let name = format!("{}_key", MODULES[module].id);
                if let Some(key) = saved[name].as_str().filter(|key| allowed_key(key)) {
                    *slot = key.into();
                }
            }
            for (index, (slot, module)) in profile.modules.iter_mut().zip(&MODULES).enumerate() {
                // On, the two places, then the options in order; see `Profile::write`.
                let Some([on, x, y, values @ ..]) = saved[module.id].as_array().map(Vec::as_slice)
                else {
                    continue;
                };
                slot.on = on.as_f64() == Some(1.0);
                for (place, saved) in slot.place.iter_mut().zip([x, y]) {
                    if let Some(saved) = saved.as_f64() {
                        *place = (saved as f32).clamp(0.0, 1.0);
                    }
                }
                for (choice, saved) in values.iter().enumerate().take(module.choices.len()) {
                    if let Some(value) = saved.as_f64() {
                        slot.set(index, choice, value as f32);
                    }
                }
            }
        }
        store
    }

    /// Written piece by piece: building a JSON tree of every profile would take most of a frame.
    pub fn to_json(&self) -> String {
        let mut out = String::with_capacity(8192);
        out.push_str("{\"open\":");
        quoted(&mut out, &self.open_key);
        flag(&mut out, ",\"blur\":", self.blur);
        flag(&mut out, ",\"azerty\":", self.azerty);
        out.push_str(",\"profile\":");
        number(&mut out, self.profile as f32);
        for (index, profile) in self.profiles.iter().enumerate() {
            out.push_str(if index == 0 {
                ",\"profiles\":[{\"name\":"
            } else {
                ",{\"name\":"
            });
            profile.write(&mut out);
        }
        out.push_str("],\"marks\":[");
        for (index, mark) in self.waypoints.iter().enumerate() {
            out.push_str(if index == 0 {
                "{\"name\":"
            } else {
                ",{\"name\":"
            });
            quoted(&mut out, &mark.name);
            let (color, dimension, [x, y, z]) = (mark.color, mark.dimension, mark.block);
            let _ = write!(
                out,
                ",\"color\":{color},\"dimension\":{dimension},\"at\":[{x},{y},{z}]}}"
            );
        }
        out.push_str("]}");
        out
    }
}

fn flag(out: &mut String, name: &str, on: bool) {
    out.push_str(name);
    out.push_str(if on { "true" } else { "false" });
}

impl Profile {
    /// Everything after `"name":`, with the closing brace. A module is a list of numbers,
    /// which reads several times faster than named ones; new options go last.
    fn write(&self, out: &mut String) {
        quoted(out, &self.name);
        for (key, module) in self.keys.iter().zip(KEYED) {
            out.push_str(",\"");
            out.push_str(MODULES[module].id);
            out.push_str("_key\":");
            quoted(out, key);
        }
        for (slot, module) in self.modules.iter().zip(&MODULES) {
            out.push_str(",\"");
            out.push_str(module.id);
            out.push_str(if slot.on { "\":[1" } else { "\":[0" });
            for place in slot.place {
                // Ten-thousandths, enough to put a module back on the same pixel.
                let _ = write!(out, ",{}e-4", (place * 10_000.0).round() as i32);
            }
            for (_, value) in module.choices.iter().zip(slot.values) {
                out.push(',');
                number(out, value);
            }
            out.push(']');
        }
        out.push('}');
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::{MINIMAP, REACH, ZOOM, minimap, reach};

    #[test]
    fn choices_survive_a_save_and_stay_per_profile() {
        let mut store = Store {
            profile: 1,
            open_key: "KeyM".into(),
            ..Store::default()
        };
        store.slot_mut(MINIMAP).on = true;
        store.slot_mut(MINIMAP).place = [0.25, 0.75];
        assert!(store.slot_mut(MINIMAP).set(MINIMAP, minimap::ZOOM, 3.0));
        assert!(!store.slot_mut(MINIMAP).set(MINIMAP, minimap::ZOOM, 3.0));
        *store.current_mut().key_mut(ZOOM) = "KeyG".into();
        let json = store.to_json();
        assert!(json.len() <= mod_api::MAX_SETTINGS_BYTES);
        assert_eq!(Store::parse(&json), store);
        store.profile = 0;
        assert!(!store.slot(MINIMAP).on);
    }

    #[test]
    fn invalid_settings_fall_back_to_defaults() {
        for json in [
            "",
            "nope",
            "[]",
            r#"{"open":"Escape","marks":[3,{"name":" "}]}"#,
        ] {
            assert_eq!(Store::parse(json), Store::default(), "{json}");
        }
        let store =
            Store::parse(r#"{"profile":9,"profiles":[{},{},{"reach":[1,7,0,1,1,1,99,900]}]}"#);
        assert_eq!((store.profile, store.profiles.len()), (2, 3));
        let slot = store.slot(REACH);
        assert_eq!((slot.place[0], slot.values[reach::SECONDS]), (1.0, 10.0));
        slot.color(reach::COLOR);
    }

    #[test]
    fn profiles_and_waypoints_stay_within_their_limits_and_survive_a_save() {
        let mut store = Store::default();
        store.slot_mut(REACH).on = true;
        for (slot, module) in store.current_mut().modules.iter_mut().zip(&MODULES) {
            if module.hud.is_some() {
                slot.place = [0.1234, 0.9876];
            }
        }
        while store.add_profile() {}
        while store.add_waypoint(-1, [i32::MIN, 64, i32::MAX]) {}
        assert_eq!(
            (store.profiles.len(), store.waypoints.len()),
            (MAX_PROFILES, MAX_WAYPOINTS)
        );
        assert!(store.slot(REACH).on, "a new profile copies the current one");
        assert!(store.rename_profile(&"é".repeat(MAX_NAME + 5)));
        assert!(store.rename_waypoint(2, " Base "));
        assert!(!store.rename_waypoint(2, "  "));
        assert_eq!(store.waypoints[2].name, "Base");
        let json = store.to_json();
        assert!(json.len() <= mod_api::MAX_SETTINGS_BYTES);
        assert_eq!(Store::parse(&json), store);
        while store.remove_profile() {}
        assert_eq!((store.profiles.len(), store.profile), (1, 0));
        assert_eq!(Store::parse(&store.to_json()), store);
    }

    #[test]
    fn every_module_fits_the_stored_options() {
        for (index, module) in MODULES.iter().enumerate() {
            assert!(module.choices.len() <= MAX_CHOICES, "{}", module.name);
            if module.hud.is_some() {
                assert_eq!(module.choices[size_choice(index)].id, "size");
            }
        }
    }
}
