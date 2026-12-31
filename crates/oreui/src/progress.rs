use super::{
    paint::{Bounds, Canvas},
    plate::{self, BLUE, Button, CAPTION, DIM, LABEL, WHITE},
    theme,
    vector_icons::Symbol,
};
use launcher::menu::join_progress;
use launcher::menu::{MenuAction, MenuView};
use ui::LoadingStage;
use ui_engine::engine::screen::{PaintError, Translate, translated};

#[cfg(test)]
mod motion_tests;
#[cfg(test)]
mod tests;
mod world;

pub(super) struct Progress<'a> {
    pub(super) title: &'a str,
    pub(super) detail: &'a str,
    pub(super) fraction: Option<f32>,
    pub(super) cancel: Option<MenuAction>,
    pub(super) stage: LoadingStage,
    pub(super) destination: Option<i32>,
}

pub(super) fn join(
    canvas: &mut Canvas<'_>,
    view: &MenuView,
    size: [f32; 2],
    translate: Translate<'_>,
) -> Result<(), PaintError> {
    let tr = |key: &str, fallback: &str| {
        join_progress::french(key)
            .map_or_else(|| translated(translate, key, fallback), str::to_owned)
    };
    let (title, detail, fraction, cancel) = if let Some(local) = &view.local.progress {
        use launcher::local_worlds::Stage;
        (
            tr("progressScreen.title.connectingLocal", "Starting World"),
            if local.detail.is_empty() {
                stage_title(local.stage).to_owned()
            } else {
                format!("{}\n{}", stage_title(local.stage), local.detail)
            },
            local.fraction,
            (local.stage != Stage::Connecting).then_some(MenuAction::LocalWorld(
                launcher::menu::LocalWorldAction::Back,
            )),
        )
    } else {
        let shown = join_progress::shown(&view.feeds.join, &tr);
        (
            shown.title,
            shown.message,
            shown.clipped.map(|clipped| (1.0 - clipped) as f32),
            shown.cancel.then_some(MenuAction::AddBack),
        )
    };
    draw(
        canvas,
        Some(view),
        size,
        &Progress {
            title: &title,
            detail: &detail,
            fraction,
            cancel,
            stage: LoadingStage::Connecting,
            destination: None,
        },
    )
}

fn stage_title(stage: launcher::local_worlds::Stage) -> &'static str {
    use launcher::local_worlds::Stage;
    match stage {
        Stage::CheckingDocker => "Vérification de Docker",
        Stage::PullingImage => "Téléchargement de l'image du serveur",
        Stage::DownloadingServer => "Téléchargement du serveur Bedrock",
        Stage::DownloadingRustBds => "Téléchargement du serveur de monde",
        Stage::InstallingRustBds => "Installation du serveur de monde",
        Stage::InstallingServer => "Installation du serveur Bedrock",
        Stage::StartingServer => "Démarrage du monde",
        Stage::Connecting => "Connexion au monde",
    }
}

/// Design pixels from the window's middle to the logo's top, the bar and the status text.
const LOGO_TOP: f32 = -139.0;
const BAR_TOP: f32 = 40.0;
const STATUS_TOP: f32 = 67.0;
/// Design pixels the bar, the status and Cancel need below the logo's top.
const LEAST: [f32; 2] = [560.0, 460.0];
const BAR_HEIGHT: f32 = 6.0;
const TITLE_GAP: f32 = 6.0;

/// The logo, the bar and the status share one group; Cancel stays at the bottom.
pub(super) fn draw(
    canvas: &mut Canvas<'_>,
    view: Option<&MenuView>,
    size: [f32; 2],
    progress: &Progress<'_>,
) -> Result<(), PaintError> {
    if !world::scenery(canvas, size, progress.stage, progress.destination)? {
        canvas.blurred_scene(size, 22.0, 0.42)?;
    }
    let entrance = canvas.begin_entrance(super::motion::Surface::Loading);
    let u = plate::unit(size, LEAST);
    let [middle, centre] = [size[0] * 0.5, size[1] * 0.5];
    canvas.plate_logo([middle, centre + (LOGO_TOP + 49.0) * u], 520.0 * u, u)?;
    let status = canvas.begin_entrance(status_surface(progress, view));
    if let Some(dimension) = progress
        .destination
        .filter(|dimension| world::has_destination_art(canvas, *dimension))
    {
        let [half, bottom] = [22.0 * u, centre + (BAR_TOP - 12.0) * u];
        world::destination(
            canvas,
            [middle - half, bottom - half * 2.0, middle + half, bottom],
            dimension,
        )?;
    }
    let top = centre + BAR_TOP * u;
    bar(
        canvas,
        [
            middle - 200.0 * u,
            top,
            middle + 200.0 * u,
            top + BAR_HEIGHT * u,
        ],
        progress.fraction,
        u,
    )?;
    let cancel = [
        middle - 80.0 * u,
        size[1] - 100.0 * u,
        middle + 80.0 * u,
        size[1] - 58.0 * u,
    ];
    let action = progress.cancel.zip(view);
    let bottom = if action.is_some() {
        cancel[1] - 16.0 * u
    } else {
        size[1] - 16.0 * u
    };
    status_text(
        canvas,
        view,
        size,
        progress,
        [centre + STATUS_TOP * u, bottom],
        u,
    )?;
    if let Some((action, view)) = action {
        let button = Button::new("Annuler", Symbol::Cross, action);
        canvas.plate_button(view, cancel, button, u)?;
    }
    canvas.end_entrance(status, size)?;
    canvas.end_entrance(entrance, size)
}

/// The status between `top` and `bottom`. It scrolls when too long, or shrinks where loading
/// has no input to scroll with.
fn status_text(
    canvas: &mut Canvas<'_>,
    view: Option<&MenuView>,
    size: [f32; 2],
    progress: &Progress<'_>,
    [top, bottom]: [f32; 2],
    u: f32,
) -> Result<(), PaintError> {
    let width = (760.0 * u).min(size[0] - 40.0 * u);
    let left = (size[0] - width) * 0.5;
    let viewport = [left, top, left + width, bottom.max(top + 1.0)];
    let room = viewport[3] - viewport[1];
    let mut scale = 1.0;
    let (lines, content) = loop {
        let mut lines = Vec::with_capacity(2);
        let mut content = 0.0;
        for (text, size, bold, color) in [
            (progress.title, LABEL, true, WHITE),
            (progress.detail, CAPTION, false, DIM),
        ] {
            if !text.is_empty() {
                // The scroll thumb keeps clear of the text on both sides.
                let layout =
                    canvas.plain_layout(text, size * u * scale, bold, Some(width - 24.0 * u))?;
                let height = layout.size_64()[1] as f32 / 64.0;
                lines.push((layout, content, color));
                content += height + TITLE_GAP * u * scale;
            }
        }
        if view.is_some() || content <= room || scale < 0.3 {
            break (lines, content);
        }
        scale *= 0.85;
    };
    // Status that fits reports exactly the viewport's height, so it never scrolls.
    let content = if content > room { content } else { room };
    if let Some(offset) = canvas.offsets.get_mut("loading_status") {
        *offset = offset.clamp(0.0, content - room);
    }
    let scroll = canvas.begin_scroll("loading_status", viewport)?;
    for (layout, offset, color) in lines {
        let at = [left + 12.0 * u, top + offset - scroll.offset];
        canvas.place_text(layout, at, width - 24.0 * u, color, false)?;
    }
    canvas.end_scroll(scroll, content)
}

/// The thin blue bar; unknown progress slides a segment, which claims no percentage.
fn bar(
    canvas: &mut Canvas<'_>,
    b: Bounds,
    fraction: Option<f32>,
    u: f32,
) -> Result<(), PaintError> {
    let radius = BAR_HEIGHT * 0.5;
    canvas.rounded(b, radius, [14, 15, 19, 230], [255, 255, 255, 18], u)?;
    let width = b[2] - b[0];
    let filled = match fraction.filter(|value| value.is_finite()) {
        Some(fraction) => {
            let shown = eased(canvas, fraction.clamp(0.0, 1.0));
            [b[0], b[1], b[0] + width * shown, b[3]]
        }
        None => {
            let turn = (canvas.seconds.max(0.0) / 2.4).fract() as f32 * std::f32::consts::TAU;
            let segment = width * 0.28;
            let left = b[0] + (width - segment) * (0.5 - 0.5 * turn.cos());
            [left, b[1], left + segment, b[3]]
        }
    };
    if filled[2] <= filled[0] {
        return Ok(());
    }
    canvas.rounded(filled, radius, BLUE, [0; 4], u)
}

/// Moves a determinate bar smoothly to `fraction`.
fn eased(canvas: &mut Canvas<'_>, fraction: f32) -> f32 {
    let (surface, seconds) = (canvas.surface, canvas.seconds);
    canvas
        .transitions
        .as_deref_mut()
        .map_or(fraction, |transitions| {
            let enabled = transitions.motion.enabled();
            transitions
                .progress
                .sample(surface, fraction, seconds, enabled)
        })
}

fn status_surface(progress: &Progress<'_>, view: Option<&MenuView>) -> super::motion::Surface {
    use std::hash::{Hash, Hasher};
    let mut key = std::collections::hash_map::DefaultHasher::new();
    std::mem::discriminant(&progress.stage).hash(&mut key);
    progress.destination.hash(&mut key);
    if let Some(view) = view {
        if let Some(local) = &view.local.progress {
            std::mem::discriminant(&local.stage).hash(&mut key);
        } else {
            std::mem::discriminant(&view.feeds.join.kind).hash(&mut key);
            std::mem::discriminant(&view.feeds.join.stage).hash(&mut key);
            if let launcher::menu::JoinStage::Packs { total_bytes, .. } = view.feeds.join.stage {
                (total_bytes > 0).hash(&mut key);
            }
        }
    }
    super::motion::Surface::LoadingStatus(key.finish())
}

/// The installed cube loader supplies unknown progress; fallback dots never imply a percentage.
pub(super) fn loader(canvas: &mut Canvas<'_>, bounds: Bounds) -> Result<(), PaintError> {
    if canvas.loading_sprite(bounds)? {
        return Ok(());
    }
    let side = canvas.r(0.8);
    let center = [(bounds[0] + bounds[2]) * 0.5, (bounds[1] + bounds[3]) * 0.5];
    let active = ((canvas.seconds.max(0.0) * 5.0) as usize) % 3;
    for index in 0..3 {
        let x = center[0] + (index as f32 - 1.0) * canvas.r(1.6);
        canvas.rotated_fill(
            [
                x - side * 0.5,
                center[1] - side * 0.5,
                x + side * 0.5,
                center[1] + side * 0.5,
            ],
            if index == active {
                theme::SUCCESS_TINT
            } else {
                theme::NEUTRAL.fill
            },
            std::f32::consts::FRAC_PI_4,
        )?;
    }
    Ok(())
}

/// Draws the shared determinate transfer bar with the existing progress motion.
pub(super) fn track(
    canvas: &mut Canvas<'_>,
    bounds: Bounds,
    fraction: Option<f32>,
) -> Result<(), PaintError> {
    canvas.fill(bounds, theme::NEUTRAL100)?;
    let edge = canvas.r(theme::EDGE);
    let inner = [
        bounds[0] + edge,
        bounds[1] + edge,
        bounds[2] - edge,
        bounds[3] - edge,
    ];
    canvas.fill(inner, theme::NEUTRAL.fill)?;
    let fraction = fraction
        .filter(|value| value.is_finite())
        .unwrap_or(0.0)
        .clamp(0.0, 1.0);
    let fraction = eased(canvas, fraction);
    let right = inner[0] + (inner[2] - inner[0]) * fraction;
    canvas.fill(
        [inner[0], inner[1], right, inner[3]],
        theme::PRIMARY_ROLE.fill,
    )?;
    canvas.fill(
        [inner[0], inner[1], right, inner[1] + edge],
        theme::PRIMARY_ROLE.specular[0],
    )
}
