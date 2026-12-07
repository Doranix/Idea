use std::fmt;

use iced::Font;
use iced::font::Weight;
use serde::{Deserialize, Serialize};

pub const MANROPE_REGULAR_BYTES: &[u8] = include_bytes!("../../assets/fonts/Manrope-Regular.ttf");
pub const MANROPE_SEMIBOLD_BYTES: &[u8] = include_bytes!("../../assets/fonts/Manrope-SemiBold.ttf");
pub const FIRA_CODE_REGULAR_BYTES: &[u8] =
    include_bytes!("../../assets/fonts/FiraCode-Regular.ttf");

pub const FONT_MANROPE_REGULAR: Font = Font::with_name("Manrope");
pub const FONT_MANROPE_SEMIBOLD: Font = Font {
    weight: Weight::Semibold,
    ..Font::with_name("Manrope")
};
pub const FONT_FIRA_REGULAR: Font = Font::with_name("Fira Code");

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum FontChoice {
    #[default]
    #[serde(alias = "Jura")]
    Manrope,
    FiraCode,
}

impl FontChoice {
    pub const ALL: [FontChoice; 2] = [FontChoice::Manrope, FontChoice::FiraCode];

    pub fn regular(self) -> Font {
        match self {
            FontChoice::Manrope => FONT_MANROPE_REGULAR,
            FontChoice::FiraCode => FONT_FIRA_REGULAR,
        }
    }

    pub fn semibold(self) -> Font {
        match self {
            FontChoice::Manrope => FONT_MANROPE_SEMIBOLD,
            FontChoice::FiraCode => FONT_FIRA_REGULAR,
        }
    }
}

impl fmt::Display for FontChoice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FontChoice::Manrope => f.write_str("Manrope"),
            FontChoice::FiraCode => f.write_str("Fira Code"),
        }
    }
}

pub fn all_font_bytes() -> [&'static [u8]; 3] {
    [
        MANROPE_REGULAR_BYTES,
        MANROPE_SEMIBOLD_BYTES,
        FIRA_CODE_REGULAR_BYTES,
    ]
}
