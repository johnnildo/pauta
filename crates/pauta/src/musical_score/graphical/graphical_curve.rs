//! Port of `src/MusicalScore/Graphical/GraphicalCurve.ts` (OSMD 1.9.7).

use crate::common::data_objects::PointF2D;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct GraphicalCurve {
    pub bezier_start_pt: PointF2D,
    pub bezier_start_control_pt: PointF2D,
    pub bezier_end_control_pt: PointF2D,
    pub bezier_end_pt: PointF2D,
}

// TODO(fork C): bezier factors (static tables), calculateCurvePointAtIndex.
