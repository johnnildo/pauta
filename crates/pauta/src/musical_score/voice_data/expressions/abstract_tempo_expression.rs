//! Port of `src/MusicalScore/VoiceData/Expressions/AbstractTempoExpression.ts` (OSMD 1.9.7).
//! Embedded as `base` in the instantaneous and continuous tempo expressions.

use crate::musical_score::ix::*;
use crate::common::js::js_trim;
use crate::musical_score::voice_data::expressions::abstract_expression::{AbstractExpression, PlacementEnum};

#[derive(Clone, Debug, PartialEq)]
pub struct AbstractTempoExpression {
    pub base: AbstractExpression,
    /// Undefined for metronome marks.
    pub label: Option<String>,
    pub staff_number: f64,
    pub parent_multi_tempo_expression: MultiTempoExpressionIx,
}

impl AbstractTempoExpression {
    pub fn new(
        label: Option<String>,
        placement: PlacementEnum,
        staff_number: f64,
        parent_multi_tempo_expression: MultiTempoExpressionIx,
    ) -> Self {
        AbstractTempoExpression { base: AbstractExpression::new(placement), label, staff_number, parent_multi_tempo_expression }
    }

    pub fn placement(&self) -> PlacementEnum {
        self.base.placement
    }

    pub fn set_placement(&mut self, value: PlacementEnum) {
        self.base.placement = value;
    }

    /// Shadows `AbstractExpression.isStringInStringList`: the input only has to contain one
    /// of the words, space-separated.
    pub fn is_string_in_string_list(words_to_find: &[&str], input_string: &str) -> bool {
        let input = js_trim(&input_string.to_lowercase()).to_string();
        words_to_find
            .iter()
            .any(|w| Self::string_contains_separated_word(&input, js_trim(&w.to_lowercase())))
    }

    fn string_contains_separated_word(str: &str, word: &str) -> bool {
        str == word || str.contains(&format!(" {word}")) || str.contains(&format!("{word} "))
    }
}
