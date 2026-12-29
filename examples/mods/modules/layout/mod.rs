//! Drawing helpers shared by the menu and the HUD document. Lengths are GUI units, two physical
//! pixels each on a 1080p screen.

pub mod hud;
pub mod icons;
pub mod menu;

use serde_json::{Value, json};

pub type Color = [f64; 4];

pub const WHITE: Color = [0.94, 0.95, 0.97, 1.0];
pub const DIM: Color = [0.62, 0.65, 0.72, 1.0];
pub const GREEN: Color = [0.149, 0.588, 0.361, 1.0];
pub const RED: Color = [0.62, 0.133, 0.267, 1.0];
pub const BLUE: Color = [0.243, 0.502, 0.941, 1.0];
pub const EDGE: Color = [1.0, 1.0, 1.0, 0.1];
pub const LINE: Color = [1.0, 1.0, 1.0, 0.06];
pub const NONE: Color = [0.0, 0.0, 0.0, 0.0];

/// Where a control sits: `[x, y, width, height]` from its parent's top left.
pub type Area = [f64; 4];

/// Places `node` at `area`.
pub fn at([x, y, width, height]: Area, mut node: Value) -> Value {
    node["offset"] = json!([x, y]);
    node["size"] = json!([width, height]);
    node["anchor_from"] = json!("top_left");
    node["anchor_to"] = json!("top_left");
    node
}

/// Adds `name` as the source of the control property `target`.
pub fn bind(mut node: Value, name: &str, target: &str) -> Value {
    if node["bindings"].is_null() {
        node["bindings"] = json!([]);
    }
    if let Some(bindings) = node["bindings"].as_array_mut() {
        bindings.push(json!({"binding_name": name, "binding_name_override": target}));
    }
    node
}

pub fn shown_if(node: Value, name: &str) -> Value {
    bind(node, name, "#visible")
}

pub fn plate(color: Color, radius: f64) -> Value {
    json!({"type": "custom", "renderer": "cinnabar_rounded_rectangle", "size": ["100%", "100%"],
        "radius": radius, "color": color})
}

pub fn edged(color: Color, radius: f64, width: f64, edge: Color) -> Value {
    let mut node = plate(color, radius);
    node["border_width"] = json!(width);
    node["border_color"] = json!(edge);
    node
}

/// Physical pixels per em of an unscaled label on a 1080p screen.
const EM: f64 = 18.0;
/// Labels up to this size sit half a unit higher, which centres their capitals.
const SMALL: f64 = 15.0;
pub const RAISED: f64 = -0.5;

/// Centred text `size` physical pixels high, or read from the binding it names when it starts
/// with `#`.
pub fn text(text: &str, size: f64, color: Color) -> Value {
    let scale = size / EM;
    let mut node = json!({"type": "label", "text": text, "localize": false,
        "font_type": "mod_panel_noto", "font_scale_factor": scale, "color": color});
    if size <= SMALL {
        node["offset"] = json!([0, RAISED]);
    }
    if text.starts_with('#') {
        node["bindings"] = json!([{"binding_name": text}]);
    }
    node
}

/// The label `node` in the bold face.
pub fn bold(mut node: Value) -> Value {
    node["font_type"] = json!("mod_panel_noto_bold");
    node
}

/// The client's logo, `width` units wide.
pub fn logo(x: f64, y: f64, width: f64) -> Value {
    let (half, height) = (width / 2.0, width * 82.0 / 418.0);
    let image = |x: f64, side: &str| {
        let texture = format!("client-raster:client-logo/{side}");
        at(
            [x, 0.0, half, height],
            json!({"type": "image", "texture": texture, "bilinear": true}),
        )
    };
    at(
        [x, y, width, height],
        group(vec![image(0.0, "left"), image(half, "right")]),
    )
}

/// Text against one side of its parent, `inset` units in.
pub fn side(mut node: Value, right: bool, inset: f64) -> Value {
    let anchor = if right { "right_middle" } else { "left_middle" };
    node["anchor_from"] = json!(anchor);
    node["anchor_to"] = json!(anchor);
    let raised = node["offset"][1].as_f64().unwrap_or(0.0);
    node["offset"] = json!([if right { -inset } else { inset }, raised]);
    node
}

/// A group of controls drawn in order.
pub fn group(controls: Vec<Value>) -> Value {
    json!({"type": "panel", "size": ["100%", "100%"], "controls": named(controls)})
}

/// Names each control of a list.
pub fn named(controls: Vec<Value>) -> Value {
    controls
        .into_iter()
        .enumerate()
        .map(|(index, control)| json!({format!("c{index}"): control}))
        .collect()
}

/// A clickable box whose plate changes under the pointer, with `controls` above it.
pub fn button(action: &str, rest: Value, hover: Value, controls: Vec<Value>) -> Value {
    let mut children = vec![json!({"rest": rest}), json!({"over": hover})];
    children.extend(
        controls
            .into_iter()
            .enumerate()
            .map(|(index, control)| json!({format!("c{index}"): control})),
    );
    json!({"type": "button", "default_control": "rest", "hover_control": "over",
        "pressed_control": "over", "controls": children,
        "button_mappings": [{"from_button_id": "button.menu_select", "to_button_id": action,
            "mapping_type": "pressed"}]})
}
