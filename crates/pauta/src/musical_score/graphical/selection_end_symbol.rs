//! Port of `src/MusicalScore/Graphical/SelectionEndSymbol.ts` (OSMD 1.9.7).
//!
//! DIVERGENCE: as in `SelectionStartSymbol`, OSMD writes into empty array slots
//! (`new Array(3)`, `new Array(8)`) and throws; the points are created as intended here.

use crate::common::data_objects::PointF2D;
use crate::musical_score::graphical::drawing_enums::OutlineAndFillStyleEnum;
use crate::musical_score::graphical::graphical_line::GraphicalLine;
use crate::musical_score::graphical::graphical_music_sheet::GraphicalMusicSheet;
use crate::musical_score::graphical::graphical_object::GraphicalObjectRef;
use crate::musical_score::graphical::ix::{BoundingBoxIx, MusicSystemIx};

#[derive(Clone, Debug)]
pub struct SelectionEndSymbol {
    pub position_and_shape: BoundingBoxIx,
    pub vertical_line: GraphicalLine,
    pub arrows: Vec<Vec<PointF2D>>,
    pub arrowlines: Vec<Vec<PointF2D>>,
}

impl SelectionEndSymbol {
    pub fn new(g: &mut GraphicalMusicSheet, system: MusicSystemIx, x_position: f64) -> Self {
        let x_coordinate = x_position;
        let y_coordinate = g.boxes[g[system].position_and_shape].absolute_position().y;
        let line_thickness = 0.4;
        let staff_lines = g[system].staff_lines.clone();
        let last = *staff_lines.last().expect("SelectionEndSymbol: system without staff lines");
        let height = g.boxes[g[last].position_and_shape].relative_position().y + 4.0;
        let vertical_line = GraphicalLine::new(
            PointF2D::new(x_coordinate, y_coordinate),
            PointF2D::new(x_coordinate, y_coordinate + height),
            line_thickness,
            OutlineAndFillStyleEnum::SelectionSymbol,
            None,
        );
        let mut arrows = Vec::new();
        let mut arrowlines = Vec::new();
        for staff_line in staff_lines {
            let mut anchor = PointF2D::new(
                x_coordinate,
                y_coordinate + g.boxes[g[staff_line].position_and_shape].relative_position().y,
            );
            anchor.y -= 0.2;
            arrows.push(vec![
                PointF2D::new(anchor.x - 3.0, anchor.y + 1.2),
                PointF2D::new(anchor.x - 2.0, anchor.y + 0.4),
                PointF2D::new(anchor.x - 2.0, anchor.y + 2.0),
            ]);
            let arrow_thickness = 0.8;
            anchor.x -= 0.1;
            anchor.y += 0.3;
            let hilfs_var = 0.2;
            let p0 = PointF2D::new(anchor.x - 2.0, anchor.y + 1.5 - hilfs_var);
            let p1 = PointF2D::new(anchor.x - 1.0, anchor.y + 1.5 - hilfs_var);
            let p2 = PointF2D::new(anchor.x - 1.0, anchor.y + 2.5);
            let p3 = PointF2D::new(anchor.x - 2.0, anchor.y + 2.5);
            let p4 = PointF2D::new(p0.x, p0.y - arrow_thickness);
            let p5 = PointF2D::new(p4.x + arrow_thickness + 1.0, p4.y);
            let p6 = PointF2D::new(p5.x, p3.y + arrow_thickness);
            let p7 = PointF2D::new(p3.x, p6.y);
            arrowlines.push(vec![p0, p1, p2, p3, p4, p5, p6, p7]);
        }
        let bb = g.boxes.create(Some(GraphicalObjectRef::SelectionEndSymbol), None, false);
        let b = &mut g.boxes[bb];
        b.set_absolute_position(PointF2D::new(x_coordinate, y_coordinate));
        b.set_border_left(-line_thickness);
        b.set_border_right(4.0);
        b.set_border_bottom(height);
        SelectionEndSymbol { position_and_shape: bb, vertical_line, arrows, arrowlines }
    }
}
