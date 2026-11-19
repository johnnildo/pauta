//! Port of `src/MusicalScore/Graphical/GraphicalRectangle.ts` (OSMD 1.9.7).

use crate::common::data_objects::PointF2D;
use crate::musical_score::graphical::drawing_enums::OutlineAndFillStyleEnum;
use crate::musical_score::graphical::graphical_music_sheet::GraphicalMusicSheet;
use crate::musical_score::graphical::graphical_object::GraphicalObjectRef;
use crate::musical_score::graphical::ix::*;

#[derive(Clone, Debug)]
pub struct GraphicalRectangle {
    pub position_and_shape: BoundingBoxIx,
    pub style: OutlineAndFillStyleEnum,
}

impl GraphicalRectangle {
    pub fn create(
        g: &mut GraphicalMusicSheet,
        upper_left_point: PointF2D,
        lower_right_point: PointF2D,
        parent: Option<BoundingBoxIx>,
        style: OutlineAndFillStyleEnum,
    ) -> GraphicalRectangleIx {
        let ix = GraphicalRectangleIx::new(g.rectangles.len());
        let bb = g.boxes.create(Some(GraphicalObjectRef::Rectangle(ix)), parent, false);
        let b = &mut g.boxes[bb];
        b.set_relative_position(upper_left_point);
        b.set_border_right(lower_right_point.x - upper_left_point.x);
        b.set_border_bottom(lower_right_point.y - upper_left_point.y);
        g.rectangles.push(GraphicalRectangle { position_and_shape: bb, style });
        ix
    }
}
