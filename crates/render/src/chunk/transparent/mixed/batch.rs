//! Draws a sub-chunk's interleaved model and water faces with one instanced draw.
//!
//! Every instance reads a face reference, so interleaving costs no extra draw calls. Faces and
//! their orders outlive the frustum, so turning the camera neither sorts nor uploads again.

use super::*;
use crate::chunk::transparent::face_metric::TransparentChunkFaceMetric;
use crate::queue_writes::ProfiledQueue as _;
use meshing::liquid::TRANSPARENT_WATER_DRAW_FLAG;

/// First instance and base vertex of one face, as `vertex_blocks` reads them.
pub(super) type FaceReference = [u32; 2];

const INITIAL_REFERENCES: usize = 65_536;
const REFERENCE_BYTES: u64 = std::mem::size_of::<FaceReference>() as u64;
/// Undrawn sub-chunks keep their order this long.
const UNUSED_LIFETIME: Duration = Duration::from_secs(20);
/// Undrawn sub-chunks are dropped, oldest first, above this many retained faces.
const MAX_RETAINED_FACES: usize = 1_048_576;
const RADIX_BITS: u32 = 11;
const NO_SLOT: u32 = u32::MAX;

/// Mesh inputs that fix a sub-chunk's faces, whatever the camera and uploaded order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct GeometryIdentity {
    pub(super) asset: ChunkTextureAssetIdentity,
    pub(super) model: TransparentModelAllocationIdentity,
    pub(super) water: TransparentAllocationIdentity,
}

/// One sub-chunk's faces in tie order: models by record and quad, then water by record.
struct Geometry {
    /// Packed local ordering anchors, parallel to the faces.
    anchors: Box<[Vec3]>,
    /// The model faces' draw words, sorted; they come before the water faces.
    model_words: Box<[[u32; 2]]>,
    /// Water faces' first instance.
    first_water: u32,
}

impl Geometry {
    fn build(
        instance: &ChunkRenderInstance,
        allocation: &GpuChunkAllocation,
        words: &[[u32; 2]],
        assets: &ChunkTextureAssets,
    ) -> Option<Self> {
        let model_base = allocation.model_range.as_ref()?.start.checked_div(4)?;
        let water = transparent_liquid_direct_draw_command(allocation)?;
        let quads = instance.liquid_quads.get(..water.instance_count as usize)?;
        let mut model_words = words.to_vec();
        model_words.sort_unstable();
        let mut anchors = Vec::with_capacity(model_words.len().checked_add(quads.len())?);
        for &words in &model_words {
            let local = words[0].checked_sub(model_base)?;
            let (centroid, expected) = transparent_model_draw_candidate(
                instance.key,
                &instance.model_refs,
                &instance.model_lighting,
                PackedModelDrawRef::new(local, words[1]),
                assets.assets().model_templates(),
                assets.assets().model_quads(),
                model_base,
            )?;
            if expected != words {
                return None;
            }
            anchors.push(TransparentChunkFaceMetric::anchor(instance.key, centroid));
        }
        anchors.extend(quads.iter().map(|&quad| {
            let centroid = Vec3::from_array(liquid_quad_centroid(instance.origin, quad));
            TransparentChunkFaceMetric::anchor(instance.key, centroid)
        }));
        Some(Self {
            anchors: anchors.into(),
            model_words: model_words.into(),
            first_water: water.first_instance,
        })
    }

    /// Where each model face sits in the uploaded order, or `None` unless `uploaded` permutes
    /// exactly this mesh's faces.
    fn model_slots(&self, uploaded: &[[u32; 2]]) -> Option<Vec<u32>> {
        if uploaded.len() != self.model_words.len() {
            return None;
        }
        let mut slots = vec![NO_SLOT; uploaded.len()];
        let Some(base) = self.model_words.first().map(|words| words[0]) else {
            return Some(slots);
        };
        let records = self.model_words.last()?[0] - base + 1;
        // Model records are contiguous within the sub-chunk, so this stays proportional to them.
        let mut starts = vec![0_u32; records as usize + 1];
        for words in &self.model_words {
            starts[(words[0] - base) as usize + 1] += 1;
        }
        for index in 1..starts.len() {
            starts[index] += starts[index - 1];
        }
        for (slot, words) in uploaded.iter().enumerate() {
            let record = words[0].checked_sub(base)? as usize;
            let faces = *starts.get(record)? as usize..*starts.get(record + 1)? as usize;
            let face = faces
                .into_iter()
                .find(|&face| self.model_words[face] == *words && slots[face] == NO_SLOT)?;
            slots[face] = slot as u32;
        }
        Some(slots)
    }

    /// The faces far to near, with ties in the stored order.
    fn order(&self, metric: TransparentChunkFaceMetric) -> Vec<u32> {
        let mut keyed = self
            .anchors
            .iter()
            .enumerate()
            .map(|(face, &anchor)| {
                (
                    farthest_first_key(metric.anchor_distance(anchor)),
                    face as u32,
                )
            })
            .collect();
        stable_radix_sort(&mut keyed);
        keyed.into_iter().map(|(_, face)| face).collect()
    }

    fn references(
        &self,
        order: &[u32],
        slots: &[u32],
        first_model: u32,
        base_vertex: u32,
    ) -> Vec<FaceReference> {
        let models = self.model_words.len() as u32;
        order
            .iter()
            .map(|&face| {
                if face < models {
                    [first_model + slots[face as usize], base_vertex]
                } else {
                    [self.first_water + (face - models), 0]
                }
            })
            .collect()
    }
}

/// Ascending keys order distances as descending `f32::total_cmp`.
fn farthest_first_key(distance: f32) -> u32 {
    let bits = distance.to_bits();
    if bits >> 31 == 0 {
        !(bits | 1 << 31)
    } else {
        bits
    }
}

/// Sorts by key and keeps equal keys in place.
fn stable_radix_sort(keyed: &mut Vec<(u32, u32)>) {
    const BUCKETS: usize = 1 << RADIX_BITS;
    if keyed.len() < BUCKETS / 4 {
        keyed.sort_by_key(|&(key, _)| key);
        return;
    }
    let mut scratch = vec![(0, 0); keyed.len()];
    for shift in (0..u32::BITS).step_by(RADIX_BITS as usize) {
        let digit = |key: u32| (key >> shift) as usize & (BUCKETS - 1);
        let mut offsets = [0_u32; BUCKETS];
        for &(key, _) in keyed.iter() {
            offsets[digit(key)] += 1;
        }
        if offsets[digit(keyed[0].0)] as usize == keyed.len() {
            continue;
        }
        let mut next = 0;
        for offset in &mut offsets {
            next += std::mem::replace(offset, next);
        }
        for &face in keyed.iter() {
            let offset = &mut offsets[digit(face.0)];
            scratch[*offset as usize] = face;
            *offset += 1;
        }
        std::mem::swap(keyed, &mut scratch);
    }
}

struct Retained {
    identity: GeometryIdentity,
    geometry: Geometry,
    class: FaceOrderClass,
    order: Vec<u32>,
    model_revision: u64,
    slots: Vec<u32>,
    references: Vec<FaceReference>,
    /// Where the references sit in the buffer once uploaded.
    uploaded: bool,
    range: Range<u32>,
    last_drawn: Instant,
}

/// Every retained sub-chunk's references and the buffer its draws read them from.
#[derive(Default)]
pub(super) struct MixedBatches {
    retained: HashMap<SubChunkKey, Retained>,
    buffer: Option<Buffer>,
    capacity: usize,
    used: usize,
    /// Sub-chunks whose references changed this frame.
    changed: Vec<SubChunkKey>,
}

/// One frame's inputs for a sub-chunk's order.
pub(super) struct BatchInput<'a> {
    pub(super) identity: GeometryIdentity,
    pub(super) camera: Vec3,
    pub(super) class: FaceOrderClass,
    pub(super) instance: &'a ChunkRenderInstance,
    pub(super) allocation: &'a GpuChunkAllocation,
    /// The uploaded model draw words and the revision that changes with them.
    pub(super) model_words: &'a [[u32; 2]],
    pub(super) model_revision: u64,
    pub(super) assets: &'a ChunkTextureAssets,
}

impl MixedBatches {
    pub(super) fn begin_frame(&mut self) {
        self.changed.clear();
    }

    pub(super) fn buffer(&self) -> Option<&Buffer> {
        self.buffer.as_ref()
    }

    /// The uploaded references `key` draws.
    pub(super) fn range(&self, key: SubChunkKey) -> Option<Range<u32>> {
        self.retained
            .get(&key)
            .filter(|retained| retained.uploaded)
            .map(|retained| retained.range.clone())
    }

    /// Brings `input`'s order up to date and returns its face count, redoing only the steps
    /// whose own inputs changed.
    pub(super) fn plan(&mut self, input: BatchInput<'_>, now: Instant) -> Option<usize> {
        let key = input.identity.model.key;
        let metric = || TransparentFaceMetric::new(input.camera).for_chunk(key);
        let model = transparent_model_direct_draw_command(input.allocation)?;
        let base_vertex = u32::try_from(model.base_vertex).ok()?;
        if model
            .first_instance
            .checked_add(model.instance_count)
            .is_none_or(|end| end > TRANSPARENT_WATER_DRAW_FLAG)
        {
            return None;
        }
        let same_mesh = self
            .retained
            .get(&key)
            .is_some_and(|retained| retained.identity == input.identity);
        if !same_mesh {
            self.retained.remove(&key);
            let geometry = Geometry::build(
                input.instance,
                input.allocation,
                input.model_words,
                input.assets,
            )?;
            let slots = geometry.model_slots(input.model_words)?;
            let order = geometry.order(metric());
            let references = geometry.references(&order, &slots, model.first_instance, base_vertex);
            self.retained.insert(
                key,
                Retained {
                    identity: input.identity,
                    geometry,
                    class: input.class,
                    order,
                    model_revision: input.model_revision,
                    slots,
                    references,
                    uploaded: false,
                    range: 0..0,
                    last_drawn: now,
                },
            );
            self.changed.push(key);
        }
        let retained = self.retained.get_mut(&key)?;
        retained.last_drawn = now;
        let reordered = retained.class != input.class;
        let moved = retained.model_revision != input.model_revision;
        if moved {
            retained.slots = retained.geometry.model_slots(input.model_words)?;
            retained.model_revision = input.model_revision;
        }
        if reordered {
            retained.order = retained.geometry.order(metric());
            retained.class = input.class;
        }
        if moved || reordered {
            retained.references = retained.geometry.references(
                &retained.order,
                &retained.slots,
                model.first_instance,
                base_vertex,
            );
            retained.uploaded = false;
            self.changed.push(key);
        }
        Some(retained.references.len())
    }

    /// Uploads the changed references and drops orders undrawn for long.
    pub(super) fn finish_frame(
        &mut self,
        device: &RenderDevice,
        queue: &RenderQueue,
        now: Instant,
    ) {
        self.evict(now);
        let mut changed = std::mem::take(&mut self.changed);
        // A key planned earlier may have failed since; its references are gone.
        changed.retain(|key| self.retained.contains_key(key));
        if !changed.is_empty() && (self.buffer.is_none() || !self.place(&changed)) {
            changed = self.repack(device);
        }
        if let Some(buffer) = &self.buffer {
            for key in &changed {
                let Some(retained) = self.retained.get_mut(key) else {
                    continue;
                };
                let bytes: &[u8] = bytemuck::cast_slice(&retained.references);
                retained.uploaded = crate::gpu_allocation::terrain_write(
                    device,
                    "mixed transparent face references",
                    bytes.len() as u64,
                    || {
                        queue.profiled_write_buffer(
                            buffer,
                            u64::from(retained.range.start) * REFERENCE_BYTES,
                            bytes,
                        );
                    },
                )
                .is_ok();
            }
        }
        changed.clear();
        self.changed = changed;
    }

    /// Gives every changed sub-chunk a range, or returns false once the buffer is full.
    fn place(&mut self, changed: &[SubChunkKey]) -> bool {
        for key in changed {
            let Some(retained) = self.retained.get_mut(key) else {
                continue;
            };
            let faces = retained.references.len();
            if retained.range.len() == faces {
                continue;
            }
            if self.used + faces > self.capacity {
                return false;
            }
            retained.range = self.used as u32..(self.used + faces) as u32;
            self.used += faces;
        }
        true
    }

    /// Packs every retained order into a buffer with room to spare; all of them upload again.
    fn repack(&mut self, device: &RenderDevice) -> Vec<SubChunkKey> {
        let faces = self.faces();
        let capacity = (faces + faces / 2)
            .next_power_of_two()
            .max(INITIAL_REFERENCES);
        if capacity != self.capacity || self.buffer.is_none() {
            let bytes = capacity as u64 * REFERENCE_BYTES;
            let label = "mixed transparent face references";
            self.buffer = (bytes <= device.limits().max_storage_buffer_binding_size)
                .then(|| {
                    crate::gpu_allocation::terrain_checked(device, label, bytes, || {
                        create_storage_buffer(device, label, bytes)
                    })
                })
                .flatten();
            self.capacity = if self.buffer.is_some() { capacity } else { 0 };
        }
        self.used = 0;
        for retained in self.retained.values_mut() {
            let end = self.used + retained.references.len();
            retained.range = self.used as u32..end as u32;
            retained.uploaded = false;
            self.used = end;
        }
        self.retained.keys().copied().collect()
    }

    fn faces(&self) -> usize {
        self.retained
            .values()
            .map(|retained| retained.references.len())
            .sum()
    }

    /// Drops orders undrawn for long, and the oldest undrawn ones above the face budget.
    fn evict(&mut self, now: Instant) {
        self.retained
            .retain(|_, retained| now.duration_since(retained.last_drawn) < UNUSED_LIFETIME);
        let mut faces = self.faces();
        if faces <= MAX_RETAINED_FACES {
            return;
        }
        let mut undrawn = self
            .retained
            .iter()
            .filter(|(_, retained)| retained.last_drawn != now)
            .map(|(&key, retained)| (retained.last_drawn, key))
            .collect::<Vec<_>>();
        undrawn.sort_unstable();
        for (_, key) in undrawn {
            if faces <= MAX_RETAINED_FACES {
                return;
            }
            if let Some(retained) = self.retained.remove(&key) {
                faces -= retained.references.len();
            }
        }
    }
}

#[cfg(test)]
mod tests;
