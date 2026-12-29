use super::{Bounds, Canvas, LoadingStage, PaintError};
use crate::images::{OVERWORLD_BLOCK_IMAGE, dimensions};

const SCENERY_TINT: [[u8; 4]; 2] = [[12, 14, 18, 160], [10, 12, 15, 182]];

/// Covers the window with the destination dimension's own scenery, where it is installed.
pub(super) fn scenery(
    canvas: &mut Canvas<'_>,
    size: [f32; 2],
    stage: LoadingStage,
    destination: Option<i32>,
) -> Result<bool, PaintError> {
    let Some(art) = destination
        .filter(|_| stage == LoadingStage::ChangingDimension)
        .and_then(dimensions::destination)
    else {
        return Ok(false);
    };
    let mut drawn = false;
    canvas.over_window(size, |canvas, bounds| {
        drawn = canvas.cover_sprite(art.background, bounds)?;
        if drawn {
            let tint = SCENERY_TINT.map(|color| canvas.appearance.backdrop(color));
            canvas.gradient(bounds, tint)?;
        }
        Ok(())
    })?;
    Ok(drawn)
}

pub(super) fn has_destination_art(canvas: &Canvas<'_>, dimension: i32) -> bool {
    canvas.destination_icon.is_some()
        || dimension == 0
            && canvas
                .originals
                .is_some_and(|originals| originals.sprites.contains_key(OVERWORLD_BLOCK_IMAGE))
}

/// The native grass image and existing item atlas supply matching block silhouettes.
pub(super) fn destination(
    canvas: &mut Canvas<'_>,
    bounds: Bounds,
    dimension: i32,
) -> Result<(), PaintError> {
    if dimension == 0 && canvas.fitted_sprite(OVERWORLD_BLOCK_IMAGE, bounds)? {
        return Ok(());
    }
    if let Some(icon) = canvas.destination_icon {
        let side = (bounds[2] - bounds[0]).min(bounds[3] - bounds[1]);
        let x = (bounds[0] + bounds[2] - side) * 0.5;
        let y = (bounds[1] + bounds[3] - side) * 0.5;
        canvas.icon_ref(icon, [x, y, x + side, y + side])?;
    }
    Ok(())
}
