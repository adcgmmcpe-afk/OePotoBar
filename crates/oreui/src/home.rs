//! The home screen: the play actions under the logo, with the account and utilities at the edges.

#[cfg(test)]
mod tests;

use super::{
    focus,
    paint::Canvas,
    plate::{self, Button, CAPTION, DIM, SQUARE},
    vector_icons::Symbol,
};
use launcher::menu::{MenuAction, MenuScreen, MenuView, auth::AuthState};
use ui_engine::engine::screen::PaintError;

/// Design pixels the corners, the play group and the utilities need.
const LEAST_WIDTH: f32 = 560.0;
const TOP: f32 = 76.0;
const GROUP: f32 = 307.0;
const BOTTOM: f32 = 78.0;

pub(super) fn draw(
    canvas: &mut Canvas<'_>,
    view: &MenuView,
    size: [f32; 2],
) -> Result<(), PaintError> {
    canvas.blurred_scene(size, 18.0, 0.6)?;
    let updates = super::updates::available(view);
    let card = |u: f32| {
        if updates {
            super::updates::card_bounds(canvas.rem, size, TOP * u)
        } else {
            [size[0], 0.0, size[0], 0.0]
        }
    };
    let mut u = plate::unit(size, [LEAST_WIDTH, TOP + GROUP + BOTTOM]);
    let covers = |u: f32| card(u)[0] < size[0] * 0.5 + 235.0 * u;
    if updates && covers(u) {
        // The update card takes its height from a window too small to show both side by side.
        let left = size[1] - (card(0.0)[3] - card(0.0)[1]);
        let fit = left / (TOP + GROUP + BOTTOM + 12.0);
        u = u.min(fit);
    }
    let top = if updates && covers(u) {
        card(u)[3] + 12.0 * u
    } else {
        TOP * u
    };
    let screen =
        canvas.begin_focus_region(focus::SCREEN, [0.0, 0.0, size[0], size[1]], None, true)?;
    canvas.focus_delegate(Some(MenuAction::Navigate(MenuScreen::Play)), None);
    play_group(canvas, view, size, top, u)?;
    corners(canvas, view, size, u)?;
    utilities(canvas, view, size, u)?;
    super::updates::notice(canvas, view, size, TOP * u)?;
    canvas.end_focus_region(screen);
    Ok(())
}

/// The logo and the ways to play, as near their design place as the room below `top` allows.
fn play_group(
    canvas: &mut Canvas<'_>,
    view: &MenuView,
    size: [f32; 2],
    top: f32,
    u: f32,
) -> Result<(), PaintError> {
    let y = (size[1] * 0.5 - 235.0 * u)
        .min(size[1] - (BOTTOM + GROUP) * u)
        .max(top);
    let middle = size[0] * 0.5;
    canvas.plate_logo([middle, y + 45.0 * u], 470.0 * u, u)?;
    let [left, right] = [middle - 200.0 * u, middle + 198.0 * u];
    let row = |index: f32| {
        let top = y + (162.0 + index * 51.0) * u;
        [top, top + 43.0 * u]
    };
    let [first, second, third] = [row(0.0), row(1.0), row(2.0)];
    let region = canvas.begin_focus_region(
        focus::CONTENT,
        [left, first[0], right, third[1]],
        None,
        true,
    )?;
    canvas.focus_delegate(Some(MenuAction::Navigate(MenuScreen::Play)), None);
    let to = MenuAction::Navigate;
    let solo = Button::new("Solo", Symbol::Player, to(MenuScreen::Play));
    canvas.plate_button(view, [left, first[0], right, first[1]], solo, u)?;
    let servers = Button::new("Multijoueur", Symbol::Players, to(MenuScreen::Servers));
    canvas.plate_button(view, [left, second[0], right, second[1]], servers, u)?;
    let split = middle - u;
    let realms = Button::new("Realms", Symbol::Globe, to(MenuScreen::Social));
    canvas.plate_button(view, [left, third[0], split - 4.0 * u, third[1]], realms, u)?;
    let wardrobe = Button::new("Vestiaire", Symbol::Shirt, to(MenuScreen::DressingRoom));
    canvas.plate_button(
        view,
        [split + 4.0 * u, third[0], right, third[1]],
        wardrobe,
        u,
    )?;
    canvas.end_focus_region(region);
    Ok(())
}

/// The account and quit buttons, and the versions under them.
fn corners(
    canvas: &mut Canvas<'_>,
    view: &MenuView,
    size: [f32; 2],
    u: f32,
) -> Result<(), PaintError> {
    let [left, top] = [20.0 * u, 22.0 * u];
    let quit = size[0] - 21.0 * u - SQUARE * u;
    let region = canvas.begin_focus_region(
        focus::HEADER,
        [left, top, size[0] - left, top + SQUARE * u],
        None,
        true,
    )?;
    let (label, action) = match view.auth_state {
        AuthState::SignedOut | AuthState::Failed(_) => ("Se connecter", view.sign_in_action()),
        AuthState::Checking => ("Connexion…", MenuAction::OpenAccounts),
        _ => (
            launcher::menu::profile::current_name(view),
            MenuAction::OpenAccounts,
        ),
    };
    let limit = quit - left - 12.0 * u;
    canvas.plate_account(view, [left, top], label, action, limit, u)?;
    let exit = MenuAction::OpenExitDialog;
    canvas.plate_icon(view, [quit, top], Symbol::Cross, exit, false, u)?;
    canvas.end_focus_region(region);
    canvas.plate_version(size, u)?;
    let game = format!("Minecraft {}", protocol::GAME_VERSION);
    let width = canvas.plain_width(&game, CAPTION * u, false)?;
    let at = [size[0] - 18.0 * u - width, size[1] - 32.0 * u];
    canvas.plain_text(&game, at, CAPTION * u, false, DIM)
}

/// Friends, inbox, mods and settings, with replays where the client records them.
fn utilities(
    canvas: &mut Canvas<'_>,
    view: &MenuView,
    size: [f32; 2],
    u: f32,
) -> Result<(), PaintError> {
    let joinable = view.social_count() > 0;
    let unread = view.feeds.home.inbox_unread > 0;
    let to = MenuAction::Navigate;
    let mods = MenuAction::Mods(launcher::mods::Action::ViewUpdates);
    let buttons = [
        Some((Symbol::Players, to(MenuScreen::Friends), joinable)),
        Some((Symbol::Mail, to(MenuScreen::Inbox), unread)),
        Some((Symbol::Grid, mods, false)),
        Some((Symbol::Gear, to(MenuScreen::Settings), false)),
        view.replays
            .available
            .then_some((Symbol::Record, to(MenuScreen::Replays), false)),
    ];
    let count = buttons.iter().flatten().count() as f32;
    let width = (count * SQUARE + (count - 1.0) * 8.0) * u;
    let mut x = (size[0] - width) * 0.5;
    let y = size[1] - 62.0 * u;
    let region =
        canvas.begin_focus_region(focus::DETAIL, [x, y, x + width, y + SQUARE * u], None, true)?;
    for (symbol, action, news) in buttons.into_iter().flatten() {
        canvas.plate_icon(view, [x, y], symbol, action, news, u)?;
        x += (SQUARE + 8.0) * u;
    }
    canvas.end_focus_region(region);
    Ok(())
}
