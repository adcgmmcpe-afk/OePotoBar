//! A compact corner card keeps the update action outside the Play menu.
use super::{
    paint::{Bounds, Canvas},
    plate::{Button, DIM, LABEL},
    vector_icons::Symbol,
};
use launcher::menu::{MenuAction, MenuView};
use ui_engine::engine::screen::PaintError;

const MARGIN: f32 = 1.6;
const WIDTH: f32 = 28.0;
const HEIGHT: f32 = 9.6;

/// Whether the home layout must reserve space for an app or mod update notice.
pub(super) fn available(view: &MenuView) -> bool {
    view.updates.manual_pending
        || view.updates.ready.is_some()
        || view.mods.library.available_updates().next().is_some()
}

/// Fits the complete card and its inset inside the viewport.
fn scale(rem: f32, size: [f32; 2]) -> f32 {
    (size[0] / (rem * (WIDTH + MARGIN * 2.0)))
        .min(size[1] / (rem * (HEIGHT + MARGIN * 2.0)))
        .min(1.0)
}

/// The update card's place in the right corner, `top` logical pixels down.
pub(super) fn card_bounds(rem: f32, size: [f32; 2], top: f32) -> Bounds {
    let rem = rem * scale(rem, size);
    let right = size[0] - rem * MARGIN;
    [right - rem * WIDTH, top, right, top + rem * HEIGHT]
}

/// Shows one app or mod update notice with an explicit action in the home corner.
pub(super) fn notice(
    canvas: &mut Canvas<'_>,
    view: &MenuView,
    size: [f32; 2],
    top: f32,
) -> Result<(), PaintError> {
    let (status, label, action) = if view.updates.manual_pending {
        (
            format!("Ferme les autres fenêtres {}", launcher::PRODUCT_NAME),
            "Installation en attente",
            None,
        )
    } else if let Some(ready) = &view.updates.ready {
        let status = if ready.switching {
            "Changement prêt"
        } else if ready.protocol_required {
            "Mise à jour obligatoire"
        } else {
            "Mise à jour disponible"
        };
        (
            format!(
                "{status} · {} {}",
                ready
                    .release
                    .channel
                    .map_or("Release", |channel| channel.title()),
                ready.release.version
            ),
            if !ready.writable {
                "Ouvrir l'installateur"
            } else if ready.switching {
                "Redémarrer et changer"
            } else {
                "Redémarrer et installer"
            },
            Some(MenuAction::Update(ready.action())),
        )
    } else {
        let updates: Vec<_> = view.mods.library.available_updates().collect();
        let Some(update) = updates.first() else {
            return Ok(());
        };
        let title = match updates.len() {
            1 => view
                .mods
                .library
                .installed
                .iter()
                .find(|item| item.id == update.id)
                .map(|item| format!("Mise à jour du mod · {}", item.name()))
                .unwrap_or_else(|| "Mise à jour de mod disponible".into()),
            count => format!("Mises à jour de mods · {count}"),
        };
        (
            title,
            "Voir les mises à jour",
            Some(MenuAction::Mods(launcher::mods::Action::ViewUpdates)),
        )
    };
    if view.over_world {
        return Ok(());
    }
    let bounds = card_bounds(canvas.rem, size, top);
    // The card's height is 96 design pixels at its own scale.
    let u = (bounds[3] - bounds[1]) / 96.0;
    canvas.dark_box(bounds, u)?;
    let pad = 12.0 * u;
    let [x, right] = [bounds[0] + pad, bounds[2] - pad];
    let natural = canvas.plain_width(&status, 14.0 * u, false)?;
    let text = 14.0 * u * ((right - x) / natural.max(1.0)).min(1.0);
    canvas.plain_text(&status, [x, top + 22.0 * u], text, false, DIM)?;
    let button = [x, bounds[3] - pad - 42.0 * u, right, bounds[3] - pad];
    let Some(action) = action else {
        return canvas.plain_text(
            label,
            [x, (button[1] + button[3]) * 0.5],
            LABEL * u,
            true,
            DIM,
        );
    };
    let button_label = Button {
        symbol: None,
        ..Button::new(label, Symbol::Down, action)
    };
    canvas.plate_button(view, button, button_label, u)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::review_tests::paint;
    use launcher::menu::updates::{Action, Ready};
    use std::collections::HashMap;

    #[test]
    fn a_manual_copy_waiting_for_the_original_client_shows_no_install_action() {
        for size in [[1280.0, 720.0], [360.0, 240.0]] {
            let mut view = MenuView::new(true, "Player".into());
            view.updates.active = false;
            view.updates.manual_pending = true;
            assert!(available(&view));
            let (_, hits, _) = paint(HashMap::new(), |canvas| {
                notice(canvas, &view, size, 0.0).unwrap();
            });
            assert!(hits.is_empty());
        }
    }

    #[test]
    fn corner_card_directly_offers_one_update_button_without_later_or_an_extra_opener() {
        for writable in [false, true] {
            for required in [false, true] {
                for size in [[1280.0, 720.0], [360.0, 240.0]] {
                    let mut view = MenuView::new(true, "Player".into());
                    view.updates.ready = Some(Ready {
                        release: update_manifest::build::Build {
                            version: "2.0.0".into(),
                            number: 2,
                            channel: Some(update_manifest::channel::Channel::Beta),
                        },
                        switching: false,
                        writable,
                        protocol_required: required,
                    });
                    let (_, hits, nodes) = paint(HashMap::new(), |canvas| {
                        notice(canvas, &view, size, 0.0).unwrap();
                    });
                    assert_eq!(hits.len(), 1);
                    assert_eq!(
                        hits[0].0,
                        MenuAction::Update(if writable {
                            Action::Restart
                        } else {
                            Action::Download
                        })
                    );
                    let bounds = hits[0].1;
                    assert!(bounds.min().x() >= 0.0 && bounds.max().x() <= size[0]);
                    assert!(bounds.min().y() >= 0.0 && bounds.max().y() <= size[1]);
                    let text: String = nodes
                        .iter()
                        .filter_map(|node| match node.visual() {
                            ui::UiVisual::Text { layout, .. } => Some(
                                layout
                                    .glyphs()
                                    .iter()
                                    .map(|glyph| glyph.codepoint)
                                    .collect::<String>(),
                            ),
                            _ => None,
                        })
                        .collect();
                    assert_eq!(text.replace(' ', "").matches("Miseàjour").count(), 1);
                    assert!(!text.contains("Later"));
                }
            }
        }
    }

    #[test]
    fn world_menus_offer_no_update_controls() {
        let mut view = MenuView::new(true, "Player".into());
        view.over_world = true;
        view.updates.ready = Some(Ready {
            release: update_manifest::build::Build {
                version: "2.0.0".into(),
                number: 2,
                channel: Some(update_manifest::channel::Channel::Beta),
            },
            switching: false,
            writable: true,
            protocol_required: true,
        });
        let (_, hits, _) = paint(HashMap::new(), |canvas| {
            notice(canvas, &view, [1280.0, 720.0], 0.0).unwrap();
        });
        assert!(hits.is_empty());
    }

    #[test]
    fn home_ignores_local_mod_update_sources() {
        let mut view = MenuView::new(true, "Player".into());
        let library = &mut std::sync::Arc::make_mut(&mut view.mods).library;
        library.installed.push(launcher::mods::InstalledMod {
            id: 1,
            file: "local.wasm".into(),
            bytes: 1,
            permissions: Vec::new(),
            metadata: Default::default(),
        });
        library.updates.push(launcher::mods::AvailableUpdate {
            id: 1,
            version: "2.0.0".into(),
            release_url: String::new(),
        });
        assert!(!available(&view));
        let (_, hits, _) = paint(HashMap::new(), |canvas| {
            notice(canvas, &view, [1280.0, 720.0], 0.0).unwrap()
        });
        assert!(hits.is_empty());
    }

    #[test]
    fn mod_notices_use_the_corner_card_and_open_the_mods_tab() {
        use launcher::mods::{Action as ModAction, AvailableUpdate};
        for size in [[1280.0, 720.0], [360.0, 240.0]] {
            let mut view = MenuView::new(true, "Player".into());
            std::sync::Arc::make_mut(&mut view.mods)
                .library
                .updates
                .push(AvailableUpdate {
                    id: 1,
                    version: "1.1.0".into(),
                    release_url: String::new(),
                });
            std::sync::Arc::make_mut(&mut view.mods)
                .library
                .installed
                .push(launcher::mods::InstalledMod {
                    id: 1,
                    file: format!("{}fixture.wasm", launcher::mods::MARKETPLACE_FILE_PREFIX),
                    bytes: 1,
                    permissions: Vec::new(),
                    metadata: Default::default(),
                });
            let (_, hits, _) = paint(HashMap::new(), |canvas| {
                notice(canvas, &view, size, 0.0).unwrap();
            });
            assert_eq!(hits.len(), 1);
            assert_eq!(hits[0].0, MenuAction::Mods(ModAction::ViewUpdates));
            let bounds = hits[0].1;
            assert!(bounds.min().x() >= 0.0 && bounds.max().x() <= size[0]);
            assert!(bounds.min().y() >= 0.0 && bounds.max().y() <= size[1]);
            view.updates.ready = Some(Ready {
                release: update_manifest::build::Build {
                    version: "2.0.0".into(),
                    number: 2,
                    channel: Some(update_manifest::channel::Channel::Beta),
                },
                switching: false,
                writable: true,
                protocol_required: false,
            });
            let (_, hits, _) = paint(HashMap::new(), |canvas| {
                notice(canvas, &view, size, 0.0).unwrap();
            });
            assert_eq!(hits.len(), 1);
            assert_eq!(hits[0].0, MenuAction::Update(Action::Restart));
            view.over_world = true;
            let (_, hits, _) = paint(HashMap::new(), |canvas| {
                notice(canvas, &view, size, 0.0).unwrap();
            });
            assert!(hits.is_empty());
        }
    }
}
