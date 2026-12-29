//! The mod's HUD document: one named control per HUD module, which the menu also previews, and a
//! root that places, scales and outlines each of them.

use super::{BLUE, NONE, WHITE, at, bind, bold, edged, group, icons, plate, shown_if, side, text};
use crate::registry::{
    ARMOR_ROWS, Hud, KEYS, LIST_ROW, LIST_STEP, MAP_LINE, MAP_SIDE, MAX_WAYPOINTS, MODULES,
    POTION_ROWS,
};
use serde_json::{Value, json};

const DARK: super::Color = [0.04, 0.043, 0.055, 0.6];
const RIM: super::Color = [0.05, 0.055, 0.07, 1.0];

/// `node` at the size the mod measured for the control `name`.
fn measured(node: Value, name: &str) -> Value {
    let node = bind(node, &format!("#{name}_width"), "#size_binding_x_absolute");
    bind(node, &format!("#{name}_height"), "#size_binding_y_absolute")
}

/// A line of text over its plate.
fn tag(name: &str) -> Value {
    let label = text(&format!("#{name}_text"), 18.0, WHITE);
    let label = bind(label, &format!("#{name}_color"), "#color");
    group(vec![
        shown_if(plate(DARK, 2.0), &format!("#{name}_plate")),
        bold(label),
    ])
}

/// The keys, each with its plate at rest and pressed.
fn keys() -> Value {
    let keys = KEYS.iter().enumerate().map(|(index, area)| {
        let rest = shown_if(
            bind(
                edged(DARK, 2.0, 0.5, [1.0, 1.0, 1.0, 0.078]),
                "#keys_fill",
                "#color",
            ),
            &format!("#key_up_{index}"),
        );
        let pressed = shown_if(
            bind(plate(WHITE, 2.0), "#keys_lit", "#color"),
            &format!("#key_down_{index}"),
        );
        let label = text(&format!("#key_text_{index}"), 17.0, WHITE);
        let label = bold(bind(label, &format!("#key_ink_{index}"), "#color"));
        let key = at(area.map(f64::from), group(vec![rest, pressed, label]));
        match index {
            4 | 5 => shown_if(key, "#keys_clicks"),
            6 => shown_if(bind(key, "#keys_space_at", "#offset"), "#keys_space"),
            _ => key,
        }
    });
    group(keys.collect())
}

/// The game's picture of the item worn in a row.
fn worn(row: usize) -> Value {
    let item = json!({"type": "custom", "renderer": "inventory_item_renderer"});
    let item = bind(item, &format!("#armor_item_{row}"), "#item_renderer_data");
    at([3.0, 1.5, 16.0, 16.0], item)
}

/// The game's icon of a row's effect, or a flask in its colour.
fn effect(row: usize) -> Value {
    let image = json!({"type": "image", "texture": ""});
    let image = bind(image, &format!("#potions_image_{row}"), "#texture");
    let flask = bind(icons::flask(), &format!("#potions_icon_{row}"), "#color");
    let flask = shown_if(
        at([4.5, 3.0, 13.0, 13.0], flask),
        &format!("#potions_flask_{row}"),
    );
    group(vec![at([3.0, 1.5, 16.0, 16.0], image), flask])
}

/// Rows of a picture and a text, each on its own plate.
fn list(name: &str, rows: usize, picture: fn(usize) -> Value) -> Value {
    let rows = (0..rows).map(|row| {
        let label = text(&format!("#{name}_text_{row}"), 17.0, WHITE);
        let label = bold(bind(label, &format!("#{name}_ink_{row}"), "#color"));
        let mut line = at(
            [
                0.0,
                row as f64 * f64::from(LIST_STEP),
                0.0,
                f64::from(LIST_ROW),
            ],
            group(vec![
                shown_if(plate(DARK, 2.0), &format!("#{name}_plate")),
                picture(row),
                side(label, false, 22.0),
            ]),
        );
        line["size"][0] = json!("100%");
        shown_if(line, &format!("#{name}_{row}"))
    });
    group(rows.collect())
}

/// The map picture under its rim, the player's arrow, the north mark and the coordinates.
fn map(hud: &Hud) -> Value {
    let side = f64::from(MAP_SIDE);
    let line = f64::from(MAP_LINE);
    let picture = json!({"type": "image", "size": ["100%", "100%"], "texture": "",
        "bindings": [{"binding_name": "#map_image", "binding_name_override": "#texture"},
            {"binding_name": "#map_shift", "binding_name_override": "#offset"}]});
    let mut turning = group(vec![picture]);
    turning["cinnabar_transform"] = json!({"scale": 1, "rotation": 0});
    let turning = bind(
        bind(turning, "#map_zoom", "#cinnabar_scale"),
        "#map_turn",
        "#cinnabar_rotation",
    );
    let mut arrow = group(vec![icons::arrow_rim(), icons::arrow()]);
    arrow["size"] = json!([8, 9]);
    arrow["cinnabar_transform"] = json!({"scale": 1, "rotation": 0});
    let arrow = bind(arrow, "#map_arrow", "#cinnabar_rotation");
    let mut north = group(vec![plate(RIM, 5.0), bold(text("N", 11.0, WHITE))]);
    north["size"] = json!([10, 10]);
    let north = bind(north, "#map_north", "#offset");
    let marks = (0..MAX_WAYPOINTS).map(|index| {
        let dot = bind(plate(WHITE, 2.0), &format!("#mark_color_{index}"), "#color");
        let mut mark = group(vec![edged(NONE, 3.0, 1.0, RIM), {
            let mut dot = dot;
            dot["size"] = json!([4, 4]);
            dot
        }]);
        mark["size"] = json!([6, 6]);
        let mark = bind(mark, &format!("#mark_at_{index}"), "#offset");
        shown_if(mark, &format!("#mark_{index}"))
    });
    let mut layers = vec![
        shown_if(plate(DARK, side / 2.0), "#map_round"),
        shown_if(plate(DARK, 3.0), "#map_square"),
        turning,
        shown_if(edged(NONE, side / 2.0, 2.5, RIM), "#map_round"),
        shown_if(edged(NONE, 3.0, 2.5, RIM), "#map_square"),
    ];
    layers.extend(marks);
    layers.extend([north, arrow]);
    let frame = at([0.0, 0.0, side, side], group(layers));
    let coordinates = shown_if(
        at(
            [0.0, side + 2.0, side, line - 2.0],
            group(vec![
                plate(DARK, 3.0),
                bold(text("#map_place", 13.0, WHITE)),
            ]),
        ),
        "#map_line",
    );
    let mut control = group(vec![frame, coordinates]);
    control["size"] = json!(hud.size);
    control
}

/// The surface with every binding hidden until the mod sets it.
pub fn surface() -> Value {
    let mut document = json!({"namespace": "modules"});
    let mut controls = Vec::new();
    let mut bindings = json!({
        "#edit": false,
        "#keys_fill": DARK, "#keys_lit": WHITE, "#keys_clicks": true, "#keys_space": true,
        "#keys_space_at": [0, 72], "#armor_plate": true, "#potions_plate": true,
        "#map_image": {"image": "map"},
        "#map_shift": [0, 0], "#map_zoom": 1, "#map_turn": 0, "#map_arrow": 0,
        "#map_north": [0, -f64::from(MAP_SIDE) / 2.0], "#map_round": true, "#map_square": false,
        "#map_line": true, "#map_place": "0  0  0"
    });
    for hud in MODULES.iter().filter_map(|module| module.hud.as_ref()) {
        let name = hud.control;
        let control = match name {
            "keys" => keys(),
            "armor" => list(name, ARMOR_ROWS, worn),
            "potions" => list(name, POTION_ROWS, effect),
            "map" => map(hud),
            _ => tag(name),
        };
        document[name] = measured(control, name);
        let outline = shown_if(edged([0.243, 0.502, 0.941, 0.12], 3.0, 0.75, BLUE), "#edit");
        let placed = json!({"type": "panel", "size": hud.size,
            "anchor_from": "top_left", "anchor_to": "top_left",
            "cinnabar_transform": {"scale": 1, "origin": [0, 0]},
            "controls": [{format!("card@modules.{name}"): {}}, {"outline": outline}]});
        let placed = bind(placed, &format!("#{name}_at"), "#offset");
        let placed = bind(placed, &format!("#{name}_scale"), "#cinnabar_scale");
        let placed = measured(placed, name);
        controls.push(shown_if(placed, &format!("#{name}_on")));
        bindings[format!("#{name}_on")] = json!(false);
        bindings[format!("#{name}_at")] = json!([0, 0]);
        bindings[format!("#{name}_scale")] = json!(1);
        bindings[format!("#{name}_width")] = json!(hud.size[0]);
        bindings[format!("#{name}_height")] = json!(hud.size[1]);
        if hud.tag.is_some() {
            bindings[format!("#{name}_plate")] = json!(true);
            bindings[format!("#{name}_text")] = json!("");
            bindings[format!("#{name}_color")] = json!(WHITE);
        }
    }
    document["root"] = group(controls);
    for index in 0..KEYS.len() {
        bindings[format!("#key_up_{index}")] = json!(true);
        bindings[format!("#key_down_{index}")] = json!(false);
        bindings[format!("#key_text_{index}")] = json!("");
        bindings[format!("#key_ink_{index}")] = json!(WHITE);
    }
    for (name, rows) in [("armor", ARMOR_ROWS), ("potions", POTION_ROWS)] {
        for row in 0..rows {
            bindings[format!("#{name}_{row}")] = json!(false);
            bindings[format!("#{name}_text_{row}")] = json!("");
            bindings[format!("#{name}_ink_{row}")] = json!(WHITE);
        }
    }
    for row in 0..ARMOR_ROWS {
        bindings[format!("#armor_item_{row}")] = json!({"item": {"identifier": "minecraft:air"}});
    }
    for row in 0..POTION_ROWS {
        bindings[format!("#potions_image_{row}")] = json!("");
        bindings[format!("#potions_flask_{row}")] = json!(false);
        bindings[format!("#potions_icon_{row}")] = json!(WHITE);
    }
    for index in 0..MAX_WAYPOINTS {
        bindings[format!("#mark_{index}")] = json!(false);
        bindings[format!("#mark_at_{index}")] = json!([0, 0]);
        bindings[format!("#mark_color_{index}")] = json!(WHITE);
    }
    json!({"screen": "modules.root", "document": document.to_string(), "bindings": bindings})
}
