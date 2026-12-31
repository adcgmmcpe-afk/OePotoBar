//! Flat category rows and group dividers in the independently scrolling settings sidebar.

use super::super::focus;
use super::super::motion::Kind;
use super::super::paint::{Bounds, Canvas};
use super::super::sidebar::background as row_background;
use super::super::theme::{self, BODY, EDGE, NEUTRAL80, TEXT};
use super::super::vector_icons::Symbol;
use super::{localization, section_index};
use crate::images::{SETTINGS_ICON_HIGHLIGHT_IMAGE, SETTINGS_ICONS};
use launcher::menu::view::SettingsFocusAxis;
use launcher::menu::{MenuAction, MenuView};
use ui::IconRef;
use ui_engine::engine::screen::PaintError;
use ui_engine::engine::screen::Translate;

/// Height of one group label, excluding its divider.
const GROUP_HEIGHT: f32 = 4.8;

/// One sidebar category; installed `art` is drawn when present, else
/// `symbol`.
struct Tab {
    section: &'static str,
    title: &'static str,
    /// The group heading drawn above this category.
    group: Option<&'static str>,
    art: Option<&'static str>,
    symbol: Symbol,
}

/// Adds OreUI artwork to the shared section metadata.
const fn tab(section: launcher::menu::settings_sections::SettingSection) -> Tab {
    use launcher::menu::settings_sections::SettingSection::*;
    let (art, symbol, group) = match section {
        Accessibility => (Some(SETTINGS_ICONS[0]), Symbol::Access, Some("Gameplay")),
        KeyboardAndMouse => (Some(SETTINGS_ICONS[1]), Symbol::Keyboard, Some("Controls")),
        ControllerAndSwitch => (Some(SETTINGS_ICONS[2]), Symbol::Gamepad, None),
        Touch => (Some(SETTINGS_ICONS[3]), Symbol::Phone, None),
        Chat => (None, Symbol::Bubble, Some("options.social")),
        Discord => (None, Symbol::Link, None),
        OePotoBar => (None, Symbol::Cube, None),
        General => (Some(SETTINGS_ICONS[4]), Symbol::Grid, None),
        Updates => (None, Symbol::Reload, None),
        Game => (None, Symbol::Gamepad, None),
        Video => (
            Some(SETTINGS_ICONS[5]),
            Symbol::Image,
            Some("Audio & Video"),
        ),
        Sound => (Some(SETTINGS_ICONS[6]), Symbol::Grid, None),
        Appearance => (None, Symbol::Player, Some("Personalization")),
        Account => (Some(SETTINGS_ICONS[7]), Symbol::Player, Some("System")),
        Privacy => (None, Symbol::Lock, None),
        GlobalTexturePack => (Some(SETTINGS_ICONS[8]), Symbol::Layers, None),
        Shaders => (None, Symbol::Sun, None),
        Mods => (None, Symbol::Grid, None),
        StorageManagement => (Some(SETTINGS_ICONS[9]), Symbol::Storage, None),
        Language => (Some(SETTINGS_ICONS[10]), Symbol::Grid, None),
        Creator => (Some(SETTINGS_ICONS[11]), Symbol::Grid, None),
        Server => (None, Symbol::Server, None),
        _ => panic!("visible settings section needs artwork"),
    };
    let definition = section.definition();
    Tab {
        section: definition.name,
        title: match definition.tab_title {
            Some(title) => title,
            None => panic!("sidebar section needs a title"),
        },
        group,
        art,
        symbol,
    }
}

/// Follows the shared registry's visible sections and order.
const fn tabs() -> [Tab; launcher::menu::settings_sections::SETTINGS_TABS.len()] {
    use launcher::menu::settings_sections::{SECTION_DEFINITIONS, SettingSection};
    let mut tabs = [const { tab(SettingSection::Accessibility) };
        launcher::menu::settings_sections::SETTINGS_TABS.len()];
    let mut index = 0;
    let mut row = 0;
    while index < SECTION_DEFINITIONS.len() {
        let definition = SECTION_DEFINITIONS[index];
        if definition.tab_title.is_some() {
            tabs[row] = tab(definition.id);
            row += 1;
        }
        index += 1;
    }
    tabs
}

const TABS: [Tab; launcher::menu::settings_sections::SETTINGS_TABS.len()] = tabs();

/// The category whose icon is the signed-in player's gamerpic.
const ACCOUNT: &str = "account_forced_index";

#[cfg(test)]
mod tests;

pub(super) fn draw(
    canvas: &mut Canvas<'_>,
    view: &MenuView,
    b: Bounds,
    translate: Translate<'_>,
    gamerpic: Option<IconRef>,
) -> Result<(), PaintError> {
    let panel = [b[0], b[1], b[2] - canvas.r(1.6), b[3]];
    canvas.shape(
        panel,
        crate::theme::CONTROL_RADIUS,
        NEUTRAL80.fill,
        theme::BORDER,
    )?;
    let edge = canvas.r(EDGE);
    let viewport = [b[0] + edge, b[1] + edge, b[2] - edge, b[3]];
    let sidebar_focus = canvas.begin_focus_region(focus::SIDEBAR, b, None, false)?;
    let sidebar_scroll_focus = canvas.begin_focus_region(
        focus::SIDEBAR_SCROLL,
        viewport,
        Some(SettingsFocusAxis::Vertical),
        true,
    )?;
    canvas.focus_delegate(
        Some(MenuAction::SettingsSection(if view.settings.section == 0 {
            section_index(TABS[0].section)
        } else {
            view.settings.section
        })),
        None,
    );
    let right = viewport[2] - canvas.r(1.6);
    let width = (right - viewport[0] - canvas.r(6.4)).max(1.0);
    let tabs: Vec<_> = TABS
        .iter()
        .filter(|tab| {
            launcher::menu::settings_sections::SettingSection::from_name(tab.section)
                .is_some_and(|section| view.settings_section_shown(section))
        })
        .collect();
    // A row with a restart dot keeps its label clear of it.
    let width = |waiting: bool, canvas: &Canvas<'_>| {
        if waiting {
            (width - canvas.r(1.6)).max(1.0)
        } else {
            width
        }
    };
    let waiting: Vec<_> = tabs
        .iter()
        .map(|tab| {
            launcher::menu::settings_sections::SettingSection::from_name(tab.section)
                .is_some_and(|section| view.section_awaits_restart(section))
        })
        .collect();
    let labels: Vec<_> = tabs
        .iter()
        .map(|Tab { title: key, .. }| {
            localization::word(key, view.settings_options.language(), translate)
        })
        .collect();
    let heights: Vec<_> = labels
        .iter()
        .zip(&waiting)
        .map(|(label, waiting)| {
            let width = width(*waiting, canvas);
            canvas
                .measure_height(label, width, BODY)
                .map(|height| canvas.r(4.8).max(height + canvas.r(1.6)))
        })
        .collect::<Result<_, _>>()?;
    let groups = tabs.iter().filter(|tab| tab.group.is_some()).count() as f32;
    let content = heights.iter().sum::<f32>() + canvas.r(1.6 + groups * (GROUP_HEIGHT + EDGE));
    let max = (content - (viewport[3] - viewport[1])).max(0.0);
    let key = crate::SETTINGS_SIDEBAR_SCROLL_KEY;
    if let Some(offset) = canvas.offsets.get_mut(key) {
        *offset = offset.min(max);
    }
    let scroll = canvas.begin_scroll(key, viewport)?;
    let mut y = viewport[1] + canvas.r(1.6) - scroll.offset;
    let mut focused_outline = None;
    for (index, (tab, label)) in tabs.iter().zip(&labels).enumerate() {
        let selector = tab.section;
        if let Some(group) = tab.group {
            let text = localization::word(group, view.settings_options.language(), translate);
            y = group_label(canvas, &text, [viewport[0], right], y)?;
        }
        let action = MenuAction::SettingsSection(section_index(selector));
        let mut state = canvas.interaction(view, Some(action));
        state.pressed &= state.hovered;
        let selected = !super::search::active(view)
            && (view.settings.section == section_index(selector)
                || view.settings.section == 0 && index == 0);
        let row = [viewport[0], y, right, y + heights[index]];
        let motion = canvas.feedback(state, true, selected, Kind::Surface);
        row_background(canvas, row, motion)?;
        if state.focused {
            let overlap = canvas.r(if selected || state.hovered { 0.4 } else { EDGE });
            focused_outline = Some([row[0], row[1] - overlap, row[2], row[3] + overlap]);
        }
        let side = super::super::icons::native_side(canvas);
        let at = [row[0] + canvas.r(1.6), (row[1] + row[3] - side) * 0.5];
        let icon_bounds = [at[0], at[1], at[0] + side, at[1] + side];
        if selector != ACCOUNT || !super::account_icon::draw(canvas, view, icon_bounds, gamerpic)? {
            icon(canvas, tab, at)?;
        }
        if let Some(frame) = canvas
            .transitions
            .as_deref()
            .and_then(|transitions| transitions.icon_frame(section_index(selector)))
        {
            canvas.sprite_frame(
                SETTINGS_ICON_HIGHLIGHT_IMAGE,
                [at[0], at[1], at[0] + side, at[1] + side],
                [255; 4],
                frame,
                super::super::transitions::ICON_HIGHLIGHT_FRAMES,
            )?;
        }
        let left = at[0] + side + canvas.r(0.8);
        let width = width(waiting[index], canvas);
        if waiting[index] {
            super::restart::dot(canvas, [row[2] - canvas.r(1.4), (row[1] + row[3]) * 0.5])?;
        }
        let text_height = canvas.measure_height(label, width, BODY)?;
        canvas.text(
            label,
            [left, (row[1] + row[3] - text_height) * 0.5],
            width,
            BODY,
            TEXT,
            false,
        )?;
        canvas.hit(action, row)?;
        y = row[3];
    }
    if let Some(bounds) = focused_outline {
        canvas.ring(bounds, theme::OUTLINE)?;
    }
    canvas.end_scroll(scroll, content)?;
    canvas.end_focus_region(sidebar_scroll_focus);
    canvas.end_focus_region(sidebar_focus);
    Ok(())
}

fn group_label(
    canvas: &mut Canvas<'_>,
    label: &str,
    span: [f32; 2],
    top: f32,
) -> Result<f32, PaintError> {
    let bottom = top + canvas.r(GROUP_HEIGHT);
    let edge = canvas.r(EDGE);
    let pad = canvas.r(1.6);
    canvas.text_line(
        &label.to_uppercase(),
        [
            span[0] + pad,
            top + canvas.r((GROUP_HEIGHT - theme::SECTION_HEADER.line) * 0.5),
        ],
        (span[1] - span[0] - pad * 2.0).max(1.0),
        theme::SECTION_HEADER,
        theme::TEXT_DIMMEST,
    )?;
    Ok(bottom + edge)
}

fn icon(canvas: &mut Canvas<'_>, tab: &Tab, at: [f32; 2]) -> Result<(), PaintError> {
    let side = super::super::icons::native_side(canvas);
    let b = [at[0], at[1], at[0] + side, at[1] + side];
    if let Some(art) = tab.art
        && canvas.sprite(art, b, [255; 4])?
    {
        return Ok(());
    }
    let middle = [at[0] + side * 0.5, at[1] + side * 0.5];
    canvas.symbol(tab.symbol, middle, tab.symbol.side(b), TEXT)
}
