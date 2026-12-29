use super::*;
use crate::{review_tests::paint, test_support::fills};
use std::collections::HashMap;

#[test]
fn radio_selection_fades_its_center_and_face_instead_of_snapping() {
    use super::super::transitions::Transitions;
    let mut transitions = Transitions::default();
    let mut frame = |checked, seconds| animated_radio(&mut transitions, checked, seconds);
    frame(false, 0.0);
    frame(true, 1.0);
    let middle = frame(true, 1.035);
    assert!(middle.iter().any(|node| {
        node.bounds().width() == node.bounds().height()
            && fills(node)
                .iter()
                .any(|color| color[..3] == [255; 3] && color[3] > 0 && color[3] < 255)
    }));
    let settled = frame(true, 1.1);
    assert!(
        settled
            .iter()
            .any(|node| fills(node).contains(&theme::PRIMARY_ROLE.fill))
    );
}

fn animated_radio(
    transitions: &mut super::super::transitions::Transitions,
    checked: bool,
    seconds: f64,
) -> Vec<ui::UiNode> {
    use ui_engine::test_support::fixture_font;
    use ui_engine::text_metrics::TextMetrics;
    let (mut nodes, mut next, mut layouts) = (Vec::new(), 1, ui::TextLayoutCache::new(8, 65536));
    let font = fixture_font();
    let metrics = TextMetrics::for_viewport([1280, 720], ui::DpiScale::new(1.0).unwrap(), Some(2));
    transitions.begin_frame(None, false, seconds);
    let mut canvas = Canvas::new(&mut nodes, &mut next, &mut layouts, &font, metrics, 0, None);
    canvas.seconds = seconds;
    canvas.transitions = Some(transitions);
    draw(
        &mut canvas,
        [100.0, 100.0],
        checked,
        Interaction {
            action: Some(launcher::menu::MenuAction::SettingsLanguage(1)),
            ..Default::default()
        },
        true,
    )
    .unwrap();
    drop(canvas);
    transitions.end_frame();
    nodes
}

#[test]
fn only_an_enabled_checked_radio_takes_the_accent() {
    for (checked, enabled) in [(true, true), (true, false), (false, true)] {
        let (_, _, nodes) = paint(HashMap::new(), |canvas| {
            draw(
                canvas,
                [100.0, 100.0],
                checked,
                Interaction::default(),
                enabled,
            )
            .unwrap();
        });
        let accent = nodes
            .iter()
            .any(|node| fills(node).contains(&theme::PRIMARY_ROLE.fill));
        assert_eq!(accent, checked && enabled);
        assert_eq!(nodes.len(), 1 + usize::from(checked));
    }
}
