//! Stable partition of validated opaque draws. The pack and transparency paths keep their refs.

use super::super::*;
use render_model::terrain_units::QUADS_PER_UNIT;
use render_scene::ChunkRenderInstance;

pub(in crate::chunk) type Bounds = [[i32; 3]; 2];

/// Conservative placed bounds in blocks, one per retained unit in each run.
#[derive(Default)]
pub(in crate::chunk) struct ModelLayout {
    pub(in crate::chunk) solid: u32,
    pub(in crate::chunk) bounds: [Vec<Bounds>; 2],
}

/// Extends a closed box to include another, including zero-thickness faces.
pub(in crate::chunk) fn include(total: &mut Bounds, other: Bounds) {
    for axis in 0..3 {
        total[0][axis] = total[0][axis].min(other[0][axis]);
        total[1][axis] = total[1][axis].max(other[1][axis]);
    }
}

/// Touching boxes may contain a depth tie even when the faces share no corners.
pub(in crate::chunk) fn overlaps(a: Bounds, b: Bounds) -> bool {
    (0..3).all(|axis| a[0][axis] <= b[1][axis] && b[0][axis] <= a[1][axis])
}

/// Reused while relocating the draw stream. Only the unit bounds survive publication.
#[derive(Default)]
pub(in crate::chunk) struct ModelPartition {
    solid: Vec<PackedModelDrawRef>,
    cutout: Vec<PackedModelDrawRef>,
    faces: FaceMemo,
}

impl ModelPartition {
    /// Returns one contiguous stream and its split, without mutating the mesh.
    pub(in crate::chunk) fn prepare(
        &mut self,
        instance: &ChunkRenderInstance,
        assets: &RuntimeAssets,
    ) -> (&[PackedModelDrawRef], Option<Arc<ModelLayout>>) {
        if instance.model_draw_refs.is_empty() {
            return (&[], None);
        }
        let layout = self.partition(
            &instance.model_refs,
            &instance.model_lighting,
            &instance.model_draw_refs,
            assets.model_templates(),
            assets.model_quads(),
            assets.materials(),
        );
        if self.solid.is_empty() {
            return (&self.cutout, Some(Arc::new(layout)));
        }
        self.solid.append(&mut self.cutout);
        (&self.solid, Some(Arc::new(layout)))
    }

    /// Never move a solid across an earlier cutout that can cover the same point.
    fn partition(
        &mut self,
        refs: &[PackedModelRef],
        lighting: &[PackedQuadLighting],
        draws: &[PackedModelDrawRef],
        templates: &[ModelTemplate],
        quads: &[assets::ModelQuad],
        materials: &[Material],
    ) -> ModelLayout {
        self.solid.clear();
        self.cutout.clear();
        self.faces.clear();
        let mut layout = ModelLayout::default();
        let mut earlier = CutoutCells::default();
        let mut inserted = None; // the faces of one plant often share their box
        for &draw in draws {
            let [transform, id, light, _] = refs[draw.words()[0] as usize].words();
            let template = templates[id as usize];
            let face = self.faces.get(
                template.quad_start + draw.quad_index(),
                transform >> 12,
                draw.surface_patch().is_some(),
                quads,
                materials,
            );
            let bounds = placed_bounds(transform, light, lighting, template.flags, face);
            let solid = face.solid && bounds != UNBOUNDED && !earlier.intersects(bounds);
            let run = if solid {
                &mut self.solid
            } else {
                if inserted.replace(bounds) != Some(bounds) {
                    earlier.insert(bounds);
                }
                &mut self.cutout
            };
            let units = &mut layout.bounds[usize::from(!solid)];
            if run.len().is_multiple_of(QUADS_PER_UNIT as usize) {
                units.push(bounds);
            } else {
                include(units.last_mut().unwrap(), bounds);
            }
            run.push(draw);
        }
        layout.solid = self.solid.len() as u32;
        layout
    }
}

/// What every placement of one turned face shares, before its block and offset.
#[derive(Clone, Copy)]
struct TurnedFace {
    /// Smallest and largest turned corner in model units, or `None` when it cannot be bounded.
    corners: Option<[[i16; 3]; 2]>,
    /// Single-sided and opaque, so it may move ahead of disjoint cutouts.
    solid: bool,
}

impl TurnedFace {
    fn new(
        quad: &assets::ModelQuad,
        turn: u32,
        patched: bool,
        materials: &[Material],
    ) -> TurnedFace {
        Self {
            corners: turned_corners(quad, turn, patched),
            solid: quad.flags & assets::MODEL_QUAD_FLAG_TWO_SIDED == 0
                && meshing::is_single_sided_opaque(materials, quad.material)
                && materials[quad.material as usize].flags & assets::MATERIAL_FLAG_ALPHA_BLEND == 0,
        }
    }
}

/// A face under the key it was turned for.
type RememberedFace = Option<([u32; 2], TurnedFace)>;

/// Faces met in the current section. Farms and storage rooms repeat a few thousands of times.
struct FaceMemo(Box<[RememberedFace; FaceMemo::SLOTS]>);

impl Default for FaceMemo {
    fn default() -> Self {
        Self(Box::new([None; Self::SLOTS]))
    }
}

impl FaceMemo {
    const SLOTS: usize = 256;

    /// Quad indices only name the same face while the section's assets stay selected.
    fn clear(&mut self) {
        self.0.fill(None);
    }

    fn get(
        &mut self,
        quad: u32,
        turn: u32,
        patched: bool,
        quads: &[assets::ModelQuad],
        materials: &[Material],
    ) -> TurnedFace {
        let key = [quad, turn << 1 | u32::from(patched)];
        let slot = (quad ^ key[1].wrapping_mul(0x9e37_79b1) >> 24) as usize % Self::SLOTS;
        match self.0[slot] {
            Some((known, face)) if known == key => face,
            _ => {
                let face = TurnedFace::new(&quads[quad as usize], turn, patched, materials);
                self.0[slot] = Some((key, face));
                face
            }
        }
    }
}

/// The extent of a face after the shader's turn. Patches stay in the full face.
fn turned_corners(quad: &assets::ModelQuad, turn: u32, patched: bool) -> Option<[[i16; 3]; 2]> {
    let scale = assets::MODEL_POSITION_SCALE;
    if quad
        .positions
        .iter()
        .flatten()
        .any(|&p| !(-scale..=2 * scale).contains(&p))
    {
        return None;
    }
    if patched {
        // Only unit faces have the convex bilinear weights assumed by the placement box.
        let axes = match quad.flags & 7 {
            0..=2 => [0, 2],
            3..=4 => [2, 1],
            _ => [0, 1],
        };
        let mut corners = 0u8;
        for position in quad.positions {
            let [u, v] = axes.map(|axis| position[axis]);
            if (u != 0 && u != scale) || (v != 0 && v != scale) {
                return None;
            }
            corners |= 1 << ((u / scale) + 2 * (v / scale));
        }
        if corners != 15 {
            return None;
        }
    }
    let mut result = [[i16::MAX; 3], [i16::MIN; 3]];
    for position in quad.positions {
        let corner = meshing::turn_model_position(position, turn);
        for axis in 0..3 {
            result[0][axis] = result[0][axis].min(corner[axis]);
            result[1][axis] = result[1][axis].max(corner[axis]);
        }
    }
    Some(result)
}

/// Rounds outwards after the shader's turn and displacement.
fn placed_bounds(
    transform: u32,
    light: u32,
    lighting: &[PackedQuadLighting],
    flags: u32,
    face: TurnedFace,
) -> Bounds {
    let Some([low, high]) = face.corners else {
        return UNBOUNDED;
    };
    let block = [0, 4, 8].map(|shift| ((transform >> shift) & 15) as i32);
    let mut offset = [0.0; 3];
    if transform & meshing::MODEL_REF_FLAG_RANDOM_OFFSET != 0 {
        let base = light as usize;
        offset = PackedQuadLighting::offset_from_prefix([lighting[base - 2], lighting[base - 1]]);
        if offset
            .iter()
            .any(|v| !v.is_finite() || v.abs() > block_transform::random_offset::MAX_AXIS_OFFSET)
        {
            return UNBOUNDED;
        }
    }
    if flags & (assets::MODEL_TEMPLATE_FLAG_BAMBOO | assets::MODEL_TEMPLATE_FLAG_LILY_PAD) != 0 {
        // Enclose all rotations and placement offsets without repeating special transforms.
        return [block.map(|v| v - 2), block.map(|v| v + 3)];
    }
    let place = |corner: i16, axis: usize| {
        f32::from(corner) / f32::from(assets::MODEL_POSITION_SCALE)
            + offset[axis]
            + block[axis] as f32
    };
    [
        std::array::from_fn(|axis| place(low[axis], axis).floor() as i32),
        std::array::from_fn(|axis| place(high[axis], axis).ceil() as i32),
    ]
}

pub(in crate::chunk) const UNBOUNDED: Bounds = [[i32::MIN; 3], [i32::MAX; 3]];

// Saturate outliers into the end cells. Overlaps can only increase under this mapping.
const SIDE: usize = world::SUB_CHUNK_SIDE + 1;
#[derive(Default)]
struct CutoutCells([[u32; SIDE]; SIDE]);

impl CutoutCells {
    /// Rows and inclusive z bits reached by a placed box.
    fn cells(bounds: Bounds) -> impl Iterator<Item = (usize, usize, u32)> {
        let [[x, y, z], [end_x, end_y, end_z]] =
            bounds.map(|p| p.map(|v| v.clamp(0, SIDE as i32 - 1) as usize));
        let mask = (u32::MAX << z) & ((1 << (end_z + 1)) - 1);
        (x..=end_x).flat_map(move |x| (y..=end_y).map(move |y| (x, y, mask)))
    }

    /// Includes demoted faces so later ties with them stay ordered too.
    fn insert(&mut self, bounds: Bounds) {
        for (x, y, mask) in Self::cells(bounds) {
            self.0[x][y] |= mask;
        }
    }

    /// Broad-phase test against all previous cutouts, independent of winding.
    fn intersects(&self, bounds: Bounds) -> bool {
        Self::cells(bounds).any(|(x, y, mask)| self.0[x][y] & mask != 0)
    }
}

#[cfg(test)]
mod tests;
