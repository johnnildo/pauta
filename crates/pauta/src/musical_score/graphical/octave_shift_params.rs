//! Port of `src/MusicalScore/Graphical/OctaveShiftParams.ts` (OSMD 1.9.7).

use crate::common::data_objects::Fraction;
use crate::musical_score::ix::OctaveShiftIx;

#[derive(Clone, Debug)]
pub struct OctaveShiftParams {
    pub get_open_octave_shift: OctaveShiftIx,
    pub get_absolute_start_timestamp: Fraction,
    pub get_absolute_end_timestamp: Fraction,
}

impl OctaveShiftParams {
    pub fn new(
        open_octave_shift: OctaveShiftIx,
        absolute_start_timestamp: Fraction,
        absolute_end_timestamp: Fraction,
    ) -> Self {
        OctaveShiftParams {
            get_open_octave_shift: open_octave_shift,
            get_absolute_start_timestamp: absolute_start_timestamp,
            get_absolute_end_timestamp: absolute_end_timestamp,
        }
    }
}
