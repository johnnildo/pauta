//! Port of `src/MusicalScore/Graphical/GraphicalPedal.ts` (OSMD 1.9.7) together with the
//! non-VexFlow fields of `VexFlow/VexFlowPedal.ts`.

use crate::musical_score::graphical::ix::{BoundingBoxIx, GraphicalMeasureIx, GraphicalVoiceEntryIx};
use crate::musical_score::graphical::music_symbol::MusicSymbol;
use crate::musical_score::ix::PedalIx;

#[derive(Clone, Debug)]
pub struct GraphicalPedal {
    pub position_and_shape: BoundingBoxIx,
    pub get_pedal: PedalIx,
    pub pedal_symbol: MusicSymbol,
    // VexFlowPedal
    pub depress_text: Option<String>,
    pub release_text: Option<String>,
    pub start_vf_voice_entry: Option<GraphicalVoiceEntryIx>,
    pub end_vf_voice_entry: Option<GraphicalVoiceEntryIx>,
    pub end_measure: Option<GraphicalMeasureIx>,
    pub change_begin: bool,
    pub change_end: bool,
    pub line: f64,
    pub end_symbol_position_and_shape: Option<BoundingBoxIx>,
    pub vf: VexFlowPedalPart,
}

/// VexFlow part: filled in phase B (`VexFlowPedal`: `startNote`, `endNote`
/// (`VF.StemmableNote`), `vfStyle: VF.PedalMarking.Styles`, and the open begin/end flags the
/// constructor takes).
#[derive(Clone, Debug, Default)]
pub struct VexFlowPedalPart {}

// TODO(fork D): constructor + setSymbol.
