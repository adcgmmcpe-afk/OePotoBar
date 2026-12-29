//! Smooth text sized in logical pixels, for the screens drawn on a design grid.

use std::sync::Arc;

use super::{
    paint::{Canvas, MEASUREMENT_WIDTH_64, layout_width},
    theme::Rgba,
};
use ui_engine::engine::screen::PaintError;

impl Canvas<'_> {
    /// Lays out smooth text of `size` logical pixels wrapped and centred within `width`, or on
    /// one line without a width.
    pub(super) fn plain_layout(
        &mut self,
        value: &str,
        size: f32,
        bold: bool,
        width: Option<f32>,
    ) -> Result<Arc<ui::TextLayout>, PaintError> {
        let name = if bold {
            ui::mod_panel::NOTO_BOLD_FONT_NAME
        } else {
            ui::mod_panel::NOTO_FONT_NAME
        };
        let limit = width.map_or(MEASUREMENT_WIDTH_64, |width| layout_width(width, 1.0));
        let value = &*self.worded(value);
        let mut request = self.font_request(value, limit, name, size, size * 1.36)?;
        if width.is_some() {
            request.wrap.align = ui::TextLineAlign::Center;
        }
        self.layouts.layout(request).map_err(PaintError::Text)
    }

    /// The width of `value` as [`Self::plain_text`] draws it.
    pub(super) fn plain_width(
        &mut self,
        value: &str,
        size: f32,
        bold: bool,
    ) -> Result<f32, PaintError> {
        Ok(self.plain_layout(value, size, bold, None)?.size_64()[0] as f32 / 64.0)
    }

    /// One line of smooth text from `at`'s x, centred vertically on its y.
    pub(super) fn plain_text(
        &mut self,
        value: &str,
        at: [f32; 2],
        size: f32,
        bold: bool,
        color: Rgba,
    ) -> Result<(), PaintError> {
        if value.is_empty() {
            return Ok(());
        }
        let layout = self.plain_layout(value, size, bold, None)?;
        let [width, height] = layout.size_64().map(|value| value as f32 / 64.0);
        self.place_text(
            layout,
            [at[0], at[1] - height * 0.5],
            width + 1.0,
            color,
            false,
        )?;
        Ok(())
    }
}
