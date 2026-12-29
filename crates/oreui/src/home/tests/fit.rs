//! Geometry regressions for home windows and GUI scales without installed assets.

use super::*;
use crate::theme::GUI_PIXELS_PER_REM;
use ui::DpiScale;
use ui_engine::text_metrics::TextMetrics;

/// A title fixture with a chosen aspect ratio.
fn title(width: u16, height: u16) -> IconRef {
    IconRef {
        color_mask: None,
        page: 18,
        uv: [0, 0, width, height],
        glint: false,
    }
}

/// Checks the header, full action extent and unclipped hit areas at one viewport and text scale.
fn assert_fits(
    size: [f32; 2],
    dpi: f32,
    preference: Option<u8>,
    artwork: Option<IconRef>,
    update_ready: bool,
) {
    let physical = size.map(|value| (value * dpi).round() as u32);
    let metrics = TextMetrics::for_viewport(physical, DpiScale::new(dpi).unwrap(), preference);
    let rem = metrics.scale.get() * ui::FONT_DESIGN_PIXEL_TEXELS as f32 * GUI_PIXELS_PER_REM;
    let mut view = view();
    if update_ready {
        view.updates.ready = Some(launcher::menu::updates::Ready {
            release: update_manifest::build::Build {
                version: launcher::PRODUCT_VERSION.into(),
                number: 2,
                channel: Some(update_manifest::channel::Channel::Beta),
            },
            switching: false,
            writable: true,
            protocol_required: false,
        });
    }
    let mut targets = Vec::new();
    let (scrolls, hits, _) = paint(HashMap::from([("oreui_home/actions".into(), 200.0)]), |c| {
        c.metrics = metrics;
        c.rem = rem;
        c.title_artwork = artwork;
        c.capture_focus = true;
        draw(c, &view, size).unwrap();
        targets = c.focus_hits.clone();
        assert_eq!(c.rem, rem, "fit scaling must not affect the next group");
        assert_eq!(c.metrics.scale, metrics.scale);
    });
    assert!(scrolls.is_empty(), "home needs no scroll range at {size:?}");
    assert_eq!(hits.len(), 10 + usize::from(update_ready));
    if update_ready {
        assert!(
            hits.iter().any(|(action, _)| *action
                == MenuAction::Update(launcher::menu::updates::Action::Restart))
        );
    }
    for (action, bounds) in targets {
        let visible = hits.iter().find(|(found, _)| *found == action).unwrap().1;
        assert_eq!(visible, bounds, "{action:?} is clipped at {size:?}");
        assert!(bounds.min().x() >= 0.0 && bounds.max().x() <= size[0] + 0.001);
        assert!(bounds.min().y() >= 0.0 && bounds.max().y() <= size[1] + 0.001);
    }
    for (index, (action, a)) in hits.iter().enumerate() {
        for (other, b) in &hits[index + 1..] {
            assert!(
                a.max().x() <= b.min().x() + 0.001
                    || b.max().x() <= a.min().x() + 0.001
                    || a.max().y() <= b.min().y() + 0.001
                    || b.max().y() <= a.min().y() + 0.001,
                "{action:?} and {other:?} overlap at {size:?}"
            );
        }
    }
}

#[test]
fn reported_short_window_fits_every_action_without_scrolling() {
    for artwork in [None, Some(title(400, 80)), Some(title(300, 100))] {
        assert_fits([1000.0, 560.0], 1.0, None, artwork, false);
    }
}

#[test]
fn smallest_supported_window_fits_every_action_without_scrolling() {
    for artwork in [None, Some(title(400, 80)), Some(title(300, 100))] {
        assert_fits(ui::MIN_WINDOW_LOGICAL_SIZE, 1.0, None, artwork, false);
    }
}

#[test]
fn fit_survives_compact_breakpoints_and_display_scales() {
    for size in [
        ui::MIN_WINDOW_LOGICAL_SIZE,
        [480.0, 270.0],
        [640.0, 420.0],
        [960.0, 440.0],
        [1000.0, 560.0],
        [1920.0, 1080.0],
    ] {
        for dpi in [0.5, 1.0, 2.0, 4.0, 8.0] {
            let physical = size.map(|value| (value * dpi).round() as u32);
            let desktop = ui::DesktopGuiScale::for_window(physical);
            let preferences = [None, Some(1), Some(2)].into_iter().chain(
                desktop
                    .choices()
                    .map(|choice| Some(desktop.scale_for_offset(choice.offset))),
            );
            for preference in preferences {
                assert_fits(size, dpi, preference, Some(title(300, 100)), false);
            }
        }
    }
}

#[test]
fn every_native_gui_scale_choice_fits_common_window_sizes() {
    for size in [
        [1280.0_f32, 720.0],
        [1366.0, 768.0],
        [1600.0, 900.0],
        [1920.0, 1080.0],
    ] {
        for dpi in [1.0, 1.25, 1.5] {
            let physical = size.map(|value| (value * dpi).round() as u32);
            let desktop = ui::DesktopGuiScale::for_window(physical);
            for choice in desktop.choices() {
                let preference = Some(desktop.scale_for_offset(choice.offset));
                for artwork in [None, Some(title(400, 80)), Some(title(300, 100))] {
                    for update_ready in [false, true] {
                        assert_fits(size, dpi, preference, artwork, update_ready);
                    }
                }
            }
        }
    }
}

#[test]
fn update_notice_fits_without_clipping_or_scrolling() {
    for size in [
        ui::MIN_WINDOW_LOGICAL_SIZE,
        [1000.0, 560.0],
        [1920.0, 1080.0],
    ] {
        for artwork in [None, Some(title(400, 80)), Some(title(300, 100))] {
            for dpi in [1.0, 2.0, 8.0] {
                assert_fits(size, dpi, None, artwork, true);
            }
        }
    }
}

/// The design grid: at 1920×1080 every control sits where it was drawn.
#[test]
fn designed_size_keeps_the_designed_places() {
    let (_, hits, _) = paint(HashMap::new(), |canvas| {
        canvas.title_artwork = Some(title(400, 80));
        draw(canvas, &view(), [1920.0, 1080.0]).unwrap();
    });
    let to = MenuAction::Navigate;
    for (action, expected) in [
        (to(MenuScreen::Play), [760.0, 467.0, 1158.0, 510.0]),
        (to(MenuScreen::Servers), [760.0, 518.0, 1158.0, 561.0]),
        (to(MenuScreen::Social), [760.0, 569.0, 955.0, 612.0]),
        (to(MenuScreen::DressingRoom), [963.0, 569.0, 1158.0, 612.0]),
        (MenuAction::OpenExitDialog, [1857.0, 22.0, 1899.0, 64.0]),
        (to(MenuScreen::Friends), [864.0, 1018.0, 906.0, 1060.0]),
        (to(MenuScreen::Settings), [1014.0, 1018.0, 1056.0, 1060.0]),
    ] {
        let found = hits.iter().find(|(found, _)| *found == action).unwrap().1;
        let found = [
            found.min().x(),
            found.min().y(),
            found.max().x(),
            found.max().y(),
        ];
        for (found, expected) in found.into_iter().zip(expected) {
            assert!(
                (found - expected).abs() <= 1.0,
                "{action:?}: {found} {expected}"
            );
        }
    }
}

#[test]
fn portrait_windows_fit_every_action() {
    for size in [[480.0, 640.0], [720.0, 1280.0], [1080.0, 1920.0]] {
        assert_fits(size, 1.0, Some(2), Some(title(400, 80)), true);
    }
}
