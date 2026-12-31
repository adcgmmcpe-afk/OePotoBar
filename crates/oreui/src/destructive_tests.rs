use super::review_tests::paint;
use std::collections::HashMap;
use {
    super::*,
    launcher::menu::{MenuAction, MenuScreen, MenuView},
};

/// Finds the rendered label contained by an action's hit area.
pub(super) fn label(nodes: &[ui::UiNode], bounds: UiRect) -> String {
    nodes
        .iter()
        .filter_map(|node| match node.visual() {
            ui::UiVisual::Text { layout, .. } if bounds.contains(node.bounds().min()) => Some(
                layout
                    .glyphs()
                    .iter()
                    .map(|glyph| glyph.codepoint)
                    .collect::<String>(),
            ),
            _ => None,
        })
        .collect::<String>()
        .replace(' ', "")
}

/// The colours of the text inside `area`.
fn text_colors(nodes: &[ui::UiNode], area: UiRect) -> Vec<[u8; 4]> {
    nodes
        .iter()
        .filter_map(|node| match node.visual() {
            ui::UiVisual::Text { color, .. } if area.contains(node.bounds().min()) => Some(*color),
            _ => None,
        })
        .collect()
}

#[test]
fn leaving_a_game_is_written_in_red_for_local_and_multiplayer() {
    for kind in [
        launcher::menu::JoinKind::Local,
        launcher::menu::JoinKind::External,
    ] {
        let mut view = MenuView::new(true, "Player".into());
        view.screen = MenuScreen::Pause;
        view.feeds.join.kind = kind;
        let (_, hits, nodes) = paint(HashMap::new(), |canvas| {
            super::pause::draw(canvas, &view, [1280.0, 720.0]).unwrap();
        });
        let bounds = |action| hits.iter().find(|(found, _)| *found == action).unwrap().1;
        let red = super::plate::RED;
        assert_eq!(
            text_colors(&nodes, bounds(MenuAction::PauseDisconnect)),
            [red]
        );
        assert_eq!(
            text_colors(&nodes, bounds(MenuAction::PauseResume)),
            [super::plate::WHITE]
        );
    }
}
