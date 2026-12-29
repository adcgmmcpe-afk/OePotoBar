//! Round radio buttons with an accent face and a white centre while selected.

use super::motion::{Kind, mix, opacity};
use super::paint::Canvas;
use super::theme::{self, Rgba};
use super::widgets::Interaction;
use ui_engine::engine::screen::PaintError;

#[cfg(test)]
mod tests;

/// How far in rem the control reaches from its centre, focus ring included.
pub(super) const REACH: f32 = 1.8;

pub(super) fn draw(
    canvas: &mut Canvas<'_>,
    centre: [f32; 2],
    checked: bool,
    state: Interaction,
    enabled: bool,
) -> Result<(), PaintError> {
    let motion = canvas.feedback(state, enabled, checked, Kind::Radio);
    let mut disc = |radius: f32, fill: Rgba, border: Rgba| {
        let reach = canvas.r(radius);
        canvas.shape(
            [
                centre[0] - reach,
                centre[1] - reach,
                centre[0] + reach,
                centre[1] + reach,
            ],
            radius,
            fill,
            border,
        )
    };
    if motion.focus > 0.0 {
        disc(REACH, [0; 4], opacity(theme::OUTLINE, motion.focus))?;
    }
    let off = motion.color(
        theme::NEUTRAL100,
        theme::SECONDARY.hovered,
        theme::SECONDARY.pressed,
    );
    let on = motion.color(
        theme::PRIMARY_ROLE.fill,
        theme::PRIMARY_ROLE.hovered,
        theme::PRIMARY_ROLE.pressed,
    );
    let (fill, border, dot) = if enabled {
        (
            mix(off, on, motion.selected),
            mix(
                theme::SECONDARY.border,
                theme::PRIMARY_ROLE.border,
                motion.selected,
            ),
            theme::TEXT,
        )
    } else {
        (
            theme::DISABLED.fill,
            theme::DISABLED.shadow,
            theme::DISABLED.text,
        )
    };
    disc(1.2, fill, border)?;
    if motion.selected > 0.0 {
        let scale = 0.75 + 0.25 * motion.selected;
        disc(0.5 * scale, opacity(dot, motion.selected), [0; 4])?;
    }
    Ok(())
}
