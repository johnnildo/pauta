//! Port of `src/MusicalScore/Graphical/GraphicalContinuousDynamicExpression.ts` (OSMD 1.9.7).

use crate::musical_score::graphical::graphical_line::GraphicalLine;
use crate::musical_score::graphical::ix::GraphicalMeasureIx;
use crate::musical_score::ix::ContinuousDynamicExpressionIx;

/// The subclass fields; the shared ones are on
/// [`GraphicalExpression`](super::abstract_graphical_expression::GraphicalExpression).
#[derive(Clone, Debug)]
pub struct GraphicalContinuousDynamicExpression {
    pub expression: ContinuousDynamicExpressionIx,
    pub is_splitted_part: bool,
    pub not_to_be_removed: bool,
    pub lines: Vec<GraphicalLine>,
    pub start_measure: Option<GraphicalMeasureIx>,
    pub end_measure: Option<GraphicalMeasureIx>,
    pub is_soft_accent: bool,
}

impl GraphicalContinuousDynamicExpression {
    pub fn new(expression: ContinuousDynamicExpressionIx) -> Self {
        GraphicalContinuousDynamicExpression {
            expression,
            is_splitted_part: false,
            not_to_be_removed: false,
            lines: Vec::new(),
            start_measure: None,
            end_measure: None,
            is_soft_accent: false,
        }
    }

    // TODO(fork D): the rest of GraphicalContinuousDynamicExpression.ts.
}
