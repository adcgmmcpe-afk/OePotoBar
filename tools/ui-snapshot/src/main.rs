//! Window-free, service-free screenshots through the production UI painters.
#![expect(
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "ui-snapshot prints listings and image metadata on stdout, and failures and fixture skips on stderr"
)]

mod carriers;
mod fixtures;
mod render;
#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};

/// Parses the small CLI and reports missing local fixtures without emitting a fake image.
fn main() {
    init_logging();
    if let Err(message) = run(std::env::args().skip(1)) {
        eprintln!("{message}");
        std::process::exit(1);
    }
}

/// Lists fixtures or writes a PNG and its viewport/backend metadata beside it.
fn run(mut args: impl Iterator<Item = String>) -> Result<(), String> {
    let mut name = None;
    let mut out = None;
    let mut calibration_font = false;
    let mut dump_rects = None;
    let mut dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../.local/assets/compiled");
    let mut list = false;
    let mut panel = None;
    let mut hud = None;
    let mut hud_images = None;
    let mut transparent = false;
    let mut resource_pack = None;
    let mut size = [1280u32, 720u32];
    let mut gui_scale = 2u8;
    let mut seconds = render::CAPTURE_SECONDS;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--list" => list = true,
            "--calibration-font" => calibration_font = true,
            "--dump-rects" => {
                dump_rects = Some(PathBuf::from(
                    args.next().ok_or("--dump-rects requires a JSON path")?,
                ));
            }
            "--resource-pack" => {
                resource_pack = Some(PathBuf::from(
                    args.next().ok_or("--resource-pack requires a directory")?,
                ))
            }
            "--panel" => {
                panel = Some(PathBuf::from(
                    args.next().ok_or("--panel requires a JSON path")?,
                ))
            }
            "--transparent" => transparent = true,
            "--hud" => {
                hud = Some(PathBuf::from(
                    args.next().ok_or("--hud requires a JSON path")?,
                ))
            }
            "--hud-images" => {
                hud_images = Some(PathBuf::from(
                    args.next().ok_or("--hud-images requires a directory")?,
                ))
            }
            "--width" => {
                size[0] = args
                    .next()
                    .ok_or("--width requires pixels")?
                    .parse::<u32>()
                    .map_err(|error| error.to_string())?
            }
            "--height" => {
                size[1] = args
                    .next()
                    .ok_or("--height requires pixels")?
                    .parse::<u32>()
                    .map_err(|error| error.to_string())?
            }
            "--gui-scale" => {
                gui_scale = args
                    .next()
                    .ok_or("--gui-scale requires a scale")?
                    .parse::<u8>()
                    .map_err(|error| error.to_string())?
            }
            "--state" => name = Some(args.next().ok_or("--state requires a name")?),
            "--out" => {
                out = Some(PathBuf::from(
                    args.next().ok_or("--out requires a PNG path")?,
                ))
            }
            "--carriers" => {
                dir = PathBuf::from(args.next().ok_or("--carriers requires a directory")?)
            }
            "--time" => {
                seconds = args
                    .next()
                    .ok_or("--time requires seconds")?
                    .parse::<f64>()
                    .map_err(|_| "--time requires finite, nonnegative seconds")?;
                if !seconds.is_finite() || seconds < 0.0 {
                    return Err("--time requires finite, nonnegative seconds".into());
                }
            }
            "--help" | "-h" => {
                println!(
                    "ui-snapshot --list | (--state NAME | [--panel JSON] [--hud JSON] [--hud-images DIR] [--transparent]) --out PNG [--carriers DIR] [--resource-pack DIR] [--width PX --height PX --gui-scale SCALE --time SECONDS] [--calibration-font] [--dump-rects PATH.json]\n\
                     Use --state server_form_parity for an asset-free JSON-UI comparison. Rectangles use virtual GUI pixels in draw order."
                );
                return Ok(());
            }
            _ => return Err(format!("unknown argument {arg}; use --help")),
        }
    }
    if list {
        for state in fixtures::states() {
            println!(
                "{} {}x{} gui-scale={}",
                state.name, state.size[0], state.size[1], state.gui_scale
            );
        }
        return Ok(());
    }
    let authored = panel.is_some() || hud.is_some();
    if authored && name.is_some() {
        return Err("--panel or --hud and --state are mutually exclusive".into());
    }
    if size.iter().any(|value| !(1..=8192).contains(value))
        || !(1..=4).contains(&gui_scale)
        || !seconds.is_finite()
        || seconds < 0.0
        || (authored && seconds > 60.0)
    {
        return Err("snapshot dimensions, GUI scale or sample time exceed their bounds".into());
    }
    let state = match name.as_ref() {
        Some(name) => Some(
            fixtures::states()
                .find(|state| state.name == name)
                .ok_or_else(|| format!("unknown state {name}; use --list"))?,
        ),
        None if authored => None,
        None => return Err("--state, --panel or --hud is required; use --list".into()),
    };
    let out = out.ok_or("--out is required")?;
    if out.extension().is_none_or(|extension| extension != "png") {
        return Err("--out must have a .png extension".into());
    }
    let sidecar = out.with_extension("json");
    if let Some(path) = &dump_rects {
        let absolute =
            |path: &std::path::Path| std::path::absolute(path).map_err(|error| error.to_string());
        if path.extension().is_none_or(|extension| extension != "json")
            || absolute(path)? == absolute(&sidecar)?
        {
            return Err("--dump-rects requires a .json path distinct from the PNG metadata".into());
        }
    }
    let mut capture = render::Capture {
        calibration_font,
        rects: dump_rects.as_ref().map(|_| Vec::new()),
    };
    let rendered = if authored {
        let output = render::ModOutput {
            panel: panel.as_deref().map(authored_json).transpose()?,
            hud: hud.as_deref().map(authored_json).transpose()?,
            images: hud_images
                .as_deref()
                .map(png_images)
                .transpose()?
                .unwrap_or_default(),
            transparent,
        };
        render::mod_png(
            output,
            size,
            gui_scale,
            seconds,
            &dir,
            resource_pack.as_deref(),
            &mut capture,
        )
    } else {
        render::png_at(
            state.expect("named state checked"),
            &dir,
            seconds,
            resource_pack.as_deref(),
            &mut capture,
        )
    };
    let (name, size, gui_scale) = state.map_or(("mod-panel", size, gui_scale), |state| {
        (state.name, state.size, state.gui_scale)
    });
    let png = match rendered {
        Ok(png) => png,
        Err(carriers::Error::Missing(message)) => {
            eprintln!("skipping {name}: missing fixture {message}");
            return Ok(());
        }
        Err(carriers::Error::Invalid(message)) => return Err(message),
    };
    let mut metadata = serde_json::json!({
        "state": name, "size": size, "gui_scale": gui_scale,
        "dpi": 1, "backend": "cpu", "time_seconds": seconds,
    });
    if calibration_font {
        metadata["calibration_font"] = true.into();
    }
    if let (Some(path), Some(rects)) = (dump_rects, capture.rects) {
        let bytes = serde_json::to_vec_pretty(&rects).map_err(|error| error.to_string())?;
        std::fs::write(&path, bytes).map_err(|error| format!("{}: {error}", path.display()))?;
    }
    std::fs::write(&out, png).map_err(|error| format!("{}: {error}", out.display()))?;
    std::fs::write(sidecar, format!("{metadata}\n")).map_err(|error| error.to_string())?;
    println!("{metadata}");
    Ok(())
}

/// Reads one bounded authored document.
fn authored_json<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T, String> {
    let bytes = std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
    if bytes.len() > ui::mod_panel::MAX_PANEL_BUNDLE_BYTES {
        return Err(format!("{} exceeds its byte limit", path.display()));
    }
    serde_json::from_slice(&bytes).map_err(|error| format!("{}: {error}", path.display()))
}

/// Every PNG of a directory as a HUD image named after its file.
fn png_images(directory: &Path) -> Result<render::HudImages, String> {
    let describe = |error: &dyn std::fmt::Display| format!("{}: {error}", directory.display());
    let mut images = render::HudImages::new();
    for entry in std::fs::read_dir(directory).map_err(|error| describe(&error))? {
        let path = entry.map_err(|error| describe(&error))?.path();
        if path.extension().is_none_or(|extension| extension != "png") {
            continue;
        }
        let pixels = image::open(&path)
            .map_err(|error| describe(&error))?
            .into_rgba8();
        let name = path.file_stem().unwrap_or_default().to_string_lossy();
        images.insert(
            name.into_owned(),
            ui::mod_hud::HudImage {
                size: pixels.dimensions().into(),
                rgba: pixels.into_raw().into(),
            },
        );
    }
    Ok(images)
}

/// Installs stderr diagnostics before any artwork loader can fall back.
fn init_logging() {
    let _ = tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_ansi(false)
        .try_init();
}
