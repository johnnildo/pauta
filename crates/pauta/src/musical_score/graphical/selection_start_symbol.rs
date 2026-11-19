//! Port of `src/MusicalScore/Graphical/SelectionStartSymbol.ts` (OSMD 1.9.7).
//!
//! DIVERGENCE: OSMD fills `new Array(7)` by writing `arrowPoints[i].x` into the empty slots,
//! a TypeError on the first staff line, so the constructor never completes there (and
//! `arrows` is never initialised). Nothing in OSMD constructs it; here the points are created
//! as intended.

use crate::common::data_objects::PointF2D;
use crate::musical_score::graphical::drawing_enums::OutlineAndFillStyleEnum;
use crate::musical_score::graphical::graphical_line::GraphicalLine;
use crate::musical_score::graphical::graphical_music_sheet::GraphicalMusicSheet;
use crate::musical_score::graphical::graphical_object::GraphicalObjectRef;
use crate::musical_score::graphical::ix::{BoundingBoxIx, MusicSystemIx};

#[derive(Clone, Debug)]
pub struct SelectionStartSymbol {
    pub position_and_shape: BoundingBoxIx,
    pub vertical_line: GraphicalLine,
    pub arrows: Vec<Vec<PointF2D>>,
}

impl SelectionStartSymbol {
    pub fn new(g: &mut GraphicalMusicSheet, system: MusicSystemIx, x_position: f64) -> Self {
        let x_coordinate = x_position;
        let y_coordinate = g.boxes[g[system].position_and_shape].absolute_position().y;
        let line_thickness = 0.4;
        let staff_lines = g[system].staff_lines.clone();
        let last = *staff_lines.last().expect("SelectionStartSymbol: system without staff lines");
        let height = g.boxes[g[last].position_and_shape].relative_position().y + 4.0;
        let vertical_line = GraphicalLine::new(
            PointF2D::new(x_coordinate, y_coordinate),
            PointF2D::new(x_coordinate, y_coordinate + height),
            line_thickness,
            OutlineAndFillStyleEnum::SelectionSymbol,
            None,
        );
        let mut arrows = Vec::new();
        for staff_line in staff_lines {
            let anchor = PointF2D::new(
                x_coordinate,
                y_coordinate + g.boxes[g[staff_line].position_and_shape].relative_position().y,
            );
            arrows.push(vec![
                PointF2D::new(anchor.x + 4.0, anchor.y + 2.0),
                PointF2D::new(anchor.x + 2.5, anchor.y + 0.5),
                PointF2D::new(anchor.x + 2.5, anchor.y + 1.3),
                PointF2D::new(anchor.x + 1.0, anchor.y + 1.3),
                PointF2D::new(anchor.x + 1.0, anchor.y + 2.7),
                PointF2D::new(anchor.x + 2.5, anchor.y + 2.7),
                PointF2D::new(anchor.x + 2.5, anchor.y + 3.5),
            ]);
        }
        let bb = g.boxes.create(Some(GraphicalObjectRef::SelectionStartSymbol), None, false);
        let b = &mut g.boxes[bb];
        b.set_absolute_position(PointF2D::new(x_coordinate, y_coordinate));
        b.set_border_left(-line_thickness);
        b.set_border_right(4.0);
        b.set_border_bottom(height);
        SelectionStartSymbol { position_and_shape: bb, vertical_line, arrows }
    }
}
