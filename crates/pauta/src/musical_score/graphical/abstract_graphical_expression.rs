//! Port of `src/MusicalScore/Graphical/AbstractGraphicalExpression.ts` (OSMD 1.9.7).
//!
//! The closed set of subclasses is [`GraphicalExpressionKind`]; the subclass fields live in
//! the payload types of their own modules. The constructor's side effect (appending to the
//! staff line's `AbstractExpressions`) is in [`GraphicalExpression::create`].

use crate::musical_score::graphical::graphical_continuous_dynamic_expression::GraphicalContinuousDynamicExpression;
use crate::musical_score::graphical::graphical_instantaneous_dynamic_expression::GraphicalInstantaneousDynamicExpression;
use crate::musical_score::graphical::graphical_instantaneous_tempo_expression::GraphicalInstantaneousTempoExpression;
use crate::musical_score::graphical::graphical_music_sheet::GraphicalMusicSheet;
use crate::musical_score::graphical::graphical_object::GraphicalObjectRef;
use crate::musical_score::graphical::graphical_unknown_expression::GraphicalUnknownExpression;
use crate::musical_score::graphical::ix::*;
use crate::musical_score::ix::SourceMeasureIx;

#[derive(Clone, Debug)]
pub struct GraphicalExpression {
    pub position_and_shape: BoundingBoxIx,
    pub label: Option<GraphicalLabelIx>,
    pub parent_staff_line: StaffLineIx,
    /// Can be undefined.
    pub parent_measure: Option<SourceMeasureIx>,
    /// The subclass, with the source expression (`expression`).
    pub kind: GraphicalExpressionKind,
}

#[derive(Clone, Debug)]
pub enum GraphicalExpressionKind {
    ContinuousDynamic(GraphicalContinuousDynamicExpression),
    InstantaneousDynamic(GraphicalInstantaneousDynamicExpression),
    InstantaneousTempo(GraphicalInstantaneousTempoExpression),
    Unknown(GraphicalUnknownExpression),
}

impl GraphicalExpression {
    /// The `AbstractGraphicalExpression` constructor: a box under the staff line, appended to
    /// the staff line's `AbstractExpressions`.
    pub fn create(
        g: &mut GraphicalMusicSheet,
        parent_staff_line: StaffLineIx,
        kind: GraphicalExpressionKind,
        parent_measure: Option<SourceMeasureIx>,
    ) -> GraphicalExpressionIx {
        let ix = GraphicalExpressionIx::new(g.expressions.len());
        let parent_box = g[parent_staff_line].position_and_shape;
        let bb = g.boxes.create(Some(GraphicalObjectRef::Expression(ix)), Some(parent_box), false);
        g.expressions.push(GraphicalExpression {
            position_and_shape: bb,
            label: None,
            parent_staff_line,
            parent_measure,
            kind,
        });
        g[parent_staff_line].abstract_expressions.push(ix);
        ix
    }

    // TODO(fork D): Placement, SourceExpression, updateSkyBottomLine dispatch.
}
