//! Port of `src/MusicalScore/VoiceData/Expressions/RehearsalExpression.ts` (OSMD 1.9.7).

use crate::musical_score::voice_data::expressions::abstract_expression::{AbstractExpression, PlacementEnum};

#[derive(Clone, Debug, PartialEq)]
pub struct RehearsalExpression {
    pub base: AbstractExpression,
    pub label: String,
}

impl RehearsalExpression {
    pub fn new(label: String, placement: PlacementEnum) -> Self {
        RehearsalExpression { base: AbstractExpression::new(placement), label }
    }
}
