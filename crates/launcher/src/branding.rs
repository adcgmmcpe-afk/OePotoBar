//! Original embedded artwork shared by the launcher windows.

/// Title artwork drawn before game resources are installed.
pub const TITLE: &[u8] = include_bytes!("../../../assets/branding/title.png");
/// Window and Discord icon; the installer uses packaging/icons/oepotobar.svg.
pub const ICON: &[u8] = include_bytes!("../../../assets/branding/icon.png");
