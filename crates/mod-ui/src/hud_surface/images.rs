//! Mods' own HUD images, keyed by owner so one mod's image name never draws another's pixels.

use std::{collections::BTreeMap, sync::Arc};

use json_ui::Scalar;
use render_model::UiTexturePage;
use ui::{mod_hud::HudImage, mod_panel::SurfaceValue};

use crate::{ModUi, PanelUiOwner};

/// The client raster namespace the presenter installs [`ModUi::hud_images`] under.
pub const HUD_IMAGE_NAMESPACE: &str = "client-raster:mod-image:";

/// Every mod's current images as textures.
#[derive(Default)]
pub(super) struct HudImages {
    /// The committed pixels each texture was made from, which identify an unchanged image.
    sources: BTreeMap<String, Arc<[u8]>>,
    pages: BTreeMap<String, UiTexturePage>,
}

/// The texture `owner`'s image `name` draws from.
fn key(owner: PanelUiOwner, name: &str) -> String {
    let (kind, id) = match owner {
        PanelUiOwner::Environment(index) => ("environment", index as u64),
        PanelUiOwner::Registration(id) => ("registration", id),
        PanelUiOwner::PacketSession(id) => ("packet", id),
    };
    format!("{HUD_IMAGE_NAMESPACE}{kind}-{id}:{name}")
}

/// A binding value of `owner`'s layer as its controls read it.
pub(super) fn scalar(owner: PanelUiOwner, value: &SurfaceValue) -> Scalar {
    match value {
        SurfaceValue::Image(image) => Scalar::Text(key(owner, &image.image)),
        value => super::values::scalar(value),
    }
}

impl ModUi {
    /// Replaces every mod's HUD images; whether any changed. Unchanged pixels keep their texture.
    pub fn set_hud_images<'a>(
        &mut self,
        images: impl Iterator<Item = (PanelUiOwner, &'a BTreeMap<String, HudImage>)>,
    ) -> bool {
        let state = &mut self.hud_surfaces.images;
        let mut live = Vec::new();
        let mut changed = false;
        for (owner, images) in images {
            for (name, image) in images {
                let key = key(owner, name);
                live.push(key.clone());
                if state
                    .sources
                    .get(&key)
                    .is_some_and(|old| Arc::ptr_eq(old, &image.rgba))
                {
                    continue;
                }
                match UiTexturePage::owned(image.size, Arc::clone(&image.rgba)) {
                    Ok(page) => state.pages.insert(key.clone(), page),
                    Err(error) => {
                        tracing::warn!(?error, "HUD image cannot be drawn");
                        state.pages.remove(&key)
                    }
                };
                state.sources.insert(key, Arc::clone(&image.rgba));
                changed = true;
            }
        }
        if live.len() != state.sources.len() {
            changed = true;
            state.sources.retain(|key, _| live.contains(key));
            state.pages.retain(|key, _| live.contains(key));
        }
        changed
    }

    /// Every mod's images by texture name, for the atlas.
    pub fn hud_images(&self) -> &BTreeMap<String, UiTexturePage> {
        &self.hud_surfaces.images.pages
    }
}
