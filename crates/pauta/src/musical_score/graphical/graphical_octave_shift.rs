//! Port of `src/MusicalScore/Graphical/GraphicalOctaveShift.ts` (OSMD 1.9.7) together with the
//! non-VexFlow fields of `VexFlow/VexFlowOctaveShift.ts`.

use crate::common::data_objects::PointF2D;
use crate::musical_score::graphical::ix::{BoundingBoxIx, GraphicalMeasureIx};
use crate::musical_score::graphical::music_symbol::MusicSymbol;
use crate::musical_score::ix::OctaveShiftIx;

#[derive(Clone, Debug)]
pub struct GraphicalOctaveShift {
    pub position_and_shape: BoundingBoxIx,
    pub get_octave_shift: OctaveShiftIx,
    pub octave_symbol: MusicSymbol,
    pub dashes_start: Option<PointF2D>,
    pub dashes_end: Option<PointF2D>,
    pub ends_on_different_staff_line: bool,
    pub graphical_end_at_measure_end: bool,
    pub end_measure: Option<GraphicalMeasureIx>,
    pub is_first_part: bool,
    pub is_second_part: bool,
    pub vf: VexFlowOctaveShiftPart,
}

/// VexFlow part: filled in phase B (`VexFlowOctaveShift`: `startNote`, `endNote`
/// (`VF.StemmableNote`), `position: VF.TextBracket.Positions`, `supscript`, `text`).
#[derive(Clone, Debug, Default)]
pub struct VexFlowOctaveShiftPart {}

// TODO(fork D): constructor + setSymbol.
