//! Skins drawn with a large cape on one 128-texel sheet, recognised without a model file.
//!
//! The body uses 64-texel detail across the top of the sheet, with the left limbs and outer layers
//! moved beside the right ones; the cape below it has five texels per model unit.

use std::{
    io::Cursor,
    sync::{Arc, LazyLock},
};

const MODEL: &[u8] = include_bytes!("cape_sheet.geo.json");
const SIDE: u32 = 128;
/// Beside the leg's top face: unused here, but part of the head on an ordinary sheet of this size.
const GAP: [u32; 4] = [0, 16, 4, 20];
/// The cape's outer face.
const CAPE: [u32; 4] = [23, 48, 73, 128];
/// Share of the cape face that must be drawn, which smaller cape layouts leave partly empty.
const DRAWN_PERCENT: usize = 90;

/// Returns the caped model when `png` is laid out for it.
pub fn model(png: &[u8]) -> Option<Arc<render_api::SkinGeometrySource>> {
    static PARSED: LazyLock<Option<Arc<render_api::SkinGeometrySource>>> =
        LazyLock::new(|| super::parse_skin_geometry(MODEL, None).ok());
    let mut reader = image::ImageReader::with_format(Cursor::new(png), image::ImageFormat::Png);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(SIDE);
    limits.max_image_height = Some(SIDE);
    reader.limits(limits);
    let sheet = reader.decode().ok()?.to_rgba8();
    if sheet.dimensions() != (SIDE, SIDE) {
        return None;
    }
    let drawn = |[left, top, right, bottom]: [u32; 4]| {
        (top..bottom)
            .flat_map(|y| (left..right).map(move |x| (x, y)))
            .filter(|&(x, y)| sheet.get_pixel(x, y).0[3] != 0)
            .count()
    };
    let area = ((CAPE[2] - CAPE[0]) * (CAPE[3] - CAPE[1])) as usize;
    (drawn(GAP) == 0 && drawn(CAPE) * 100 >= area * DRAWN_PERCENT)
        .then(|| PARSED.clone())
        .flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A sheet of `side` texels drawn only inside `areas`.
    fn sheet(side: u32, areas: &[[u32; 4]]) -> Vec<u8> {
        let image = image::RgbaImage::from_fn(side, side, |x, y| {
            let inside = |a: &[u32; 4]| (a[0]..a[2]).contains(&x) && (a[1]..a[3]).contains(&y);
            image::Rgba([9, 9, 9, if areas.iter().any(inside) { 255 } else { 0 }])
        });
        let mut png = Cursor::new(Vec::new());
        image.write_to(&mut png, image::ImageFormat::Png).unwrap();
        png.into_inner()
    }

    #[test]
    fn only_the_large_cape_layout_gets_the_caped_model() {
        let model = model(&sheet(128, &[CAPE])).expect("a caped sheet");
        assert!(model.resource_patch.contains("cape_sheet"));
        let head = [0, 16, 64, 32];
        for (name, png) in [
            ("ordinary", sheet(128, &[head, [16, 32, 96, 64]])),
            ("fully opaque", sheet(128, &[[0, 0, 128, 128]])),
            ("smaller cape", sheet(128, &[[40, 60, 128, 128]])),
            ("classic", sheet(64, &[[0, 0, 64, 64]])),
            ("not an image", vec![1, 2, 3]),
        ] {
            assert!(super::model(&png).is_none(), "{name}");
        }
    }
}
