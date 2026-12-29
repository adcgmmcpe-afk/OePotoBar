//! Neutral form rows fit their wrapped content and keep native divider bevels.

use super::super::theme::{BORDER, DISABLED, EDGE};
use super::*;
use crate::images::HARDCORE_ICON;

pub(super) fn row(
    canvas: &mut Canvas<'_>,
    area: Bounds,
    y: f32,
    draw: impl FnOnce(&mut Canvas<'_>, Bounds) -> Result<f32, PaintError>,
) -> Result<f32, PaintError> {
    let edge = canvas.r(EDGE);
    let pad = canvas.r(2.4);
    let vertical = canvas.r(1.2);
    let end = draw(
        canvas,
        [area[0] + pad, y + vertical, area[2] - pad, area[3]],
    )? + vertical;
    let bounds = [area[0], y, area[2], end + edge * 2.0];
    canvas.fill(
        [
            area[0] + pad,
            bounds[3] - edge * 0.5,
            area[2] - pad,
            bounds[3],
        ],
        BORDER,
    )?;
    Ok(bounds[3])
}

pub(super) fn hardcore(canvas: &mut Canvas<'_>, area: Bounds) -> Result<f32, PaintError> {
    let width = canvas.r(6.4);
    let gap = canvas.r(1.6);
    let label_area = [area[0], area[1], area[2] - width - gap, area[3]];
    let y = label(canvas, "Hardcore", label_area, area[1])?;
    let end = caption(
        canvas,
        "You can't respawn if you die. Good luck! You'll need it.",
        label_area,
        y,
    )?;
    let at = [area[2] - width, (area[1] + end - canvas.r(3.2)) * 0.5];
    let rail = [
        at[0] + canvas.r(0.2),
        at[1] + canvas.r(0.2),
        area[2] - canvas.r(0.2),
        at[1] + canvas.r(3.0),
    ];
    canvas.shape(rail, 1.4, DISABLED.shadow, BORDER)?;
    let side = canvas.r(1.6);
    let thumb = [at[0], at[1], at[0] + canvas.r(3.2), at[1] + canvas.r(3.2)];
    let x = (thumb[0] + thumb[2] - side) * 0.5;
    let y = (thumb[1] + thumb[3] - side) * 0.5;
    canvas.sprite(HARDCORE_ICON, [x, y, x + side, y + side], [255; 4])?;
    Ok(end.max(thumb[3]))
}
