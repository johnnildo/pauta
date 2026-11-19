//! Port of `src/MusicalScore/MusicSource/Repetition.ts` (OSMD 1.9.7).
//!
//! `RepetitionEndingPart`s are shared between `endingParts` and `endingIndexDict` in OSMD;
//! here the dict holds indices into [`Repetition::ending_parts`].

use std::collections::BTreeMap;

use crate::common::data_objects::Fraction;
use crate::musical_score::ix::*;
use crate::musical_score::music_sheet::MusicSheet;
use crate::musical_score::music_source::part_list_entry::PartListEntry;
use crate::musical_score::music_source::source_music_part::SourceMusicPart;

#[derive(Clone, Debug)]
pub struct Repetition {
    pub base: PartListEntry,
    pub start_marker: Option<RepetitionInstructionIx>,
    pub end_marker: Option<RepetitionInstructionIx>,
    pub forward_jump_instruction: Option<RepetitionInstructionIx>,
    pub skip_repetition: bool,
    user_number_of_repetitions: f64,
    backward_jump_instructions: Vec<RepetitionInstructionIx>,
    ending_parts: Vec<RepetitionEndingPart>,
    /// Ending number to index in `ending_parts`; integer keys, so ascending order.
    ending_index_dict: BTreeMap<i64, usize>,
    pub visibles: Vec<bool>,
    from_words: bool,
    repetiton_iteration_order: Vec<f64>,
    number_of_endings: f64,
    virtual_overall_repetition: bool,
}

impl Repetition {
    pub fn new(virtual_overall_repetition: bool) -> Repetition {
        Repetition {
            base: PartListEntry::default(),
            start_marker: None,
            end_marker: None,
            forward_jump_instruction: None,
            skip_repetition: false,
            user_number_of_repetitions: 0.0,
            backward_jump_instructions: Vec::new(),
            ending_parts: Vec::new(),
            ending_index_dict: BTreeMap::new(),
            visibles: Vec::new(),
            from_words: false,
            repetiton_iteration_order: Vec::new(),
            number_of_endings: 1.0,
            virtual_overall_repetition,
        }
    }

    pub fn backward_jump_instructions(&self) -> &[RepetitionInstructionIx] {
        &self.backward_jump_instructions
    }

    pub fn backward_jump_instructions_mut(&mut self) -> &mut Vec<RepetitionInstructionIx> {
        &mut self.backward_jump_instructions
    }

    pub fn ending_index_dict(&self) -> &BTreeMap<i64, usize> {
        &self.ending_index_dict
    }

    pub fn ending_parts(&self) -> &[RepetitionEndingPart] {
        &self.ending_parts
    }

    pub fn ending_part(&self, ending_number: i64) -> Option<&RepetitionEndingPart> {
        self.ending_index_dict.get(&ending_number).map(|&i| &self.ending_parts[i])
    }

    pub fn default_number_of_repetitions(&self, sheet: &MusicSheet) -> f64 {
        let default_number = if self.virtual_overall_repetition { 1.0 } else { 2.0 };
        f64::max(
            f64::max(default_number, self.ending_index_dict.len() as f64),
            self.check_repetition_for_multiple_lyric_verses(sheet),
        )
    }

    pub fn user_number_of_repetitions(&self) -> f64 {
        self.user_number_of_repetitions
    }

    pub fn set_user_number_of_repetitions(&mut self, value: f64) {
        self.user_number_of_repetitions = value;
        self.repetiton_iteration_order.clear();
        let endings_diff = value - self.number_of_endings;
        let mut i = 1.0;
        while i <= value {
            if i <= endings_diff {
                self.repetiton_iteration_order.push(1.0);
            } else {
                self.repetiton_iteration_order.push(i - endings_diff);
            }
            i += 1.0;
        }
    }

    /// Measure index to jump to in this iteration (1-based), -1 for none; -2 (Fine) ends the
    /// piece.
    pub fn get_forward_jump_target_for_iteration(&self, iteration: usize) -> i64 {
        let ending_index = iteration.checked_sub(1).and_then(|i| self.repetiton_iteration_order.get(i));
        match ending_index.filter(|e| e.fract() == 0.0).and_then(|&e| self.ending_part(e as i64)) {
            Some(part) => part.part.start_index(),
            None => -1,
        }
    }

    pub fn get_backward_jump_target(&self, sheet: &MusicSheet) -> usize {
        self.start_index(sheet)
    }

    pub fn set_endings_start_index(&mut self, ending_numbers: &[i64], start_index: i64) {
        let part = RepetitionEndingPart::new(SourceMusicPart::new(Some(start_index), Some(start_index)));
        self.ending_parts.push(part);
        let ix = self.ending_parts.len() - 1;
        for &ending_number in ending_numbers {
            self.ending_index_dict.insert(ending_number, ix);
            self.ending_parts[ix].ending_indices.push(ending_number);
            if self.number_of_endings < ending_number as f64 {
                self.number_of_endings = ending_number as f64;
            }
        }
    }

    pub fn set_ending_start_index(&mut self, ending_number: i64, start_index: i64) {
        let part = RepetitionEndingPart::new(SourceMusicPart::new(Some(start_index), Some(start_index)));
        self.ending_parts.push(part);
        let ix = self.ending_parts.len() - 1;
        self.ending_index_dict.insert(ending_number, ix);
        self.ending_parts[ix].ending_indices.push(ending_number);
        if self.number_of_endings < ending_number as f64 {
            self.number_of_endings = ending_number as f64;
        }
    }

    pub fn set_ending_end_index(&mut self, ending_number: i64, end_index: i64) {
        if let Some(&ix) = self.ending_index_dict.get(&ending_number) {
            self.ending_parts[ix].part.set_end_index(end_index);
        }
    }

    pub fn number_of_endings(&self) -> f64 {
        self.number_of_endings
    }

    pub fn from_words(&self) -> bool {
        self.from_words
    }

    pub fn set_from_words(&mut self, value: bool) {
        self.from_words = value;
    }

    pub fn absolute_timestamp(&self, sheet: &MusicSheet) -> Fraction {
        Fraction::create_from_fraction(&sheet.source_measures[self.start_index(sheet)].absolute_timestamp)
    }

    pub fn start_index(&self, sheet: &MusicSheet) -> usize {
        sheet.repetition_instruction(self.start_marker.expect("Repetition.startMarker")).measure_index
    }

    pub fn end_index(&self, sheet: &MusicSheet) -> usize {
        let Some(&last) = self.backward_jump_instructions.last() else { return self.start_index(sheet) };
        let result = sheet.repetition_instruction(last).measure_index;
        match self.ending_part(self.number_of_endings as i64) {
            Some(part) => usize::try_from(part.part.end_index()).map_or(result, |end| end.max(result)),
            None => result,
        }
    }

    /// OSMD indexes the measure's containers by staff index and counts verses with
    /// `LyricsEntries.keys.length` (the arity of a method, 0), so this is always 0.
    fn check_repetition_for_multiple_lyric_verses(&self, _sheet: &MusicSheet) -> f64 {
        0.0
    }

    pub fn first_source_measure_number(&self, sheet: &MusicSheet) -> usize {
        sheet.source_measure(self.base.get_first_source_measure().expect("PartListEntry.startIndex")).measure_number
    }

    pub fn last_source_measure_number(&self, sheet: &MusicSheet) -> usize {
        sheet.source_measure(self.base.get_last_source_measure().expect("PartListEntry.endIndex")).measure_number
    }

    pub fn covers_identical_measures(&self, sheet: &MusicSheet, other: &Repetition) -> bool {
        self.start_index(sheet) == other.start_index(sheet) && self.end_index(sheet) == other.end_index(sheet)
    }

    pub fn remove_from_repetition_instructions(sheet: &mut MusicSheet, this: RepetitionIx) {
        let rep = sheet.repetition(this).clone();
        for ix in rep.start_marker.into_iter().chain(rep.end_marker).chain(rep.backward_jump_instructions) {
            sheet.repetition_instruction_mut(ix).parent_repetition = None;
        }
    }
}

#[derive(Clone, Debug)]
pub struct RepetitionEndingPart {
    pub part: SourceMusicPart,
    pub ending_indices: Vec<i64>,
}

impl RepetitionEndingPart {
    pub fn new(ending_part: SourceMusicPart) -> Self {
        RepetitionEndingPart { part: ending_part, ending_indices: Vec::new() }
    }
}

impl std::fmt::Display for RepetitionEndingPart {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let parts: Vec<String> = self.ending_indices.iter().map(i64::to_string).collect();
        f.write_str(&parts.join(", "))
    }
}
