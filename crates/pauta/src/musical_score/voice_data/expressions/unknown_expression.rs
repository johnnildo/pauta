//! Port of `src/MusicalScore/VoiceData/Expressions/UnknownExpression.ts` (OSMD 1.9.7).

use crate::common::enums::{FontStyles, TextAlignmentEnum};
use crate::musical_score::voice_data::expressions::abstract_expression::{AbstractExpression, PlacementEnum};

#[derive(Clone, Debug, PartialEq)]
pub struct UnknownExpression {
    pub base: AbstractExpression,
    pub label: String,
    pub text_alignment: TextAlignmentEnum,
    pub staff_number: f64,
    pub font_style: Option<FontStyles>,
    pub default_y_xml: Option<f64>,
}

impl UnknownExpression {
    /// An undefined alignment becomes `LeftBottom`.
    pub fn new(
        label: String,
        placement: PlacementEnum,
        text_alignment: Option<TextAlignmentEnum>,
        staff_number: f64,
    ) -> Self {
        UnknownExpression {
            base: AbstractExpression::new(placement),
            label,
            text_alignment: text_alignment.unwrap_or(TextAlignmentEnum::LeftBottom),
            staff_number,
            font_style: None,
            default_y_xml: None,
        }
    }

    pub fn placement(&self) -> PlacementEnum {
        self.base.placement
    }

    pub fn set_placement(&mut self, value: PlacementEnum) {
        self.base.placement = value;
    }
}
