use super::*;

/// A horizontal half-block face in template space.
fn face(material: u32, flags: u32) -> assets::ModelQuad {
    assets::ModelQuad {
        positions: [[0, 128, 0], [0, 128, 256], [256, 128, 256], [256, 128, 0]],
        uvs: [[0; 2]; 4],
        material,
        flags,
    }
}

#[test]
fn stairs_and_slabs_move_ahead_of_disjoint_foliage_only() {
    let plain = Material::unvaried();
    let materials = [
        plain,
        Material {
            flags: assets::MATERIAL_FLAG_ALPHA_CUTOUT,
            ..plain
        },
        Material {
            flags: assets::MATERIAL_FLAG_TWO_SIDED,
            ..plain
        },
        Material {
            variation_start: 1,
            variation_count: 1,
            ..plain
        },
        Material {
            flags: assets::MATERIAL_FLAG_ALPHA_BLEND,
            ..plain
        },
    ];
    let quads = [
        face(1, 0),
        face(0, 0),
        face(0, assets::MODEL_QUAD_FLAG_TWO_SIDED),
        face(2, 0),
        face(3, 0),
        face(0, 0),
        face(4, 0),
    ];
    let templates = std::array::from_fn::<_, 7, _>(|i| ModelTemplate {
        quad_start: i as u32,
        quad_count: 1,
        flags: if i == 1 {
            assets::MODEL_TEMPLATE_FLAG_STAIR
        } else {
            0
        },
    });
    let refs = std::array::from_fn::<_, 7, _>(|i| {
        PackedModelRef::new(i as u32 * 2, i as u32, i as u32, 1)
    });
    let draws = std::array::from_fn::<_, 7, _>(|i| PackedModelDrawRef::new(i as u32, 0));
    let mut partition = ModelPartition::default();
    let layout = partition.partition(&refs, &[], &draws, &templates, &quads, &materials);
    assert_eq!(layout.solid, 2);
    assert_eq!(partition.solid, [draws[1], draws[5]]);
    assert_eq!(
        partition.cutout,
        [draws[0], draws[2], draws[3], draws[4], draws[6]]
    );
}

#[test]
fn rotated_partial_overlaps_and_transitive_ties_keep_the_mesh_order() {
    let mut inner = face(0, 0);
    inner.positions = [
        [64, 128, 64],
        [192, 128, 64],
        [192, 128, 192],
        [64, 128, 192],
    ];
    let quads = [
        inner,
        face(0, assets::MODEL_QUAD_FLAG_TWO_SIDED),
        face(0, 0),
        inner,
    ];
    let refs = [PackedModelRef::new(1 << 12, 0, 0, 15)];
    let template = ModelTemplate {
        quad_start: 0,
        quad_count: 4,
        flags: 0,
    };
    let draws = [0, 1, 2, 3].map(|index| PackedModelDrawRef::new(0, index));
    let mut partition = ModelPartition::default();
    let layout = partition.partition(
        &refs,
        &[],
        &draws,
        &[template],
        &quads,
        &[Material::unvaried()],
    );
    assert_eq!(layout.solid, 1);
    assert_eq!(partition.solid, [draws[0]]);
    assert_eq!(partition.cutout, draws[1..]);
}

#[test]
fn separate_references_on_a_shared_block_boundary_cannot_swap() {
    let mut left = face(0, assets::MODEL_QUAD_FLAG_TWO_SIDED);
    let mut right = face(0, 0);
    for p in &mut left.positions {
        p[1] = 256;
    }
    for p in &mut right.positions {
        p[1] = 0;
    }
    let templates = [0, 1].map(|quad_start| ModelTemplate {
        quad_start,
        quad_count: 1,
        flags: 0,
    });
    let refs = [
        PackedModelRef::new(0, 0, 0, 1),
        PackedModelRef::new(1 << 4, 1, 1, 1),
    ];
    let draws = [0, 1].map(|index| PackedModelDrawRef::new(index, 0));
    let mut partition = ModelPartition::default();
    let layout = partition.partition(
        &refs,
        &[],
        &draws,
        &templates,
        &[left, right],
        &[Material::unvaried()],
    );
    assert_eq!(layout.solid, 0);
    assert_eq!(partition.cutout, draws);
}

#[test]
fn placed_bounds_include_random_displacement_and_fail_closed_for_oversized_packs() {
    let mut quad = face(0, 0);
    let materials = [Material::unvaried()];
    let prefix = PackedQuadLighting::offset_prefix([-0.125, 0.0, 0.125]);
    let transform = meshing::MODEL_REF_FLAG_RANDOM_OFFSET;
    assert_eq!(
        placed_bounds(
            transform,
            2,
            &prefix,
            0,
            TurnedFace::new(&quad, 0, false, &materials)
        ),
        [[-1, 0, 0], [1, 1, 2]]
    );
    quad.positions[2][0] = i16::MAX;
    assert_eq!(
        placed_bounds(
            transform,
            2,
            &prefix,
            0,
            TurnedFace::new(&quad, 0, false, &materials)
        ),
        UNBOUNDED
    );
}

/// Bounds straight from the four placed corners, as every draw computed them before the memo.
fn reference_bounds(
    transform: u32,
    offset: [f32; 3],
    flags: u32,
    quad: &assets::ModelQuad,
) -> Bounds {
    let block = [0, 4, 8].map(|shift| ((transform >> shift) & 15) as i32);
    if flags & assets::MODEL_TEMPLATE_FLAG_BAMBOO != 0 {
        return [block.map(|v| v - 2), block.map(|v| v + 3)];
    }
    let scale = f32::from(assets::MODEL_POSITION_SCALE);
    let mut result = [[i32::MAX; 3], [i32::MIN; 3]];
    for position in quad.positions {
        let corner = meshing::turn_model_position(position, transform >> 12);
        for axis in 0..3 {
            let value = f32::from(corner[axis]) / scale + offset[axis] + block[axis] as f32;
            result[0][axis] = result[0][axis].min(value.floor() as i32);
            result[1][axis] = result[1][axis].max(value.ceil() as i32);
        }
    }
    result
}

#[test]
fn remembered_faces_place_exactly_like_their_own_corners() {
    let mut tilted = face(0, 0);
    tilted.positions = [[-37, 3, 250], [16, 128, 256], [511, 200, -1], [90, 0, 0]];
    // More quads than memo slots, so faces also displace one another.
    let quads: Vec<_> = (0..600)
        .map(|index| {
            let mut quad = if index % 2 == 0 { face(0, 0) } else { tilted };
            quad.positions[0][1] = index as i16 - 200;
            quad
        })
        .collect();
    let materials = [Material::unvaried()];
    let mut faces = FaceMemo::default();
    let shift = [-0.125, 0.0, 0.2];
    let prefix = PackedQuadLighting::offset_prefix(shift);
    let shift = PackedQuadLighting::offset_from_prefix(prefix);
    for pass in 0..2 {
        for (index, quad) in quads.iter().enumerate() {
            for turn in 0..16u32 {
                let cell = (index as u32 * 7 + turn) & 0xfff;
                for random in [0, meshing::MODEL_REF_FLAG_RANDOM_OFFSET] {
                    for flags in [0, assets::MODEL_TEMPLATE_FLAG_BAMBOO] {
                        let transform = cell | turn << 12 | random;
                        let offset = if random == 0 { [0.0; 3] } else { shift };
                        let known =
                            faces.get(index as u32, transform >> 12, false, &quads, &materials);
                        assert_eq!(
                            placed_bounds(transform, 2, &prefix, flags, known),
                            reference_bounds(transform, offset, flags, quad),
                            "pass {pass} quad {index} turn {turn}"
                        );
                    }
                }
            }
        }
    }
}
