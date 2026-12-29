//! Composes the tiles around the player into one square picture.

use super::tiles::{SIDE as TILE, Tile};

/// Texels along each side of the picture.
pub const SIDE: usize = mod_api::MAX_HUD_IMAGE_SIDE as usize;
const ROW: usize = SIDE * 4;
/// Tiles that keep a slot; the widest view needs nine by nine.
const GRID: i32 = 16;

/// Tiles by column, in slots that columns far apart share.
pub struct Tiles(Vec<Option<Box<Tile>>>);

impl Default for Tiles {
    fn default() -> Self {
        Self((0..GRID * GRID).map(|_| None).collect())
    }
}

fn slot(x: i32, z: i32) -> usize {
    (z.rem_euclid(GRID) * GRID + x.rem_euclid(GRID)) as usize
}

impl Tiles {
    pub fn get(&self, x: i32, z: i32) -> Option<&Tile> {
        self.0[slot(x, z)]
            .as_deref()
            .filter(|tile| (tile.x, tile.z) == (x, z))
    }

    /// Keeps `tile`, shaded with its northern neighbour, and reshades the row south of it.
    pub fn insert(&mut self, mut tile: Box<Tile>) {
        let (x, z) = (tile.x, tile.z);
        let north = self.get(x, z - 1).map(Tile::south);
        tile.shade(TILE, north.as_ref());
        let south = tile.south();
        self.0[slot(x, z)] = Some(tile);
        if let Some(next) = self.0[slot(x, z + 1)]
            .as_deref_mut()
            .filter(|next| (next.x, next.z) == (x, z + 1))
        {
            next.shade(1, Some(&south));
        }
    }
}

/// Paints the view centred on texel `center`, at `zoom` texels per block, into `pixels`.
/// Cells without a known block stay transparent, as does everything outside a `round` view.
pub fn paint(tiles: &Tiles, center: [i32; 2], zoom: i32, round: bool, pixels: &mut Vec<u8>) {
    pixels.clear();
    pixels.resize(ROW * SIDE, 0);
    let origin = center.map(|center| center - SIDE as i32 / 2);
    let mut last = None;
    for row in 0..SIDE {
        let block = (origin[1] + row as i32).div_euclid(zoom);
        if last == Some(block) {
            pixels.copy_within((row - 1) * ROW..row * ROW, row * ROW);
        } else {
            let line = &mut pixels[row * ROW..][..ROW];
            paint_row(tiles, origin[0], block, zoom, line);
        }
        last = Some(block);
    }
    if round {
        cut_round(pixels);
    }
}

/// One texel row across the tiles holding block row `z`.
fn paint_row(tiles: &Tiles, origin: i32, z: i32, zoom: i32, line: &mut [u8]) {
    let side = TILE as i32;
    let from = z.rem_euclid(side) as usize * TILE * 4;
    let mut texel = 0;
    while texel < SIDE as i32 {
        let block = (origin + texel).div_euclid(zoom);
        let column = block.div_euclid(side);
        let end = ((column + 1) * side * zoom - origin).min(SIDE as i32);
        if let Some(tile) = tiles.get(column, z.div_euclid(side)) {
            let source = &tile.pixels[from..from + TILE * 4];
            if zoom == 1 {
                let first = block.rem_euclid(side) as usize * 4;
                let bytes = (end - texel) as usize * 4;
                line[texel as usize * 4..][..bytes].copy_from_slice(&source[first..first + bytes]);
            } else {
                // Each block fills `zoom` texels, fewer where the view cuts it.
                let zoom = zoom as usize;
                let cells = &source.as_chunks::<4>().0[block.rem_euclid(side) as usize..];
                let texels = &mut line.as_chunks_mut::<4>().0[texel as usize..end as usize];
                let cut = zoom - (origin + texel).rem_euclid(zoom as i32) as usize;
                let (first, rest) = texels.split_at_mut(cut.min(texels.len()));
                first.fill(cells[0]);
                for (wide, cell) in rest.chunks_mut(zoom).zip(&cells[1..]) {
                    for texel in wide {
                        *texel = *cell;
                    }
                }
            }
        }
        texel = end;
    }
}

/// Clears everything outside a circle that ends under the rim however the picture slides.
fn cut_round(pixels: &mut [u8]) {
    let middle = SIDE as f32 / 2.0;
    let radius = middle - 2.2;
    for (row, line) in pixels.as_chunks_mut::<ROW>().0.iter_mut().enumerate() {
        let away = row as f32 + 0.5 - middle;
        let half = (radius * radius - away * away).max(0.0).sqrt();
        let edge = ((middle - half).round() as usize).min(SIDE / 2) * 4;
        line[..edge].fill(0);
        line[ROW - edge..].fill(0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::minimap::tiles::tests::{column, scan, section};

    fn tile(x: i32, z: i32) -> Box<Tile> {
        let mut tile = scan(
            column(vec![section(0, |_, y, _| u32::from(y == 0))]),
            i32::MAX,
        );
        (tile.x, tile.z) = (x, z);
        tile
    }

    fn alpha(pixels: &[u8], x: usize, z: usize) -> u8 {
        pixels[z * ROW + x * 4 + 3]
    }

    #[test]
    fn a_view_shows_known_columns_where_they_lie() {
        let mut tiles = Tiles::default();
        tiles.insert(tile(-1, 0));
        let mut pixels = Vec::new();
        for zoom in 1..=4 {
            paint(&tiles, [0, 0], zoom, false, &mut pixels);
            let (middle, reach) = (SIDE / 2, 16 * zoom as usize);
            assert_eq!(alpha(&pixels, middle - 1, middle), 255);
            assert_eq!(alpha(&pixels, middle - reach, middle + reach - 1), 255);
            assert_eq!(alpha(&pixels, middle, middle), 0, "east is unknown");
            assert_eq!(
                alpha(&pixels, middle - 1, middle - 1),
                0,
                "north is unknown"
            );
            if reach < middle {
                assert_eq!(alpha(&pixels, middle - reach - 1, middle), 0);
            }
        }
    }

    #[test]
    fn a_round_view_has_empty_corners() {
        let mut tiles = Tiles::default();
        for x in -5..5 {
            for z in -5..5 {
                tiles.insert(tile(x, z));
            }
        }
        let mut pixels = Vec::new();
        paint(&tiles, [3, -7], 1, true, &mut pixels);
        assert_eq!(alpha(&pixels, 0, 0), 0);
        assert_eq!(alpha(&pixels, SIDE - 1, SIDE - 1), 0);
        assert_eq!(alpha(&pixels, SIDE / 2, 2), 255);
        assert_eq!(alpha(&pixels, SIDE - 3, SIDE / 2), 255);
    }

    #[test]
    fn far_columns_replace_the_slot_they_share() {
        let mut tiles = Tiles::default();
        tiles.insert(tile(1, 1));
        tiles.insert(tile(1 + GRID, 1));
        assert!(tiles.get(1, 1).is_none());
        assert!(tiles.get(1 + GRID, 1).is_some());
    }
}
