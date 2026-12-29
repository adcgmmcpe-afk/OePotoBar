//! The highest visible block of each cell of a column, found a few sections per frame, and the
//! shaded 16 by 16 picture made from them.

use super::colors;
use mod_api::bindings::cinnabar::extension::terrain::{Column, ColumnSection, PackedStorage};
use std::collections::BTreeMap;

pub const SIDE: usize = 16;
const CELLS: usize = SIDE * SIDE;
/// Map brightness of a block below, level with and above its northern neighbour.
const SHADES: [u16; 3] = [180, 220, 255];

/// The colour of a block without a known name.
const UNNAMED: [u8; 3] = [112; 3];

/// Map colours by runtime ID; 0 is a block the map looks through.
pub type Palette = BTreeMap<u32, u32>;

/// Packs an opaque colour, so 0 stays free.
fn pack([r, g, b]: [u8; 3]) -> u32 {
    u32::from_le_bytes([r, g, b, u8::MAX])
}

/// Learns the names one answer brought.
pub fn learn(palette: &mut Palette, names: &Column) {
    for state in &names.states {
        let color = state
            .identifier
            .as_deref()
            .map_or(Some(UNNAMED), colors::of);
        palette.insert(state.runtime_id, color.map_or(0, pack));
    }
}

#[derive(Clone)]
pub struct Tile {
    pub x: i32,
    pub z: i32,
    pub revision: u64,
    /// The height the scan started from.
    pub ceiling: i32,
    /// When it was scanned, on the map's clock.
    pub read: f32,
    /// By `z * 16 + x`.
    heights: [i16; CELLS],
    colors: [u32; CELLS],
    /// RGBA rows from the north, `z` then `x`.
    pub pixels: [u8; CELLS * 4],
}

impl Tile {
    /// The lowest height found; none while a cell is empty.
    pub fn floor(&self) -> Option<i32> {
        self.colors
            .iter()
            .all(|color| *color != 0)
            .then(|| self.heights.iter().min().copied().map(i32::from))?
    }

    /// Shades rows `0..rows` against each cell's northern neighbour, the first against `north`.
    pub fn shade(&mut self, rows: usize, north: Option<&[i16; SIDE]>) {
        for cell in 0..rows * SIDE {
            let height = self.heights[cell];
            let behind = match cell.checked_sub(SIDE) {
                Some(behind) => self.heights[behind],
                None => north.map_or(height, |north| north[cell]),
            };
            let shade = SHADES[(height.cmp(&behind) as i8 + 1) as usize];
            let [r, g, b, a] = self.colors[cell].to_le_bytes();
            let lit = [r, g, b].map(|channel| (u16::from(channel) * shade / 255) as u8);
            self.pixels[cell * 4..][..4].copy_from_slice(&[lit[0], lit[1], lit[2], a]);
        }
    }

    /// Heights of the southern row, which shade the next tile's first one.
    pub fn south(&self) -> [i16; SIDE] {
        std::array::from_fn(|x| self.heights[CELLS - SIDE + x])
    }
}

/// What a scan needs next.
#[derive(Debug, PartialEq)]
pub enum Progress {
    More,
    /// Names of the states in this section.
    Names(i32),
    Done,
}

/// One column being scanned from its top section down.
pub struct Scan {
    column: Column,
    /// Sections left, the next one last.
    left: usize,
    empty: usize,
    tile: Box<Tile>,
}

/// The colour of each palette entry; none when one is not learned yet.
fn local(storage: &PackedStorage, palette: &Palette) -> Option<Vec<u32>> {
    storage
        .palette
        .iter()
        .map(|id| palette.get(id).copied())
        .collect()
}

impl Scan {
    pub fn new(column: Column, ceiling: i32, now: f32) -> Self {
        Self {
            left: column.sections.len(),
            empty: CELLS,
            tile: Box::new(Tile {
                x: column.x,
                z: column.z,
                revision: column.stamp.revision,
                ceiling,
                read: now,
                heights: [i16::MIN; CELLS],
                colors: [0; CELLS],
                pixels: [0; CELLS * 4],
            }),
            column,
        }
    }

    /// Whether some cell found no block.
    pub fn gaps(&self) -> bool {
        self.empty > 0
    }

    /// The column's position.
    pub fn column(&self) -> (i32, i32) {
        (self.tile.x, self.tile.z)
    }

    /// Gives blocks of `section` that no answer named the colour of stone, so the scan goes on.
    pub fn settle(&self, section: i32, palette: &mut Palette) {
        let layers = self
            .column
            .sections
            .iter()
            .filter(|entry| entry.y == section)
            .filter_map(|entry| entry.layers.first());
        for id in layers.flat_map(|layer| &layer.palette) {
            palette.entry(*id).or_insert(pack(UNNAMED));
        }
    }

    pub fn finish(self) -> Box<Tile> {
        self.tile
    }

    /// Scans down to and including the next section holding blocks.
    pub fn step(&mut self, palette: &Palette) -> Progress {
        while self.empty > 0 && self.left > 0 {
            let section = &self.column.sections[self.left - 1];
            if section.y * SIDE as i32 > self.tile.ceiling || section.layers.is_empty() {
                self.left -= 1;
                continue;
            }
            let Some(colors) = local(&section.layers[0], palette) else {
                return Progress::Names(section.y);
            };
            self.left -= 1;
            if colors.iter().any(|color| *color != 0) {
                self.empty -= fill(&mut self.tile, section, &colors);
                return Progress::More;
            }
        }
        Progress::Done
    }
}

/// Gives each still empty cell its highest visible block in `section`; returns how many got one.
fn fill(tile: &mut Tile, section: &ColumnSection, colors: &[u32]) -> usize {
    let storage = &section.layers[0];
    let bits = u32::from(storage.bits);
    let base = section.y * SIDE as i32;
    let top = tile.ceiling.saturating_sub(base).clamp(0, SIDE as i32 - 1) as usize;
    let per_word = if bits == 0 { 1 } else { 32 / bits as usize };
    let mask = if bits == 0 {
        0
    } else {
        u32::MAX >> (32 - bits)
    };
    let mut found = 0;
    for x in 0..SIDE {
        for z in 0..SIDE {
            let cell = z * SIDE + x;
            if tile.colors[cell] != 0 {
                continue;
            }
            let bottom = (x * SIDE + z) * SIDE;
            let (mut at, mut place) = ((bottom + top) / per_word, (bottom + top) % per_word);
            let mut word = storage.words.get(at).copied().unwrap_or(0);
            for y in (0..=top).rev() {
                let entry = (word >> (place as u32 * bits)) & mask;
                if place > 0 {
                    place -= 1;
                } else if y > 0 {
                    (at, place) = (at.saturating_sub(1), per_word - 1);
                    word = storage.words.get(at).copied().unwrap_or(0);
                }
                let color = colors.get(entry as usize).copied().unwrap_or(0);
                if color != 0 {
                    tile.colors[cell] = color;
                    tile.heights[cell] = (base + y as i32) as i16;
                    found += 1;
                    break;
                }
            }
        }
    }
    found
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use mod_api::bindings::cinnabar::extension::terrain::Stamp;

    pub const AIR: u32 = 10;
    pub const STONE: u32 = 11;
    const GLASS: u32 = 12;

    pub fn palette() -> Palette {
        [(AIR, 0), (STONE, pack([100; 3])), (GLASS, 0)].into()
    }

    /// A section whose cell `(x, y, z)` holds the palette entry `block` returns.
    pub fn section(y: i32, block: impl Fn(usize, usize, usize) -> u32) -> ColumnSection {
        let mut words = vec![0; CELLS * SIDE / 16];
        for index in 0..CELLS * SIDE {
            let entry = block(index / CELLS, index % SIDE, index / SIDE % SIDE);
            words[index / 16] |= entry << (index % 16 * 2);
        }
        ColumnSection {
            y,
            layers: vec![PackedStorage {
                bits: 2,
                words,
                palette: vec![AIR, STONE, GLASS],
            }],
        }
    }

    pub fn column(sections: Vec<ColumnSection>) -> Column {
        Column {
            stamp: Stamp {
                session: 1,
                dimension: 0,
                registry: 1,
                revision: 5,
            },
            x: 0,
            z: 0,
            complete: true,
            sections,
            state_count: 0,
            states: Vec::new(),
            biomes: Vec::new(),
            block_entity_count: 0,
            block_entities: Vec::new(),
            block_entity_nbt: Vec::new(),
        }
    }

    pub fn scan(column: Column, ceiling: i32) -> Box<Tile> {
        let mut scan = Scan::new(column, ceiling, 0.0);
        while scan.step(&palette()) == Progress::More {}
        scan.finish()
    }

    #[test]
    fn a_scan_finds_the_highest_visible_block_of_each_cell() {
        let sections = vec![
            section(3, |_, _, _| 1),
            // One block at (2, 70, 5) under glass, air elsewhere.
            section(4, |x, y, z| match (x, y, z) {
                (2, 6, 5) => 1,
                (2, 7, 5) => 2,
                _ => 0,
            }),
            ColumnSection {
                y: 5,
                layers: Vec::new(),
            },
        ];
        let tile = scan(column(sections), i32::MAX);
        assert_eq!(tile.heights[5 * SIDE + 2], 70);
        assert_eq!(tile.heights[2 * SIDE + 5], 63);
        assert_eq!(tile.floor(), Some(63));
    }

    #[test]
    fn a_ceiling_hides_the_roof_above_it() {
        let sections = vec![
            section(2, |_, y, _| u32::from(y == 4)),
            section(7, |_, _, _| 1),
        ];
        assert_eq!(scan(column(sections), 60).heights[0], 36);
    }

    #[test]
    fn unknown_blocks_ask_for_names_before_scanning() {
        let mut scan = Scan::new(column(vec![section(-4, |_, _, _| 1)]), i32::MAX, 0.0);
        let mut palette = Palette::new();
        assert_eq!(scan.step(&palette), Progress::Names(-4));
        palette = tests::palette();
        assert_eq!(scan.step(&palette), Progress::More);
        assert_eq!(scan.step(&palette), Progress::Done);
    }

    #[test]
    fn slopes_are_shaded_from_the_north() {
        let steps = column(vec![section(0, |_, y, z| u32::from(y <= z.min(3)))]);
        let mut tile = scan(steps, i32::MAX);
        tile.shade(SIDE, Some(&[9; SIDE]));
        let shade = |z: usize| tile.pixels[z * SIDE * 4];
        assert_eq!([shade(0), shade(1), shade(9)], [70, 100, 86]);
    }
}
