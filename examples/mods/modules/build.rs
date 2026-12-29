//! Writes the menu pages and the HUD document once, so the mod never builds them while playing.

#[path = "layout/mod.rs"]
mod layout;
#[allow(
    dead_code,
    reason = "The build script and the mod each read part of the shared list."
)]
#[path = "src/registry.rs"]
mod registry;

use std::{env, error::Error, fs, path::PathBuf};

fn main() -> Result<(), Box<dyn Error>> {
    println!("cargo:rerun-if-changed=layout");
    println!("cargo:rerun-if-changed=src/registry.rs");
    println!("cargo:rerun-if-changed=build.rs");
    let out = PathBuf::from(env::var("OUT_DIR")?);
    let mut pages = String::from("[");
    for (module, _) in registry::MODULES.iter().enumerate() {
        let name = format!("choices_{module}.json");
        fs::write(out.join(&name), layout::menu::choices(module).to_string())?;
        pages.push_str(&format!("include_str!(\"{name}\"),"));
    }
    pages.push(']');
    fs::write(out.join("choices.rs"), pages)?;
    fs::write(out.join("menu.json"), layout::menu::modules().to_string())?;
    fs::write(
        out.join("settings.json"),
        layout::menu::settings().to_string(),
    )?;
    fs::write(
        out.join("waypoints.json"),
        layout::menu::waypoints().to_string(),
    )?;
    fs::write(out.join("place.json"), layout::menu::place().to_string())?;
    fs::write(out.join("hud.json"), layout::hud::surface().to_string())?;
    Ok(())
}
