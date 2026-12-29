//! Play tab faces through the menu adapter.

use super::super::super::UiPresentationRuntime;
use launcher::menu::{MenuAction, MenuScreen, MenuView};
use ui::oreui_theme as theme;
use ui_engine::test_support::fixture_font;
use ui_engine::text_metrics::TextMetrics;

#[test]
fn play_tabs_mark_the_open_one_and_keep_fixed_targets_while_pressed() {
    let mut runtime = UiPresentationRuntime::new(fixture_font()).unwrap();
    let mut view = MenuView::new(true, "Fixture".into());
    view.screen = MenuScreen::Play;
    let metrics = TextMetrics::for_viewport([1280, 720], ui::DpiScale::new(1.0).unwrap(), Some(2));
    let mut frame = |pressed, seconds| {
        view.pressed = pressed;
        runtime.set_menu_seconds(seconds);
        let (mut nodes, mut next) = (Vec::new(), 1);
        let hits = runtime
            .append_oreui_screen(
                &view,
                &mut nodes,
                &mut next,
                metrics,
                [1280.0, 720.0],
                None,
                &|_| None,
            )
            .unwrap()
            .unwrap();
        runtime.end_animation_frame();
        (nodes, hits)
    };
    let (rest, rest_hits) = frame(None, 0.0);
    let (_, press_hits) = frame(Some(MenuAction::Navigate(MenuScreen::Servers)), 0.1);
    let (_, settled_hits) = frame(Some(MenuAction::Navigate(MenuScreen::Servers)), 0.15);
    assert_eq!(rest_hits, press_hits);
    assert_eq!(rest_hits, settled_hits);
    let tab = |screen| {
        rest_hits
            .iter()
            .find(|(action, _)| *action == MenuAction::Navigate(screen))
            .unwrap()
            .1
    };
    let (realms, servers) = (tab(MenuScreen::Social), tab(MenuScreen::Servers));
    let faces = |color| {
        oreui::test_support::solids(&rest)
            .into_iter()
            .filter(|(b, found)| {
                *found == color
                    && b[1] == realms.min().y()
                    && (b[2] - b[0] - realms.width()).abs() < 0.01
            })
            .map(|(b, _)| b[0])
            .collect::<Vec<_>>()
    };
    let open = faces(theme::ACTIVE.fill);
    assert!(matches!(open.as_slice(), [x] if *x < realms.min().x()));
    assert_eq!(
        faces(theme::NEUTRAL80.fill),
        [realms.min().x(), servers.min().x()]
    );
}
