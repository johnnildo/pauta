//! Port of `src/MusicalScore/VoiceData/VerticalSourceStaffEntryContainer.ts` (OSMD 1.9.7).
//! The DOM `Comment[]` list OSMD never fills is left out.

use crate::common::data_objects::Fraction;
use crate::musical_score::ix::*;
use crate::musical_score::music_sheet::MusicSheet;

/// The staff entries at one timestamp across all staves; indexed by global staff index.
#[derive(Clone, Debug)]
pub struct VerticalSourceStaffEntryContainer {
    pub timestamp: Fraction,
    pub staff_entries: Vec<Option<SourceStaffEntryIx>>,
    pub parent_measure: SourceMeasureIx,
}

impl VerticalSourceStaffEntryContainer {
    pub fn new(parent_measure: SourceMeasureIx, timestamp: Fraction, size: usize) -> Self {
        VerticalSourceStaffEntryContainer { timestamp, staff_entries: vec![None; size], parent_measure }
    }

    /// `$get$`; out of range reads `undefined` as in JS.
    pub fn get(&self, index: usize) -> Option<SourceStaffEntryIx> {
        self.staff_entries.get(index).copied().flatten()
    }

    /// `$set$`; JS arrays grow on assignment past the end.
    pub fn set(&mut self, index: usize, value: Option<SourceStaffEntryIx>) {
        if index >= self.staff_entries.len() {
            self.staff_entries.resize(index + 1, None);
        }
        self.staff_entries[index] = value;
    }

    pub fn get_absolute_timestamp(&self, sheet: &MusicSheet) -> Fraction {
        Fraction::plus(self.timestamp, sheet.source_measure(self.parent_measure).absolute_timestamp)
    }
}
