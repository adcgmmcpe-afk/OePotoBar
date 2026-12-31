//! Pause keeps every action inside the window, clear of the logo and the character.

use super::*;
use crate::review_tests::paint;

const LOGO: ui::IconRef = ui::IconRef {
    color_mask: None,
    page: 18,
    uv: [0, 0, 400, 80],
    glint: false,
};

fn actions() -> [MenuAction; 6] {
    [
        MenuAction::PauseResume,
        MenuAction::PauseModules,
        MenuAction::PauseSettings,
        MenuAction::Navigate(MenuScreen::Friends),
        MenuAction::Navigate(MenuScreen::DressingRoom),
        MenuAction::PauseDisconnect,
    ]
}

#[test]
fn every_action_fits_every_window_beside_the_character() {
    let mut view = MenuView::new(true, "Fixture".into());
    view.touch_available = true;
    for size in [
        ui::MIN_WINDOW_LOGICAL_SIZE,
        [480.0, 270.0],
        [480.0, 640.0],
        [1000.0, 560.0],
        [1280.0, 720.0],
        [1920.0, 1080.0],
    ] {
        let mut preview = None;
        let (_, hits, nodes) = paint(Default::default(), |c| {
            c.title_artwork = Some(LOGO);
            preview = draw(c, &view, size).unwrap();
        });
        let logo = nodes
            .iter()
            .find(|node| {
                matches!(
                    node.visual(),
                    ui::UiVisual::Sprite {
                        texture_page: 18,
                        ..
                    }
                )
            })
            .unwrap()
            .bounds();
        assert!(logo.min().y() >= 0.0);
        for action in actions() {
            let bounds = hits.iter().find(|(found, _)| *found == action).unwrap().1;
            assert!(bounds.min().x() >= 0.0 && bounds.max().x() <= size[0]);
            assert!(bounds.min().y() > logo.max().y() && bounds.max().y() <= size[1]);
            if let Some(preview) = &preview {
                assert!(preview.control[0] >= 0.0 && preview.control[2] < bounds.min().x());
            }
        }
        if size[0] >= 1280.0 {
            assert!(preview.is_some());
        }
    }
}

#[test]
fn designed_size_keeps_the_designed_places() {
    let view = MenuView::new(true, "Fixture".into());
    let (_, hits, _) = paint(Default::default(), |c| {
        c.title_artwork = Some(LOGO);
        draw(c, &view, [1920.0, 1080.0]).unwrap();
    });
    let expected = [
        [655.0, 310.0, 1265.0, 362.0],
        [655.0, 372.0, 956.0, 424.0],
        [964.0, 372.0, 1265.0, 424.0],
        [655.0, 434.0, 956.0, 486.0],
        [964.0, 434.0, 1265.0, 486.0],
        [655.0, 496.0, 1265.0, 548.0],
    ];
    for (action, expected) in actions().into_iter().zip(expected) {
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

/// An invite that arrives during play shows on the button that opens it, while signed in.
#[test]
fn the_social_button_counts_pending_invites() {
    let mut view = MenuView::new(true, "Fixture".into());
    view.auth_state = launcher::menu::auth::AuthState::Authenticated;
    let label = |view: &MenuView| {
        let (_, hits, nodes) = paint(Default::default(), |c| {
            draw(c, view, [1280.0, 720.0]).unwrap();
        });
        let social = MenuAction::Navigate(MenuScreen::Friends);
        let bounds = hits.iter().find(|(found, _)| *found == social).unwrap().1;
        crate::destructive_tests::label(&nodes, bounds)
    };
    assert_eq!(label(&view), "Amis");
    std::sync::Arc::make_mut(&mut view.social).invites =
        vec![launcher::menu::social::WorldInvite {
            id: 1,
            gamertag: "Sender".into(),
            xuid: String::new(),
            expires: None,
        }];
    assert_eq!(label(&view), "Amis(1)");
    view.auth_state = launcher::menu::auth::AuthState::SignedOut;
    assert_eq!(label(&view), "Amis");
}
