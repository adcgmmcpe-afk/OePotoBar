//! The dark rounded look of the home, pause and loading screens, drawn on a 1080-pixel design
//! grid over a blurred scene.

use super::{
    motion::{Kind, mix},
    paint::{Bounds, Canvas},
    theme::Rgba,
    vector_icons::{self, Symbol},
    widgets::Interaction,
};
use launcher::menu::{MenuAction, MenuView};
use ui_engine::engine::{
    RoundedPaint,
    glass::{Backdrop, backdrop_mesh},
    rounded_mesh,
    screen::PaintError,
};

pub(super) const WHITE: Rgba = [240, 242, 246, 255];
pub(super) const DIM: Rgba = [150, 156, 168, 255];
pub(super) const BLUE: Rgba = [74, 142, 255, 255];
pub(super) const RED: Rgba = [255, 112, 120, 255];
const FACE: Rgba = [14, 15, 19, 236];
const FACE_LIT: Rgba = [30, 33, 41, 245];
const FACE_PRESSED: Rgba = [8, 9, 12, 245];
const LINE: Rgba = [255, 255, 255, 20];
const LINE_LIT: Rgba = [74, 142, 255, 170];
const RADIUS: f32 = 7.0;
/// Text and icon sizes, in design pixels.
pub(super) const LABEL: f32 = 18.0;
pub(super) const CAPTION: f32 = 15.0;
const ICON: f32 = 19.5;
/// Side of an icon button.
pub(super) const SQUARE: f32 = 42.0;
const DESIGN: [f32; 2] = [1920.0, 1080.0];
/// Smallest unit a window keeps while the screen still fits it, so text stays readable.
const READABLE_UNIT: f32 = 0.8;

/// Logical pixels per design pixel for a screen that needs `least` design pixels to fit.
pub(super) fn unit(size: [f32; 2], least: [f32; 2]) -> f32 {
    let fit = |design: [f32; 2]| (size[0] / design[0]).min(size[1] / design[1]);
    fit(DESIGN).max(READABLE_UNIT.min(fit(least)))
}

/// What a button shows.
#[derive(Clone, Copy)]
pub(super) struct Button<'a> {
    pub(super) label: &'a str,
    pub(super) symbol: Option<Symbol>,
    pub(super) action: MenuAction,
    pub(super) color: Rgba,
}

impl<'a> Button<'a> {
    pub(super) fn new(label: &'a str, symbol: Symbol, action: MenuAction) -> Self {
        Self {
            label,
            symbol: Some(symbol),
            action,
            color: WHITE,
        }
    }
}

impl Canvas<'_> {
    /// Blurs and dims the scene or panorama behind the whole window.
    pub(super) fn blurred_scene(
        &mut self,
        size: [f32; 2],
        blur: f64,
        brightness: f64,
    ) -> Result<(), PaintError> {
        let physical = self.metrics.dpi_scale.get() * (size[1] / DESIGN[1]);
        let backdrop = Backdrop {
            blur,
            brightness,
            ..Backdrop::default()
        };
        let Some(mesh) = backdrop_mesh(self.solid_page, backdrop, physical) else {
            return Ok(());
        };
        self.over_window(size, |canvas, bounds| canvas.mesh(bounds, mesh))
    }

    /// A rounded box with a hairline inside border; `u` is the size of a design pixel.
    pub(super) fn rounded(
        &mut self,
        b: Bounds,
        radius: f32,
        fill: Rgba,
        line: Rgba,
        u: f32,
    ) -> Result<(), PaintError> {
        let dpi = self.metrics.dpi_scale.get();
        let paint = RoundedPaint {
            size: [b[2] - b[0], b[3] - b[1]],
            radius: radius * u,
            fill,
            border: if line[3] == 0 { 0.0 } else { u.max(1.0 / dpi) },
            border_color: line,
        };
        match rounded_mesh(paint, dpi, self.solid_page) {
            Some(mesh) => self.mesh(b, mesh),
            None => Ok(()),
        }
    }

    pub(super) fn dark_box(&mut self, b: Bounds, u: f32) -> Result<(), PaintError> {
        self.rounded(b, RADIUS, FACE, LINE, u)
    }

    /// `symbol` centred on `at`, `side` logical pixels wide.
    pub(super) fn symbol(
        &mut self,
        symbol: Symbol,
        at: [f32; 2],
        side: f32,
        color: Rgba,
    ) -> Result<(), PaintError> {
        let half = side * 0.5;
        let bounds = [at[0] - half, at[1] - half, at[0] + half, at[1] + half];
        let dpi = self.metrics.dpi_scale.get();
        match vector_icons::mesh(symbol, side, dpi, self.solid_page, color) {
            Some(mesh) => self.mesh(bounds, mesh),
            None => Ok(()),
        }
    }

    /// A button's face in its current state, lit when hovered, focused or the resting main one.
    fn plate_face(
        &mut self,
        state: Interaction,
        lit: bool,
        b: Bounds,
        u: f32,
    ) -> Result<(), PaintError> {
        let motion = self.feedback(state, true, false, Kind::Button);
        let glow = if lit {
            1.0
        } else {
            motion.hover.max(motion.focus)
        };
        let fill = mix(mix(FACE, FACE_LIT, glow), FACE_PRESSED, motion.press);
        let line = mix(LINE, LINE_LIT, glow.max(motion.press));
        self.rounded(b, RADIUS, fill, line, u)
    }

    /// A button with its icon and label centred together.
    pub(super) fn plate_button(
        &mut self,
        view: &MenuView,
        b: Bounds,
        button: Button<'_>,
        u: f32,
    ) -> Result<(), PaintError> {
        let state = self.interaction(view, Some(button.action));
        self.plate_face(state, false, b, u)?;
        let icon = button.symbol.map_or(0.0, |_| ICON * u);
        let gap = if icon > 0.0 { 12.0 * u } else { 0.0 };
        let room = (b[2] - b[0] - icon - gap - 16.0 * u).max(1.0);
        // A translated label shrinks rather than leaving its button.
        let natural = self.plain_width(button.label, LABEL * u, true)?;
        let text = LABEL * u * (room / natural.max(1.0)).min(1.0);
        let width = natural.min(room);
        let left = (b[0] + b[2] - icon - gap - width) * 0.5;
        let middle = (b[1] + b[3]) * 0.5;
        if let Some(symbol) = button.symbol {
            let color = if button.color == WHITE {
                DIM
            } else {
                button.color
            };
            self.symbol(symbol, [left + icon * 0.5, middle], icon, color)?;
        }
        self.plain_text(
            button.label,
            [left + icon + gap, middle + 1.5 * u],
            text,
            true,
            button.color,
        )?;
        self.hit(button.action, b)
    }

    /// A square button showing only an icon, with a blue dot when it has `news`.
    pub(super) fn plate_icon(
        &mut self,
        view: &MenuView,
        at: [f32; 2],
        symbol: Symbol,
        action: MenuAction,
        news: bool,
        u: f32,
    ) -> Result<(), PaintError> {
        let side = SQUARE * u;
        let b = [at[0], at[1], at[0] + side, at[1] + side];
        let state = self.interaction(view, Some(action));
        self.plate_face(state, false, b, u)?;
        let centre = [at[0] + side * 0.5, at[1] + side * 0.5];
        self.symbol(symbol, centre, side * 0.5, WHITE)?;
        if news {
            let dot = 9.0 * u;
            let corner = [b[2] - dot - 5.0 * u, b[1] + 5.0 * u];
            let bounds = [corner[0], corner[1], corner[0] + dot, corner[1] + dot];
            self.rounded(bounds, 4.5, BLUE, [0; 4], u)?;
        }
        self.hit(action, b)
    }

    /// The signed-in player's name as a button, from `at`.
    pub(super) fn plate_account(
        &mut self,
        view: &MenuView,
        at: [f32; 2],
        label: &str,
        action: MenuAction,
        limit: f32,
        u: f32,
    ) -> Result<(), PaintError> {
        let text = 15.5 * u;
        let natural = self.plain_width(label, text, true)?;
        let width = natural.min(limit - 88.0 * u).max(1.0);
        let side = SQUARE * u;
        let right = at[0] + (width + 88.0 * u).max(170.0 * u);
        let b = [at[0], at[1], right, at[1] + side];
        let state = self.interaction(view, Some(action));
        self.plate_face(state, false, b, u)?;
        let middle = at[1] + side * 0.5;
        self.symbol(Symbol::Player, [at[0] + 22.0 * u, middle], 20.0 * u, WHITE)?;
        let fitted = text * (width / natural.max(1.0));
        self.plain_text(
            label,
            [at[0] + 42.0 * u, middle + 1.5 * u],
            fitted,
            true,
            WHITE,
        )?;
        self.symbol(Symbol::Down, [right - 18.0 * u, middle], 15.0 * u, DIM)?;
        self.hit(action, b)
    }

    /// The client's title art, or its name without the art, centred on `centre`.
    pub(super) fn plate_logo(
        &mut self,
        centre: [f32; 2],
        width: f32,
        u: f32,
    ) -> Result<(), PaintError> {
        let Some(icon) = self.title_artwork else {
            let size = width / 7.0;
            let name = launcher::PRODUCT_NAME;
            let drawn = self.plain_width(name, size, true)?;
            return self.plain_text(name, [centre[0] - drawn * 0.5, centre[1]], size, true, BLUE);
        };
        let ratio =
            f32::from(icon.uv[2] - icon.uv[0]) / f32::from((icon.uv[3] - icon.uv[1]).max(1));
        // Art of another shape keeps clear of the controls below it.
        let height = (width / ratio).min(110.0 * u);
        let half = [height * ratio * 0.5, height * 0.5];
        self.icon_ref(
            icon,
            [
                centre[0] - half[0],
                centre[1] - half[1],
                centre[0] + half[0],
                centre[1] + half[1],
            ],
        )
    }

    /// The client's version in the bottom left corner.
    pub(super) fn plate_version(&mut self, size: [f32; 2], u: f32) -> Result<(), PaintError> {
        let app = format!("{} {}", launcher::PRODUCT_NAME, launcher::PRODUCT_VERSION);
        let at = [18.0 * u, size[1] - 32.0 * u];
        self.plain_text(&app, at, CAPTION * u, false, DIM)
    }
}
