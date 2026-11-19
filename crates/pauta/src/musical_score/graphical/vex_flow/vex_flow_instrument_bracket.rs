//! `src/MusicalScore/Graphical/VexFlow/VexFlowInstrumentBracket.ts` and
//! `VexFlowInstrumentBrace.ts` (OSMD 1.9.7): the type only; phase B ports the constructor
//! (`addConnector` on the first measures' staves) and `draw`.

use crate::musical_score::graphical::ix::BoundingBoxIx;

#[derive(Clone, Debug)]
pub struct InstrumentBracket {
    pub position_and_shape: BoundingBoxIx,
    /// `VexFlowInstrumentBrace` rather than `VexFlowInstrumentBracket`.
    pub is_brace: bool,
    pub visible: bool,
    pub vf: VexFlowInstrumentBracketPart,
}

/// VexFlow part: filled in phase B (`vexflowConnector: VF.StaveConnector`).
#[derive(Clone, Debug, Default)]
pub struct VexFlowInstrumentBracketPart {}
