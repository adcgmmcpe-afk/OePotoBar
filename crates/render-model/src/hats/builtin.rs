//! Cosmetics shipped inside the client, available without the online catalog.
use super::PreparedHat;
use cosmetics::{Asset, Assets, BUILTIN_NAMESPACE, Descriptor, RenderFlags};
use sha2::{Digest, Sha256};

const GEOMETRY: &[u8] = include_bytes!("builtin/hamster.geo.json");
const TEXTURE: &[u8] = include_bytes!("builtin/hamster.png");
const ANIMATION: &[u8] = include_bytes!("builtin/hamster.animation.json");

/// Builds every bundled item through the same validation as catalog items.
pub fn prepare() -> Vec<PreparedHat> {
    super::prepare(hamster(), GEOMETRY, TEXTURE, ANIMATION)
        .into_iter()
        .collect()
}

/// A small ground companion that follows its owner.
fn hamster() -> Descriptor {
    Descriptor {
        id: format!("{BUILTIN_NAMESPACE}hamster"),
        slot: "pet".into(),
        display_name: "Hamster".into(),
        tags: vec!["free".into()],
        free: true,
        assets: Assets {
            geometry: asset(GEOMETRY),
            texture: asset(TEXTURE),
            animation: Some(asset(ANIMATION)),
        },
        geometry_id: "geometry.oepotobar.hamster".into(),
        attachment_bone: "root".into(),
        offset: [0.0; 3],
        render_flags: RenderFlags {
            double_sided: false,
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

    /// The posed corners of one gait sample, in blocks.
    fn posed(gait: Gait, seconds: f32) -> Vec<(u32, Vec3)> {
        let rig = hamster_rig();
        let pose = rig.companion_pose(Pose { gait, seconds });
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
                let points = posed(gait, length * step as f32 / 32.0);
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
            let points = posed(gait, 0.0);
            let head: Vec<_> = points.iter().filter(|p| p.0 == 2).map(|p| p.1.y).collect();
            head.iter().sum::<f32>() / head.len() as f32
        };
        assert!(head(Gait::Sit) > head(Gait::Idle) + 0.075);
    }
}
