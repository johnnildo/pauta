//! Port of `src/MusicalScore/Graphical/GraphicalTie.ts` (OSMD 1.9.7).

use crate::musical_score::graphical::ix::{GraphicalMeasureIx, GraphicalNoteIx};
use crate::musical_score::ix::TieIx;

#[derive(Clone, Debug)]
pub struct GraphicalTie {
    pub tie: TieIx,
    pub start_note: Option<GraphicalNoteIx>,
    pub end_note: Option<GraphicalNoteIx>,
    pub vf: VexFlowTiePart,
}

/// VexFlow part: filled in phase B (`vfTie: VF.StaveTie`).
#[derive(Clone, Debug, Default)]
pub struct VexFlowTiePart {
    /// `vfTie`: the StaveTie, kept in the start measure's `vf_ties` (measure, index).
    pub vf_tie: Option<(GraphicalMeasureIx, usize)>,
}

impl GraphicalTie {
    pub fn new(tie: TieIx, start: Option<GraphicalNoteIx>, end: Option<GraphicalNoteIx>) -> Self {
        GraphicalTie { tie, start_note: start, end_note: end, vf: VexFlowTiePart::default() }
    }
}
