use super::super::review_tests::paint;
use std::collections::HashMap;
use ui::UiVisual;
use {
    super::*,
    launcher::menu::{MenuAction, MenuScreen, MenuView},
    ui::IconRef,
};

mod fit;

/// A signed-in home view with a stable identity and no downloaded artwork.
fn view() -> MenuView {
    let mut view = MenuView::new(true, "Fallback".into());
    view.auth_state = launcher::menu::auth::AuthState::Authenticated;
    view.feeds.profile.gamertag = "ActualPlayer".into();
    view
}

/// Returns `node`'s top-left corner in screen space by adding every ancestor's offset.
fn screen_origin(nodes: &[ui::UiNode], node: &ui::UiNode) -> [f32; 2] {
    let mut point = [node.bounds().min().x(), node.bounds().min().y()];
    let mut parent = node.parent();
    while let Some(id) = parent {
        let ancestor = nodes.iter().find(|candidate| candidate.id() == id).unwrap();
        point[0] += ancestor.bounds().min().x();
        point[1] += ancestor.bounds().min().y();
        parent = ancestor.parent();
    }
    point
}

/// Everything written on the screen, without spaces.
fn text(nodes: &[ui::UiNode]) -> String {
    nodes
        .iter()
        .filter_map(|node| match node.visual() {
            UiVisual::Text { layout, .. } => Some(layout),
            _ => None,
        })
        .flat_map(|layout| layout.glyphs().iter().map(|glyph| glyph.codepoint))
        .filter(|codepoint| *codepoint != ' ')
        .collect()
}

#[test]
fn marketplace_browsing_is_hidden_with_or_without_an_account() {
    for auth in [
        launcher::menu::auth::AuthState::SignedOut,
        launcher::menu::auth::AuthState::Authenticated,
    ] {
        let mut view = view();
        view.auth_state = auth;
        for size in [[1280.0, 720.0], [480.0, 340.0]] {
            let (_, hits, nodes) = paint(HashMap::new(), |canvas| {
                draw(canvas, &view, size).unwrap();
            });
            let text = nodes
                .iter()
                .filter_map(|node| match node.visual() {
                    UiVisual::Text { layout, .. } => Some(
                        layout
                            .glyphs()
                            .iter()
                            .map(|glyph| glyph.codepoint)
                            .collect::<String>(),
                    ),
                    _ => None,
                })
                .collect::<String>();
            assert!(!text.to_ascii_lowercase().contains("marketplace"));
            assert!(
                hits.iter()
                    .any(|(action, _)| *action == MenuAction::Navigate(MenuScreen::Settings))
            );
        }
    }
}

#[test]
fn brand_sits_above_the_actions_and_the_corners_name_both_versions() {
    let view = view();
    let (_, hits, nodes) = paint(HashMap::new(), |c| {
        c.title_artwork = Some(IconRef {
            color_mask: None,
            page: 18,
            uv: [0, 0, 400, 80],
            glint: false,
        });
        draw(c, &view, [1280.0, 720.0]).unwrap();
    });
    let logo = nodes
        .iter()
        .find(|node| {
            matches!(
                node.visual(),
                UiVisual::Sprite {
                    texture_page: 18,
                    ..
                }
            )
        })
        .unwrap();
    let play = hits
        .iter()
        .find(|(action, _)| *action == MenuAction::Navigate(MenuScreen::Play))
        .unwrap()
        .1;
    assert!(logo.bounds().max().y() < play.min().y());
    let text = text(&nodes);
    assert!(text.contains(&format!(
        "{}{}",
        launcher::PRODUCT_NAME,
        launcher::PRODUCT_VERSION
    )));
    assert!(text.contains(&format!("Minecraft{}", protocol::GAME_VERSION)));
}

#[test]
fn compact_and_short_home_keep_all_actions_reachable() {
    let view = view();
    for size in [[480.0, 640.0], [480.0, 340.0], [960.0, 340.0]] {
        let mut targets = Vec::new();
        let (scrolls, _, _) = paint(HashMap::new(), |c| {
            c.capture_focus = true;
            draw(c, &view, size).unwrap();
            targets = c.focus_hits.clone();
        });
        assert!(scrolls.is_empty(), "home actions fit without scrolling");
        for action in [
            MenuAction::Navigate(MenuScreen::Play),
            MenuAction::Navigate(MenuScreen::Servers),
            MenuAction::Navigate(MenuScreen::Settings),
            MenuAction::Navigate(MenuScreen::Social),
            MenuAction::Navigate(MenuScreen::DressingRoom),
            MenuAction::OpenAccounts,
            MenuAction::Navigate(MenuScreen::Friends),
            MenuAction::Navigate(MenuScreen::Inbox),
            MenuAction::OpenExitDialog,
        ] {
            let target = targets
                .iter()
                .find(|(found, _)| *found == action)
                .unwrap()
                .1;
            let (_, hits, _) = paint(HashMap::new(), |c| {
                draw(c, &view, size).unwrap();
            });
            let bounds = hits
                .iter()
                .find(|(found, _)| *found == action)
                .unwrap_or_else(|| panic!("missing {action:?} at {size:?}; hits: {hits:?}"))
                .1;
            assert_eq!(bounds, target, "{action:?} must be fully visible");
            assert!(bounds.min().y() >= 0.0 && bounds.max().y() <= size[1]);
            assert!(bounds.min().x() >= 0.0 && bounds.max().x() <= size[0]);
            for (i, (_, a)) in hits.iter().enumerate() {
                for (_, b) in &hits[i + 1..] {
                    assert!(
                        a.max().x() <= b.min().x()
                            || b.max().x() <= a.min().x()
                            || a.max().y() <= b.min().y()
                            || b.max().y() <= a.min().y()
                    );
                }
            }
        }
    }
}

/// The friends button is dotted for the invites and worlds its drawer offers, not the raw lists.
#[test]
fn social_badge_follows_only_the_drawers_invites_and_joinable_worlds() {
    let mut view = view();
    view.friends = ["7", "7", "", "bad", "+8", "9"]
        .into_iter()
        .map(|xuid| launcher::menu::MenuFriendCard {
            gamertag: "Host".into(),
            world_name: "World".into(),
            members: String::new(),
            xuid: xuid.into(),
            max_members: 0,
        })
        .collect();
    let drawn = |view: &MenuView| {
        let (_, _, nodes) = paint(HashMap::new(), |c| {
            draw(c, view, [1280.0, 720.0]).unwrap();
        });
        nodes.len()
    };
    let friends = std::mem::take(&mut view.friends);
    let plain = drawn(&view);
    let badge = |view: &MenuView| drawn(view) > plain;
    view.friends = friends;
    assert_eq!(view.joinable_friend_worlds().count(), 2);
    assert!(badge(&view));
    std::sync::Arc::make_mut(&mut view.social).invites =
        vec![launcher::menu::social::WorldInvite {
            id: 1,
            gamertag: "Sender".into(),
            xuid: String::new(),
            expires: None,
        }];
    assert!(badge(&view));
    view.friend_query = "nobody".into();
    assert!(badge(&view), "a left-over search hides none");
    view.auth_state = launcher::menu::auth::AuthState::Failed("Sign in again.".into());
    let failed = drawn(&view);
    view.friends.clear();
    std::sync::Arc::make_mut(&mut view.social).invites.clear();
    assert_eq!(drawn(&view), failed);
}

#[test]
fn signed_out_home_has_a_direct_sign_in_action() {
    let mut view = view();
    view.auth_state = launcher::menu::auth::AuthState::SignedOut;
    let (_, hits, _) = paint(HashMap::new(), |c| {
        draw(c, &view, [1280.0, 720.0]).unwrap();
    });
    assert!(
        hits.iter()
            .any(|(action, _)| *action == MenuAction::StartSignIn)
    );
    let signin = hits
        .iter()
        .find(|(action, _)| *action == MenuAction::StartSignIn)
        .unwrap()
        .1;
    let quit = hits
        .iter()
        .find(|(action, _)| *action == MenuAction::OpenExitDialog)
        .unwrap()
        .1;
    assert_eq!(signin.min().y(), quit.min().y());
    assert!(
        hits.iter()
            .any(|(action, _)| *action == MenuAction::Navigate(MenuScreen::Play))
    );

    view.feeds
        .accounts
        .push(launcher::accounts::AccountProfile {
            id: "1".into(),
            gamertag: "Saved player".into(),
            picture_path: None,
        });
    let (_, saved_hits, _) = paint(HashMap::new(), |c| {
        draw(c, &view, [1280.0, 720.0]).unwrap();
    });
    assert!(
        saved_hits
            .iter()
            .any(|(action, _)| *action == MenuAction::OpenAccounts)
    );
}

#[test]
fn update_ready_notice_leaves_quit_and_play_reachable() {
    let mut view = view();
    view.updates.ready = Some(launcher::menu::updates::Ready {
        release: update_manifest::build::Build {
            version: "2.0.0".into(),
            number: 2,
            channel: Some(update_manifest::channel::Channel::Beta),
        },
        switching: false,
        writable: true,
        protocol_required: false,
    });
    let (_, hits, nodes) = paint(HashMap::new(), |canvas| {
        draw(canvas, &view, [1280.0, 720.0]).unwrap();
    });
    assert!(
        hits.iter()
            .any(|(action, _)| *action == MenuAction::OpenExitDialog)
    );
    assert!(
        hits.iter()
            .any(|(action, _)| *action == MenuAction::Navigate(MenuScreen::Play))
    );
    let text = nodes
        .iter()
        .filter_map(|node| match node.visual() {
            UiVisual::Text { layout, .. } => Some(
                layout
                    .glyphs()
                    .iter()
                    .map(|glyph| glyph.codepoint)
                    .collect::<String>(),
            ),
            _ => None,
        })
        .collect::<String>()
        .replace(' ', "");
    assert!(text.contains("Miseàjourdisponible"));
    assert!(
        hits.iter()
            .any(|(action, _)| *action
                == MenuAction::Update(launcher::menu::updates::Action::Restart))
    );
    assert!(
        !hits.iter().any(
            |(action, _)| *action == MenuAction::Update(launcher::menu::updates::Action::Later)
        )
    );
}

#[test]
fn actions_rest_alike_and_only_the_pointed_one_lights() {
    let mut view = view();
    view.navigation_focus_visible = false;
    view.focused_action = None;
    let to = MenuAction::Navigate;
    let lit = |view: &MenuView, action| {
        let (_, hits, nodes) = paint(HashMap::new(), |c| {
            draw(c, view, [1920.0, 1080.0]).unwrap();
        });
        let area = hits.iter().find(|(found, _)| *found == action).unwrap().1;
        nodes
            .iter()
            .find(|node| {
                let [x, y] = screen_origin(&nodes, node);
                matches!(node.visual(), UiVisual::Mesh(_))
                    && [x, y] == [area.min().x(), area.min().y()]
            })
            .map(|node| match node.visual() {
                UiVisual::Mesh(mesh) => format!("{mesh:?}"),
                _ => unreachable!(),
            })
            .unwrap()
    };
    let resting = [MenuScreen::Play, MenuScreen::Servers].map(|screen| lit(&view, to(screen)));
    assert_eq!(resting[0], resting[1]);
    view.hovered = Some(to(MenuScreen::Servers));
    let hovering = [MenuScreen::Play, MenuScreen::Servers].map(|screen| lit(&view, to(screen)));
    assert_eq!(hovering[0], resting[0]);
    assert_ne!(hovering[1], resting[1]);
}
