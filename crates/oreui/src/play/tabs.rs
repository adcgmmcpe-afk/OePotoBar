use super::super::{
    icons,
    motion::{Feedback, Kind, mix, opacity},
    paint::{Bounds, Canvas},
    theme::{ACTIVE, BODY, BORDER, CONTROL_RADIUS, EDGE, NEUTRAL80, OUTLINE, TEXT},
};
use crate::images::{PLAY_TAB_ICONS, SETTINGS_ICON_HIGHLIGHT_IMAGE};
use {
    super::PaintError,
    launcher::menu::{MenuAction, MenuView, play::PLAY_TABS},
};

#[cfg(test)]
mod tests;

/// The Worlds tab's label, counting every row the tab lists.
fn worlds_label(view: &MenuView) -> String {
    let count = view.friends.len() + view.lan_worlds.len() + view.local_worlds.len();
    format!("Worlds ({count})")
}

pub(super) fn draw(
    canvas: &mut Canvas<'_>,
    view: &MenuView,
    b: Bounds,
    selected: usize,
) -> Result<(), PaintError> {
    if let Some(transitions) = canvas.transitions.as_deref_mut() {
        transitions.begin_play(selected as u8);
    }
    let worlds = worlds_label(view);
    let labels = [worlds.as_str(), "Realms", "Servers"];
    let screens = PLAY_TABS;
    let gap = canvas.r(0.4);
    let width = (b[2] - b[0] - gap * (labels.len() - 1) as f32) / labels.len() as f32;
    for (i, screen) in screens.into_iter().enumerate() {
        let left = b[0] + (width + gap) * i as f32;
        canvas.focus_target(
            MenuAction::Navigate(screen),
            [left, b[1], left + width, b[3]],
        )?;
    }
    let feedback: [Feedback; 3] = std::array::from_fn(|i| {
        let state = canvas.interaction(view, Some(MenuAction::Navigate(screens[i])));
        canvas.feedback(state, true, i == selected, Kind::Tab)
    });
    // Raised focus artwork overlaps the shared border and belongs above its neighbors.
    let order = (0..labels.len())
        .filter(|&i| feedback[i].focus == 0.0)
        .chain((0..labels.len()).filter(|&i| feedback[i].focus > 0.0));
    for i in order {
        let label = labels[i];
        let left = b[0] + (width + gap) * i as f32;
        let cell = [left, b[1], left + width, b[3]];
        let action = MenuAction::Navigate(screens[i]);
        let motion = feedback[i];
        let face = cell;
        face_art(canvas, face, motion, motion.selected)?;
        let side = icons::native_side(canvas);
        let has_icon = canvas
            .originals
            .is_some_and(|art| art.sprites.contains_key(PLAY_TAB_ICONS[i]));
        let label_width = canvas.measure(label, BODY)?;
        let icon_gap = if has_icon { canvas.r(0.8) } else { 0.0 };
        let icon_width = if has_icon { side } else { 0.0 };
        let x = (face[0] + face[2] - label_width - icon_width - icon_gap) * 0.5;
        let middle = (face[1] + face[3]) * 0.5;
        if has_icon {
            let icon = [x, middle - side * 0.5, x + side, middle + side * 0.5];
            canvas.sprite(PLAY_TAB_ICONS[i], icon, [255; 4])?;
            if let Some(frame) = canvas
                .transitions
                .as_deref()
                .and_then(|t| t.play_icon_frame(i as u8))
            {
                canvas.sprite_frame(
                    SETTINGS_ICON_HIGHLIGHT_IMAGE,
                    icon,
                    [255; 4],
                    frame,
                    super::super::transitions::ICON_HIGHLIGHT_FRAMES,
                )?;
            }
        }
        canvas.text_line(
            label,
            [
                x + icon_width + icon_gap,
                middle - canvas.r(BODY.line) * 0.5,
            ],
            label_width + 1.0,
            BODY,
            TEXT,
        )?;
        if i != selected {
            canvas.pointer_hit(action, cell)?;
        }
    }
    Ok(())
}

/// Side of each `[` / `]` keycap beside the tab bar, in rem.
pub(super) const KEY_HINT_SIDE: f32 = 3.2;
/// Width each keycap, its gap to the bar and its screen-edge clearance take, in rem.
pub(super) const KEY_HINT_RESERVE: f32 = KEY_HINT_SIDE + EDGE * 2.0;

/// Draws the bumpers that switch tabs just outside each end of `bar`, only while a controller
/// drives the menu.
pub(super) fn key_hints(
    canvas: &mut Canvas<'_>,
    view: &MenuView,
    bar: Bounds,
) -> Result<(), PaintError> {
    if !view.gamepad_input || view.touch_input {
        return Ok(());
    }
    let side = canvas.r(KEY_HINT_SIDE);
    let gap = canvas.r(EDGE);
    let top = (bar[1] + bar[3] - side) * 0.5;
    for (glyph, left) in [("LB", bar[0] - gap - side), ("RB", bar[2] + gap)] {
        let key = [left, top, left + side, top + side];
        face_art(canvas, key, Feedback::default(), 0.0)?;
        canvas.text_centred(glyph, key, BODY, TEXT, false)?;
    }
    Ok(())
}

/// Paints a raised neutral tab face, from the native artwork when it is
/// A flat rounded tab face; `down` fades in the selected accent.
fn face_art(
    canvas: &mut Canvas<'_>,
    face: Bounds,
    motion: Feedback,
    down: f32,
) -> Result<(), PaintError> {
    let role = canvas.role(NEUTRAL80);
    canvas.shape(
        face,
        CONTROL_RADIUS,
        mix(
            mix(role.fill, role.hovered, motion.hover),
            ACTIVE.fill,
            down,
        ),
        mix(BORDER, ACTIVE.border, down),
    )?;
    if motion.focus > 0.0 {
        canvas.ring(face, opacity(OUTLINE, motion.focus))?;
    }
    Ok(())
}
