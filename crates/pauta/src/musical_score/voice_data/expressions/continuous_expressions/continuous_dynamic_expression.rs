//! Port of `src/MusicalScore/VoiceData/Expressions/ContinuousExpressions/ContinuousDynamicExpression.ts` (OSMD 1.9.7). STUB: filled in by the expressions port.

use crate::musical_score::ix::*;

#[derive(Clone, Debug)]
pub struct ContinuousDynamicExpression {
    pub start_multi_expression: MultiExpressionIx,
    pub end_multi_expression: Option<MultiExpressionIx>,
}
