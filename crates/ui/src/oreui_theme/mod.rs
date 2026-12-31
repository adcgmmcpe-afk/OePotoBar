//! Shared OreUI colours, control styles, type sizes and spacing. Sizes are in rem.

mod font;
pub use font::OreUiFont;

mod appearance;
mod metrics;
pub use appearance::Appearance;
pub use metrics::{
    BUTTON_DEPTH, BUTTON_HEIGHT, CANCEL_WIDTH, GUI_PIXELS_PER_REM, LOADING_FOOTER_AREA,
    LOADING_PAD, LOADING_PROGRESS_AREA, LOADING_WIDTH, PROGRESS_HEIGHT, minimum_gui_scale,
};

pub type Rgba = [u8; 4];

const fn rgb(value: u32) -> Rgba {
    [(value >> 16) as u8, (value >> 8) as u8, value as u8, 255]
}

const fn white(alpha: u8) -> Rgba {
    [255, 255, 255, alpha]
}

const fn black(alpha: u8) -> Rgba {
    [0, 0, 0, alpha]
}

pub const TEXT: Rgba = rgb(0xf0f2f6);
pub const TEXT_DIMMER: Rgba = rgb(0xbcc2ce);
pub const TEXT_DIMMEST: Rgba = rgb(0x969ca8);
pub const TEXT_DARK: Rgba = rgb(0x1e1e1f);
pub const BORDER: Rgba = white(20);
pub const OUTLINE: Rgba = rgb(0x4a8eff);
pub const OVERLAY_SCREEN: Rgba = black(128);
/// The dimming behind a modal.
pub const OVERLAY_MODAL: Rgba = black(150);
pub const TEXT_SHADOW: Rgba = black(77);

/// One semantic role's fills, text and edge colours.
#[derive(Clone, Copy)]
pub struct Role {
    pub fill: Rgba,
    pub hovered: Rgba,
    pub pressed: Rgba,
    pub text: Rgba,
    /// The elevated strip under a raised control.
    pub shadow: Rgba,
    /// The one-texel outline of a raised control.
    pub border: Rgba,
    /// Top-left and bottom-right inner edges.
    pub specular: [Rgba; 2],
    pub specular_hovered: [Rgba; 2],
}

pub const NEUTRAL: Role = Role {
    fill: [23, 25, 31, 240],
    hovered: [36, 40, 49, 245],
    pressed: [10, 11, 14, 245],
    text: TEXT,
    shadow: [10, 11, 14, 245],
    border: BORDER,
    specular: [black(0), black(0)],
    specular_hovered: [black(0), black(0)],
};

pub const NEUTRAL20: Role = Role {
    fill: [10, 11, 14, 226],
    hovered: [36, 40, 49, 245],
    pressed: [8, 9, 12, 245],
    text: TEXT,
    shadow: [8, 9, 12, 245],
    border: BORDER,
    specular: [black(0), black(0)],
    specular_hovered: [black(0), black(0)],
};

pub const NEUTRAL80: Role = Role {
    fill: [14, 15, 19, 236],
    hovered: [30, 33, 41, 245],
    pressed: [8, 9, 12, 245],
    text: TEXT,
    shadow: [8, 9, 12, 245],
    border: BORDER,
    specular: [black(0), black(0)],
    specular_hovered: [black(0), black(0)],
};

pub const PRIMARY_ROLE: Role = Role {
    fill: rgb(0x4a8eff),
    hovered: rgb(0x6ea6ff),
    pressed: rgb(0x3672d8),
    text: TEXT,
    shadow: rgb(0x3672d8),
    border: white(40),
    specular: [black(0), black(0)],
    specular_hovered: [black(0), black(0)],
};

/// The main action and the selected choice: a dark blue face with the accent outline.
pub const ACTIVE: Role = Role {
    fill: [25, 40, 72, 245],
    hovered: [35, 57, 104, 250],
    pressed: [17, 27, 50, 250],
    text: TEXT,
    shadow: [17, 27, 50, 250],
    border: [74, 142, 255, 170],
    specular: [black(0), black(0)],
    specular_hovered: [black(0), black(0)],
};

pub const SECONDARY: Role = Role {
    fill: [27, 30, 37, 245],
    hovered: [42, 46, 57, 250],
    pressed: [12, 13, 17, 250],
    text: TEXT,
    shadow: [12, 13, 17, 250],
    border: white(26),
    specular: [black(0), black(0)],
    specular_hovered: [black(0), black(0)],
};

pub const DESTRUCTIVE: Role = Role {
    fill: [52, 21, 27, 245],
    hovered: [80, 29, 37, 250],
    pressed: [36, 14, 18, 250],
    text: rgb(0xff7078),
    shadow: [36, 14, 18, 250],
    border: [255, 112, 120, 90],
    specular: [black(0), black(0)],
    specular_hovered: [black(0), black(0)],
};

/// A disabled raised control in every role: no speculars.
pub const DISABLED: Role = Role {
    fill: [18, 19, 24, 220],
    hovered: [18, 19, 24, 220],
    pressed: [18, 19, 24, 220],
    text: rgb(0x666c78),
    shadow: rgb(0x3a3f4a),
    border: white(12),
    specular: [black(0), black(0)],
    specular_hovered: [black(0), black(0)],
};

/// Which bundle's art a screen draws with: menus screens draw raised controls from
/// nine-slice art, gameplay screens (death, bed) from the role table above.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Bundle {
    #[default]
    Menus,
    Gameplay,
}

/// The menus art where it departs from the role table; primary matches it.
pub const MENU_NEUTRAL: Role = Role {
    specular_hovered: [black(0), black(0)],
    ..NEUTRAL
};
pub const MENU_SECONDARY: Role = Role {
    border: SECONDARY.border,
    specular: [black(0), black(0)],
    specular_hovered: [black(0), black(0)],
    ..SECONDARY
};
pub const MENU_DESTRUCTIVE: Role = Role {
    specular_hovered: [black(0), black(0)],
    ..DESTRUCTIVE
};
/// Menus art for every pressed or focused face: a `BORDER` outline over these speculars.
pub const MENU_SPECULAR_ACTIVE: [Rgba; 2] = [black(0), black(0)];

/// The modal menu item surface (`neutral60`): fills per state and its borders.
pub const MENU_ITEM: Role = Role {
    fill: [30, 33, 41, 245],
    hovered: [36, 40, 49, 245],
    pressed: [10, 11, 14, 245],
    text: TEXT,
    shadow: [10, 11, 14, 245],
    border: white(20),
    specular: [black(0), black(0)],
    specular_hovered: [black(0), black(0)],
};
pub const MENU_ITEM_DISABLED: Role = Role {
    fill: [18, 19, 24, 220],
    hovered: [18, 19, 24, 220],
    pressed: [18, 19, 24, 220],
    text: TEXT_DIMMEST,
    border: white(12),
    ..MENU_ITEM
};

/// Text field facts from `baseTextField*`: white text, dimmest placeholder, green caret.
pub const FIELD_PLACEHOLDER: Rgba = TEXT_DIMMEST;
pub const FIELD_CARET: Rgba = ACCENT;

/// The accent marking the selected or highlighted item.
pub const ACCENT: Rgba = rgb(0x4a8eff);

/// Section tints from the vanilla theme (`informativeTint`, `successTint`, `destructiveTint`).
pub const INFORMATIVE_TINT: Rgba = rgb(0x8cb3ff);
pub const SUCCESS_TINT: Rgba = rgb(0x7fd6a0);
pub const DESTRUCTIVE_TINT: Rgba = rgb(0xff7078);
/// Our amber for cautions and changes that wait for a restart; vanilla has no such tint.
pub const CAUTION_TINT: Rgba = rgb(0xffc94a);

/// Solid surfaces.
pub const NEUTRAL90: Rgba = rgb(0x0a0b0e);
pub const NEUTRAL100: Rgba = rgb(0x08090c);
pub const HEADER_STRIP: Rgba = white(20);
/// A quiet line between items on any menu surface.
pub const DIVIDER: Rgba = white(16);

/// A semantic face with its CSS em size and line height in rem.
#[derive(Clone, Copy)]
pub struct Type {
    pub size: f32,
    pub line: f32,
    pub face: OreUiFont,
}

pub const HEADER3: Type = Type {
    size: 3.2,
    line: 4.0,
    face: OreUiFont::SmoothBold,
};
pub const HEADER5: Type = Type {
    size: 2.0,
    line: 2.4,
    face: OreUiFont::SmoothBold,
};
pub const SECTION_HEADER: Type = Type {
    size: 1.6,
    line: 2.0,
    face: OreUiFont::SmoothBold,
};
pub const BODY: Type = Type {
    size: 1.6,
    line: 2.0,
    face: OreUiFont::Smooth,
};
pub const CAPTION: Type = Type {
    size: 1.4,
    line: 2.0,
    face: OreUiFont::Smooth,
};
pub const PRIMARY_BUTTON: Type = Type {
    size: 2.0,
    line: 2.4,
    face: OreUiFont::SmoothBold,
};
pub const SECONDARY_BUTTON: Type = Type {
    size: 1.6,
    line: 2.0,
    face: OreUiFont::SmoothBold,
};

pub const LETTER_SPACING: f32 = 0.0;

/// Spacer steps 1..=8 in rem.
pub const SPACE: [f32; 8] = [0.4, 0.8, 1.2, 1.6, 2.0, 2.4, 3.2, 6.4];
/// A scroll thumb over any menu surface.
pub const SCROLL_THUMB: Rgba = white(60);
/// Corner radii of small controls and of panels.
pub const CONTROL_RADIUS: f32 = 0.7;
pub const PANEL_RADIUS: f32 = 0.9;
/// The standard one-texel edge.
pub const EDGE: f32 = 0.2;
/// Header bar height including its bottom strip.
pub const HEADER_HEIGHT: f32 = 4.8;
