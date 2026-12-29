//! Named font roles and their carrier definitions.
use assets::carriers::{self, Carrier};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OreUiFont {
    Seven,
    Ten,
    Five,
    FiveBold,
    /// The smooth Noto Sans face every menu uses; it loads beside [`Self::ALL`].
    Smooth,
    /// Its bold weight, for headings and labels.
    SmoothBold,
}

impl OreUiFont {
    pub const ALL: [Self; 4] = [Self::Seven, Self::Ten, Self::Five, Self::FiveBold];

    /// Selects the shared carrier definition for this theme role.
    pub const fn carrier(self) -> &'static Carrier {
        match self {
            Self::Seven => &carriers::FONT_SEVEN,
            Self::Ten => &carriers::FONT_TEN,
            Self::Five => &carriers::FONT_FIVE,
            Self::FiveBold => &carriers::FONT_FIVE_BOLD,
            Self::Smooth | Self::SmoothBold => &carriers::FONT_SMOOTH,
        }
    }

    /// Returns the shipped family name used by the theme and font catalog.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Smooth => crate::mod_panel::NOTO_FONT_NAME,
            Self::SmoothBold => crate::mod_panel::NOTO_BOLD_FONT_NAME,
            _ => self.carrier().font_face.unwrap().name,
        }
    }
}
