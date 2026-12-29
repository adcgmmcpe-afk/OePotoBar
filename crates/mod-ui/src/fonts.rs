//! Shared typography for authored mod surfaces, independent of server glyph overrides.

use assets::RuntimeFontCatalog;
use std::sync::{Arc, OnceLock};

const INTER: &[u8] = include_bytes!("../../../assets/fonts/InterVariable.ttf");
const NOTO: &[u8] = include_bytes!("../../../assets/fonts/NotoSans-Regular.ttf");

type Rasterizer = fn(&[u8], f32, u32, u32) -> Result<RuntimeFontCatalog, String>;

/// The shipped faces by the name surfaces select them with.
const FACES: [(&str, &[u8], Rasterizer); 3] = [
    (
        ui::mod_panel::SANS_FONT_NAME,
        INTER,
        assets::rasterize_outline_font,
    ),
    (
        ui::mod_panel::NOTO_FONT_NAME,
        NOTO,
        assets::rasterize_outline_font,
    ),
    (
        ui::mod_panel::NOTO_BOLD_FONT_NAME,
        NOTO,
        assets::rasterize_bold_outline_font,
    ),
];

/// Adds the shipped faces while preserving all existing default and named fonts.
/// Rasterization happens once during UI initialization, before any frame is painted.
pub fn install(base: Arc<RuntimeFontCatalog>) -> Result<Arc<RuntimeFontCatalog>, String> {
    if FACES
        .iter()
        .all(|(name, ..)| base.named_fonts().contains_key(*name))
    {
        return Ok(base);
    }
    static RASTERS: OnceLock<Result<Vec<RuntimeFontCatalog>, String>> = OnceLock::new();
    let rasters = RASTERS
        .get_or_init(|| {
            FACES
                .iter()
                .map(|(_, source, rasterize)| {
                    rasterize(source, 18.0, 2, render_model::UI_LOCAL_FONT_PAGE_SIDE)
                })
                .collect()
        })
        .as_ref()
        .map_err(Clone::clone)?;
    let mut font = base;
    for ((name, ..), raster) in FACES.iter().zip(rasters) {
        if !font.named_fonts().contains_key(*name) {
            font = font
                .with_named_font(name, raster)
                .map(Arc::new)
                .map_err(|error| error.to_string())?;
        }
    }
    Ok(font)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn authored_sans_has_antialiased_texels_and_is_installed_only_once() {
        let source = assets::rasterize_outline_font(
            include_bytes!("../../../assets/fonts/InterVariable.ttf"),
            18.0,
            2,
            render_model::UI_LOCAL_FONT_PAGE_SIDE,
        )
        .unwrap();
        let base = Arc::new(source);
        let font = install(Arc::clone(&base)).unwrap();
        assert_eq!(font.glyph('A'), base.glyph('A'));
        let sans = font.font_named(ui::mod_panel::SANS_FONT_NAME);
        assert!(sans.linear_sampling());
        for character in ['A', 'g', 'y'] {
            let glyph = sans.glyph(character).unwrap();
            let page = &sans.pages()[glyph.page as usize];
            let [left, top, right, bottom] = glyph.uv.map(usize::from);
            for y in top..bottom {
                for x in left..right {
                    if x == left || x == right - 1 || y == top || y == bottom - 1 {
                        assert_eq!(
                            page.pixels.texel(y * page.width as usize + x).unwrap()[3],
                            0,
                            "filtered glyph {character} needs transparent room around its ink"
                        );
                    }
                }
            }
        }
        for page in sans.pages() {
            for index in 0..(page.width as usize * page.height as usize) {
                assert_eq!(
                    page.pixels.texel(index).unwrap()[..3],
                    [255; 3],
                    "filtered monochrome glyphs need white transparent gutters"
                );
            }
        }
        assert!(sans.pages().iter().any(|page| {
            (0..(page.width as usize * page.height as usize))
                .any(|index| (1..255).contains(&page.pixels.texel(index).unwrap()[3]))
        }));
        assert!(Arc::ptr_eq(&font, &install(Arc::clone(&font)).unwrap()));
    }

    /// Characters missing from the face are rasterized from `?` under their own codepoint.
    #[test]
    fn authored_sans_draws_western_european_text_rather_than_its_fallback() {
        let source = assets::rasterize_outline_font(
            include_bytes!("../../../assets/fonts/InterVariable.ttf"),
            18.0,
            2,
            render_model::UI_LOCAL_FONT_PAGE_SIDE,
        )
        .unwrap();
        let shape = |character| {
            let glyph = source.glyph(character).expect("a glyph in the atlas");
            (glyph.bearing, glyph.advance_64)
        };
        for character in "\u{b0}éèêëàâçùûôîïÉÈÀÇœŒ«»ñüß’–€".chars() {
            assert_ne!(shape(character), shape('?'), "{character}");
        }
    }

    #[test]
    fn the_bold_face_has_more_ink_and_the_same_advances() {
        let base = assets::rasterize_outline_font(NOTO, 18.0, 2, 512).unwrap();
        let font = install(Arc::new(base)).unwrap();
        let measure = |name| {
            let face = font.font_named(name);
            let glyph = face.glyph('l').unwrap();
            let page = &face.pages()[glyph.page as usize];
            let [left, top, right, bottom] = glyph.uv.map(usize::from);
            let ink: u32 = (top..bottom)
                .flat_map(|y| (left..right).map(move |x| y * page.width as usize + x))
                .map(|texel| u32::from(page.pixels.texel(texel).unwrap()[3]))
                .sum();
            (ink, glyph.advance_64)
        };
        let regular = measure(ui::mod_panel::NOTO_FONT_NAME);
        let bold = measure(ui::mod_panel::NOTO_BOLD_FONT_NAME);
        assert!(bold.0 > regular.0 * 5 / 4, "{bold:?} {regular:?}");
        assert_eq!(bold.1, regular.1);
    }
}
