//! Port of `src/MusicalScore/Graphical/SelectionEndSymbol.ts` (OSMD 1.9.7).

use crate::common::data_objects::PointF2D;
use crate::musical_score::graphical::graphical_line::GraphicalLine;
use crate::musical_score::graphical::ix::BoundingBoxIx;

#[derive(Clone, Debug)]
pub struct SelectionEndSymbol {
    pub position_and_shape: BoundingBoxIx,
    pub vertical_line: GraphicalLine,
    pub arrows: Vec<Vec<PointF2D>>,
    pub arrowlines: Vec<Vec<PointF2D>>,
}

// TODO(fork A): constructor.
