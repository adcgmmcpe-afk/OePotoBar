use {
    super::*,
    launcher::menu::{MenuAction, MenuScreen, MenuView},
};

#[test]
fn play_tab_focus_order_stays_left_to_right_when_any_tab_is_raised() {
    let screens = [MenuScreen::Play, MenuScreen::Social, MenuScreen::Servers];
    let expected = screens.map(MenuAction::Navigate);
    for (selected, screen) in screens.into_iter().enumerate() {
        for focused in expected {
            let mut view = MenuView::new(true, "Fixture".into());
            view.screen = screen;
            view.navigation_focus_visible = true;
            view.focused_action = Some(focused);
            crate::review_tests::paint(Default::default(), |canvas| {
                canvas.capture_focus = true;
                draw(canvas, &view, [100.0, 100.0, 1000.0, 160.0], selected).unwrap();
                let actions: Vec<_> = canvas
                    .focus_hits
                    .iter()
                    .map(|(action, _)| *action)
                    .collect();
                assert_eq!(
                    actions, expected,
                    "selected {screen:?}, focused {focused:?}"
                );
                assert_eq!(canvas.hits.len(), expected.len() - 1);
                assert!(
                    canvas
                        .hits
                        .iter()
                        .all(|(action, _)| *action != expected[selected]),
                    "the open tab takes focus without taking clicks"
                );
            });
        }
    }
}

#[test]
fn the_focused_play_tab_draws_its_outline_after_every_other_tab() {
    use crate::{review_tests::paint, test_support::solids};
    let mut view = MenuView::new(true, "Fixture".into());
    view.navigation_focus_visible = true;
    view.focused_action = Some(MenuAction::Navigate(MenuScreen::Social));
    let (_, _, nodes) = paint(Default::default(), |canvas| {
        draw(canvas, &view, [100.0, 100.0, 1000.0, 160.0], 1).unwrap();
    });
    let (outline, color) = *solids(&nodes).last().unwrap();
    assert_eq!(color, OUTLINE);
    assert!(outline[0] > 400.0 && outline[2] < 700.0, "{outline:?}");
}

/// LAN rows count toward the Worlds tab, so a tab showing only LAN worlds is never `(0)`.
#[test]
fn worlds_tab_counts_lan_worlds() {
    let mut view = MenuView::new(true, "Fixture".into());
    assert_eq!(worlds_label(&view), "Worlds (0)");
    view.lan_worlds = vec![launcher::menu::MenuLanCard::default()].into();
    assert_eq!(worlds_label(&view), "Worlds (1)");
}

#[test]
fn tab_switch_keycaps_sit_outside_each_end_of_the_tab_bar_only_for_a_controller() {
    use crate::{review_tests::paint, test_support::solids};
    let bar = [200.0, 100.0, 900.0, 160.0];
    for gamepad in [false, true] {
        let mut view = MenuView::new(true, "Fixture".into());
        view.gamepad_input = gamepad;
        let (_, _, nodes) = paint(Default::default(), |canvas| {
            key_hints(canvas, &view, bar).unwrap();
        });
        let outlines: Vec<_> = solids(&nodes)
            .into_iter()
            .filter(|(_, color)| *color == BORDER)
            .map(|(bounds, _)| bounds)
            .collect();
        if !gamepad {
            assert!(nodes.is_empty(), "a keyboard needs no keycaps");
            continue;
        }
        assert_eq!(outlines.len(), 2, "one keycap at each end");
        assert!(
            outlines
                .iter()
                .any(|b| b[2] < bar[0] && b[1] >= bar[1] && b[3] <= bar[3])
        );
        assert!(
            outlines
                .iter()
                .any(|b| b[0] > bar[2] && b[1] >= bar[1] && b[3] <= bar[3])
        );
    }
}

#[test]
fn touch_input_hides_the_tab_switch_keycaps() {
    use crate::review_tests::paint;
    let mut view = MenuView::new(true, "Fixture".into());
    view.touch_input = true;
    view.gamepad_input = true;
    let (_, _, nodes) = paint(Default::default(), |canvas| {
        key_hints(canvas, &view, [200.0, 100.0, 900.0, 160.0]).unwrap();
    });
    assert!(nodes.is_empty());
}
