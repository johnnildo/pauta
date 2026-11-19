//! Port of `src/MusicalScore/Graphical/GraphicalGlissando.ts` (OSMD 1.9.7) together with
//! `VexFlow/VexFlowGlissando.ts`'s field.

use crate::musical_score::graphical::graphical_line::GraphicalLine;
use crate::musical_score::graphical::ix::{GraphicalStaffEntryIx, StaffLineIx};
use crate::musical_score::ix::GlissandoIx;

#[derive(Clone, Debug)]
pub struct GraphicalGlissando {
    pub glissando: GlissandoIx,
    pub line: Option<GraphicalLine>,
    pub staff_entries: Vec<GraphicalStaffEntryIx>,
    pub staff_line: Option<StaffLineIx>,
    pub width: Option<f64>,
    /// VexFlow colour format; undefined = black.
    pub color: Option<String>,
    pub vf: VexFlowGlissandoPart,
}

/// VexFlow part: filled in phase B (`vfTie: VF.StaveTie`).
#[derive(Clone, Debug, Default)]
pub struct VexFlowGlissandoPart {}

impl GraphicalGlissando {
    pub fn new(glissando: GlissandoIx) -> Self {
        GraphicalGlissando {
            glissando,
            line: None,
            staff_entries: Vec::new(),
            staff_line: None,
            width: None,
            color: None,
            vf: VexFlowGlissandoPart::default(),
        }
    }

    // TODO(fork C): calculateLine.
}
