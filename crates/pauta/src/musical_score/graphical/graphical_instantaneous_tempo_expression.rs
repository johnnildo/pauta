//! Port of `src/MusicalScore/Graphical/GraphicalInstantaneousTempoExpression.ts` (OSMD 1.9.7).

use crate::musical_score::voice_data::expressions::AbstractTempoExpressionRef;

#[derive(Clone, Debug)]
pub struct GraphicalInstantaneousTempoExpression {
    pub tempo_expression: AbstractTempoExpressionRef,
}

// TODO(fork D): constructor (parent staff line from the label's parent box), updateSkyBottomLine (empty).
