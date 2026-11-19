//! Port of `src/MusicalScore/MusicSource/PartListEntry.ts` (OSMD 1.9.7): the base fields
//! shared by [`Repetition`](super::repetition::Repetition) and
//! [`SourceMusicPart`](super::source_music_part::SourceMusicPart), embedded in each.
//! Indices are signed: RepetitionCalculator stores -1 and -2 in ending parts.

use crate::common::data_objects::Fraction;
use crate::musical_score::ix::*;

#[derive(Clone, Debug)]
pub struct PartListEntry {
    pub absolute_timestamp: Option<Fraction>,
    pub start_index: Option<i64>,
    pub end_index: Option<i64>,
    pub enrolled_timestamps: Vec<Fraction>,
    pub visible: bool,
}

impl Default for PartListEntry {
    fn default() -> Self {
        PartListEntry {
            absolute_timestamp: None,
            start_index: None,
            end_index: None,
            enrolled_timestamps: Vec::new(),
            visible: true,
        }
    }
}

impl PartListEntry {
    pub fn get_first_source_measure(&self) -> Option<SourceMeasureIx> {
        self.start_index.and_then(|i| usize::try_from(i).ok()).map(SourceMeasureIx::new)
    }

    pub fn get_last_source_measure(&self) -> Option<SourceMeasureIx> {
        self.end_index.and_then(|i| usize::try_from(i).ok()).map(SourceMeasureIx::new)
    }
}
