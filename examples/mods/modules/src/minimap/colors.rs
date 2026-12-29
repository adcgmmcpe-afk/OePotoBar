//! The map colour of each block, close to the game's own filled maps.

type Rgb = [u8; 3];

const GRASS: Rgb = [127, 178, 56];
const SAND: Rgb = [247, 233, 163];
const COBWEB: Rgb = [199, 199, 199];
const LAVA: Rgb = [255, 90, 0];
const ICE: Rgb = [160, 160, 255];
const METAL: Rgb = [167, 167, 167];
const PLANT: Rgb = [0, 124, 0];
const SNOW: Rgb = [255, 255, 255];
const CLAY: Rgb = [164, 168, 184];
const DIRT: Rgb = [151, 109, 77];
const STONE: Rgb = [112, 112, 112];
const WATER: Rgb = [64, 64, 255];
const WOOD: Rgb = [143, 119, 72];
const QUARTZ: Rgb = [255, 252, 245];
const DEEPSLATE: Rgb = [100, 100, 100];
const NETHER: Rgb = [112, 2, 0];
const PODZOL: Rgb = [129, 86, 49];
const BLACK: Rgb = [25, 25, 25];

/// Blocks a map looks through, matched as whole names.
const CLEAR: &[&str] = &[
    "air",
    "cave_air",
    "void_air",
    "barrier",
    "structure_void",
    "light_block",
    "lever",
    "tripwire",
    "trip_wire",
    "tripwire_hook",
    "redstone_wire",
    "ladder",
    "frame",
    "glow_frame",
    "end_rod",
    "chain",
    "iron_chain",
    "iron_bars",
    "bubble_column",
];
/// Blocks a map looks through, matched anywhere in the name.
const CLEAR_PARTS: &[&str] = &[
    "glass",
    "torch",
    "rail",
    "button",
    "light_block",
    "candle",
    "skull",
    "_head",
    "flower_pot",
];

/// Dye names with their map colours; longer names come before the names they contain.
const DYES: &[(&str, Rgb)] = &[
    ("light_blue", [102, 153, 216]),
    ("light_gray", [153, 153, 153]),
    ("silver", [153, 153, 153]),
    ("white", [255, 255, 255]),
    ("orange", [216, 127, 51]),
    ("magenta", [178, 76, 216]),
    ("yellow", [229, 229, 51]),
    ("lime", [127, 204, 25]),
    ("pink", [242, 127, 165]),
    ("gray", [76, 76, 76]),
    ("cyan", [76, 127, 153]),
    ("purple", [127, 63, 178]),
    ("blue", [51, 76, 178]),
    ("brown", [102, 76, 51]),
    ("green", [102, 127, 51]),
    ("red", [153, 51, 51]),
    ("black", BLACK),
];
/// Families whose blocks take their dye's colour.
const DYED: &[&str] = &[
    "wool",
    "carpet",
    "concrete",
    "terracotta",
    "stained_hardened_clay",
    "shulker_box",
    "bed",
];

/// Name parts in order of precedence.
const PARTS: &[(&str, Rgb)] = &[
    ("water", WATER),
    ("seagrass", WATER),
    ("kelp", WATER),
    ("lava", LAVA),
    ("fire", LAVA),
    ("magma", NETHER),
    ("warped_nylium", [22, 126, 134]),
    ("warped_wart", [20, 180, 133]),
    ("warped", [58, 142, 140]),
    ("crimson_nylium", [189, 48, 49]),
    ("crimson", [148, 63, 97]),
    ("nether_wart", [153, 51, 51]),
    ("nether", NETHER),
    ("ancient_debris", BLACK),
    ("soul_", [102, 76, 51]),
    ("basalt", BLACK),
    ("blackstone", BLACK),
    ("obsidian", BLACK),
    ("coal_block", BLACK),
    ("bedrock", STONE),
    ("glowstone", SAND),
    ("snow", SNOW),
    ("powder_snow", SNOW),
    ("ice", ICE),
    ("dirt_with_roots", DIRT),
    ("grass_path", DIRT),
    ("mycelium", [127, 63, 178]),
    ("podzol", PODZOL),
    ("grass_block", GRASS),
    ("leaves", PLANT),
    ("sandstone", SAND),
    ("sand", SAND),
    ("birch", SAND),
    ("cherry", [209, 177, 161]),
    ("pale_oak", QUARTZ),
    ("bamboo", [229, 229, 51]),
    ("acacia", [216, 127, 51]),
    ("dark_oak", [102, 76, 51]),
    ("mangrove", [153, 51, 51]),
    ("spruce", PODZOL),
    ("jungle", DIRT),
    ("moss", [102, 127, 51]),
    ("azalea", PLANT),
    ("gravel", STONE),
    ("clay", CLAY),
    ("mud", [87, 92, 92]),
    ("farmland", DIRT),
    ("dirt", DIRT),
    ("granite", DIRT),
    ("diorite", QUARTZ),
    ("quartz", QUARTZ),
    ("calcite", QUARTZ),
    ("end_stone", SAND),
    ("end_brick", SAND),
    ("purpur", [178, 76, 216]),
    ("prismarine", [92, 219, 213]),
    ("diamond_block", [92, 219, 213]),
    ("beacon", [92, 219, 213]),
    ("emerald_block", [0, 217, 58]),
    ("lapis_block", [74, 128, 255]),
    ("gold_block", [250, 238, 77]),
    ("iron_block", METAL),
    ("redstone_block", LAVA),
    ("tnt", LAVA),
    ("copper", [216, 127, 51]),
    ("deepslate", DEEPSLATE),
    ("tuff", [57, 41, 35]),
    ("sculk", BLACK),
    ("brick_block", [153, 51, 51]),
    ("hay_block", [229, 229, 51]),
    ("pumpkin", [216, 127, 51]),
    ("melon", [127, 204, 25]),
    ("wheat", PLANT),
    ("carrots", PLANT),
    ("potatoes", PLANT),
    ("beetroot", PLANT),
    ("reeds", PLANT),
    ("cactus", PLANT),
    ("vine", PLANT),
    ("lily", PLANT),
    ("sapling", PLANT),
    ("fern", PLANT),
    ("bush", PLANT),
    ("flower", PLANT),
    ("tulip", PLANT),
    ("poppy", PLANT),
    ("dandelion", PLANT),
    ("grass", PLANT),
    ("web", COBWEB),
    ("planks", WOOD),
    ("log", WOOD),
    ("wood", WOOD),
    ("oak", WOOD),
    ("chest", WOOD),
    ("crafting_table", WOOD),
    ("bookshelf", WOOD),
    ("fence", WOOD),
];

/// The colour of a block by its identifier; none for blocks a map looks through.
pub fn of(identifier: &str) -> Option<Rgb> {
    let name = identifier
        .split_once(':')
        .map_or(identifier, |(_, name)| name);
    let has = |part: &&str| name.contains(part);
    if CLEAR.contains(&name) || CLEAR_PARTS.iter().any(has) {
        return None;
    }
    if DYED.iter().any(has)
        && let Some((_, color)) = DYES.iter().find(|(dye, _)| name.starts_with(dye))
    {
        return Some(*color);
    }
    let color = PARTS.iter().find(|(part, _)| name.contains(part));
    Some(color.map_or(STONE, |(_, color)| *color))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn common_blocks_read_like_a_filled_map() {
        for (name, color) in [
            ("minecraft:grass_block", Some(GRASS)),
            ("minecraft:water", Some(WATER)),
            ("minecraft:flowing_lava", Some(LAVA)),
            ("minecraft:stone", Some(STONE)),
            ("minecraft:oak_leaves", Some(PLANT)),
            ("minecraft:light_blue_wool", Some([102, 153, 216])),
            ("minecraft:black_concrete", Some(BLACK)),
            ("minecraft:netherrack", Some(NETHER)),
            ("minecraft:crimson_nylium", Some([189, 48, 49])),
            ("minecraft:deepslate", Some(DEEPSLATE)),
            ("minecraft:air", None),
            ("minecraft:white_stained_glass", None),
            ("minecraft:redstone_torch", None),
            ("custom:unknown", Some(STONE)),
        ] {
            assert_eq!(of(name), color, "{name}");
        }
    }

    /// An earlier name part that contains a later one would hide it.
    #[test]
    fn no_name_part_hides_a_later_one() {
        for (index, (later, color)) in PARTS.iter().enumerate() {
            let earlier = PARTS[..index].iter().find(|(part, _)| later.contains(part));
            assert!(
                earlier.is_none_or(|(_, hidden)| hidden == color),
                "{later} is hidden by {earlier:?}"
            );
        }
    }
}
