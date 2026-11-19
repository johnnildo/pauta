//! Port of `src/MusicalScore/MusicSource/SourceMusicPart.ts` (OSMD 1.9.7).

use crate::common::data_objects::Fraction;
use crate::musical_score::ix::*;
use crate::musical_score::music_sheet::MusicSheet;
use crate::musical_score::music_source::part_list_entry::PartListEntry;

#[derive(Clone, Debug, Default)]
pub struct SourceMusicPart {
    pub base: PartListEntry,
    pub parent_repetition: Option<RepetitionIx>,
}

impl SourceMusicPart {
    pub fn new(start_index: Option<usize>, end_index: Option<usize>) -> Self {
        SourceMusicPart {
            base: PartListEntry { start_index, end_index, ..Default::default() },
            parent_repetition: None,
        }
    }

    pub fn measures_count(&self) -> usize {
        self.end_index() + 1 - self.start_index()
    }

    pub fn start_index(&self) -> usize {
        self.base.start_index.expect("SourceMusicPart.StartIndex")
    }

    pub fn end_index(&self) -> usize {
        self.base.end_index.expect("SourceMusicPart.EndIndex")
    }

    pub fn absolute_timestamp(&self, sheet: &MusicSheet) -> Fraction {
        Fraction::create_from_fraction(&sheet.source_measures[self.start_index()].absolute_timestamp)
    }

    pub fn set_start_index(&mut self, start_index: usize) {
        self.base.start_index = Some(start_index);
    }

    pub fn set_end_index(&mut self, index: usize) {
        self.base.end_index = Some(index);
    }
}
