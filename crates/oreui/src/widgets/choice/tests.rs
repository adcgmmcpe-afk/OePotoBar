use crate::{review_tests::paint, test_support::solids};
use {
    super::*,
    launcher::menu::{MenuAction, MenuView},
};

fn draw_choice(selected: bool) -> Vec<ui::UiNode> {
    let view = MenuView::new(true, "Player".into());
    paint(Default::default(), |canvas| {
        choice(
            canvas,
            &view,
            [100.0, 100.0, 300.0, 160.0],
            "Choice",
            selected,
            MenuAction::SettingsOption(0, i32::from(selected)),
        )
        .unwrap();
    })
    .2
}

#[test]
fn unselected_segment_uses_the_secondary_face_and_label() {
    let nodes = draw_choice(false);
    assert!(
        solids(&nodes)
            .iter()
            .any(|(_, color)| *color == theme::SECONDARY.fill)
    );
    assert!(nodes.iter().any(|node| matches!(node.visual(),
        ui::UiVisual::Text { color, .. } if *color == theme::SECONDARY.text)));
}

#[test]
fn selected_segment_takes_the_accent_face() {
    let nodes = draw_choice(true);
    let drawn = solids(&nodes);
    assert!(drawn.iter().any(|(_, color)| *color == theme::ACTIVE.fill));
    assert!(
        !drawn
            .iter()
            .any(|(_, color)| *color == theme::SECONDARY.fill)
    );
}
