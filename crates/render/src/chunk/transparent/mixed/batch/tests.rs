use super::super::plan::{MixedFace, MixedStream, sort_faces};
use super::*;
use meshing::liquid::TRANSPARENT_WATER_RECORD_FLAG;

const MODEL_BASE: u32 = 40;
const FIRST_MODEL: u32 = 700;
const FIRST_WATER: u32 = TRANSPARENT_WATER_DRAW_FLAG | TRANSPARENT_WATER_RECORD_FLAG | 90;
const BASE_VERTEX: u32 = 12;

fn random(seed: u32) -> impl FnMut(u32) -> u32 {
    let mut state = seed;
    move |bound| {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        state % bound
    }
}

/// Faces on a coarse grid, so many of them tie, with several quads on each model record.
fn faces(key: SubChunkKey, models: u32, water: u32, seed: u32) -> (Geometry, Vec<Vec3>) {
    let origin = Vec3::from_array(chunk_origin(key).map(|value| value as f32));
    let mut next = random(seed);
    let centroids = (0..models + water)
        .map(|_| origin + Vec3::from_array(std::array::from_fn(|_| next(65) as f32 / 4.0)))
        .collect::<Vec<_>>();
    let geometry = Geometry {
        anchors: centroids
            .iter()
            .map(|&centroid| TransparentChunkFaceMetric::anchor(key, centroid))
            .collect(),
        model_words: (0..models)
            .map(|index| [MODEL_BASE + index / 3, index % 3])
            .collect(),
        first_water: FIRST_WATER,
    };
    (geometry, centroids)
}

/// The uploaded model order after a worker sorted it for some other camera.
fn shuffled(geometry: &Geometry, seed: u32) -> Vec<[u32; 2]> {
    let mut next = random(seed);
    let mut words = geometry.model_words.to_vec();
    for index in (1..words.len()).rev() {
        words.swap(index, next(index as u32 + 1) as usize);
    }
    words
}

/// The faces as the former per-run draws ordered them.
fn expected(
    key: SubChunkKey,
    camera: Vec3,
    geometry: &Geometry,
    centroids: &[Vec3],
    uploaded: &[[u32; 2]],
) -> Vec<FaceReference> {
    let models = geometry.model_words.len();
    let mut mixed = uploaded
        .iter()
        .enumerate()
        .map(|(slot, words)| MixedFace {
            stream: MixedStream::Model,
            index: slot as u32,
            centroid: centroids[geometry.model_words.binary_search(words).unwrap()],
            stable: [words[0] - MODEL_BASE, words[1]],
        })
        .chain((models..centroids.len()).map(|face| MixedFace {
            stream: MixedStream::Water,
            index: (face - models) as u32,
            centroid: centroids[face],
            stable: [(face - models) as u32, 0],
        }))
        .collect::<Vec<_>>();
    sort_faces(key, camera, &mut mixed);
    mixed
        .into_iter()
        .map(|face| match face.stream {
            MixedStream::Model => [FIRST_MODEL + face.index, BASE_VERTEX],
            MixedStream::Water => [FIRST_WATER + face.index, 0],
        })
        .collect()
}

#[test]
fn batched_references_keep_the_native_order_of_separate_draws() {
    let key = SubChunkKey::new(0, 2, -1, -3);
    let origin = Vec3::from_array(chunk_origin(key).map(|value| value as f32));
    for (models, water) in [(9, 5), (150, 700), (3_000, 4_000), (0, 900)] {
        let (geometry, centroids) = faces(key, models, water, 0x1234_5678);
        for (seed, camera) in [
            origin + Vec3::new(3.2, 7.7, 9.4),
            origin + Vec3::new(8.0, 8.0, 8.0),
            origin + Vec3::new(-90.0, 40.0, 3.0),
            origin + Vec3::new(200.0, -70.0, 90.0),
        ]
        .into_iter()
        .enumerate()
        {
            let uploaded = shuffled(&geometry, seed as u32 + 1);
            let slots = geometry.model_slots(&uploaded).unwrap();
            let order = geometry.order(TransparentFaceMetric::new(camera).for_chunk(key));
            assert_eq!(
                geometry.references(&order, &slots, FIRST_MODEL, BASE_VERTEX),
                expected(key, camera, &geometry, &centroids, &uploaded),
                "{models} models, {water} water, camera {camera}"
            );
        }
    }
}

#[test]
fn an_uploaded_order_of_another_mesh_is_refused() {
    let (geometry, _) = faces(SubChunkKey::new(0, 0, 0, 0), 30, 4, 7);
    let words = shuffled(&geometry, 3);
    assert!(geometry.model_slots(&words).is_some());
    assert!(geometry.model_slots(&words[1..]).is_none());
    for wrong in [[MODEL_BASE - 1, 0], [MODEL_BASE + 99, 0], words[1]] {
        let mut changed = words.clone();
        changed[0] = wrong;
        assert!(geometry.model_slots(&changed).is_none(), "{wrong:?}");
    }
}

#[test]
fn radix_keys_sort_every_distance_farthest_first() {
    let mut distances = vec![0.0, -0.0, 1.0, -1.0, 0.5, -0.5, 1e30, -1e30, 1e-30, -1e-30];
    distances.sort_by_key(|&distance| farthest_first_key(distance));
    assert!(
        distances
            .windows(2)
            .all(|pair| pair[1].total_cmp(&pair[0]).is_lt())
    );
}

fn retained(key: SubChunkKey, count: usize, now: Instant) -> Retained {
    Retained {
        identity: GeometryIdentity {
            asset: ChunkTextureAssetIdentity::new(0, 1),
            model: TransparentModelAllocationIdentity {
                entity: Entity::from_bits(1),
                key,
                generation: 1,
                model_range: 0..4,
                draw_range: 4..6,
            },
            water: TransparentAllocationIdentity::new(key, 1, 0..4, 4..6, 0),
        },
        geometry: faces(key, 0, 1, 5).0,
        class: FaceOrderClass::Far([0, 0, 1]),
        order: Vec::new(),
        model_revision: 1,
        slots: Vec::new(),
        references: vec![[1, 2]; count],
        uploaded: false,
        range: 0..0,
        last_drawn: now,
    }
}

/// No two sub-chunks share references, every drawn one is uploaded, and a sub-chunk off screen
/// keeps its place until it has gone undrawn for long.
#[test]
fn references_stay_disjoint_while_the_buffer_fills_and_repacks() {
    let (app, _) = crate::queue_review_support::app();
    let device = app.world().resource::<RenderDevice>();
    let queue = app.world().resource::<RenderQueue>();
    let start = Instant::now();
    let mut batches = MixedBatches::default();
    let mut next = random(99);
    for frame in 0..200_u32 {
        let now = start + Duration::from_millis(u64::from(frame) * 500);
        batches.begin_frame();
        let mut drawn = Vec::new();
        for _ in 0..4 {
            let key = SubChunkKey::new(0, next(12) as i32, 0, 0);
            if next(3) == 0 || !batches.retained.contains_key(&key) {
                let mut entry = retained(key, 1 + next(20_000) as usize, now);
                if let Some(old) = batches.retained.get(&key) {
                    entry.range = old.range.clone();
                }
                batches.retained.insert(key, entry);
                batches.changed.push(key);
            }
            batches.retained.get_mut(&key).unwrap().last_drawn = now;
            drawn.push(key);
        }
        batches.finish_frame(device, queue, now);
        for key in drawn {
            let range = batches.range(key).expect("a drawn sub-chunk is uploaded");
            assert_eq!(range.len(), batches.retained[&key].references.len());
        }
        let mut ranges = batches
            .retained
            .values()
            .map(|retained| retained.range.clone())
            .collect::<Vec<_>>();
        ranges.sort_unstable_by_key(|range| range.start);
        assert!(ranges.windows(2).all(|pair| pair[0].end <= pair[1].start));
        assert!(ranges.last().unwrap().end as usize <= batches.capacity);
    }
    let later = start + Duration::from_secs(3_600);
    batches.begin_frame();
    batches.finish_frame(device, queue, later);
    assert!(batches.retained.is_empty());
}

/// Prints the cost of ordering the faces of a base with four dense sub-chunks around the camera.
#[test]
#[ignore = "timing report"]
fn dense_base_order_cost() {
    let keys = [(0, 0), (0, 1), (1, 0), (1, 1)].map(|(x, z)| SubChunkKey::new(0, x, 0, z));
    let bases = keys.map(|key| {
        let (geometry, centroids) = faces(key, 6_456, 12_194, 0x1234_5678 ^ key.x as u32);
        let uploaded = shuffled(&geometry, 5);
        (key, geometry, centroids, uploaded)
    });
    let camera = |step: u32| Vec3::new(15.0 + step as f32 / 32.0, 7.0, 15.5);
    let time = |label: &str, mut work: Box<dyn FnMut(u32) + '_>| {
        let mut samples = (0..60)
            .map(|step| {
                let started = Instant::now();
                work(step);
                started.elapsed().as_secs_f64() * 1e3
            })
            .collect::<Vec<_>>();
        samples.sort_by(f64::total_cmp);
        println!("{label}: median {:.3} ms", samples[30]);
    };
    time(
        "separate draws",
        Box::new(|step| {
            for (key, geometry, centroids, uploaded) in &bases {
                std::hint::black_box(expected(*key, camera(step), geometry, centroids, uploaded));
            }
        }),
    );
    time(
        "batched, camera moved",
        Box::new(|step| {
            for (key, geometry, _, uploaded) in &bases {
                let slots = geometry.model_slots(uploaded).unwrap();
                let order =
                    geometry.order(TransparentFaceMetric::new(camera(step)).for_chunk(*key));
                std::hint::black_box(geometry.references(&order, &slots, FIRST_MODEL, BASE_VERTEX));
            }
        }),
    );
}
