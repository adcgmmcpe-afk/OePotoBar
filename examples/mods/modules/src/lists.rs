//! Armor Status and Potion Effects: rows of the game's own picture and a text.

use crate::{
    layer::Layer,
    registry::{
        ARMOR, ARMOR_ROWS, LIST_ROW, LIST_STEP, MODULES, POTION_ROWS, POTIONS, armor, potions,
    },
    store::Store,
    text,
};
use mod_api::bindings::cinnabar::extension::{
    facts,
    hud::{self, VanillaElement},
    player_state::{self, Effect, Equipment, Item, Slot},
};
use std::collections::BTreeMap;

const POLL_SECONDS: f32 = 0.25;
const GREEN: [u8; 3] = [120, 226, 120];
const ORANGE: [u8; 3] = [240, 190, 80];
const RED: [u8; 3] = [240, 90, 80];
/// Room for the icon left of a row's text and free space right of it.
const TEXT_AT: f32 = 22.0;
const TEXT_END: f32 = 6.0;

/// What a row shows left of its text.
#[derive(Clone, Debug, PartialEq)]
enum Picture {
    /// The item's picture, by identifier.
    Item(String),
    /// The effect's icon as JSON-UI names it.
    Effect(String),
    /// A flask in the effect's colour, for the few the game has no icon for.
    Flask([u8; 3]),
}

impl Picture {
    fn write(&self, layer: &mut Layer, name: &str, index: usize) {
        let patch = &mut layer.patch;
        let mut flask = |shown| patch.flag(&format!("#{name}_flask_{index}"), shown);
        match self {
            Self::Item(identifier) => patch.item(&format!("#{name}_item_{index}"), identifier),
            Self::Effect(texture) => {
                flask(false);
                patch.text(&format!("#{name}_image_{index}"), texture);
            }
            Self::Flask(color) => {
                flask(true);
                patch.text(&format!("#{name}_image_{index}"), "");
                patch.color(&format!("#{name}_icon_{index}"), *color);
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Row {
    text: String,
    picture: Picture,
    ink: [u8; 3],
}

/// Rows as last drawn.
#[derive(Default)]
struct List(Vec<Row>);

impl List {
    /// Draws `rows` in `module`'s control when they changed or `fresh` asks for all of them.
    fn draw(
        &mut self,
        store: &Store,
        layer: &mut Layer,
        (module, least): (usize, f32),
        rows: Vec<Row>,
        fresh: bool,
    ) {
        layer.show(store, module, !rows.is_empty());
        if self.0 == rows && !fresh {
            return;
        }
        let Some(hud) = MODULES[module].hud else {
            return;
        };
        let name = hud.control;
        for index in 0..rows.len().max(self.0.len()) {
            let (old, row) = (self.0.get(index), rows.get(index));
            if old.is_some() != row.is_some() || fresh {
                layer.patch.flag(&format!("#{name}_{index}"), row.is_some());
            }
            let Some(row) = row else { continue };
            if fresh || old.is_none_or(|old| old.text != row.text) {
                layer
                    .patch
                    .text(&format!("#{name}_text_{index}"), &row.text);
            }
            if fresh || old.is_none_or(|old| old.picture != row.picture) {
                row.picture.write(layer, name, index);
            }
            if fresh || old.is_none_or(|old| old.ink != row.ink) {
                layer.patch.color(&format!("#{name}_ink_{index}"), row.ink);
            }
        }
        if !rows.is_empty() {
            let width = rows
                .iter()
                .map(|row| (TEXT_AT + text::width(&row.text, 17.0) + TEXT_END).ceil())
                .fold(least, f32::max);
            let height = (rows.len() - 1) as f32 * LIST_STEP + LIST_ROW;
            layer.resize(store, module, [width, height]);
        }
        self.0 = rows;
    }
}

fn wear(item: &Item, percent: bool) -> Option<Row> {
    let most = item.max_durability.filter(|most| *most > 0)?;
    let left = most.saturating_sub(item.damage.unwrap_or(0));
    let share = left as f32 / most as f32;
    Some(Row {
        text: if percent {
            format!("{} %", (share * 100.0).ceil())
        } else {
            left.to_string()
        },
        picture: Picture::Item(item.identifier.clone()?),
        ink: match share {
            share if share > 0.5 => GREEN,
            share if share > 0.2 => ORANGE,
            _ => RED,
        },
    })
}

fn armor_rows(equipment: &Equipment, percent: bool, hand: bool) -> Vec<Row> {
    let held = equipment
        .selected_slot
        .and_then(|slot| equipment.inventory.get(usize::from(slot)))
        .filter(|_| hand);
    let item = |slot: &Slot| slot.item.as_ref().and_then(|item| wear(item, percent));
    let mut rows: Vec<Row> = equipment
        .armor
        .iter()
        .chain(held)
        .filter_map(item)
        .collect();
    rows.truncate(ARMOR_ROWS);
    rows
}

/// An effect's name and colour by its id.
fn effect(id: i32) -> (&'static str, [u8; 3]) {
    match id {
        1 => ("Vitesse", [124, 200, 255]),
        2 => ("Lenteur", [139, 175, 224]),
        3 => ("Célérité", [217, 192, 67]),
        4 => ("Fatigue", [120, 110, 60]),
        5 => ("Force", [232, 92, 84]),
        6 => ("Soin instantané", [248, 36, 35]),
        7 => ("Dégâts instantanés", [169, 101, 106]),
        8 => ("Saut amélioré", [120, 240, 110]),
        9 => ("Nausée", [130, 80, 120]),
        10 => ("Régénération", [230, 110, 190]),
        11 => ("Résistance", [145, 130, 200]),
        12 => ("Résistance au feu", [255, 153, 0]),
        13 => ("Respiration aquatique", [152, 218, 192]),
        14 => ("Invisibilité", [220, 224, 230]),
        15 => ("Cécité", [100, 100, 120]),
        16 => ("Vision nocturne", [194, 255, 102]),
        17 => ("Faim", [130, 150, 90]),
        18 => ("Faiblesse", [130, 140, 130]),
        19 => ("Poison", [135, 190, 70]),
        20 => ("Wither", [115, 97, 86]),
        21 => ("Vie améliorée", [248, 125, 35]),
        22 => ("Absorption", [60, 130, 230]),
        23 => ("Saturation", [248, 70, 60]),
        24 => ("Lévitation", [206, 255, 255]),
        25 => ("Poison mortel", [100, 160, 60]),
        26 => ("Force de conduit", [29, 194, 209]),
        27 => ("Chute lente", [243, 207, 185]),
        28 => ("Mauvais présage", [60, 130, 80]),
        29 => ("Héros du village", [68, 255, 68]),
        30 => ("Obscurité", [90, 90, 130]),
        31 => ("Présage d'épreuve", [22, 166, 166]),
        32 => ("Charge de vent", [189, 201, 255]),
        33 => ("Tissage", [160, 140, 130]),
        34 => ("Suintement", [153, 255, 163]),
        35 => ("Infestation", [140, 155, 140]),
        36 => ("Présage de raid", [222, 64, 88]),
        _ => ("Effet", [200, 204, 212]),
    }
}

/// " II" for the second level; the first has none.
fn level(amplifier: i32) -> String {
    const NUMERALS: [&str; 9] = ["II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X"];
    match usize::try_from(amplifier) {
        Ok(0) | Err(_) => String::new(),
        Ok(index) => NUMERALS.get(index - 1).map_or_else(
            || format!(" {}", index + 1),
            |numeral| format!(" {numeral}"),
        ),
    }
}

fn potion(
    (id, amplifier, ticks): (i32, i32, Option<u64>),
    ink: [u8; 3],
    icons: &mut BTreeMap<i32, String>,
) -> Row {
    let (name, color) = effect(id);
    let texture = icons.entry(id).or_insert_with(|| {
        let facts = facts::read_effect(id).ok().flatten();
        facts.map_or_else(String::new, |facts| facts.texture)
    });
    let left = ticks.map_or("infini".to_owned(), |ticks| {
        let seconds = ticks.div_ceil(20);
        format!("{}:{:02}", seconds / 60, seconds % 60)
    });
    Row {
        text: format!("{name}{}  {left}", level(amplifier)),
        picture: if texture.is_empty() {
            Picture::Flask(color)
        } else {
            Picture::Effect(texture.clone())
        },
        ink,
    }
}

/// What the player wears and is under, followed a few times a second.
#[derive(Default)]
pub struct Lists {
    armor: List,
    potions: List,
    equipment: Option<Equipment>,
    /// The equipment revision last read.
    revision: Option<(u64, u64)>,
    effects: Vec<Effect>,
    /// The texture of each effect seen so far; empty without one.
    icons: BTreeMap<i32, String>,
    wait: f32,
    /// Effects' turn; the two never read in one frame.
    second: bool,
    /// Whether the game's own effect icons are hidden.
    hiding: bool,
}

impl Lists {
    /// Draws both lists, with samples where `sample` says the player is looking at an empty one.
    pub fn frame(
        &mut self,
        seconds: f32,
        active: impl Fn(usize) -> bool,
        sample: impl Fn(usize) -> bool,
        store: &Store,
        layer: &mut Layer,
        fresh: bool,
    ) {
        self.wait -= seconds;
        let (mut worn, mut under) = (fresh, fresh);
        if std::mem::take(&mut self.second) {
            under = true;
            if active(POTIONS) {
                self.effects = player_state::read_effects()
                    .ok()
                    .flatten()
                    .map_or_else(Vec::new, |read| read.effects);
            }
        } else if self.wait <= 0.0 {
            self.wait = POLL_SECONDS;
            self.second = true;
            worn = true;
            if active(ARMOR) {
                self.follow_equipment();
            }
        }
        if worn && active(ARMOR) {
            let slot = store.slot(ARMOR);
            let (percent, hand) = (slot.flag(armor::PERCENT), slot.flag(armor::HAND));
            let mut rows = self
                .equipment
                .as_ref()
                .map_or_else(Vec::new, |equipment| armor_rows(equipment, percent, hand));
            if rows.is_empty() && sample(ARMOR) {
                rows = [
                    ("helmet", 363, GREEN),
                    ("chestplate", 528, GREEN),
                    ("leggings", 495, GREEN),
                    ("boots", 210, ORANGE),
                ]
                .map(|(part, left, ink)| Row {
                    text: left.to_string(),
                    picture: Picture::Item(format!("minecraft:diamond_{part}")),
                    ink,
                })
                .into();
            }
            if fresh {
                layer.patch.flag("#armor_plate", slot.flag(armor::PLATE));
            }
            self.armor.draw(store, layer, (ARMOR, 55.0), rows, fresh);
        }
        if under && active(POTIONS) {
            let slot = store.slot(POTIONS);
            let ink = slot.color(potions::COLOR);
            let mut rows: Vec<Row> = self
                .effects
                .iter()
                .take(POTION_ROWS)
                .map(|read| {
                    let read = (read.effect_id, read.amplifier, read.remaining_ticks);
                    potion(read, ink, &mut self.icons)
                })
                .collect();
            if rows.is_empty() && sample(POTIONS) {
                rows = [(1, 1, Some(1680)), (5, 0, Some(960))]
                    .map(|read| potion(read, ink, &mut self.icons))
                    .into();
            }
            if fresh {
                layer
                    .patch
                    .flag("#potions_plate", slot.flag(potions::PLATE));
            }
            self.potions
                .draw(store, layer, (POTIONS, 92.0), rows, fresh);
        }
    }

    fn follow_equipment(&mut self) {
        let revision = player_state::read_revisions()
            .ok()
            .flatten()
            .map(|revisions| (revisions.session, revisions.equipment));
        if revision.is_none() || revision != self.revision {
            self.equipment = player_state::read_equipment().ok().flatten();
            self.revision = revision;
        }
    }

    /// Hides the game's own effect icons while Potion Effects replaces them.
    pub fn hide_vanilla(&mut self, store: &Store) {
        let slot = store.slot(POTIONS);
        let hide = slot.on && slot.flag(potions::HIDE);
        if hide != self.hiding {
            let elements: &[VanillaElement] = if hide {
                &[VanillaElement::StatusEffects]
            } else {
                &[]
            };
            if hud::set_hidden_elements(elements).is_ok() {
                self.hiding = hide;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(identifier: &str, damage: u32) -> Item {
        Item {
            identifier: Some(identifier.into()),
            network_id: 1,
            metadata: 0,
            count: 1,
            block: false,
            damage: Some(damage),
            max_durability: Some(400),
        }
    }

    #[test]
    fn wear_is_counted_down_and_coloured() {
        let row = wear(&item("minecraft:diamond_helmet", 40), false).unwrap();
        assert_eq!((row.text.as_str(), row.ink), ("360", GREEN));
        assert_eq!(
            row.picture,
            Picture::Item("minecraft:diamond_helmet".into())
        );
        let row = wear(&item("minecraft:iron_boots", 390), true).unwrap();
        assert_eq!((row.text.as_str(), row.ink), ("3 %", RED));
        let mut apple = item("minecraft:apple", 0);
        apple.max_durability = None;
        assert_eq!(wear(&apple, false), None);
    }

    #[test]
    fn effects_read_like_the_games_own_list() {
        let mut icons = BTreeMap::from([
            (1, "textures/ui/speed_effect".into()),
            (5, String::new()),
            (10, String::new()),
        ]);
        let mut row = |id, amplifier, ticks| potion((id, amplifier, ticks), GREEN, &mut icons);
        assert_eq!(
            row(1, 0, None).picture,
            Picture::Effect("textures/ui/speed_effect".into())
        );
        assert_eq!(row(5, 0, None).picture, Picture::Flask([232, 92, 84]));
        let mut text = |id, amplifier, ticks| row(id, amplifier, ticks).text;
        assert_eq!(text(1, 1, Some(1680)), "Vitesse II  1:24");
        assert_eq!(text(5, 0, Some(41)), "Force  0:03");
        assert_eq!(text(10, 20, None), "Régénération 21  infini");
    }
}
