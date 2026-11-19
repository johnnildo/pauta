//! Port of `src/MusicalScore/Graphical/GraphicalSlur.ts` (OSMD 1.9.7). `GraphicalSlur extends
//! GraphicalCurve`: the curve is the [`GraphicalSlur::curve`] field. `SVGElement` is left out.

use crate::musical_score::graphical::graphical_curve::GraphicalCurve;
use crate::musical_score::graphical::ix::GraphicalStaffEntryIx;
use crate::musical_score::ix::SlurIx;
use crate::musical_score::voice_data::expressions::PlacementEnum;

#[derive(Clone, Debug)]
pub struct GraphicalSlur {
    pub curve: GraphicalCurve,
    pub slur: SlurIx,
    pub staff_entries: Vec<GraphicalStaffEntryIx>,
    /// Undefined until calculated.
    pub placement: Option<PlacementEnum>,
    pub grace_start: bool,
    pub grace_end: bool,
}

impl GraphicalSlur {
    pub fn new(slur: SlurIx) -> Self {
        GraphicalSlur {
            curve: GraphicalCurve::default(),
            slur,
            staff_entries: Vec::new(),
            placement: None,
            grace_start: false,
            grace_end: false,
        }
    }

    // TODO(fork C): the rest of GraphicalSlur.ts.
}
