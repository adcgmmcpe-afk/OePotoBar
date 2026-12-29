use crate::images::{checkout_compiled_dir, load_optional_oreui_images};
use crate::paint::Originals;
use std::collections::HashMap;
use ui_engine::test_support::fixture_font;
use ui_engine::text_metrics::TextMetrics;
use {
    super::*,
    launcher::menu::{MenuAction, MenuView},
};

/// The position of the category named `section`.
fn at(section: &str) -> usize {
    TABS.iter()
        .position(|tab| tab.section == section)
        .expect("a listed category")
}

#[test]
fn installed_settings_categories_use_their_full_native_icon_cells() {
    let Some(images) = load_optional_oreui_images(&checkout_compiled_dir()) else {
        eprintln!(
            "skipping installed_settings_categories_use_their_full_native_icon_cells: compiled OreUI artwork carrier unavailable"
        );
        return;
    };
    for key in SETTINGS_ICONS {
        let sprite = images
            .sprites
            .get(key)
            .expect("native Settings icon exists");
        let [left, top, right, bottom] = sprite.bounds;
        assert_eq!([right - left, bottom - top], [24; 2], "{key}");
    }
}

#[test]
fn mods_follow_resource_packs_in_the_same_group() {
    let position = |section: &str| TABS.iter().position(|tab| tab.section == section).unwrap();
    let packs = position("global_texture_pack_forced_index");
    let mods = position(launcher::mods::SECTION);
    assert_eq!(mods, packs + 1);
    assert!(TABS[mods].group.is_none());
    assert_ne!(section_index(launcher::mods::SECTION), 0);
}

#[test]
fn every_installed_category_icon_belongs_to_exactly_one_tab() {
    for key in SETTINGS_ICONS {
        assert_eq!(
            TABS.iter().filter(|tab| tab.art == Some(key)).count(),
            1,
            "{key}"
        );
    }
    assert!(
        TABS.iter()
            .filter_map(|tab| tab.art)
            .all(|art| SETTINGS_ICONS.contains(&art))
    );
}

#[test]
fn category_group_label_keeps_its_own_flow_slot_without_a_band() {
    use super::super::super::{review_tests::paint, test_support::solids};
    let (_, _, nodes) = paint(HashMap::new(), |canvas| {
        assert_eq!(
            group_label(canvas, "Controls", [20.0, 300.0], 100.0).unwrap(),
            100.0 + canvas.r(GROUP_HEIGHT + EDGE)
        );
    });
    assert!(solids(&nodes).is_empty());
}

#[test]
fn category_images_keep_native_pixel_steps_at_odd_gui_scales() {
    let originals = Originals::new(0, crate::test_support::settings_icon_images());
    let font = fixture_font();
    for (gui, dpi, expected) in [
        (1, 1.0, 12.0),
        (2, 1.0, 12.0),
        (3, 1.0, 24.0),
        (4, 1.0, 24.0),
        (3, 2.0, 12.0),
    ] {
        let metrics =
            TextMetrics::for_viewport([3840, 2160], ui::DpiScale::new(dpi).unwrap(), Some(gui));
        let (mut nodes, mut next, mut layouts) = (Vec::new(), 1, ui::TextLayoutCache::new(8, 4096));
        let mut canvas = Canvas::new(
            &mut nodes,
            &mut next,
            &mut layouts,
            &font,
            metrics,
            0,
            Some(&originals),
        );
        icon(
            &mut canvas,
            &TABS[at("keyboard_and_mouse_forced_index")],
            [100.0, 100.0],
        )
        .unwrap();
        let cell = nodes.last().unwrap().bounds();
        assert_eq!(
            [
                cell.max().x() - cell.min().x(),
                cell.max().y() - cell.min().y()
            ],
            [expected; 2]
        );
    }
}

#[test]
fn category_faces_follow_selection_hover_and_press() {
    use super::super::super::{review_tests::paint, test_support::solids};

    let tab = &TABS[at("oepotobar_discord_index")];
    let other_tab = TABS
        .iter()
        .find(|other| other.section != tab.section)
        .expect("another registered category");
    let action = MenuAction::SettingsSection(section_index(tab.section));
    for (selected, hovered, pressed, fill) in [
        (false, false, false, NEUTRAL80.fill),
        (false, false, true, NEUTRAL80.fill),
        (false, true, false, NEUTRAL80.hovered),
        (false, true, true, NEUTRAL80.hovered),
        (true, false, false, NEUTRAL80.hovered),
        (true, true, true, NEUTRAL80.hovered),
    ] {
        let mut view = MenuView::new(true, "Player".into());
        view.settings.section = section_index(if selected {
            tab.section
        } else {
            other_tab.section
        });
        view.hovered = hovered.then_some(action);
        view.pressed = pressed.then_some(action);
        let (_, hits, nodes) = paint(HashMap::new(), |canvas| {
            draw(canvas, &view, [20.0, 20.0, 420.0, 1800.0], &|_| None, None).unwrap();
        });
        let row = hits.iter().find(|(found, _)| *found == action).unwrap().1;
        let inside: Vec<_> = solids(&nodes)
            .into_iter()
            .filter(|(b, _)| {
                b[0] >= row.min().x()
                    && b[2] <= row.max().x()
                    && b[1] >= row.min().y()
                    && b[3] <= row.max().y()
            })
            .collect();
        assert_eq!(
            inside[0].1, fill,
            "selected={selected}, hovered={hovered}, pressed={pressed}"
        );
        assert_eq!(
            inside.iter().any(|(_, color)| *color == theme::ACCENT),
            selected,
            "only the open category carries the accent"
        );
    }
}

#[test]
fn category_press_and_selection_keep_the_same_highlight_brightness() {
    use super::super::super::{motion::Feedback, review_tests::paint, test_support::solids};
    let color = |motion| {
        let (_, _, nodes) = paint(HashMap::new(), |canvas| {
            row_background(canvas, [20.0, 20.0, 420.0, 80.0], motion).unwrap();
        });
        solids(&nodes)[0].1
    };
    assert_eq!(
        color(Feedback {
            press: 1.0,
            ..Default::default()
        }),
        color(Feedback {
            selected: 1.0,
            ..Default::default()
        }),
    );
}

#[test]
fn focused_category_outline_is_drawn_last_and_clipped_with_the_list() {
    use super::super::super::{review_tests::paint, test_support::fills};

    let action = MenuAction::SettingsSection(section_index("global_texture_pack_forced_index"));
    for (selected, hovered) in [(true, false), (false, false), (false, true)] {
        let mut view = MenuView::new(true, "Player".into());
        view.settings.section = if selected {
            section_index("global_texture_pack_forced_index")
        } else {
            section_index(TABS[0].section)
        };
        view.focused_action = Some(action);
        view.hovered = hovered.then_some(action);
        let (_, _, nodes) = paint(
            HashMap::from([(crate::SETTINGS_SIDEBAR_SCROLL_KEY.into(), 120.0)]),
            |canvas| {
                draw(canvas, &view, [20.0, 20.0, 420.0, 720.0], &|_| None, None).unwrap();
            },
        );
        let last_row_node = nodes
            .iter()
            .rfind(|node| node.parent().is_some() && !fills(node).is_empty())
            .unwrap();
        assert_eq!(
            fills(last_row_node),
            [theme::OUTLINE],
            "the outline covers later rows: selected={selected}, hovered={hovered}"
        );
        let viewport = nodes
            .iter()
            .find(|node| Some(node.id()) == last_row_node.parent())
            .unwrap();
        assert!(viewport.clips_children());
    }
}
