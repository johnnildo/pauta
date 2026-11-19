//! Port of `src/MusicalScore/Graphical/GraphicalUnknownExpression.ts` (OSMD 1.9.7).

use crate::musical_score::graphical::abstract_graphical_expression::{GraphicalExpression, GraphicalExpressionKind};
use crate::musical_score::graphical::graphical_music_sheet::GraphicalMusicSheet;
use crate::musical_score::graphical::ix::*;
use crate::musical_score::graphical::sky_bottom_line_calculator::SkyBottomLineCalculator;
use crate::musical_score::ix::{MultiExpressionIx, SourceMeasureIx};
use crate::musical_score::voice_data::expressions::{AbstractExpression, PlacementEnum};

#[derive(Clone, Debug)]
pub struct GraphicalUnknownExpression {
    /// `new AbstractExpression(placement)`, owned by the graphical expression.
    pub expression: AbstractExpression,
    pub source_multi_expression: Option<MultiExpressionIx>,
}

impl GraphicalUnknownExpression {
    /// `new GraphicalUnknownExpression(staffLine, label, placement, measure, sourceMultiExpression)`.
    pub fn create(
        g: &mut GraphicalMusicSheet,
        staff_line: StaffLineIx,
        label: GraphicalLabelIx,
        placement: PlacementEnum,
        measure: Option<SourceMeasureIx>,
        source_multi_expression: Option<MultiExpressionIx>,
    ) -> GraphicalExpressionIx {
        let ix = GraphicalExpression::create(
            g,
            staff_line,
            GraphicalExpressionKind::Unknown(GraphicalUnknownExpression {
                expression: AbstractExpression::new(placement),
                source_multi_expression,
            }),
            measure,
        );
        g[ix].label = Some(label);
        ix
    }

    /// `Err` where `updateInRange` throws in OSMD (an inverted range).
    pub fn update_sky_bottom_line(g: &mut GraphicalMusicSheet, this: GraphicalExpressionIx) -> Result<(), String> {
        let staff_line = g[this].parent_staff_line;
        let label = g[this].label.expect("GraphicalUnknownExpression without label");
        let lb = &g.boxes[g[label].position_and_shape];
        let left = lb.relative_position().x + lb.border_margin_left();
        let right = lb.relative_position().x + lb.border_margin_right();
        let y_above = lb.border_margin_top() + lb.relative_position().y;
        let y_below = lb.border_margin_bottom() + lb.relative_position().y;
        match GraphicalExpression::placement(g, this) {
            PlacementEnum::Above => {
                SkyBottomLineCalculator::update_sky_line_in_range(g, staff_line, left, right, y_above)
            }
            PlacementEnum::Below => {
                SkyBottomLineCalculator::update_bottom_line_in_range(g, staff_line, left, right, y_below)
            }
            _ => Ok(()), // OSMD logs an error
        }
    }
}
