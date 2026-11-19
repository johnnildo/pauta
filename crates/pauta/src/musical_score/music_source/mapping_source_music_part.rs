//! Port of `src/MusicalScore/MusicSource/MappingSourceMusicPart.ts` (OSMD 1.9.7).

use std::cmp::Ordering;

use crate::common::data_objects::Fraction;
use crate::musical_score::ix::*;
use crate::musical_score::music_sheet::MusicSheet;
use crate::musical_score::music_source::source_music_part::SourceMusicPart;

#[derive(Clone, Debug)]
pub struct MappingSourceMusicPart {
    source_music_part: SourceMusicPart,
    /// Both `parentRepetition` and `parentPartListEntry` in OSMD (always the same object).
    parent_repetition: Option<RepetitionIx>,
    start_timestamp: Fraction,
    repetition_run: i32,
    is_ending: bool,
}

impl MappingSourceMusicPart {
    pub fn new(
        source_music_part: SourceMusicPart,
        start_timestamp: Fraction,
        parent_part_list_entry: Option<RepetitionIx>,
        repetition_run: i32,
        is_ending: bool,
    ) -> Self {
        MappingSourceMusicPart {
            source_music_part,
            parent_repetition: parent_part_list_entry,
            start_timestamp: Fraction::create_from_fraction(&start_timestamp),
            repetition_run,
            is_ending,
        }
    }

    pub fn is_repetition(&self) -> bool {
        self.parent_repetition.is_some()
    }

    pub fn is_ending(&self) -> bool {
        self.is_ending
    }

    pub fn is_last_repetition_run(&self, sheet: &MusicSheet) -> bool {
        self.parent_repetition
            .is_some_and(|r| f64::from(self.repetition_run + 1) == sheet.repetition(r).user_number_of_repetitions())
    }

    pub fn repetition_run(&self) -> i32 {
        self.repetition_run
    }

    pub fn parent_part_list_entry(&self) -> Option<RepetitionIx> {
        self.parent_repetition
    }

    pub fn source_music_part(&self) -> &SourceMusicPart {
        &self.source_music_part
    }

    pub fn start_timestamp(&self) -> Fraction {
        self.start_timestamp
    }

    pub fn compare_to(&self, comp: Option<&MappingSourceMusicPart>) -> Ordering {
        match comp {
            Some(c) => self.start_timestamp.compare_to(&c.start_timestamp),
            None => Ordering::Greater,
        }
    }
}
