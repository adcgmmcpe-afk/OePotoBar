//! Shared flat category faces keep press and selection brightness continuous.

use super::motion::{Feedback, mix, opacity};
use super::paint::{Bounds, Canvas};
use super::theme::{ACCENT, CONTROL_RADIUS, EDGE, NEUTRAL80};
use ui_engine::engine::screen::PaintError;

pub(super) fn background(
    canvas: &mut Canvas<'_>,
    row: Bounds,
    motion: Feedback,
) -> Result<(), PaintError> {
    background_on(canvas, row, motion, NEUTRAL80.fill)
}

pub(super) fn transparent_background(
    canvas: &mut Canvas<'_>,
    row: Bounds,
    motion: Feedback,
) -> Result<(), PaintError> {
    background_on(canvas, row, motion, [0; 4])
}

fn background_on(
    canvas: &mut Canvas<'_>,
    row: Bounds,
    motion: Feedback,
    idle: super::theme::Rgba,
) -> Result<(), PaintError> {
    let role = canvas.role(NEUTRAL80);
    let idle = if idle[3] == 0 {
        [role.hovered[0], role.hovered[1], role.hovered[2], 0]
    } else {
        canvas.appearance.surface(idle)
    };
    let fill = mix(
        idle,
        role.hovered,
        motion.hover.max(motion.press).max(motion.selected),
    );
    let inset = [canvas.r(0.6), canvas.r(EDGE)];
    canvas.shape(
        [
            row[0] + inset[0],
            row[1] + inset[1],
            row[2] - inset[0],
            row[3] - inset[1],
        ],
        CONTROL_RADIUS,
        fill,
        [0; 4],
    )?;
    if motion.selected > 0.0 {
        let middle = (row[1] + row[3]) * 0.5;
        let half = canvas.r(1.2).min((row[3] - row[1]) * 0.3);
        canvas.shape(
            [
                row[0] + inset[0],
                middle - half,
                row[0] + inset[0] + canvas.r(0.4),
                middle + half,
            ],
            0.2,
            opacity(ACCENT, motion.selected),
            [0; 4],
        )?;
    }
    Ok(())
}
