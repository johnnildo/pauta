//! Port of `src/MusicalScore/Graphical/AbstractGraphicalExpression.ts` (OSMD 1.9.7).
//!
//! The closed set of subclasses is [`GraphicalExpressionKind`]; the subclass fields live in
//! the payload types of their own modules, which also hold the subclass constructors. The
//! constructor's side effect (appending to the staff line's `AbstractExpressions`) is in
//! [`GraphicalExpression::create`]. `rules` is `g.sheet.rules`.

use crate::musical_score::graphical::graphical_continuous_dynamic_expression::GraphicalContinuousDynamicExpression;
use crate::musical_score::graphical::graphical_instantaneous_dynamic_expression::GraphicalInstantaneousDynamicExpression;
use crate::musical_score::graphical::graphical_instantaneous_tempo_expression::GraphicalInstantaneousTempoExpression;
use crate::musical_score::graphical::graphical_music_sheet::GraphicalMusicSheet;
use crate::musical_score::graphical::graphical_object::GraphicalObjectRef;
use crate::musical_score::graphical::graphical_unknown_expression::GraphicalUnknownExpression;
use crate::musical_score::graphical::ix::*;
use crate::musical_score::ix::SourceMeasureIx;
use crate::musical_score::voice_data::expressions::{AbstractExpression, PlacementEnum};

#[derive(Clone, Debug)]
pub struct GraphicalExpression {
    pub position_and_shape: BoundingBoxIx,
    /// `Label`: the graphical label, if the expression has one.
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

    /// `SourceExpression`'s base fields (placement, parent measure, XML colour).
    pub fn source_expression(g: &GraphicalMusicSheet, this: GraphicalExpressionIx) -> &AbstractExpression {
        let sheet = &g.sheet;
        match &g[this].kind {
            GraphicalExpressionKind::ContinuousDynamic(c) => &sheet.continuous_dynamic_expression(c.expression).base,
            GraphicalExpressionKind::InstantaneousDynamic(i) => {
                &sheet.instantaneous_dynamic_expression(i.instantaneous_dynamic_expression).base
            }
            GraphicalExpressionKind::InstantaneousTempo(t) => &t.tempo_expression.base(sheet).base,
            GraphicalExpressionKind::Unknown(u) => &u.expression,
        }
    }

    /// `Placement`: the source expression's placement.
    pub fn placement(g: &GraphicalMusicSheet, this: GraphicalExpressionIx) -> PlacementEnum {
        Self::source_expression(g, this).placement
    }

    /// The abstract `updateSkyBottomLine`, dispatched to the subclass.
    /// `Err` where `updateInRange` throws in OSMD (an inverted range).
    pub fn update_sky_bottom_line(g: &mut GraphicalMusicSheet, this: GraphicalExpressionIx) -> Result<(), String> {
        match &g[this].kind {
            GraphicalExpressionKind::ContinuousDynamic(_) => {
                GraphicalContinuousDynamicExpression::update_sky_bottom_line(g, this)
            }
            GraphicalExpressionKind::InstantaneousDynamic(_) => {
                GraphicalInstantaneousDynamicExpression::update_sky_bottom_line(g, this)
            }
            GraphicalExpressionKind::InstantaneousTempo(_) => Ok(()), // not implemented in OSMD
            GraphicalExpressionKind::Unknown(_) => GraphicalUnknownExpression::update_sky_bottom_line(g, this),
        }
    }
}
