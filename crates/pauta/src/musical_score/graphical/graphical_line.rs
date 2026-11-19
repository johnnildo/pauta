//! Port of `src/MusicalScore/Graphical/GraphicalLine.ts` (OSMD 1.9.7).
//!
//! Lines are values owned by whatever holds them (staff line, expression, cursor list).
//! `SVGElement` is left out (no DOM).

use crate::common::data_objects::PointF2D;
use crate::musical_score::graphical::drawing_enums::OutlineAndFillStyleEnum;

#[derive(Clone, Debug, PartialEq)]
pub struct GraphicalLine {
    pub style_id: OutlineAndFillStyleEnum,
    pub start: PointF2D,
    pub end: PointF2D,
    pub width: f64,
    /// Overrides `style_id` when set.
    pub color_hex: Option<String>,
}

impl GraphicalLine {
    pub fn new(
        start: PointF2D,
        end: PointF2D,
        width: f64,
        style_enum: OutlineAndFillStyleEnum,
        color_hex: Option<String>,
    ) -> GraphicalLine {
        GraphicalLine { style_id: style_enum, start, end, width, color_hex }
    }

    /// `new GraphicalLine(start, end)`: width 0, base writing colour.
    pub fn with_defaults(start: PointF2D, end: PointF2D) -> GraphicalLine {
        GraphicalLine::new(start, end, 0.0, OutlineAndFillStyleEnum::BaseWritingColor, None)
    }
}
