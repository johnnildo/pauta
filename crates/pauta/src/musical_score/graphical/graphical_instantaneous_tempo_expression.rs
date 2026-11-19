//! Port of `src/MusicalScore/Graphical/GraphicalInstantaneousTempoExpression.ts` (OSMD 1.9.7).

use crate::musical_score::graphical::abstract_graphical_expression::{GraphicalExpression, GraphicalExpressionKind};
use crate::musical_score::graphical::graphical_music_sheet::GraphicalMusicSheet;
use crate::musical_score::graphical::graphical_object::GraphicalObjectRef;
use crate::musical_score::graphical::ix::*;
use crate::musical_score::voice_data::expressions::AbstractTempoExpressionRef;

#[derive(Clone, Debug)]
pub struct GraphicalInstantaneousTempoExpression {
    pub tempo_expression: AbstractTempoExpressionRef,
}

impl GraphicalInstantaneousTempoExpression {
    /// `new GraphicalInstantaneousTempoExpression(tempoExpression, label)`: the staff line is the
    /// data object of the label's parent box.
    pub fn create(
        g: &mut GraphicalMusicSheet,
        tempo_expression: AbstractTempoExpressionRef,
        label: GraphicalLabelIx,
    ) -> GraphicalExpressionIx {
        let label_parent = g.boxes[g[label].position_and_shape].parent();
        let staff_line = match label_parent.and_then(|p| g.boxes[p].data_object()) {
            Some(GraphicalObjectRef::StaffLine(sl)) => sl,
            _ => panic!("GraphicalInstantaneousTempoExpression: the label's parent is not a staff line"),
        };
        let parent_measure = tempo_expression.base(&g.sheet).base.parent_measure;
        let ix = GraphicalExpression::create(
            g,
            staff_line,
            GraphicalExpressionKind::InstantaneousTempo(GraphicalInstantaneousTempoExpression { tempo_expression }),
            parent_measure,
        );
        g[ix].label = Some(label);
        ix
    }
}
