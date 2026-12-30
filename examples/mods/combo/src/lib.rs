//! A looping combo macro that one configurable key starts and stops.
//!
//! F7 opens the setup: the next key pressed becomes the combo key, the up and down arrows set how
//! far the view comes back up, and the left and right arrows set the speed. Enter switches the up
//! and down arrows to how long the combo mines.

mod sequence;

use mod_api::bindings::{
    Guest,
    cinnabar::extension::{automation, gameplay, hud, input, player_state, settings, terrain},
};
use sequence::{Combo, Seen, Trapdoor, Tuning};
use std::cell::RefCell;

const SETUP_KEY: &str = "F7";
/// Switches what the up and down arrows set.
const SWITCH_KEY: &str = "Enter";
const ARROWS: [&str; 4] = ["ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight"];
/// Keys the combo itself or the pause menu needs.
const REFUSED_KEYS: [&str; 3] = ["MouseLeft", "MouseRight", "Escape"];
/// How long a message stays, in seconds.
const MESSAGE_SECONDS: f32 = 8.0;
/// Chat messages read a frame, the host's most.
const CHAT_MESSAGES: u32 = 4;

/// The player's saved choices.
#[derive(Clone, Debug, PartialEq)]
struct Options {
    key: String,
    /// Degrees the view comes back up before the last jump.
    up: f32,
    /// Percent of the macro's own speed.
    speed: f32,
    /// Milliseconds the mining click is held, whatever the speed.
    mining: f32,
}

impl Default for Options {
    /// The macro's F key, its 300 mouse counts at the sensitivity it was written for, its
    /// click, and twice its pace.
    fn default() -> Self {
        Self {
            key: "KeyF".into(),
            up: 17.0,
            speed: 200.0,
            mining: 250.0,
        }
    }
}

impl Options {
    /// Reads the saved file; anything missing or invalid keeps its default.
    fn parse(json: &str) -> Self {
        let saved: serde_json::Value = serde_json::from_str(json).unwrap_or_default();
        let number = |name: &str, default: f32, [low, high]: [f32; 2]| {
            saved[name]
                .as_f64()
                .map_or(default, |value| (value as f32).clamp(low, high))
        };
        let defaults = Self::default();
        Self {
            key: saved["key"]
                .as_str()
                .filter(|key| allowed(key) && key.len() <= mod_api::MAX_CONTROL_KEY_BYTES)
                .map_or(defaults.key, Into::into),
            up: number("up", defaults.up, UP_RANGE),
            speed: number("speed", defaults.speed, SPEED_RANGE),
            mining: number("mining", defaults.mining, MINING_RANGE),
        }
    }

    fn to_json(&self) -> String {
        serde_json::json!({"key": self.key, "up": self.up, "speed": self.speed, "mining": self.mining})
            .to_string()
    }

    /// Applies one arrow key and reports whether it was one. `mining` makes up and down set the
    /// mining time.
    fn adjust(&mut self, key: &str, mining: bool) -> bool {
        let (value, step, [low, high]) = match key {
            "ArrowUp" if mining => (&mut self.mining, 50.0, MINING_RANGE),
            "ArrowDown" if mining => (&mut self.mining, -50.0, MINING_RANGE),
            "ArrowUp" => (&mut self.up, 1.0, UP_RANGE),
            "ArrowDown" => (&mut self.up, -1.0, UP_RANGE),
            "ArrowRight" => (&mut self.speed, 5.0, SPEED_RANGE),
            "ArrowLeft" => (&mut self.speed, -5.0, SPEED_RANGE),
            _ => return false,
        };
        *value = (*value + step).clamp(low, high);
        true
    }
}

const UP_RANGE: [f32; 2] = [0.0, 180.0];
const SPEED_RANGE: [f32; 2] = [50.0, 200.0];
const MINING_RANGE: [f32; 2] = [50.0, 3_000.0];

/// Whether `key` can start the combo.
fn allowed(key: &str) -> bool {
    !key.is_empty()
        && ![SETUP_KEY, SWITCH_KEY].contains(&key)
        && !REFUSED_KEYS.contains(&key)
        && !ARROWS.contains(&key)
}

/// A key name as players know it.
fn shown(key: &str) -> &str {
    key.strip_prefix("Key")
        .or_else(|| key.strip_prefix("Digit"))
        .unwrap_or(key)
}

#[derive(Default)]
struct State {
    options: Options,
    setup: bool,
    /// Whether the setup's up and down arrows set the mining time.
    mining: bool,
    combo: Option<Combo>,
    /// Sequence of the last chat message read.
    chat: u64,
    /// Seconds the current message still shows.
    message: f32,
}

impl State {
    /// Handles this frame's key presses; returns whether the options or the setup changed.
    fn press(&mut self, keys: &[String]) -> bool {
        let mut changed = false;
        for key in keys {
            if key == SETUP_KEY {
                self.setup = !self.setup;
                self.mining = false;
                self.combo = None;
                changed = true;
            } else if self.setup {
                if key == SWITCH_KEY {
                    self.mining = !self.mining;
                    changed = true;
                } else if self.options.adjust(key, self.mining) {
                    changed = true;
                } else if allowed(key) {
                    self.options.key.clone_from(key);
                    self.setup = false;
                    changed = true;
                }
            } else if *key == self.options.key {
                self.combo = match self.combo {
                    Some(_) => None,
                    None => Some(Combo::default()),
                };
            }
        }
        changed
    }

    fn label(&self) -> String {
        let key = shown(&self.options.key);
        if self.setup {
            let seconds = self.options.mining / 1_000.0;
            let (vertical, other) = if self.mining {
                (format!("casse {seconds:.2} s"), "vue")
            } else {
                (format!("vue {}°", self.options.up), "temps de casse")
            };
            format!(
                "Combo : appuie sur la touche voulue ({key}) | haut/bas : {vertical} | Entrée : régler {other} | gauche/droite : vitesse {}% | F7 : fermer",
                self.options.speed
            )
        } else if self.combo.is_some() {
            format!("Combo ON ({key} : stop)")
        } else {
            format!("Combo : {key} = lancer, F7 = changer la touche")
        }
    }

    /// Reserves the mod's keys, so the game does not act on them as well.
    fn reserve(&self) {
        let mut keys = vec![SETUP_KEY.to_owned(), self.options.key.clone()];
        if self.setup {
            keys.push(SWITCH_KEY.to_owned());
            keys.extend(ARROWS.map(String::from));
        }
        let _ = input::reserve_keys(&keys);
    }

    fn show(&mut self) {
        self.message = MESSAGE_SECONDS;
        let _ = hud::set_label(&self.label());
    }

    /// Sends the running combo's inputs for this frame. A refused input stops it.
    fn run(&mut self, seconds: f32) {
        let Some(combo) = &mut self.combo else { return };
        let mut seen = look(combo.counts_items(), combo.climbs_from());
        for message in player_state::read_chat(self.chat, CHAT_MESSAGES).unwrap_or_default() {
            self.chat = message.sequence;
            seen.sold |= announces_sale(&message.text);
        }
        let (held, turn) = combo.frame(
            seconds * 1_000.0,
            seen,
            Tuning {
                speed: self.options.speed / 100.0,
                up_degrees: self.options.up,
                mining_ms: self.options.mining,
            },
        );
        let sent = automation::set_held_input(Some(automation::HeldInput {
            attack: held.attack,
            item_use: held.item_use,
            hotbar_slot: held.slot,
        }))
        .and_then(|()| {
            gameplay::set_movement_input(Some(gameplay::MovementOverride {
                right: None,
                forward: None,
                jump: held.jump,
                sneak: held.sneak,
                sprint: false,
            }))
        })
        // Games up to 0.4.5 forget a synthesized hold after one frame, so mining is also asked for.
        .and_then(|()| gameplay::set_block_mining(held.attack))
        .and_then(|()| gameplay::rotate(0.0, turn));
        let lost = combo.lost_block();
        if lost || sent.is_err() {
            self.combo = None;
            let _ = automation::set_held_input(None);
            let _ = gameplay::set_movement_input(None);
            let _ = gameplay::set_block_mining(false);
            self.message = MESSAGE_SECONDS;
            let _ = hud::set_label(&match sent {
                Err(error) => format!("Combo : permission manquante ({error})"),
                Ok(()) => "Combo STOP : le coffre n'est pas revenu en case 1".into(),
            });
        }
    }
}

/// Whether a chat line tells the player that their items were sold.
fn announces_sale(text: &str) -> bool {
    let mut plain = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(char) = chars.next() {
        if char == '§' {
            chars.next();
        } else {
            plain.extend(char.to_lowercase());
        }
    }
    // Another player's line starts with their name.
    let line = plain.trim_start_matches(|char: char| !char.is_alphanumeric());
    ["vous avez vendu", "you sold", "you have sold"]
        .iter()
        .any(|sale| line.starts_with(sale))
}

/// Reads what the game did with the last inputs. Anything it cannot tell stays unknown.
fn look(count: bool, climb: Option<f32>) -> Seen {
    let slot = player_state::read_selected_slot()
        .ok()
        .flatten()
        .map(|selected| selected.slot);
    let position = player_state::read_world()
        .ok()
        .flatten()
        .map(|world| world.position);
    let target = gameplay::read_block_target().ok().flatten();
    let trapdoors = climb
        .zip(position)
        .and_then(|(ground, (x, _, z))| read_trapdoors([x, ground, z], target));
    Seen {
        on_ground: gameplay::read_movement()
            .ok()
            .flatten()
            .map(|motion| motion.on_ground),
        feet: position.map(|position| position.1),
        slot,
        count: slot.filter(|_| count).and_then(held_count),
        stock: count.then(first_slot).flatten(),
        target: target.map(|block| block.y),
        aimed: target.map(|at| [at.x, at.y, at.z].map(|axis| axis.floor() as i32)),
        trapdoors,
        sold: false,
    }
}

/// Reads `height` cells upwards from one cell.
fn read_column([x, y, z]: [i32; 3], height: i32) -> Option<terrain::Region> {
    let query = terrain::RegionQuery {
        min: terrain::Position { x, y, z },
        max: terrain::Position {
            x: x + 1,
            y: y + height,
            z: z + 1,
        },
        geometry: terrain::Geometry::empty(),
    };
    match terrain::read_region(query, None).ok()? {
        terrain::ReadResult::Changed(region) => Some(region),
        _ => None,
    }
}

/// Reads the trapdoors in the column of `foot`, from the block it stands in upwards.
fn read_trapdoors(
    foot: [f32; 3],
    target: Option<gameplay::Vector3>,
) -> Option<[Option<Trapdoor>; 4]> {
    const HEIGHT: i32 = 7;
    let [x, y, z] = foot.map(|axis| axis.floor() as i32);
    let region = read_column([x, y, z], HEIGHT)?;
    let mut found = [None; 4];
    let trapdoors = (0..HEIGHT).filter_map(|up| {
        let state = region
            .palette
            .get(usize::from(*region.states.get(up as usize)?))?;
        state.identifier.as_ref()?.ends_with("trapdoor").then(|| {
            let bottom = (y + up) as f32;
            let on = |target: f32, cell: i32| target.floor() as i32 == cell;
            Trapdoor {
                y: bottom,
                open: is_open(state.canonical_state.as_deref().unwrap_or_default()),
                aimed: target.is_some_and(|at| on(at.x, x) && on(at.y, y + up) && on(at.z, z)),
            }
        })
    });
    for (slot, trapdoor) in found.iter_mut().zip(trapdoors) {
        *slot = Some(trapdoor);
    }
    Some(found)
}

/// Whether a block state's text sets its open property.
fn is_open(state: &str) -> bool {
    state.split_once("open_bit").is_some_and(|(_, value)| {
        // A typed value nests its type and value in braces.
        let value = value.trim_start_matches(['"', ':', '=', ' ']);
        let end = if value.starts_with('{') {
            value.find('}')
        } else {
            value.find([',', '}', ']'])
        };
        value
            .get(..end.unwrap_or(value.len()))
            .is_some_and(|value| value.contains('1') || value.contains("true"))
    })
}

/// The size of the held stack when a use should shrink it. A tool or a single item such as a
/// bucket may stay, so its use is not checked.
fn held_count(slot: u8) -> Option<u16> {
    let equipment = player_state::read_equipment().ok().flatten()?;
    let item = equipment.inventory.get(usize::from(slot))?.item.as_ref()?;
    (item.max_durability.is_none() && (item.block || item.count > 1)).then_some(item.count)
}

/// Items in the first hotbar slot, none being zero.
fn first_slot() -> Option<u16> {
    let equipment = player_state::read_equipment().ok().flatten()?;
    let slot = equipment.inventory.first()?;
    Some(slot.item.as_ref().map_or(0, |item| item.count))
}

thread_local! { static STATE: RefCell<State> = RefCell::default(); }

struct ComboMod;

impl Guest for ComboMod {
    fn init() {
        STATE.with_borrow_mut(|state| {
            state.options = Options::parse(&settings::load().unwrap_or_default());
            state.reserve();
            state.show();
        });
    }

    /// Inputs are renewed every frame, so stopping releases everything at once.
    fn frame() {
        let Ok(controls) = input::read_controls() else {
            return;
        };
        STATE.with_borrow_mut(|state| {
            if !(controls.focused && controls.gameplay) {
                // A menu, the chat or another window stops the combo and the setup.
                if state.setup || state.combo.is_some() {
                    state.setup = false;
                    state.combo = None;
                    state.reserve();
                    state.show();
                }
                return;
            }
            let running = state.combo.is_some();
            if state.press(&controls.keys_pressed) {
                let _ = settings::save(&state.options.to_json());
                state.reserve();
                state.show();
            } else if running != state.combo.is_some() {
                state.show();
            }
            if !state.setup && state.combo.is_none() && state.message > 0.0 {
                state.message -= controls.seconds;
                if state.message <= 0.0 {
                    let _ = hud::set_label("");
                }
            }
            state.run(controls.seconds);
        });
    }
}

mod_api::bindings::export!(ComboMod with_types_in mod_api::bindings);

#[cfg(test)]
mod tests {
    use super::*;

    fn press(state: &mut State, key: &str) -> bool {
        state.press(&[key.to_owned()])
    }

    #[test]
    fn the_chosen_key_starts_and_stops_the_combo() {
        let mut state = State::default();
        press(&mut state, "KeyF");
        assert!(state.combo.is_some());
        press(&mut state, "KeyG");
        assert!(state.combo.is_some(), "other keys do nothing");
        press(&mut state, "KeyF");
        assert!(state.combo.is_none());
    }

    #[test]
    fn setup_takes_the_next_key_and_stops_a_running_combo() {
        let mut state = State::default();
        press(&mut state, "KeyF");
        assert!(press(&mut state, SETUP_KEY));
        assert!(state.setup && state.combo.is_none());
        assert!(!press(&mut state, "MouseLeft"));
        assert!(press(&mut state, "ArrowUp") && state.setup);
        assert_eq!(state.options.up, 18.0);
        assert!(press(&mut state, SWITCH_KEY) && state.setup);
        press(&mut state, "ArrowUp");
        assert_eq!((state.options.up, state.options.mining), (18.0, 300.0));
        assert!(press(&mut state, "MouseMiddle"));
        assert!(!state.setup && state.combo.is_none());
        press(&mut state, "KeyF");
        assert!(state.combo.is_none(), "the old key is free again");
        press(&mut state, "MouseMiddle");
        assert!(state.combo.is_some());
        assert_eq!(Options::parse(&state.options.to_json()), state.options);
    }

    #[test]
    fn invalid_settings_fall_back_to_defaults() {
        for json in ["", "nope", "[]", r#"{"key":"F7"}"#, r#"{"key":3,"up":"x"}"#] {
            assert_eq!(Options::parse(json), Options::default(), "{json}");
        }
        assert_eq!(Options::parse(r#"{"speed":9000}"#).speed, 200.0);
        // Files saved before the mining time existed keep the player's other choices.
        let older = Options::parse(r#"{"key":"KeyG","speed":100.0,"up":20.0}"#);
        assert_eq!((older.up, older.mining), (20.0, 250.0));
    }

    #[test]
    fn open_trapdoors_are_told_from_closed_ones() {
        for state in [
            r#"minecraft:trapdoor["direction"=0,"open_bit"=true]"#,
            r#"{"open_bit":1,"direction":0}"#,
            r#"{"open_bit":{"type":"byte","value":1},"direction":{"type":"int","value":0}}"#,
        ] {
            assert!(is_open(state), "{state}");
        }
        assert!(!is_open(
            r#"["direction"=1,"open_bit"=false,"upside_down_bit"=true]"#
        ));
        assert!(!is_open(
            r#"{"open_bit":{"type":"byte","value":0},"direction":{"type":"int","value":1}}"#
        ));
        assert!(!is_open("minecraft:stone"));
    }

    #[test]
    fn only_the_servers_own_line_announces_a_sale() {
        for line in [
            "§a» Vous avez vendu 415 items pour 2,871.80$",
            "» §l§aVous §ravez vendu §e1 item",
            "You sold 3 items",
        ] {
            assert!(announces_sale(line), "{line}");
        }
        for line in ["", "§", "jaya : vous avez vendu", "Le coffre est vide"] {
            assert!(!announces_sale(line), "{line}");
        }
    }

    #[test]
    fn labels_fit_the_host_limit() {
        const HOST_LABEL_BYTES: usize = 256;
        for (setup, mining) in [(false, false), (true, false), (true, true)] {
            let state = State {
                setup,
                mining,
                ..State::default()
            };
            assert!(state.label().len() <= HOST_LABEL_BYTES);
        }
    }
}
