//! Port of `src/MusicalScore/Graphical/GraphicalUnknownExpression.ts` (OSMD 1.9.7).

use crate::musical_score::ix::MultiExpressionIx;
use crate::musical_score::voice_data::expressions::AbstractExpression;

#[derive(Clone, Debug)]
pub struct GraphicalUnknownExpression {
    /// `new AbstractExpression(placement)`, owned by the graphical expression.
    pub expression: AbstractExpression,
    pub source_multi_expression: Option<MultiExpressionIx>,
}

// TODO(fork D): constructor, updateSkyBottomLine.
