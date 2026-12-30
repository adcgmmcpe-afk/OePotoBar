//! Draws player capes with prepared skin pixels and the shared cape pose.
use super::actors::ActorPresentationBatch;
use actor_animation::ActorRigSnapshot;
use assets::RuntimeEntityAssets;
use client_world::PlayerProfile;
use protocol::PlayerSkin;
use render_api::SkinRgba8;
use render_model::{
    ACTOR_LAYER_BODY, ActorRigRoute, ActorRigSubmission, RenderBoneTransform, cape::CapeRig,
    java_animation::JavaCapeInput,
};
use std::{borrow::Cow, sync::Arc};

/// Render layer of a player's cape, below the extra texture layers.
pub const ACTOR_LAYER_CAPE: u8 = 24;

/// The cape rig, resolved on first use; an absent geometry leaves capes undrawn.
#[derive(Default)]
pub struct CapeState {
    resolved: bool,
    rig: Option<CapeRig>,
    preparation: actor_animation::CapePreparationQueue,
}

impl CapeState {
    /// Resolves the rig once and borrows its worker readiness queue for this draw pass.
    pub fn rig(
        &mut self,
        assets: Option<&RuntimeEntityAssets>,
    ) -> Option<(&CapeRig, &mut actor_animation::CapePreparationQueue)> {
        if !self.resolved
            && let Some(assets) = assets
        {
            self.resolved = true;
            self.rig = CapeRig::resolve(assets);
        }
        Some((self.rig.as_ref()?, &mut self.preparation))
    }

    /// How far any cape can swing from its wearer's shoulder, in blocks; zero while none can draw.
    pub(crate) fn reach(&mut self, assets: Option<&RuntimeEntityAssets>) -> f32 {
        self.rig(assets).map_or(0.0, |(rig, _)| rig.reach())
    }
}

/// Converts one immutable body rest bone from model pixels to block coordinates.
fn rest_pose(
    bones: &[actor_animation::BoneTransform],
    index: usize,
) -> Option<RenderBoneTransform> {
    let bone = bones.get(index)?;
    RenderBoneTransform::from_model_space_scaled(
        bone.rotation,
        bone.translation_scale,
        bone.axis_scale,
    )
}

/// What the wearer's cape trails, at the drawn frame, for any body animation.
pub(crate) fn trailing_input(rig: &ActorRigSnapshot<'_>, alpha: f32) -> JavaCapeInput {
    let lerp = |[from, to]: [f32; 2]| from + (to - from) * alpha;
    let [chase_from, chase_to] = rig.java.cape.map(bevy::math::Vec3::from_array);
    let turn = (rig.body_yaw - rig.previous_body_yaw + 180.0).rem_euclid(360.0) - 180.0;
    JavaCapeInput {
        chase: chase_from.lerp(chase_to, alpha),
        body_yaw: rig.previous_body_yaw + turn * alpha,
        bob: lerp(rig.java.bob),
        walked: lerp(rig.java.walked),
        sneaking: false,
    }
}

/// The bone of a cape modelled into the skin itself.
fn skin_cape(names: &[Box<str>]) -> Option<usize> {
    names
        .iter()
        .position(|name| name.eq_ignore_ascii_case("cape"))
}

/// Makes the cape a skin's own model carries trail the wearer like any other cape.
pub(crate) fn trail_skin_cape(
    body: &mut ActorRigSubmission,
    rig: &ActorRigSnapshot<'_>,
    input: &JavaCapeInput,
) {
    let Some(cape) = skin_cape(rig.bone_names) else {
        return;
    };
    let torso = rig
        .bone_names
        .iter()
        .position(|name| name.eq_ignore_ascii_case("body"));
    let rest = |index: Option<usize>| {
        index
            .and_then(|index| rest_pose(rig.rest, index))
            .map_or(bevy::math::Quat::IDENTITY, |bone| {
                bevy::math::Quat::from_array(bone.rotation)
            })
    };
    // The cape's authored attitude on the body at rest, which the swing starts from.
    let hanging = rest(torso).inverse() * rest(Some(cape));
    edit_bones(body, |bones| {
        let parent = torso.and_then(|torso| bones.get(torso).copied());
        if let Some(bone) = bones.get_mut(cape) {
            let swing = render_model::cape::trailing_rotation(parent.as_ref(), input);
            bone.rotation = (swing * hanging).to_array();
        }
    });
}

/// Hides the cape a skin's own model carries, for a wearer of another one.
pub(crate) fn hide_skin_cape(body: &mut ActorRigSubmission, names: &[Box<str>]) {
    let Some(cape) = skin_cape(names) else {
        return;
    };
    edit_bones(body, |bones| {
        if let Some(bone) = bones.get_mut(cape) {
            bone.translation_scale = [0.0; 4];
        }
    });
}

/// Rewrites both frame endpoints, which stay shared when they were.
fn edit_bones(body: &mut ActorRigSubmission, edit: impl Fn(&mut [RenderBoneTransform])) {
    let edited = |bones: &Arc<[RenderBoneTransform]>| {
        let mut bones = bones.to_vec();
        edit(&mut bones);
        Arc::from(bones)
    };
    let shared = Arc::ptr_eq(&body.input.previous_bones, &body.input.current_bones);
    body.input.current_bones = edited(&body.input.current_bones);
    body.input.previous_bones = if shared {
        Arc::clone(&body.input.current_bones)
    } else {
        edited(&body.input.previous_bones)
    };
}

/// Queues a published profile's cape and reads only its ready worker result.
fn cape_of(
    profile: &PlayerProfile,
    preparation: &mut actor_animation::CapePreparationQueue,
) -> Option<SkinRgba8> {
    let PlayerSkin::Standard(skin) = &profile.skin else {
        return None;
    };
    preparation.request(skin.cape.as_ref()?)
}

/// Uses cape art on worn wings, otherwise appends a cape with Java inputs when supplied.
/// Capes beyond the skin-layer budget are dropped without invalidating the frame.
pub fn apply_capes<'a>(
    batch: &mut ActorPresentationBatch,
    cape: &CapeRig,
    preparation: &mut actor_animation::CapePreparationQueue,
    rig_of: impl Fn(u64) -> Option<ActorRigSnapshot<'a>>,
    profile_of: impl Fn(u64) -> Option<&'a PlayerProfile>,
    java_cape: impl Fn(u64) -> Option<JavaCapeInput>,
    alpha: f32,
    mut elytra_of: impl FnMut(u64) -> bool,
) {
    preparation.begin_frame();
    let mut capes: Vec<(SkinRgba8, u32)> = Vec::new();
    let mut extras = Vec::new();
    for index in 0..batch.submissions.len() {
        let body = &batch.submissions[index];
        let identity = body.input.identity;
        if identity.layer != ACTOR_LAYER_BODY || batch.artwork.contains_key(&identity) {
            continue;
        }
        let wearing_elytra = elytra_of(identity.runtime_id);
        if body.route == ActorRigRoute::NoDraw && !wearing_elytra {
            continue;
        }
        let Some(cape_pixels) =
            profile_of(identity.runtime_id).and_then(|profile| cape_of(profile, preparation))
        else {
            continue;
        };
        let layer = match capes.iter().find(|(known, _)| *known == cape_pixels) {
            Some((_, layer)) => *layer,
            None => {
                let Some(layer) = batch.admit_skin(cape_pixels.clone()) else {
                    continue;
                };
                capes.push((cape_pixels, layer));
                layer
            }
        };
        if wearing_elytra {
            replace_elytra_texture(batch, identity.runtime_id, layer);
            continue;
        }
        let Some(rig) = rig_of(identity.runtime_id) else {
            continue;
        };
        let bindings = rig
            .attachments
            .and_then(|bindings| bindings.cape_for(cape))
            .map_or_else(|| Cow::Owned(cape.bind(rig.bone_names)), Cow::Borrowed);
        let body = &batch.submissions[index];
        let mut submission: ActorRigSubmission = body.clone();
        submission.input.identity.layer = ACTOR_LAYER_CAPE;
        submission.input.rig = cape.geometry.id;
        match java_cape(identity.runtime_id) {
            Some(input) => {
                let pose = cape.pose_bound(
                    &bindings,
                    |index| rest_pose(rig.rest, index),
                    &body.input.current_bones,
                    Some(&input),
                );
                submission.input.previous_bones = Arc::clone(&pose);
                submission.input.current_bones = pose;
            }
            None => {
                let input = trailing_input(&rig, alpha);
                let hang = |bones: &[RenderBoneTransform]| -> Arc<[RenderBoneTransform]> {
                    let mut pose = Vec::new();
                    let rest = |index| rest_pose(rig.rest, index);
                    cape.pose_bound_into(&bindings, rest, bones, None, &mut pose);
                    cape.trail(&bindings, bones, &input, &mut pose);
                    pose.into()
                };
                let current = hang(&body.input.current_bones);
                // Shared body endpoints also share their cape pose and cached matrices.
                submission.input.previous_bones =
                    if Arc::ptr_eq(&body.input.previous_bones, &body.input.current_bones) {
                        Arc::clone(&current)
                    } else {
                        hang(&body.input.previous_bones)
                    };
                submission.input.current_bones = current;
            }
        }
        submission.texture_layer = layer;
        submission.tint = 0;
        submission.overlay_rgba8 = 0;
        extras.push(submission);
    }
    preparation.submit();
    batch.submissions.extend(extras);
}

/// The cape replaces the worn wings' base image while retaining their geometry and glint.
fn replace_elytra_texture(batch: &mut ActorPresentationBatch, runtime_id: u64, layer: u32) {
    for submission in &mut batch.submissions {
        let identity = submission.input.identity;
        if identity.runtime_id == runtime_id && super::equipment::is_elytra_layer(identity.layer) {
            submission.texture_layer = layer;
            batch.artwork.remove(&identity);
        }
    }
}

#[cfg(test)]
#[path = "cape_elytra_tests.rs"]
mod elytra_tests;

#[cfg(test)]
mod tests {
    /// Builds an original cape rig for pose and wing-routing tests.
    pub(super) fn fixture_cape() -> super::CapeRig {
        let source = serde_json::json!({
            "format_version":"1.12.0",
            "minecraft:geometry":[{
                "description":{"identifier":"geometry.fixture","texture_width":64,"texture_height":32},
                "bones":[{"name":"body","pivot":[0,24,0]},
                    {"name":"cape","parent":"body","pivot":[0,24,3],"bind_pose_rotation":[0,180,0],
                    "cubes":[{"origin":[-5,8,3],"size":[10,16,1],"uv":[0,0]}]}]
            }]
        });
        let model = assets::parse_skin_geometry(
            r#"{"geometry":{"default":"geometry.fixture"}}"#,
            &source.to_string(),
        )
        .unwrap()
        .unwrap();
        let geometry = render_model::skin_geometry(&model, render_model::EntityRigId(1)).unwrap();
        super::CapeRig::new(geometry, &model.bones)
    }
}
