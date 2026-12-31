//! OreUI components drawn from the theme: the screen overlay and header bar,
//! solid buttons (elevated, dropping 0.4rem when pressed), panels, dividers,
//! list rows, modal menu items, solid tabs, text fields and segmented controls.

mod choice;
pub(super) use choice::{choice, choice_focus, choice_height, choice_min_width};
mod wrapped;
pub(super) use wrapped::{button as wrapped_button, measure as wrapped_button_size};

use super::icons::{self, Icon};
use super::motion::{Kind, mix, opacity};
use super::paint::{Bounds, Canvas};
use super::theme::{
    ACCENT, ACTIVE, BODY, BORDER, Bundle, CAPTION, CONTROL_RADIUS, DESTRUCTIVE, DISABLED, DIVIDER,
    EDGE, FIELD_CARET, FIELD_PLACEHOLDER, HEADER_HEIGHT, HEADER_STRIP, HEADER5, MENU_DESTRUCTIVE,
    MENU_ITEM, MENU_ITEM_DISABLED, MENU_NEUTRAL, MENU_SECONDARY, NEUTRAL, NEUTRAL20, NEUTRAL80,
    NEUTRAL90, NEUTRAL100, OUTLINE, PANEL_RADIUS, PRIMARY_BUTTON, Rgba, Role, SECONDARY,
    SECONDARY_BUTTON, TEXT, TEXT_DIMMER, TEXT_DIMMEST, Type,
};
use launcher::menu::{MenuAction, MenuView};
use ui::IconRef;
use ui_engine::caret::TextSpot;
use ui_engine::engine::screen::PaintError;

/// Standard height in rem of the fixed route tab row.
pub(super) const TAB_HEIGHT: f32 = 4.8;
/// Corner radius of a small tag, in rem.
const TAG_RADIUS: f32 = 0.5;
/// How far a focused row's outline sits outside the row, in rem.
pub(super) const FOCUS_RING: f32 = 0.4;

/// How a control is being interacted with this frame.
#[derive(Clone, Copy, Default)]
pub(super) struct Interaction {
    pub(super) action: Option<MenuAction>,
    pub(super) hovered: bool,
    pub(super) pressed: bool,
    pub(super) focused: bool,
}

impl Interaction {
    pub(super) fn of(view: &MenuView, action: Option<MenuAction>) -> Self {
        let Some(action) = action else {
            return Self::default();
        };
        Self {
            action: Some(action),
            hovered: view.hovered == Some(action),
            pressed: view.pressed == Some(action),
            focused: view.navigation_focus_visible && view.focused_action == Some(action),
        }
    }
}

/// A solid button's colour variant.
#[derive(Clone, Copy)]
pub(super) enum Variant {
    /// Primary colours with the large heading label.
    Hero,
    Primary,
    Secondary,
    Neutral,
    Destructive,
}

impl Variant {
    /// Resolves the button palette used by its face, label and accompanying artwork.
    pub(super) fn role(self, bundle: Bundle) -> Role {
        match (bundle, self) {
            (_, Self::Hero | Self::Primary) => ACTIVE,
            (Bundle::Menus, Self::Secondary) => MENU_SECONDARY,
            (Bundle::Menus, Self::Neutral) => MENU_NEUTRAL,
            (Bundle::Menus, Self::Destructive) => MENU_DESTRUCTIVE,
            (Bundle::Gameplay, Self::Secondary) => SECONDARY,
            (Bundle::Gameplay, Self::Neutral) => NEUTRAL,
            (Bundle::Gameplay, Self::Destructive) => DESTRUCTIVE,
        }
    }

    fn label(self) -> Type {
        match self {
            Self::Hero => PRIMARY_BUTTON,
            _ => SECONDARY_BUTTON,
        }
    }
}

/// The blurred, dimmed scene every OreUI screen draws over the world or panorama.
pub(super) fn screen_overlay(canvas: &mut Canvas<'_>, size: [f32; 2]) -> Result<(), PaintError> {
    canvas.blurred_scene(size, 18.0, 0.5)
}

/// The light header bar with an optional back button; returns its bottom edge.
pub(super) fn header(
    canvas: &mut Canvas<'_>,
    view: &MenuView,
    title: &str,
    width: f32,
    back: Option<MenuAction>,
) -> Result<f32, PaintError> {
    let role = canvas.role(NEUTRAL20);
    let bottom = canvas.r(HEADER_HEIGHT);
    canvas.fill([0.0, 0.0, width, bottom], role.fill)?;
    canvas.fill([0.0, bottom, width, bottom + canvas.r(EDGE)], HEADER_STRIP)?;
    let pad = canvas.r(6.0);
    canvas.text_centred(
        title,
        [pad, 0.0, width - pad, bottom],
        HEADER5,
        role.text,
        false,
    )?;
    if let Some(action) = back {
        let inset = (bottom - canvas.r(4.0)) * 0.5;
        let button = [inset, inset, inset + canvas.r(4.0), bottom - inset];
        let state = Interaction::of(view, Some(action));
        let motion = canvas.feedback(state, true, false, Kind::Surface);
        let fill = motion.color(role.fill, role.hovered, role.pressed);
        canvas.shape(button, CONTROL_RADIUS, fill, [0; 4])?;
        if state.focused {
            canvas.ring(button, OUTLINE)?;
        }
        let [texel_w, texel_h] = Icon::ArrowBack.texels();
        let texel = canvas.r(EDGE);
        let at = [
            (button[0] + button[2] - texel_w as f32 * texel) * 0.5,
            (button[1] + button[3] - texel_h as f32 * texel) * 0.5,
        ];
        icons::draw(canvas, Icon::ArrowBack, at, role.text)?;
        canvas.hit(action, button)?;
    }
    Ok(canvas.r(HEADER_HEIGHT) + canvas.r(EDGE))
}

/// A flat rounded button that lightens on hover and darkens while pressed.
pub(super) fn button(
    canvas: &mut Canvas<'_>,
    view: &MenuView,
    b: Bounds,
    variant: Variant,
    label: &str,
    action: Option<MenuAction>,
) -> Result<(), PaintError> {
    let interaction = canvas.interaction(view, action);
    button_face(canvas, b, variant, label, interaction, action.is_some())?;
    if let Some(action) = action {
        canvas.hit(action, b)?;
    }
    Ok(())
}

/// A button's face in `state`; the caller owns its hit area. Focus adds a ring just outside it.
pub(super) fn button_face(
    canvas: &mut Canvas<'_>,
    b: Bounds,
    variant: Variant,
    label: &str,
    state: Interaction,
    enabled: bool,
) -> Result<(), PaintError> {
    let (face, text) = button_art(canvas, b, variant, state, enabled)?;
    canvas.text_centred(label, face, variant.label(), text, false)
}

/// A solid button showing `icon` instead of a label.
pub(super) fn icon_button(
    canvas: &mut Canvas<'_>,
    view: &MenuView,
    b: Bounds,
    variant: Variant,
    icon: Icon,
    action: Option<MenuAction>,
) -> Result<(), PaintError> {
    let interaction = canvas.interaction(view, action);
    let (face, text) = button_art(canvas, b, variant, interaction, action.is_some())?;
    icons::draw_centred(canvas, icon, face, text)?;
    if let Some(action) = action {
        canvas.hit(action, b)?;
    }
    Ok(())
}

/// Paints a solid button without its content; returns the content area and colour.
fn button_art(
    canvas: &mut Canvas<'_>,
    b: Bounds,
    variant: Variant,
    state: Interaction,
    enabled: bool,
) -> Result<(Bounds, Rgba), PaintError> {
    let role = if enabled {
        variant.role(canvas.bundle)
    } else {
        DISABLED
    };
    let role = canvas.role(role);
    let motion = canvas.feedback(state, enabled, false, Kind::Button);
    let fill = motion.color(role.fill, role.hovered, role.pressed);
    canvas.shape(b, CONTROL_RADIUS, fill, role.border)?;
    if motion.focus > 0.0 {
        let outset = canvas.r(FOCUS_RING);
        canvas.ring(
            [b[0] - outset, b[1] - outset, b[2] + outset, b[3] + outset],
            opacity(OUTLINE, motion.focus),
        )?;
    }
    Ok((b, role.text))
}

/// A rounded neutral80 panel with a hairline border.
pub(super) fn panel(canvas: &mut Canvas<'_>, b: Bounds) -> Result<(), PaintError> {
    canvas.shape(b, PANEL_RADIUS, NEUTRAL80.fill, BORDER)
}

/// A hairline divider.
pub(super) fn divider(
    canvas: &mut Canvas<'_>,
    left: f32,
    right: f32,
    y: f32,
) -> Result<(), PaintError> {
    let w = canvas.r(EDGE) * 0.5;
    canvas.fill([left, y, right, y + w], DIVIDER)
}

/// A world or server list row: a rounded action face that lightens on hover.
pub(super) fn row(
    canvas: &mut Canvas<'_>,
    view: &MenuView,
    b: Bounds,
    selected: bool,
    action: Option<MenuAction>,
) -> Result<(), PaintError> {
    let state = canvas.interaction(view, action);
    let motion = canvas.feedback(state, action.is_some(), selected, Kind::Surface);
    let role = canvas.role(NEUTRAL);
    let fill = mix(
        motion.color(role.fill, role.hovered, role.pressed),
        role.hovered,
        motion.selected * (1.0 - motion.press),
    );
    canvas.shape(
        b,
        CONTROL_RADIUS,
        fill,
        mix(BORDER, ACCENT, motion.selected),
    )?;
    if motion.focus > 0.0 {
        let ring = canvas.r(FOCUS_RING);
        canvas.ring(
            [b[0] - ring, b[1] - ring, b[2] + ring, b[3] + ring],
            opacity(OUTLINE, motion.focus),
        )?;
    }
    if let Some(action) = action {
        canvas.hit(action, b)?;
    }
    Ok(())
}

/// One modal menu item.
pub(super) struct MenuItem<'a> {
    pub(super) label: &'a str,
    /// Reserves the picture slot; a missing picture shows the player silhouette.
    pub(super) picture_slot: bool,
    pub(super) picture: Option<IconRef>,
    pub(super) selected: bool,
    pub(super) enabled: bool,
    pub(super) action: Option<MenuAction>,
}

/// A 4.8rem modal menu item, filled while selected or hovered:
/// a 2.4rem picture, the label, and a check at the right while selected.
pub(super) fn menu_item(
    canvas: &mut Canvas<'_>,
    view: &MenuView,
    b: Bounds,
    item: &MenuItem<'_>,
) -> Result<(), PaintError> {
    let action = item.action.filter(|_| item.enabled);
    let state = canvas.interaction(view, action);
    let motion = canvas.feedback(state, item.enabled, item.selected, Kind::Surface);
    let role = if item.enabled {
        MENU_ITEM
    } else {
        MENU_ITEM_DISABLED
    };
    let role = canvas.role(role);
    let edge = canvas.r(EDGE);
    let inset = canvas.r(0.4);
    let face = [b[0] + inset, b[1] + edge, b[2] - inset, b[3] - edge];
    let idle = if item.selected { role.fill } else { [0; 4] };
    canvas.shape(
        face,
        CONTROL_RADIUS,
        motion.color(idle, role.hovered, role.pressed),
        [0; 4],
    )?;
    if motion.focus > 0.0 {
        canvas.ring(face, opacity(OUTLINE, motion.focus))?;
    }
    let pad = canvas.r(1.6);
    let middle = (face[1] + face[3]) * 0.5;
    let mut left = face[0] + pad;
    if item.picture_slot || item.picture.is_some() {
        let side = canvas.r(2.4);
        if let Some(picture) = item.picture {
            canvas.icon_ref(
                picture,
                [left, middle - side * 0.5, left + side, middle + side * 0.5],
            )?;
        } else {
            let [w, h] = Icon::Player.texels().map(|texels| texels as f32 * edge);
            let at = [left + (side - w) * 0.5, middle - h * 0.5];
            icons::draw(canvas, Icon::Player, at, TEXT_DIMMEST)?;
        }
        left += side + canvas.r(0.8);
    }
    let [check_w, check_h] = Icon::Check.texels().map(|texels| texels as f32 * edge);
    let check_left = face[2] - pad - check_w;
    let top = middle - canvas.r(BODY.line) * 0.5;
    canvas.text_line(
        item.label,
        [left, top],
        check_left - canvas.r(0.8) - left,
        BODY,
        role.text,
    )?;
    if item.selected {
        icons::draw(
            canvas,
            Icon::Check,
            [check_left, middle - check_h * 0.5],
            role.text,
        )?;
    }
    if let Some(action) = action {
        canvas.hit(action, b)?;
    }
    Ok(())
}

/// A row of flat rounded tabs; the selected one takes the accent colour.
pub(super) fn tabs(
    canvas: &mut Canvas<'_>,
    view: &MenuView,
    b: Bounds,
    labels: &[(&str, Option<MenuAction>)],
    selected: usize,
) -> Result<(), PaintError> {
    tab_bar(canvas, view, b, labels, selected, false)
}

/// [`tabs`] whose selected tab keeps keyboard focus when `selected_focus` is set.
pub(super) fn tab_bar(
    canvas: &mut Canvas<'_>,
    view: &MenuView,
    b: Bounds,
    labels: &[(&str, Option<MenuAction>)],
    selected: usize,
    selected_focus: bool,
) -> Result<(), PaintError> {
    if labels.is_empty() {
        return Ok(());
    }
    let idle = canvas.role(NEUTRAL80);
    let gap = canvas.r(0.4);
    let width = (b[2] - b[0] - gap * (labels.len() - 1) as f32) / labels.len() as f32;
    for (index, (label, action)) in labels.iter().enumerate() {
        let left = b[0] + (width + gap) * index as f32;
        let cell = [left, b[1], left + width, b[3]];
        let state = canvas.interaction(view, *action);
        let motion = canvas.feedback(state, true, index == selected, Kind::Tab);
        canvas.shape(
            cell,
            CONTROL_RADIUS,
            mix(
                motion.color(idle.fill, idle.hovered, idle.pressed),
                ACTIVE.fill,
                motion.selected,
            ),
            mix(BORDER, ACTIVE.border, motion.selected),
        )?;
        if motion.focus > 0.0 && (index != selected || selected_focus) {
            canvas.ring(cell, opacity(OUTLINE, motion.focus))?;
        }
        canvas.text_centred(label, cell, BODY, NEUTRAL.text, false)?;
        if let Some(action) = action {
            if index != selected {
                canvas.hit(*action, cell)?;
            } else if selected_focus {
                canvas.focus_target(*action, cell)?;
            }
        }
    }
    Ok(())
}

/// The side menu panel with its border.
pub(super) fn side_menu(canvas: &mut Canvas<'_>, b: Bounds) -> Result<(), PaintError> {
    canvas.shape(b, PANEL_RADIUS, NEUTRAL80.fill, BORDER)
}

/// `style` shrunk so `label` fits `width` whole, down to 0.6 of its size: the open font runs
/// wider than vanilla's.
pub(super) fn fitted(
    canvas: &mut Canvas<'_>,
    label: &str,
    width: f32,
    style: Type,
) -> Result<Type, PaintError> {
    let natural = canvas.measure(label, style)?;
    Ok(if natural > width {
        Type {
            size: style.size * (width / natural * 0.98).max(0.6),
            ..style
        }
    } else {
        style
    })
}

/// A side-menu section label (bottom-aligned caption over a divider); returns its bottom.
pub(super) fn section_label(
    canvas: &mut Canvas<'_>,
    label: &str,
    span: [f32; 2],
    top: f32,
) -> Result<f32, PaintError> {
    let height = canvas.r(4.8);
    let pad = canvas.r(1.6);
    let text_top = top + height - canvas.r(0.8) - canvas.r(CAPTION.line);
    let width = span[1] - span[0] - pad * 2.0;
    let style = fitted(canvas, label, width, CAPTION)?;
    canvas.text_line(label, [span[0] + pad, text_top], width, style, TEXT_DIMMER)?;
    divider(canvas, span[0], span[1], top + height - canvas.r(EDGE))?;
    Ok(top + height)
}

/// A list row's title and caption, one line each, centred in a 4.8rem row.
pub(super) fn row_text(
    canvas: &mut Canvas<'_>,
    [left, top]: [f32; 2],
    width: f32,
    title: &str,
    caption: &str,
) -> Result<(), PaintError> {
    let pad = (4.8 - BODY.line - CAPTION.line) * 0.5;
    canvas.text_line(title, [left, top + canvas.r(pad)], width, BODY, TEXT)?;
    canvas.text_line(
        caption,
        [left, top + canvas.r(pad + BODY.line)],
        width,
        CAPTION,
        TEXT_DIMMER,
    )?;
    Ok(())
}

/// A small solid tag; returns its right edge.
pub(super) fn tag(
    canvas: &mut Canvas<'_>,
    label: &str,
    at: [f32; 2],
    fill: Rgba,
    text: Rgba,
) -> Result<f32, PaintError> {
    let pad = canvas.r(0.6);
    let width = canvas.measure(label, BODY)? + pad * 2.0;
    let b = [at[0], at[1], at[0] + width, at[1] + canvas.r(2.0)];
    canvas.shape(b, TAG_RADIUS, fill, [0; 4])?;
    canvas.text(label, [b[0] + pad, b[1]], width, BODY, text, false)?;
    Ok(b[2])
}

/// An even inset frames the centered value or placeholder and the focused caret.
pub(super) fn text_field(
    canvas: &mut Canvas<'_>,
    view: &MenuView,
    b: Bounds,
    value: &str,
    placeholder: &str,
    focused: bool,
    action: Option<MenuAction>,
) -> Result<(), PaintError> {
    field(
        canvas,
        view,
        b,
        value,
        placeholder,
        focused,
        action,
        NEUTRAL100,
        None,
    )
}

/// Fields inherit the darker input surface inside a neutral settings panel.
pub(super) fn text_field_on_panel(
    canvas: &mut Canvas<'_>,
    view: &MenuView,
    b: Bounds,
    value: &str,
    placeholder: &str,
    focused: bool,
    action: Option<MenuAction>,
) -> Result<(), PaintError> {
    field(
        canvas,
        view,
        b,
        value,
        placeholder,
        focused,
        action,
        NEUTRAL80.fill,
        None,
    )
}

/// An editable search field reserves space for its magnifying-glass icon.
pub(super) fn search_field(
    canvas: &mut Canvas<'_>,
    view: &MenuView,
    b: Bounds,
    value: &str,
    placeholder: &str,
    focused: bool,
    action: Option<MenuAction>,
) -> Result<(), PaintError> {
    field(
        canvas,
        view,
        b,
        value,
        placeholder,
        focused,
        action,
        NEUTRAL90,
        Some(super::icons::Icon::Search),
    )
}

#[allow(clippy::too_many_arguments)]
fn field(
    canvas: &mut Canvas<'_>,
    view: &MenuView,
    b: Bounds,
    value: &str,
    placeholder: &str,
    focused: bool,
    action: Option<MenuAction>,
    fill: Rgba,
    leading: Option<super::icons::Icon>,
) -> Result<(), PaintError> {
    let mut state = canvas.interaction(view, action);
    state.focused |= focused;
    let motion = canvas.feedback(state, action.is_some(), false, Kind::Field);
    let edge = canvas.r(EDGE);
    let fill = canvas.appearance.surface(fill);
    let hovered = canvas.role(NEUTRAL80).hovered;
    canvas.shape(b, CONTROL_RADIUS, mix(fill, hovered, motion.hover), BORDER)?;
    let mut left = b[0] + canvas.r(1.4);
    if let Some(icon) = leading {
        super::icons::draw(
            canvas,
            icon,
            [left, b[1] + canvas.r(1.0)],
            FIELD_PLACEHOLDER,
        )?;
        left += canvas.r(3.0);
    }
    let width = (b[2] - canvas.r(1.2) - left).max(1.0);
    let shown = if value.is_empty() { placeholder } else { value };
    let color = if value.is_empty() {
        FIELD_PLACEHOLDER
    } else {
        TEXT
    };
    let viewport = [left, b[1], left + width - edge, b[3]];
    canvas.verbatim = !value.is_empty();
    let line = canvas.editable_line(value, placeholder, viewport, BODY);
    canvas.verbatim = false;
    let mut line = line?;
    let target = if focused {
        line.caret(value, view.caret.byte)
    } else {
        0.0
    };
    let (caret, insertion) = if focused
        && let Some(action) = action
        && let Some(transitions) = canvas.transitions.as_deref_mut()
    {
        transitions.text.sample(
            canvas.surface,
            action,
            value,
            target,
            canvas.seconds,
            transitions.motion.enabled(),
        )
    } else {
        (target, None)
    };
    if focused {
        line.reveal_caret(caret, viewport);
    }
    let clip = canvas.begin_clip([left, b[1], left + width, b[3]])?;
    canvas.placed_text_typing(
        shown,
        line.layout.clone(),
        line.at,
        viewport,
        color,
        insertion,
    )?;
    let [top, bottom] = line.vertical;
    if focused && let Some(selection) = view.caret.selection {
        for [left, right] in line.selected(value, selection) {
            canvas.invert([left, top, right, bottom])?;
        }
    }
    if focused && view.caret.shown && view.caret.selection.is_none() {
        let caret_x = line.at[0] + caret;
        canvas.fill([caret_x, top, caret_x + edge, bottom], FIELD_CARET)?;
    }
    canvas.end_clip(clip);
    if motion.focus > 0.0 {
        let ring = if focused { 0.0 } else { canvas.r(0.4) };
        canvas.ring(
            [b[0] - ring, b[1] - ring, b[2] + ring, b[3] + ring],
            opacity(OUTLINE, motion.focus),
        )?;
    }
    let Some(action) = action else {
        return Ok(());
    };
    canvas.hit(action, b)?;
    // A press inside the field places its caret by character.
    if let Some(field) = action.text_field()
        && let Some(&(hit, bounds)) = canvas.hits.last()
        && hit == action
    {
        let metrics = canvas.metrics;
        let request = canvas.text_request(value, 65536 * 64, BODY)?;
        let factor = request.scale.get() / metrics.scale.get();
        let letter_spacing_64 = request.wrap.letter_spacing_64;
        canvas.spots.push(TextSpot {
            layout: (!line.placeholder).then(|| line.layout.clone()),
            field,
            bounds,
            left: line.at[0],
            factor,
            effect_scale_1024: 0,
            font: Some(BODY.face.name().into()),
            letter_spacing_64,
            metrics,
        });
    }
    Ok(())
}

/// Choices keep the selected cell in the accent colour, with fixed input targets.
pub(super) fn segmented(
    canvas: &mut Canvas<'_>,
    view: &MenuView,
    b: Bounds,
    options: &[(&str, MenuAction, bool)],
) -> Result<(), PaintError> {
    if options.is_empty() {
        return Ok(());
    }
    let width = (b[2] - b[0]) / options.len() as f32;
    for (index, (label, action, selected)) in options.iter().enumerate() {
        let left = b[0] + width * index as f32;
        choice(
            canvas,
            view,
            [left, b[1], left + width, b[3]],
            label,
            *selected,
            *action,
        )?;
    }
    for (index, (_, action, selected)) in options.iter().enumerate() {
        let left = b[0] + width * index as f32;
        choice_focus(
            canvas,
            view,
            [left, b[1], left + width, b[3]],
            *selected,
            *action,
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::super::{review_tests::paint, test_support::solids};
    use super::*;

    /// One 40×4.4rem secondary face's fills and the logical px per rem.
    fn face(bundle: Bundle, state: Interaction, enabled: bool) -> (Vec<(Bounds, Rgba)>, f32) {
        let mut rem = 0.0;
        let (_, _, nodes) = paint(HashMap::new(), |canvas| {
            canvas.bundle = bundle;
            rem = canvas.rem;
            let b = [0.0, 0.0, canvas.r(40.0), canvas.r(4.4)];
            button_face(canvas, b, Variant::Secondary, "", state, enabled).unwrap();
        });
        (solids(&nodes), rem)
    }

    fn has(fills: &[(Bounds, Rgba)], color: Rgba, b: Bounds) -> bool {
        fills
            .iter()
            .any(|(at, c)| *c == color && at.iter().zip(b).all(|(x, y)| (x - y).abs() < 0.01))
    }

    #[test]
    fn a_button_is_one_flat_shape_with_its_role_border() {
        for (bundle, role) in [
            (Bundle::Menus, MENU_SECONDARY),
            (Bundle::Gameplay, SECONDARY),
        ] {
            let (fills, rem) = face(bundle, Interaction::default(), true);
            let b = [0.0, 0.0, 40.0 * rem, 4.4 * rem];
            assert!(has(&fills, role.border, b), "{fills:?}");
            assert!(has(&fills, role.fill, b), "{fills:?}");
            assert_eq!(fills.len(), 2);
        }
    }

    #[test]
    fn pressing_or_disabling_a_button_recolours_it_in_place() {
        let pressed = Interaction {
            pressed: true,
            ..Interaction::default()
        };
        let (fills, rem) = face(Bundle::Menus, pressed, true);
        let b = [0.0, 0.0, 40.0 * rem, 4.4 * rem];
        assert!(has(&fills, MENU_SECONDARY.pressed, b), "{fills:?}");
        let (fills, _) = face(Bundle::Menus, pressed, false);
        assert!(has(&fills, DISABLED.border, b), "{fills:?}");
        assert!(has(&fills, DISABLED.fill, b), "{fills:?}");
    }

    #[test]
    fn focus_ring_surrounds_the_button() {
        let focused = Interaction {
            focused: true,
            ..Interaction::default()
        };
        let (fills, rem) = face(Bundle::Menus, focused, true);
        let [w, h, r] = [40.0 * rem, 4.4 * rem, FOCUS_RING * rem];
        assert!(has(&fills, OUTLINE, [-r, -r, w + r, h + r]), "{fills:?}");
    }
}
