//! Temporary stand-ins for the MusicSheetCalculator.ts methods of lines 2131-3974 (fork P2),
//! with the signatures the first half calls. P2 deletes this file when it integrates.

#![allow(unused_variables)]

use crate::common::data_objects::{Fraction, PointF2D};
use crate::musical_score::graphical::accidental_calculator::AccidentalCalculator;
use crate::musical_score::graphical::graphical_music_sheet::GraphicalMusicSheet;
use crate::musical_score::graphical::ix::*;
use crate::musical_score::graphical::music_sheet_calculator::MusicSheetCalculator;
use crate::musical_score::graphical::octave_shift_params::OctaveShiftParams;
use crate::musical_score::ix::*;
use crate::musical_score::voice_data::instructions::clef_instruction::ClefInstruction;

impl MusicSheetCalculator {
    pub fn create_accidental_calculators(&mut self, g: &mut GraphicalMusicSheet) -> Vec<AccidentalCalculator> {
        todo!("P2")
    }

    #[allow(clippy::ptr_arg)]
    pub fn create_graphical_measures_for_source_measure(
        &mut self,
        g: &mut GraphicalMusicSheet,
        source_measure: SourceMeasureIx,
        accidental_calculators: &mut [AccidentalCalculator],
        open_lyric_words: &mut Vec<LyricsWordIx>,
        open_octave_shifts: &mut [Option<OctaveShiftParams>],
        active_clefs: &mut [ClefInstruction],
    ) -> Vec<Option<GraphicalMeasureIx>> {
        todo!("P2")
    }

    pub fn handle_staff_entries(&mut self, g: &mut GraphicalMusicSheet, staff_is_percussion_array: &[bool]) {
        todo!("P2")
    }

    pub fn calculate_vertical_containers_list(&mut self, g: &mut GraphicalMusicSheet) {
        todo!("P2")
    }

    pub fn set_indices_to_vertical_graphical_containers(&mut self, g: &mut GraphicalMusicSheet) {
        todo!("P2")
    }

    pub fn create_graphical_ties(&mut self, g: &mut GraphicalMusicSheet) {
        todo!("P2")
    }

    pub fn calculate_sheet_label_bounding_boxes(&mut self, g: &mut GraphicalMusicSheet) {
        todo!("P2")
    }

    pub fn max_instr_name_label_length(&mut self, g: &mut GraphicalMusicSheet) -> f64 {
        todo!("P2")
    }

    pub fn optimize_rest_placement(&mut self, g: &mut GraphicalMusicSheet) {
        todo!("P2")
    }

    pub fn calculate_staff_entry_articulation_marks(&mut self, g: &mut GraphicalMusicSheet) {
        todo!("P2")
    }

    pub fn calculate_tie_curves(&mut self, g: &mut GraphicalMusicSheet) {
        todo!("P2")
    }

    pub fn calculate_sky_bottom_lines(&mut self, g: &mut GraphicalMusicSheet) {
        todo!("P2")
    }

    pub fn calculate_fingerings(&mut self, g: &mut GraphicalMusicSheet) {
        todo!("P2")
    }

    pub fn calculate_ornaments(&mut self, g: &mut GraphicalMusicSheet) {
        todo!("P2")
    }

    pub fn calculate_dynamic_expressions(&mut self, g: &mut GraphicalMusicSheet) {
        todo!("P2")
    }

    pub fn calculate_mood_and_unknown_expressions(&mut self, g: &mut GraphicalMusicSheet) {
        todo!("P2")
    }

    pub fn calculate_expression_alignements(&mut self, g: &mut GraphicalMusicSheet) {
        todo!("P2")
    }

    pub fn calculate_octave_shifts(&mut self, g: &mut GraphicalMusicSheet) {
        todo!("P2")
    }

    pub fn calculate_pedals(&mut self, g: &mut GraphicalMusicSheet) {
        todo!("P2")
    }

    pub fn calculate_word_repetition_instructions(&mut self, g: &mut GraphicalMusicSheet) {
        todo!("P2")
    }

    pub fn calculate_repetition_endings(&mut self, g: &mut GraphicalMusicSheet) {
        todo!("P2")
    }

    pub fn calculate_tempo_expressions(&mut self, g: &mut GraphicalMusicSheet) {
        todo!("P2")
    }

    pub fn calculate_rehearsal_marks(&mut self, g: &mut GraphicalMusicSheet) {
        todo!("P2")
    }

    pub fn calculate_lyrics_position(&mut self, g: &mut GraphicalMusicSheet) {
        todo!("P2")
    }

    pub fn calculate_page_labels(&mut self, g: &mut GraphicalMusicSheet, page: GraphicalMusicPageIx) {
        todo!("P2")
    }

    #[allow(clippy::too_many_arguments)]
    pub fn get_relative_position_in_staff_line_from_timestamp(
        &mut self,
        g: &mut GraphicalMusicSheet,
        timestamp: Fraction,
        vertical_index: usize,
        staff_line: StaffLineIx,
        multi_staff_instrument: bool,
        first_visible_measure_relative_x: f64,
        use_staff_entry_border_left: bool,
    ) -> PointF2D {
        todo!("P2")
    }

    pub fn calculate_single_lyric_word(&mut self, g: &mut GraphicalMusicSheet, lyric_entry: GraphicalLyricEntryIx) {
        todo!("P2")
    }

    pub fn calculate_lyric_extend(&mut self, g: &mut GraphicalMusicSheet, lyric_entry: GraphicalLyricEntryIx) {
        todo!("P2")
    }
}
