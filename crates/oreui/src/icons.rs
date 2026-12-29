//! The menu icons, drawn as smooth symbols at the sizes the pages lay out for.

use super::paint::{Bounds, Canvas};
use super::theme::{EDGE, Rgba};
use super::vector_icons::Symbol;
use ui_engine::engine::screen::PaintError;

/// Native category sprites round their 24-texel squares down at odd GUI scales.
pub(super) fn native_side(canvas: &Canvas<'_>) -> f32 {
    24.0 * native_scale(canvas)
}

pub(super) fn native_scale(canvas: &Canvas<'_>) -> f32 {
    let dpi = canvas.metrics.dpi_scale.get();
    let gui_scale = canvas.rem * dpi / 5.0;
    (gui_scale * 0.5).floor().max(0.5) / dpi
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Icon {
    ArrowBack,
    Cross,
    Search,
    Player,
    Pencil,
    Check,
    Filter,
    Lock,
    Trash,
    Sun,
    Off,
    Reload,
    Info,
    Pin,
    Pinned,
    Star,
    StarFilled,
    Play,
    Pause,
    SkipBack,
    SkipForward,
}

impl Icon {
    fn symbol(self) -> Symbol {
        match self {
            Self::ArrowBack => Symbol::Back,
            Self::Cross => Symbol::Cross,
            Self::Search => Symbol::Search,
            Self::Player => Symbol::Player,
            Self::Pencil => Symbol::Pencil,
            Self::Check => Symbol::Check,
            Self::Filter => Symbol::Filter,
            Self::Lock => Symbol::Lock,
            Self::Trash => Symbol::Trash,
            Self::Sun => Symbol::Sun,
            Self::Off => Symbol::Off,
            Self::Reload => Symbol::Reload,
            Self::Info => Symbol::Info,
            Self::Pin => Symbol::PinLine,
            Self::Pinned => Symbol::Pin,
            Self::Star => Symbol::StarLine,
            Self::StarFilled => Symbol::Star,
            Self::Play => Symbol::Play,
            Self::Pause => Symbol::Pause,
            Self::SkipBack => Symbol::SkipBack,
            Self::SkipForward => Symbol::SkipForward,
        }
    }

    /// Size of the space an icon takes, in 0.2rem steps.
    pub(super) fn texels(self) -> [usize; 2] {
        match self {
            Self::Play | Self::Pause | Self::SkipBack | Self::SkipForward => [8, 8],
            Self::Check | Self::Cross | Self::Info => [9, 9],
            Self::Pin | Self::Pinned | Self::Star | Self::StarFilled | Self::ArrowBack => [11, 11],
            _ => [12, 12],
        }
    }
}

/// Draws `icon` with its top-left at `at`, tinted by `color`.
pub(super) fn draw(
    canvas: &mut Canvas<'_>,
    icon: Icon,
    at: [f32; 2],
    color: Rgba,
) -> Result<(), PaintError> {
    let color = canvas.appearance.ink(color);
    let side = canvas.r(icon.texels()[0] as f32 * EDGE);
    canvas.symbol(
        icon.symbol(),
        [at[0] + side * 0.5, at[1] + side * 0.5],
        side,
        color,
    )
}

/// Draws `icon` centred in `bounds`, snapped to whole pixels.
pub(super) fn draw_centred(
    canvas: &mut Canvas<'_>,
    icon: Icon,
    bounds: Bounds,
    color: Rgba,
) -> Result<(), PaintError> {
    let [width, height] = icon.texels().map(|texels| canvas.r(texels as f32 * EDGE));
    draw(
        canvas,
        icon,
        [
            ((bounds[0] + bounds[2] - width) * 0.5).round(),
            ((bounds[1] + bounds[3] - height) * 0.5).round(),
        ],
        color,
    )
}
