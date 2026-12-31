//! Settings controls share one round knob, pill rail and focus geometry.

use super::super::motion::{Kind, mix, opacity};
use super::super::paint::{Bounds, Canvas};
use super::super::theme::{self, EDGE, Rgba};
use super::super::widgets::Interaction;
use launcher::menu::{MenuAction, MenuView};
use ui_engine::engine::screen::PaintError;

pub(super) const RAIL_OFF: Rgba = theme::DISABLED.shadow;
/// Diameters in rem of the round slider and switch knobs.
const SLIDER_KNOB: f32 = 2.4;
const SWITCH_KNOB: f32 = 2.0;
/// The least distance in rem between two drawn slider stops.
const MIN_TICK_SPACING: f32 = 1.2;

/// The round knob centred in `b`; focus rings the whole control area.
fn thumb(
    canvas: &mut Canvas<'_>,
    b: Bounds,
    diameter: f32,
    state: Interaction,
    enabled: bool,
) -> Result<(), PaintError> {
    let motion = canvas.feedback(state, enabled, false, Kind::Thumb);
    let color = if enabled {
        motion.color(theme::TEXT_DIMMER, theme::TEXT, theme::TEXT)
    } else {
        theme::DISABLED.text
    };
    let half = canvas.r(diameter) * 0.5;
    let centre = [(b[0] + b[2]) * 0.5, (b[1] + b[3]) * 0.5];
    canvas.shape(
        [
            centre[0] - half,
            centre[1] - half,
            centre[0] + half,
            centre[1] + half,
        ],
        diameter * 0.5,
        color,
        [0; 4],
    )?;
    if motion.focus > 0.0 {
        canvas.shape(b, 1.6, [0; 4], opacity(theme::OUTLINE, motion.focus))?;
    }
    Ok(())
}

pub(crate) fn toggle_control(
    canvas: &mut Canvas<'_>,
    view: &MenuView,
    at: [f32; 2],
    on: bool,
    action: MenuAction,
    enabled: bool,
) -> Result<(), PaintError> {
    let knob = canvas.transitions.as_deref_mut().map_or(
        super::super::transitions::switch_target(on),
        |transitions| {
            transitions.switch(action, on, view.settings.control_activation, canvas.seconds)
        },
    );
    let state = canvas.switch_interaction(view, Some(action));
    toggle_at(canvas, at, knob, state, enabled)
}

/// A switch that takes no input, such as a setting fixed once the world exists.
pub(super) fn fixed_toggle(
    canvas: &mut Canvas<'_>,
    at: [f32; 2],
    on: bool,
) -> Result<(), PaintError> {
    let knob = super::super::transitions::switch_target(on);
    toggle_at(canvas, at, knob, Interaction::default(), false)
}

/// Draws a switch at `at` with its knob `knob` rem from the left; the caller owns input.
pub(crate) fn toggle_at(
    canvas: &mut Canvas<'_>,
    at: [f32; 2],
    knob: f32,
    state: Interaction,
    enabled: bool,
) -> Result<(), PaintError> {
    let [x, y] = at;
    let rail = [
        x + canvas.r(0.2),
        y + canvas.r(0.2),
        x + canvas.r(6.2),
        y + canvas.r(3.0),
    ];
    let on = (knob / super::super::transitions::switch_target(true)).clamp(0.0, 1.0);
    let color = mix(RAIL_OFF, theme::PRIMARY_ROLE.fill, on);
    canvas.shape(
        rail,
        1.4,
        if enabled { color } else { opacity(color, 0.45) },
        [0; 4],
    )?;
    let knob_x = x + canvas.r(knob);
    thumb(
        canvas,
        [knob_x, y, knob_x + canvas.r(3.2), y + canvas.r(3.2)],
        SWITCH_KNOB,
        state,
        enabled,
    )
}

/// A slider's stops and where its thumb rests.
pub(super) struct Rail<'a> {
    pub(super) actions: &'a [MenuAction],
    /// The live value, which may sit between two stops.
    pub(super) current: MenuAction,
    pub(super) fraction: f32,
    /// Where marks are drawn between the ends, as fractions of the rail.
    pub(super) marks: &'a [f32],
}

/// Draws a rail whose thumb rests on stop `selected`, with a mark at each stop if `show_steps`.
pub(super) fn slider(
    canvas: &mut Canvas<'_>,
    view: &MenuView,
    b: Bounds,
    actions: &[MenuAction],
    selected: usize,
    show_steps: bool,
) -> Result<(), PaintError> {
    let Some(last) = actions.len().checked_sub(1) else {
        return Ok(());
    };
    let selected = selected.min(last);
    let fraction = |stop: usize| stop as f32 / last.max(1) as f32;
    let marks: Vec<f32> = if show_steps {
        (1..last).map(fraction).collect()
    } else {
        Vec::new()
    };
    rail(
        canvas,
        view,
        b,
        &Rail {
            actions,
            current: actions[selected],
            fraction: fraction(selected),
            marks: &marks,
        },
    )
}

/// Draws a slider's rail and thumb and takes presses on its stops.
pub(super) fn rail(
    canvas: &mut Canvas<'_>,
    view: &MenuView,
    b: Bounds,
    &Rail {
        actions,
        current,
        fraction: resting,
        marks,
    }: &Rail<'_>,
) -> Result<(), PaintError> {
    if actions.is_empty() {
        return Ok(());
    }
    let [start, end] = slider_travel(canvas, b);
    let half = start - b[0];
    let travel = end - start;
    let index = actions[0].settings_slider_row();
    let pointer = view
        .settings
        .slider_pointer
        .filter(|pointer| Some(pointer.option) == index && pointer.fraction.is_finite());
    let target = pointer.map_or(resting, |pointer| pointer.fraction.clamp(0.0, 1.0));
    let fraction = match (canvas.transitions.as_deref_mut(), index) {
        (Some(transitions), Some(index))
            if pointer.is_some() && matches!(actions[0], MenuAction::SettingsScale(_)) =>
        {
            transitions.drag_slider(index, target, canvas.seconds)
        }
        (Some(transitions), Some(index)) => transitions.slider(
            index,
            target,
            pointer.is_some_and(|pointer| pointer.mouse_input),
            canvas.seconds,
        ),
        _ => target,
    };
    // Focus on a value between two stops is still focus on this slider.
    let same = |focus: MenuAction| {
        actions.contains(&focus) || index.is_some() && focus.settings_slider_row() == index
    };
    let state = Interaction {
        action: Some(current),
        hovered: (view.settings.slider_pointer.is_none()
            && index.is_some_and(|index| view.settings.slider_hovered == Some(index)))
            || pointer.is_some()
            || index.is_some_and(|index| view.settings.slider_selected == Some(index)),
        pressed: false,
        focused: view.navigation_focus_visible && view.focused_action.is_some_and(same),
    };
    let enabled = actions.len() > 1;
    let thumb_bounds = if matches!(actions[0], MenuAction::SettingsScale(_))
        && pointer.is_some_and(|pointer| pointer.captured_track.is_some())
    {
        None
    } else {
        Some(slider_face(canvas, b, fraction, marks, state, enabled)?)
    };
    if enabled {
        let track = [b[0] + half, b[1], b[2] - half, b[3]];
        canvas.slider_track(actions[0], track, thumb_bounds)?;
        canvas.focus_target(current, track)?;
    }
    if actions.len() <= 1 {
        return Ok(());
    }
    let capture_focus = canvas.capture_focus;
    canvas.capture_focus = false;
    let result = actions.iter().enumerate().try_for_each(|(index, action)| {
        let steps = actions.len().saturating_sub(1) as f32;
        let left = if index == 0 {
            b[0]
        } else {
            b[0] + half + travel * (index as f32 - 0.5) / steps
        };
        let right = if index + 1 == actions.len() {
            b[2]
        } else {
            b[0] + half + travel * (index as f32 + 0.5) / steps
        };
        canvas.hit(*action, [left, b[1], right, b[3]])
    });
    canvas.capture_focus = capture_focus;
    result
}

/// The x range a slider thumb's centre moves over in `b`: inset by half the thumb at each end.
pub(crate) fn slider_travel(canvas: &Canvas<'_>, b: Bounds) -> [f32; 2] {
    let half = canvas.r(1.6).min((b[2] - b[0]) * 0.5);
    [b[0] + half, (b[2] - half).max(b[0] + half)]
}

/// Draws a slider rail filled up to `fraction` and its thumb in `state`; returns the thumb
/// bounds. `marks` are the fractions of the rail that get a tick; the caller owns input.
pub(crate) fn slider_face(
    canvas: &mut Canvas<'_>,
    b: Bounds,
    fraction: f32,
    marks: &[f32],
    state: Interaction,
    enabled: bool,
) -> Result<Bounds, PaintError> {
    let [start, end] = slider_travel(canvas, b);
    let half = start - b[0];
    let travel = end - start;
    let centre = start + fraction * travel;
    let middle = (b[1] + b[3]) * 0.5;
    let thickness = canvas.r(0.3);
    let rail = [b[0], middle - thickness, b[2], middle + thickness];
    canvas.shape(
        rail,
        0.3,
        if enabled {
            RAIL_OFF
        } else {
            theme::DISABLED.fill
        },
        [0; 4],
    )?;
    if centre > rail[0] {
        canvas.shape(
            [rail[0], rail[1], centre, rail[3]],
            0.3,
            if enabled {
                theme::PRIMARY_ROLE.fill
            } else {
                theme::DISABLED.shadow
            },
            [0; 4],
        )?;
    }
    // Stops closer together than a tick's own clearance would read as a solid bar.
    let spaced = marks
        .windows(2)
        .all(|pair| (pair[1] - pair[0]) * travel >= canvas.r(MIN_TICK_SPACING));
    let edge = canvas.r(EDGE);
    for mark in marks.iter().filter(|_| spaced) {
        let x = start + travel * mark;
        canvas.fill([x, rail[1] - edge, x + edge, rail[3] + edge], RAIL_OFF)?;
    }
    let thumb_bounds = [centre - half, b[1], centre + half, b[3]];
    thumb(canvas, thumb_bounds, SLIDER_KNOB, state, enabled)?;
    Ok(thumb_bounds)
}

#[cfg(test)]
mod tests;
