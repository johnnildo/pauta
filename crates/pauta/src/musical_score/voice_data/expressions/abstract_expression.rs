//! Port of `src/MusicalScore/VoiceData/Expressions/AbstractExpression.ts` (OSMD 1.9.7).
//! The base fields are embedded in each expression type as an `AbstractExpression` value.

use crate::musical_score::ix::*;

#[derive(Clone, Debug, PartialEq)]
pub struct AbstractExpression {
    pub placement: PlacementEnum,
    /// Can be undefined in OSMD.
    pub parent_measure: Option<SourceMeasureIx>,
    pub color_xml: Option<String>,
}

impl AbstractExpression {
    pub fn new(placement: PlacementEnum) -> Self {
        AbstractExpression { placement, parent_measure: None, color_xml: None }
    }

    pub fn placement(&self) -> PlacementEnum {
        self.placement
    }

    /// Case-insensitive match against a list whose entries are trimmed first.
    pub fn is_string_in_string_list(string_list: &[&str], input_string: &str) -> bool {
        let input = input_string.to_lowercase();
        string_list.iter().any(|s| input == s.to_lowercase().trim())
    }

    pub fn placement_enum_from_string(placement_string: &str) -> PlacementEnum {
        match placement_string.to_lowercase().as_str() {
            "above" => PlacementEnum::Above,
            "below" => PlacementEnum::Below,
            "aboveorbelow" | "abovebelow" => PlacementEnum::AboveOrBelow,
            "left" => PlacementEnum::Left,
            "right" => PlacementEnum::Right,
            _ => PlacementEnum::NotYetDefined,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PlacementEnum {
    Above = 0,
    Below = 1,
    Left = 2,
    Right = 3,
    NotYetDefined = 4,
    /// Piano scores: above for the right hand, below for the left.
    AboveOrBelow = 5,
}
