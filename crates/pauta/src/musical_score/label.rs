//! Port of `src/MusicalScore/Label.ts` (OSMD 1.9.7).

use crate::common::data_objects::OSMDColor;
use crate::common::enums::{FontStyles, Fonts, TextAlignmentEnum};

#[derive(Clone, Debug, PartialEq)]
pub struct Label {
    pub text: String,
    pub print: bool,
    pub color: Option<OSMDColor>,
    /// VexFlow color string for defaults.
    pub color_default: Option<String>,
    pub font: Option<Fonts>,
    /// `None`: `EngravingRules.DefaultFontFamily` at rendering.
    pub font_family: Option<String>,
    pub font_style: Option<FontStyles>,
    pub font_height: Option<f64>,
    pub text_alignment: TextAlignmentEnum,
    pub is_credit_label: bool,
}

impl Label {
    pub fn new(text: impl Into<String>, alignment: TextAlignmentEnum, font: Option<Fonts>, print: bool) -> Label {
        Label {
            text: text.into(),
            print,
            color: None,
            color_default: None,
            font,
            font_family: None,
            font_style: None,
            font_height: None,
            text_alignment: alignment,
            is_credit_label: false,
        }
    }

    /// `new Label(text)` with the default alignment (center bottom).
    pub fn from_text(text: impl Into<String>) -> Label {
        Label::new(text, TextAlignmentEnum::CenterBottom, None, true)
    }
}

impl Default for Label {
    fn default() -> Self {
        Label::from_text("")
    }
}
