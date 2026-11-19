//! Port of `src/MusicalScore/Graphical/GraphicalInstantaneousDynamicExpression.ts` (OSMD 1.9.7).

use crate::musical_score::graphical::ix::GraphicalMeasureIx;
use crate::musical_score::ix::InstantaneousDynamicExpressionIx;

#[derive(Clone, Debug)]
pub struct GraphicalInstantaneousDynamicExpression {
    pub instantaneous_dynamic_expression: InstantaneousDynamicExpressionIx,
    pub measure: GraphicalMeasureIx,
}

// TODO(fork D): updateSkyBottomLine.
