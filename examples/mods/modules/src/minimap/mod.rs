//! Minimap: the terrain the client already holds around the player, seen from above. It shows
//! no players or creatures. Columns are read one at a time and kept, and the picture is only
//! painted again when the player crosses a texel or a column changes.

mod colors;
mod picture;
mod tiles;

use crate::{
    patch::Patch,
    registry::{COLORS, MAP_SIDE, MAX_WAYPOINTS, MINIMAP, minimap},
    store::{Slot, Store},
};
use mod_api::bindings::cinnabar::extension::{
    hud::{self, Image},
    player_state::{WorldObservation, read_motion},
    terrain::{
        ColumnArea, ColumnParts, ColumnQuery, ColumnResult, ReadError, list_columns, read_column,
    },
};
use picture::Tiles;
use tiles::{Palette, Progress, Scan};

const NETHER: i32 = 1;
/// Seconds between two lists of the columns around the player.
const LIST_SECONDS: f32 = 0.5;
/// Seconds before a column that keeps changing is read again.
const REREAD_SECONDS: f32 = 2.0;
/// Seconds between two moves of the picture, about 120 a second.
const MOVE_SECONDS: f32 = 0.008;
/// How far the player climbs or falls in the Nether before its columns are read again.
const NETHER_STEP: i32 = 6;
/// GUI units per texel, with one texel of margin hidden under the rim on each side.
const TEXEL: f32 = MAP_SIDE / picture::SIDE as f32;
/// The picture's scale that hides that margin.
const OVERSCAN: f32 = picture::SIDE as f32 / (picture::SIDE - 2) as f32;

/// What the last HUD update showed.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Pose {
    shift: [f32; 2],
    turn: f32,
    arrow: f32,
    north: [f32; 2],
}

#[derive(Default)]
pub struct Minimap {
    session: (u64, i32),
    registry: u64,
    palette: Palette,
    tiles: Tiles,
    /// Columns to read, the next one last.
    queue: Vec<(i32, i32)>,
    scan: Option<Scan>,
    /// Whether the scan only received the column's upper sections.
    partial: bool,
    /// A column to read whole because its upper sections had gaps.
    deep: Option<(i32, i32)>,
    /// The section whose block names are being read, and the next page of them.
    naming: Option<(i32, u32)>,
    clock: f32,
    listed: f32,
    moved: f32,
    /// The texel, zoom and shape last painted.
    painted: Option<([i32; 2], i32, bool)>,
    stale: bool,
    pose: Option<Pose>,
    /// Where each waypoint's mark was last put; none when hidden.
    marks: Option<[Option<[f32; 2]>; MAX_WAYPOINTS]>,
    block: Option<[i32; 3]>,
    image: Vec<u8>,
}

/// Degrees within half a turn of zero, in half-degree steps.
fn turn(degrees: f32) -> f32 {
    let wrapped = (degrees + 180.0).rem_euclid(360.0) - 180.0;
    (wrapped * 2.0).round() / 2.0
}

/// How the picture lies for a player at `texel` looking `yaw` degrees left of north.
fn pose(texel: [f32; 2], yaw: f32, turning: bool) -> Pose {
    let round = |value: f32| (value * 20.0).round() / 20.0;
    let shift = texel.map(|texel| round(-(texel - texel.floor()) * TEXEL));
    let half = MAP_SIDE / 2.0;
    if turning {
        let turn = turn(yaw);
        let (sin, cos) = turn.to_radians().sin_cos();
        Pose {
            shift,
            turn,
            arrow: 0.0,
            north: [round(sin * half), round(-cos * half)],
        }
    } else {
        Pose {
            shift,
            turn: 0.0,
            arrow: turn(-yaw),
            north: [0.0, -half],
        }
    }
}

/// Columns the view reaches on each side of the player's.
fn reach(zoom: i32) -> i32 {
    (picture::SIDE as i32 / 2 / zoom + 15) / 16
}

/// Where a waypoint `away` blocks east and south of the player lies from the map's centre, held
/// at the rim when it is farther.
fn mark(away: [f32; 2], zoom: f32, turn: f32, round: bool) -> [f32; 2] {
    let half = MAP_SIDE / 2.0;
    let (sin, cos) = turn.to_radians().sin_cos();
    let [x, z] = away.map(|axis| axis * zoom * TEXEL);
    let at = [x * cos - z * sin, x * sin + z * cos];
    let far = if round {
        at[0].hypot(at[1])
    } else {
        at[0].abs().max(at[1].abs())
    };
    let held = if far > half { half / far } else { 1.0 };
    at.map(|axis| (axis * held * 5.0).round() / 5.0)
}

fn zoom(slot: &Slot) -> i32 {
    slot.values[minimap::ZOOM] as i32
}

fn round(slot: &Slot) -> bool {
    slot.flag(minimap::ROUND)
}

impl Minimap {
    /// Forgets everything; the tiles would be out of date once the module is on again.
    pub fn stop(&mut self) {
        if self.painted.take().is_some() {
            let _ = hud::set_image("map", None);
            *self = Self::default();
        }
    }

    /// Asks for everything the HUD shows to be written again.
    pub fn remark(&mut self) {
        self.marks = None;
        self.pose = None;
        self.block = None;
    }

    /// Follows the player and, when this frame has room for `work`, does one bounded piece of it:
    /// a paint, or a step of reading.
    pub fn frame(
        &mut self,
        seconds: f32,
        world: &WorldObservation,
        store: &Store,
        patch: &mut Patch,
        work: bool,
    ) {
        let slot = store.slot(MINIMAP);
        let session = (world.session, world.dimension);
        if session != self.session {
            *self = Self {
                session,
                palette: std::mem::take(&mut self.palette),
                registry: self.registry,
                stale: true,
                ..Self::default()
            };
        }
        self.clock += seconds;
        self.moved += seconds;
        let position = [world.position.0, world.position.1, world.position.2];
        if self.moved >= MOVE_SECONDS || self.painted.is_none() {
            self.moved = 0.0;
            self.follow(position, store, patch);
        }
        if !work {
            return;
        }
        let texel = [position[0], position[2]].map(|axis| (axis * zoom(slot) as f32).floor());
        let view = (texel.map(|axis| axis as i32), zoom(slot), round(slot));
        if self.stale || self.painted != Some(view) {
            self.paint(view);
        } else {
            self.read(position, zoom(slot));
        }
    }

    /// Moves, turns and labels what is painted.
    fn follow(&mut self, position: [f32; 3], store: &Store, patch: &mut Patch) {
        let slot = store.slot(MINIMAP);
        let yaw = read_motion()
            .ok()
            .flatten()
            .map_or(0.0, |motion| motion.yaw);
        let texel = [position[0], position[2]].map(|axis| axis * zoom(slot) as f32);
        // Only a round map can turn inside its rim.
        let pose = pose(texel, yaw, round(slot) && slot.flag(minimap::TURN));
        let old = self.pose.replace(pose);
        if old.is_none() {
            patch.number("#map_zoom", OVERSCAN);
        }
        if old.is_none_or(|old| old.shift != pose.shift) {
            patch.pair("#map_shift", pose.shift);
        }
        if old.is_none_or(|old| old.turn != pose.turn) {
            patch.number("#map_turn", pose.turn);
        }
        if old.is_none_or(|old| old.arrow != pose.arrow) {
            patch.number("#map_arrow", pose.arrow);
        }
        if old.is_none_or(|old| old.north != pose.north) {
            patch.pair("#map_north", pose.north);
        }
        let first = self.marks.is_none();
        let marks = self.marks.get_or_insert([None; MAX_WAYPOINTS]);
        for (index, old) in marks.iter_mut().enumerate() {
            let waypoint = store
                .waypoints
                .get(index)
                .filter(|waypoint| waypoint.dimension == self.session.1);
            let new = waypoint.map(|waypoint| {
                let away = [0, 2].map(|axis| waypoint.block[axis] as f32 + 0.5 - position[axis]);
                mark(away, zoom(slot) as f32, pose.turn, round(slot))
            });
            if first || old.is_some() != new.is_some() {
                patch.flag(&format!("#mark_{index}"), new.is_some());
                if let Some(waypoint) = waypoint {
                    let color = COLORS[waypoint.color];
                    patch.color(&format!("#mark_color_{index}"), color);
                }
            }
            if let Some(new) = new.filter(|new| *old != Some(*new)) {
                patch.pair(&format!("#mark_at_{index}"), new);
            }
            *old = new;
        }
        let block = position.map(|axis| axis.floor() as i32);
        if slot.flag(minimap::COORDINATES) && self.block != Some(block) {
            self.block = Some(block);
            let [x, y, z] = block;
            patch.text("#map_place", &format!("{x}  {y}  {z}"));
        }
    }

    fn paint(&mut self, view: ([i32; 2], i32, bool)) {
        let (center, zoom, round) = view;
        let mut rgba = std::mem::take(&mut self.image);
        picture::paint(&self.tiles, center, zoom, round, &mut rgba);
        let image = Image {
            width: picture::SIDE as u32,
            height: picture::SIDE as u32,
            rgba,
        };
        let _ = hud::set_image("map", Some(&image));
        self.image = image.rgba;
        self.painted = Some(view);
        self.stale = false;
    }

    fn read(&mut self, position: [f32; 3], zoom: i32) {
        let [x, y, z] = position.map(|axis| axis.floor() as i32);
        let ceiling = if self.session.1 == NETHER {
            y + 2
        } else {
            i32::MAX
        };
        if let Some((section, first)) = self.naming {
            self.name(section, first);
        } else if self.scan.is_some() {
            self.step();
        } else if self.clock >= self.listed {
            self.list([x.div_euclid(16), z.div_euclid(16)], reach(zoom), ceiling);
        } else if let Some(&column) = self.queue.last() {
            self.column(column, ceiling);
        }
    }

    /// Queues the columns in view that are new or changed, nearest first.
    fn list(&mut self, [x, z]: [i32; 2], reach: i32, ceiling: i32) {
        let area = ColumnArea {
            min_x: x - reach,
            min_z: z - reach,
            max_x: x + reach + 1,
            max_z: z + reach + 1,
        };
        match list_columns(area) {
            // Pending: the same question is asked again next frame.
            Ok(None) => return,
            Ok(Some(list)) => {
                let (tiles, clock) = (&self.tiles, self.clock);
                self.queue = list
                    .columns
                    .iter()
                    .filter(|column| {
                        tiles.get(column.x, column.z).is_none_or(|tile| {
                            (tile.revision != column.revision
                                || tile.ceiling.abs_diff(ceiling) >= NETHER_STEP as u32)
                                && clock - tile.read >= REREAD_SECONDS
                        })
                    })
                    .map(|column| (column.x, column.z))
                    .collect();
                self.queue.sort_unstable_by_key(|(column_x, column_z)| {
                    let (dx, dz) = (column_x - x, column_z - z);
                    std::cmp::Reverse(dx * dx + dz * dz)
                });
            }
            Err(_) => {}
        }
        self.listed = self.clock + LIST_SECONDS;
    }

    fn column(&mut self, (x, z): (i32, i32), ceiling: i32) {
        // A column seen before only needs its sections from just under its lowest visible block.
        let floor = self
            .tiles
            .get(x, z)
            .filter(|tile| tile.ceiling == ceiling && self.deep != Some((x, z)))
            .and_then(|tile| tile.floor());
        let query = ColumnQuery {
            x,
            z,
            parts: ColumnParts::BLOCKS,
            min_section: floor.map_or(i32::MIN, |floor| floor.div_euclid(16) - 1),
            max_section: if ceiling == i32::MAX {
                i32::MAX
            } else {
                ceiling.div_euclid(16) + 1
            },
            first_state: 0,
            first_block_entity: 0,
        };
        match read_column(query, None) {
            Ok(ColumnResult::Changed(column)) => {
                self.queue.pop();
                self.partial = floor.is_some();
                self.deep = None;
                if self.registry != column.stamp.registry {
                    self.registry = column.stamp.registry;
                    self.palette.clear();
                }
                self.scan = Some(Scan::new(column, ceiling, self.clock));
            }
            Ok(_) | Err(ReadError::BudgetExhausted) => {}
            Err(_) => {
                self.queue.pop();
            }
        }
    }

    fn step(&mut self) {
        let Some(scan) = &mut self.scan else { return };
        match scan.step(&self.palette) {
            Progress::More => {}
            Progress::Names(section) => self.naming = Some((section, 0)),
            Progress::Done => {
                if let Some(scan) = self.scan.take() {
                    if self.partial && scan.gaps() {
                        self.deep = Some(scan.column());
                        self.queue.push(scan.column());
                        return;
                    }
                    self.tiles.insert(scan.finish());
                    self.stale = true;
                }
            }
        }
    }

    /// Learns the names of one section's blocks, one page per answer.
    fn name(&mut self, section: i32, first: u32) {
        let Some((x, z)) = self.scan.as_ref().map(Scan::column) else {
            self.naming = None;
            return;
        };
        let query = ColumnQuery {
            x,
            z,
            parts: ColumnParts::STATES,
            min_section: section,
            max_section: section + 1,
            first_state: first,
            first_block_entity: 0,
        };
        match read_column(query, None) {
            Ok(ColumnResult::Changed(names)) => {
                tiles::learn(&mut self.palette, &names);
                let next = first + names.states.len() as u32;
                self.naming = (next < names.state_count && !names.states.is_empty())
                    .then_some((section, next));
                if self.naming.is_none()
                    && let Some(scan) = &mut self.scan
                {
                    scan.settle(section, &mut self.palette);
                }
            }
            Ok(_) | Err(ReadError::BudgetExhausted) => {}
            Err(_) => {
                // The column is gone; the next list says whether it is back.
                self.naming = None;
                self.scan = None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_turning_map_keeps_the_looked_at_side_up() {
        let west = pose([0.0; 2], 90.0, true);
        assert_eq!((west.turn, west.arrow), (90.0, 0.0));
        assert_eq!(west.north, [MAP_SIDE / 2.0, 0.0], "north lies to the right");
        let fixed = pose([0.0; 2], 90.0, false);
        assert_eq!((fixed.turn, fixed.arrow), (0.0, -90.0));
        assert_eq!(fixed.north, [0.0, -MAP_SIDE / 2.0]);
    }

    #[test]
    fn the_picture_slides_within_one_texel() {
        for texel in [-3.75, -0.01, 0.0, 0.5, 12.99] {
            let [shift, _] = pose([texel, 0.0], 0.0, true).shift;
            assert!((-TEXEL - 0.03..=0.0).contains(&shift), "{texel} {shift}");
        }
    }

    #[test]
    fn waypoints_lie_where_the_map_shows_them_and_stop_at_the_rim() {
        let near = mark([8.0, 0.0], 2.0, 0.0, true);
        assert!((near[0] - 16.0 * TEXEL).abs() < 0.2 && near[1] == 0.0);
        let north = mark([0.0, -9000.0], 1.0, 90.0, true);
        assert_eq!(north, pose([0.0; 2], 90.0, true).north);
        let corner = mark([5000.0, 5000.0], 1.0, 0.0, false);
        assert_eq!(corner, [MAP_SIDE / 2.0; 2]);
    }

    #[test]
    fn turns_stay_within_the_hosts_range() {
        for degrees in [-720.0, -181.0, 0.2, 359.9, 1000.0] {
            assert!(turn(degrees).abs() <= 180.0);
        }
        assert_eq!(turn(270.0), -90.0);
    }

    #[test]
    fn every_zoom_reaches_its_corner_columns_within_the_kept_tiles() {
        assert_eq!([reach(1), reach(2), reach(4)], [4, 2, 1]);
    }
}
