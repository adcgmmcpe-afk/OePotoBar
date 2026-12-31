//! The pause screen: the game's actions under the logo, beside the player's character.

use super::{
    CharacterPreview, focus,
    paint::Canvas,
    plate::{self, BLUE, Button, CAPTION, RED},
    vector_icons::Symbol,
};
use launcher::menu::{MenuAction, MenuScreen, MenuView, settings_options::SettingId};
use ui_engine::engine::screen::PaintError;

#[cfg(test)]
mod tests;

const ROW: f32 = 52.0;
const STEP: f32 = 62.0;
/// Design pixels from the logo's top to the first row, and around the group.
const HEAD: f32 = 126.0;
const MARGINS: f32 = 64.0;
/// Design width at which the character fits beside the actions.
const CHARACTER_WIDTH: f32 = 1540.0;

fn recording(view: &MenuView) -> bool {
    view.settings_options.value(SettingId::RecordReplays) != 0
}

pub(super) fn draw(
    canvas: &mut Canvas<'_>,
    view: &MenuView,
    size: [f32; 2],
) -> Result<Option<CharacterPreview>, PaintError> {
    canvas.blurred_scene(size, 16.0, 0.5)?;
    let rows = if recording(view) { 5.0 } else { 4.0 };
    let group = HEAD + STEP * rows - (STEP - ROW);
    let u = plate::unit(size, [650.0, group + MARGINS]);
    let middle = size[0] * 0.5;
    let y = (size[1] * 0.5 - 356.0 * u)
        .max(16.0 * u)
        .max((size[1] * 0.5 - group * u).min(120.0 * u))
        .min(size[1] - (group + 48.0) * u);
    canvas.plate_logo([middle, y + 31.0 * u], 330.0 * u, u)?;
    let [left, right] = [middle - 305.0 * u, middle + 305.0 * u];
    let mut top = y + HEAD * u;
    let region =
        canvas.begin_focus_region(focus::SCREEN, [left, top, right, y + group * u], None, true)?;
    canvas.focus_delegate(Some(MenuAction::PauseResume), None);
    let resume = Button::new("Reprendre la partie", Symbol::Play, MenuAction::PauseResume);
    canvas.plate_button(view, [left, top, right, top + ROW * u], resume, u)?;
    top += STEP * u;
    let to = MenuAction::Navigate;
    let friends = super::friends::entry_label(view, "Amis");
    for pair in [
        [
            Button::new("Mods", Symbol::Grid, MenuAction::PauseModules),
            Button::new("Paramètres", Symbol::Gear, MenuAction::PauseSettings),
        ],
        [
            Button::new(&friends, Symbol::Players, to(MenuScreen::Friends)),
            Button::new("Vestiaire", Symbol::Shirt, to(MenuScreen::DressingRoom)),
        ],
    ] {
        let sides = [[left, middle - 4.0 * u], [middle + 4.0 * u, right]];
        for (button, [x0, x1]) in pair.into_iter().zip(sides) {
            canvas.plate_button(view, [x0, top, x1, top + ROW * u], button, u)?;
        }
        top += STEP * u;
    }
    if recording(view) {
        let save = MenuAction::Replays(launcher::replays::Action::SaveRecent);
        let button = Button::new("Garder les 30 dernières secondes", Symbol::Record, save);
        canvas.plate_button(view, [left, top, right, top + ROW * u], button, u)?;
        top += STEP * u;
    }
    let quit = Button {
        color: RED,
        ..Button::new(
            "Quitter la partie",
            Symbol::Cross,
            MenuAction::PauseDisconnect,
        )
    };
    canvas.plate_button(view, [left, top, right, top + ROW * u], quit, u)?;
    canvas.end_focus_region(region);
    canvas.plate_version(size, u)?;
    if view.updates.ready.is_some() {
        let at = [18.0 * u, size[1] - 56.0 * u];
        canvas.plain_text("Mise à jour prête", at, CAPTION * u, false, BLUE)?;
    }
    if size[0] < CHARACTER_WIDTH * u {
        return Ok(None);
    }
    let x = middle - 632.0 * u;
    let preview = [x - 130.0 * u, y + 66.0 * u, x + 130.0 * u, y + 426.0 * u];
    Ok(Some(CharacterPreview {
        control: preview,
        clip: preview,
    }))
}
