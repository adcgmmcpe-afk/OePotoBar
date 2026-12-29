//! Sparse binding changes for one HUD or panel update.

use std::{collections::BTreeMap, fmt::Write};

/// Writes a number to thousandths, which costs a fraction of formatting every digit.
pub fn number(out: &mut String, value: f32) {
    let thousandths = (value * 1000.0).round() as i32;
    if thousandths < 0 {
        out.push('-');
    }
    let size = thousandths.unsigned_abs();
    let _ = write!(out, "{}", size / 1000);
    let part = size % 1000;
    if part != 0 {
        out.push('.');
        for digit in [part / 100, part / 10 % 10, part % 10] {
            out.push((b'0' + digit as u8) as char);
        }
    }
}

/// A JSON string.
pub fn quoted(out: &mut String, text: &str) {
    out.push('"');
    for character in text.chars() {
        match character {
            '"' | '\\' => out.extend(['\\', character]),
            control if control.is_control() => {
                let _ = write!(out, "\\u{:04x}", u32::from(control));
            }
            other => out.push(other),
        }
    }
    out.push('"');
}

fn list(values: &[f32]) -> String {
    let mut out = String::with_capacity(values.len() * 8);
    for (index, value) in values.iter().enumerate() {
        out.push(if index == 0 { '[' } else { ',' });
        number(&mut out, *value);
    }
    out.push(']');
    out
}

/// The last value written for each name.
#[derive(Default)]
pub struct Patch(BTreeMap<String, String>);

impl Patch {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn put(&mut self, name: &str, value: String) {
        if let Some(old) = self.0.get_mut(name) {
            *old = value;
        } else {
            self.0.insert(name.into(), value);
        }
    }

    pub fn flag(&mut self, name: &str, value: bool) {
        self.put(name, if value { "true" } else { "false" }.into());
    }

    pub fn number(&mut self, name: &str, value: f32) {
        let mut out = String::new();
        number(&mut out, value);
        self.put(name, out);
    }

    pub fn pair(&mut self, name: &str, pair: [f32; 2]) {
        self.put(name, list(&pair));
    }

    /// An opaque sRGB colour.
    pub fn color(&mut self, name: &str, color: [u8; 3]) {
        self.tint(name, color, 1.0);
    }

    pub fn tint(&mut self, name: &str, color: [u8; 3], alpha: f32) {
        let [r, g, b] = color.map(|channel| f32::from(channel) / 255.0);
        self.put(name, list(&[r, g, b, alpha]));
    }

    pub fn text(&mut self, name: &str, value: &str) {
        let mut out = String::with_capacity(value.len() + 2);
        quoted(&mut out, value);
        self.put(name, out);
    }

    /// An item's own picture, for an item renderer.
    pub fn item(&mut self, name: &str, identifier: &str) {
        let mut out = String::from("{\"item\":{\"identifier\":");
        quoted(&mut out, identifier);
        out.push_str("}}");
        self.put(name, out);
    }

    /// The changes as the JSON object HUD and panel updates take, leaving this patch empty.
    pub fn take(&mut self) -> String {
        let mut out = self.open();
        out.push('}');
        out
    }

    /// [`Self::take`] without its closing brace, for an update with more to say.
    pub fn open(&mut self) -> String {
        let changes = std::mem::take(&mut self.0);
        let size: usize = changes
            .iter()
            .map(|(name, value)| name.len() + value.len() + 4)
            .sum();
        let mut out = String::with_capacity(size + 32);
        out.push_str("{\"binding_changes\":{");
        for (index, (name, value)) in changes.iter().enumerate() {
            out.push_str(if index == 0 { "\"" } else { ",\"" });
            out.push_str(name);
            out.push_str("\":");
            out.push_str(value);
        }
        out.push('}');
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn updates_are_json_the_host_reads() {
        let mut patch = Patch::default();
        assert_eq!(patch.take(), r#"{"binding_changes":{}}"#);
        patch.number("#a", -0.25);
        patch.pair("#b", [12.0, 0.0625]);
        patch.text("#c", "l'\"été\" \\ \n");
        patch.flag("#d", true);
        patch.color("#e", [255, 0, 51]);
        patch.item("#f", "minecraft:bow");
        let read: serde_json::Value = serde_json::from_str(&patch.take()).unwrap();
        assert_eq!(
            read["binding_changes"],
            serde_json::json!({"#a": -0.25, "#b": [12, 0.063], "#c": "l'\"été\" \\ \n", "#d": true,
                "#e": [1, 0, 0.2, 1], "#f": {"item": {"identifier": "minecraft:bow"}}})
        );
    }
}
