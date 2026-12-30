//! Cosmetics shipped inside the client, available without the online catalog.
use super::PreparedHat;
use cosmetics::{Asset, Assets, BUILTIN_NAMESPACE, Descriptor, RenderFlags};
use sha2::{Digest, Sha256};

/// One bundled item and its embedded files.
struct Bundled {
    id: &'static str,
    name: &'static str,
    slot: &'static str,
    bone: &'static str,
    /// Model name after `geometry.oepotobar.`.
    model: &'static str,
    double_sided: bool,
    geometry: &'static [u8],
    texture: &'static [u8],
    animation: &'static [u8],
}

const CAPE: Bundled = Bundled {
    id: "cape_white",
    name: "Cape OePoto blanche",
    slot: "back",
    bone: "body",
    model: "cape",
    double_sided: true,
    geometry: include_bytes!("builtin/cape.geo.json"),
    texture: include_bytes!("builtin/cape_white.png"),
    animation: include_bytes!("builtin/cape.animation.json"),
};

const ITEMS: [Bundled; 5] = [
    // A small ground companion that follows its owner.
    Bundled {
        id: "hamster",
        name: "Hamster",
        slot: "pet",
        bone: "root",
        model: "hamster",
        double_sided: false,
        geometry: include_bytes!("builtin/hamster.geo.json"),
        texture: include_bytes!("builtin/hamster.png"),
        animation: include_bytes!("builtin/hamster.animation.json"),
    },
    // Another companion, which also waves while its owner stands still.
    Bundled {
        id: "minitoi",
        name: "Minitoi",
        slot: "pet",
        bone: "root",
        model: "minitoi",
        double_sided: false,
        geometry: include_bytes!("builtin/minitoi.geo.json"),
        texture: include_bytes!("builtin/minitoi.png"),
        animation: include_bytes!("builtin/minitoi.animation.json"),
    },
    CAPE,
    Bundled {
        id: "cape_red",
        name: "Cape OePoto rouge",
        texture: include_bytes!("builtin/cape_red.png"),
        ..CAPE
    },
    // Its lettering is cut out over a gradient that slides inside the cape.
    Bundled {
        id: "cape_rainbow",
        name: "Cape OePoto arc-en-ciel",
        model: "cape_rainbow",
        geometry: include_bytes!("builtin/cape_rainbow.geo.json"),
        texture: include_bytes!("builtin/cape_rainbow.png"),
        animation: include_bytes!("builtin/cape_rainbow.animation.json"),
        ..CAPE
    },
];

/// Builds every bundled item through the same validation as catalog items.
pub fn prepare() -> Vec<PreparedHat> {
    ITEMS
        .iter()
        .filter_map(|item| {
            super::prepare(
                descriptor(item),
                item.geometry,
                item.texture,
                item.animation,
            )
        })
        .collect()
}

/// Describes a bundled item as the catalog would; every one is free.
fn descriptor(item: &Bundled) -> Descriptor {
    Descriptor {
        id: format!("{BUILTIN_NAMESPACE}{}", item.id),
        slot: item.slot.into(),
        display_name: item.name.into(),
        tags: vec!["free".into()],
        free: true,
        assets: Assets {
            geometry: asset(item.geometry),
            texture: asset(item.texture),
            animation: Some(asset(item.animation)),
        },
        geometry_id: format!("geometry.oepotobar.{}", item.model),
        attachment_bone: item.bone.into(),
        offset: [0.0; 3],
        render_flags: RenderFlags {
            double_sided: item.double_sided,
            emissive: false,
        },
    }
}

/// Describes embedded bytes; nothing is ever downloaded, so the address stays empty.
fn asset(bytes: &[u8]) -> Asset {
    Asset {
        url: String::new(),
        sha256: format!("{:x}", Sha256::digest(bytes)),
        bytes: bytes.len(),
    }
}

#[cfg(test)]
mod tests {
    use super::super::companion::{Gait, Pose};
    use super::*;
    use glam::{Quat, Vec3};

    fn hamster_rig() -> &'static super::super::HatRig {
        let item = prepare()
            .into_iter()
            .find_map(super::super::install)
            .expect("the bundled hamster is valid");
        assert_eq!(item.id(), "oepotobar:hamster");
        assert!(item.is_owned());
        super::super::rig(item)
    }

    /// The posed corners of one sample, in blocks.
    fn posed(rig: &super::super::HatRig, sample: Pose) -> Vec<(u32, Vec3)> {
        let pose = rig.companion_pose(sample);
        rig.geometry
            .vertices
            .iter()
            .map(|vertex| {
                let index = vertex.bone_index as usize;
                let bone = pose[index];
                let point = Vec3::from_slice(&bone.translation_scale[..3])
                    + Quat::from_array(bone.rotation)
                        * (Vec3::from_array(vertex.position)
                            - Vec3::from_array(rig.geometry.bone_pivots[index]));
                (vertex.bone_index, point)
            })
            .collect()
    }

    #[test]
    fn the_hamster_keeps_its_authored_size_and_stays_on_the_ground() {
        let rig = hamster_rig();
        assert!(rig.companion().is_some());
        for (gait, length) in [
            (Gait::Idle, 4.0),
            (Gait::Sit, 6.0),
            (Gait::Trot, 0.6),
            (Gait::Gallop, 0.5),
        ] {
            for step in 0..32 {
                let seconds = length * step as f32 / 32.0;
                let points = posed(rig, Pose { gait, seconds });
                let low = points.iter().map(|p| p.1.y).fold(f32::INFINITY, f32::min);
                let high = points.iter().map(|p| p.1.y).fold(0.0, f32::max);
                assert!(low > -0.09, "{gait:?} sinks to {low}");
                assert!((0.375..0.9).contains(&high), "{gait:?} reaches {high}");
            }
        }
    }

    /// Sitting lifts the chest: the head ends above the rump instead of in the floor.
    #[test]
    fn the_sitting_hamster_holds_its_head_up() {
        let head = |gait| {
            let points = posed(hamster_rig(), Pose { gait, seconds: 0.0 });
            let head: Vec<_> = points.iter().filter(|p| p.0 == 2).map(|p| p.1.y).collect();
            head.iter().sum::<f32>() / head.len() as f32
        };
        assert!(head(Gait::Sit) > head(Gait::Idle) + 0.075);
    }

    #[test]
    fn every_bundled_item_is_admitted() {
        let ids: Vec<_> = prepare()
            .into_iter()
            .filter_map(super::super::install)
            .map(|item| item.id())
            .collect();
        assert_eq!(
            ids,
            [
                "oepotobar:hamster",
                "oepotobar:minitoi",
                "oepotobar:cape_white",
                "oepotobar:cape_red",
                "oepotobar:cape_rainbow"
            ]
        );
    }

    /// The gradient stays inside the cape, so only the lettering shows it, and never stops moving.
    #[test]
    fn the_rainbow_slides_behind_the_lettering() {
        let item = prepare()
            .into_iter()
            .filter_map(super::super::install)
            .find(|item| item.id() == "oepotobar:cape_rainbow")
            .unwrap();
        let rig = super::super::rig(item);
        let strip = rig.geometry.bone_pivots.len() as u32 - 1;
        let heights = |seconds, on_strip| {
            let vertices = rig.preview_vertices(rig.preview_motion(seconds));
            rig.geometry
                .vertices
                .iter()
                .zip(vertices)
                .filter(|(source, _)| (source.bone_index == strip) == on_strip)
                .map(|(_, vertex)| vertex.position[1])
                .fold((f32::INFINITY, f32::NEG_INFINITY), |(low, high), y| {
                    (low.min(y), high.max(y))
                })
        };
        let cape = heights(0.0, false);
        let mut last = f32::NEG_INFINITY;
        for step in 0..40 {
            let (low, high) = heights(f64::from(step) * 0.1, true);
            assert!(low > cape.0 && high < cape.1, "step {step}");
            assert!(low > last, "step {step}");
            last = low;
        }
    }

    /// The companion keeps the height its author chose, about 0.9 block, and its feet on the ground.
    #[test]
    fn the_minitoi_keeps_its_authored_size() {
        let item = prepare()
            .into_iter()
            .filter_map(super::super::install)
            .find(|item| item.id() == "oepotobar:minitoi")
            .unwrap();
        let rig = super::super::rig(item);
        for gait in [
            Gait::Idle,
            Gait::Sit,
            Gait::Trot,
            Gait::Gallop,
            Gait::Trick(0),
        ] {
            for step in 0..32 {
                let seconds = 3.0 * step as f32 / 32.0;
                let points = posed(rig, Pose { gait, seconds });
                let low = points.iter().map(|p| p.1.y).fold(f32::INFINITY, f32::min);
                let high = points.iter().map(|p| p.1.y).fold(0.0, f32::max);
                assert!(low > -0.09, "{gait:?} sinks to {low}");
                assert!((0.85..1.05).contains(&high), "{gait:?} reaches {high}");
            }
        }
    }
}
