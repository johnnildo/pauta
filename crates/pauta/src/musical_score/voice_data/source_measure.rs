//! Port of `src/MusicalScore/VoiceData/SourceMeasure.ts` (OSMD 1.9.7).
//!
//! `Rules` is the sheet's [`EngravingRules`] (passed in where needed); `VerticalMeasureList`
//! (graphical measures) belongs to the layout stream. Methods that follow links are
//! associated functions taking the sheet and the measure's index.

use crate::common::data_objects::Fraction;
use crate::musical_score::graphical::engraving_rules::EngravingRules;
use crate::musical_score::graphical::system_lines_enum::SystemLinesEnum;
use crate::musical_score::ix::*;
use crate::musical_score::music_sheet::MusicSheet;
use crate::musical_score::voice_data::expressions::RehearsalExpression;
use crate::musical_score::voice_data::instructions::abstract_notation_instruction::InstructionKind;
use crate::musical_score::voice_data::instructions::repetition_instruction::{
    AlignmentType, RepetitionInstructionEnum,
};
use crate::musical_score::voice_data::source_staff_entry::SourceStaffEntry;
use crate::musical_score::voice_data::vertical_source_staff_entry_container::VerticalSourceStaffEntryContainer;
use crate::musical_score::voice_data::voice_entry::VoiceEntry;

/// One measure across all instruments and staves, as written (not unrolled for repeats).
#[derive(Clone, Debug)]
pub struct SourceMeasure {
    /// Index in `MusicSheet::source_measures`.
    pub measure_list_index: usize,
    pub ending_bar_style_xml: String,
    pub ending_bar_style_enum: SystemLinesEnum,
    /// The MusicXML asks for a system break here.
    pub print_new_system_xml: bool,
    pub print_new_page_xml: bool,
    pub is_system_start_measure: bool,
    /// Width multiplier, also read from the custom `osmdWidthFactor` measure attribute.
    pub width_factor: f64,
    pub measure_number: usize,
    pub measure_number_xml: Option<i64>,
    pub measure_number_printed: Option<i64>,
    pub rhythm_printed: Option<InstructionIx>,
    /// From `<multiple-rest>`; can be NaN like OSMD's `parseInt`.
    pub multiple_rest_measures: Option<f64>,
    pub absolute_timestamp: Fraction,
    complete_number_of_staves: usize,
    /// Can be 1/1 in a 4/4 measure.
    pub duration: Fraction,
    pub active_time_signature: Option<Fraction>,
    pub has_lyrics: bool,
    pub has_mood_expressions: bool,
    /// Only rests, no other entries.
    pub all_rests: bool,
    pub is_reduced_to_multi_rest: bool,
    pub multiple_rest_measure_number: usize,
    pub staff_linked_expressions: Vec<Vec<MultiExpressionIx>>,
    pub tempo_expressions: Vec<MultiTempoExpressionIx>,
    pub rehearsal_expression: Option<RehearsalExpression>,
    pub vertical_source_staff_entry_containers: Vec<VerticalContainerIx>,
    pub implicit_measure: bool,
    pub has_end_line: bool,
    pub has_end_clef: bool,
    graphical_measure_errors: Vec<bool>,
    /// Indexed by global staff index; JS arrays, so they grow on assignment.
    pub first_instructions_staff_entries: Vec<Option<SourceStaffEntryIx>>,
    pub last_instructions_staff_entries: Vec<Option<SourceStaffEntryIx>>,
    pub first_repetition_instructions: Vec<RepetitionInstructionIx>,
    pub last_repetition_instructions: Vec<RepetitionInstructionIx>,
    pub tempo_in_bpm: f64,
}

impl SourceMeasure {
    pub fn new(complete_number_of_staves: usize) -> SourceMeasure {
        SourceMeasure {
            measure_list_index: 0,
            ending_bar_style_xml: String::new(),
            ending_bar_style_enum: SystemLinesEnum::SingleThin,
            print_new_system_xml: false,
            print_new_page_xml: false,
            is_system_start_measure: false,
            width_factor: 1.0,
            measure_number: 0,
            measure_number_xml: None,
            measure_number_printed: None,
            rhythm_printed: None,
            multiple_rest_measures: None,
            absolute_timestamp: Fraction::default(),
            complete_number_of_staves,
            duration: Fraction::default(),
            active_time_signature: None,
            has_lyrics: false,
            has_mood_expressions: false,
            all_rests: false,
            is_reduced_to_multi_rest: false,
            multiple_rest_measure_number: 0,
            staff_linked_expressions: vec![Vec::new(); complete_number_of_staves],
            tempo_expressions: Vec::new(),
            rehearsal_expression: None,
            vertical_source_staff_entry_containers: Vec::new(),
            implicit_measure: false,
            has_end_line: false,
            has_end_clef: false,
            graphical_measure_errors: vec![false; complete_number_of_staves],
            first_instructions_staff_entries: vec![None; complete_number_of_staves],
            last_instructions_staff_entries: vec![None; complete_number_of_staves],
            first_repetition_instructions: Vec::new(),
            last_repetition_instructions: Vec::new(),
            tempo_in_bpm: 0.0,
        }
    }

    pub fn get_printed_measure_number(&mut self, rules: &EngravingRules) -> i64 {
        if rules.use_xml_measure_numbers
            && let Some(n) = self.measure_number_xml
        {
            self.measure_number_printed = Some(n);
            return n;
        }
        self.measure_number_printed = Some(self.measure_number as i64);
        self.measure_number as i64
    }

    pub fn complete_number_of_staves(&self) -> usize {
        self.complete_number_of_staves
    }

    pub fn get_error_in_measure(&self, staff_index: usize) -> bool {
        self.graphical_measure_errors.get(staff_index).copied().unwrap_or(false)
    }

    pub fn set_error_in_graphical_measure(&mut self, staff_index: usize, has_error: bool) {
        if staff_index >= self.graphical_measure_errors.len() {
            self.graphical_measure_errors.resize(staff_index + 1, false);
        }
        self.graphical_measure_errors[staff_index] = has_error;
    }

    pub fn get_next_measure(&self, sheet: &MusicSheet) -> Option<SourceMeasureIx> {
        let next = self.measure_list_index + 1;
        (next < sheet.source_measures.len()).then(|| SourceMeasureIx::new(next))
    }

    /// Like OSMD, `None` for the first two measures.
    pub fn get_previous_measure(&self) -> Option<SourceMeasureIx> {
        (self.measure_list_index > 1).then(|| SourceMeasureIx::new(self.measure_list_index - 1))
    }

    /// Writes into a `firstInstructionsStaffEntries`-style JS array, growing it if needed.
    pub fn set_staff_entry_slot(
        list: &mut Vec<Option<SourceStaffEntryIx>>,
        index: usize,
        value: Option<SourceStaffEntryIx>,
    ) {
        if index >= list.len() {
            list.resize(index + 1, None);
        }
        list[index] = value;
    }

    /// Finds (or creates, timestamp-ordered) the vertical container at `in_measure_timestamp`
    /// and in it the staff entry at `in_source_measure_staff_index`. Returns
    /// `(createdNewContainer, staffEntry)`.
    pub fn find_or_create_staff_entry(
        sheet: &mut MusicSheet,
        this: SourceMeasureIx,
        in_measure_timestamp: Fraction,
        in_source_measure_staff_index: usize,
        staff: Option<StaffIx>,
    ) -> (bool, SourceStaffEntryIx) {
        let existing = sheet
            .source_measure(this)
            .vertical_source_staff_entry_containers
            .iter()
            .copied()
            .find(|&c| sheet.vertical_container(c).timestamp.equals(&in_measure_timestamp));
        if let Some(container) = existing {
            if let Some(sse) = sheet.vertical_container(container).get(in_source_measure_staff_index) {
                return (false, sse);
            }
            let sse = sheet.push_source_staff_entry(SourceStaffEntry::new(Some(container), staff));
            sheet.vertical_container_mut(container).set(in_source_measure_staff_index, Some(sse));
            return (false, sse);
        }
        let n = sheet.source_measure(this).complete_number_of_staves;
        let containers = sheet.source_measure(this).vertical_source_staff_entry_containers.clone();
        let insert_at = match containers.last() {
            None => Some(0),
            Some(&last) if sheet.vertical_container(last).timestamp.lt(&in_measure_timestamp) => Some(containers.len()),
            _ => {
                let mut at = None;
                for i in (0..containers.len()).rev() {
                    if sheet.vertical_container(containers[i]).timestamp.lt(&in_measure_timestamp) {
                        at = Some(i + 1);
                        break;
                    }
                    if i == 0 {
                        at = Some(0);
                    }
                }
                at
            }
        };
        let at = insert_at.expect("findOrCreateStaffEntry: a position is always found");
        let container = sheet.push_vertical_container(VerticalSourceStaffEntryContainer::new(
            this,
            Fraction::create_from_fraction(&in_measure_timestamp),
            n,
        ));
        sheet.source_measure_mut(this).vertical_source_staff_entry_containers.insert(at, container);
        let sse = sheet.push_source_staff_entry(SourceStaffEntry::new(Some(container), staff));
        sheet.vertical_container_mut(container).set(in_source_measure_staff_index, Some(sse));
        (true, sse)
    }

    /// Returns `(createdVoiceEntry, voiceEntry)`.
    pub fn find_or_create_voice_entry(
        sheet: &mut MusicSheet,
        sse: SourceStaffEntryIx,
        voice: VoiceIx,
    ) -> (bool, VoiceEntryIx) {
        let found = sheet
            .source_staff_entry(sse)
            .voice_entries
            .iter()
            .copied()
            .find(|&ve| sheet.voice_entry(ve).parent_voice == voice);
        if let Some(ve) = found {
            return (false, ve);
        }
        let timestamp = sheet.source_staff_entry(sse).timestamp(sheet).expect("staff entry in a container");
        (true, VoiceEntry::create(sheet, timestamp, voice, Some(sse), false, false, false))
    }

    /// OSMD indexes the container object itself (`containers[i][verticalIndex]`), which is
    /// always undefined, so this never finds anything.
    pub fn get_previous_source_staff_entry_from_index(
        &self,
        _vertical_index: usize,
        _horizontal_index: usize,
    ) -> Option<SourceStaffEntryIx> {
        None
    }

    pub fn get_vertical_container_index_by_timestamp(
        &self,
        sheet: &MusicSheet,
        music_timestamp: &Fraction,
    ) -> Option<usize> {
        self.vertical_source_staff_entry_containers
            .iter()
            .position(|&c| sheet.vertical_container(c).timestamp.equals(music_timestamp))
    }

    pub fn get_vertical_container_by_timestamp(
        &self,
        sheet: &MusicSheet,
        music_timestamp: &Fraction,
    ) -> Option<VerticalContainerIx> {
        self.vertical_source_staff_entry_containers
            .iter()
            .copied()
            .find(|&c| sheet.vertical_container(c).timestamp.equals(music_timestamp))
    }

    /// OSMD's emptiness test reads `containers[index][i]` (always undefined), so the
    /// container at `index` is always removed.
    pub fn check_for_empty_vertical_container(&mut self, index: usize) {
        self.vertical_source_staff_entry_containers.remove(index);
    }

    /// For a missing last staff entry, looks back for a tie start that gives the measure
    /// duration. The look-back reads `containers[m][staff]` like OSMD, which is always
    /// undefined, so the result is `max(0, maxInstDuration)`.
    pub fn reverse_check(sheet: &MusicSheet, this: SourceMeasureIx, max_inst_duration: Fraction) -> Fraction {
        let mut max_duration = Fraction::of(0.0, 1.0);
        let mut instruments_durations = Vec::new();
        for i in 0..sheet.instruments.len() {
            let instrument_duration = Fraction::of(0.0, 1.0);
            let first = sheet.get_global_staff_index_of_first_staff(InstrumentIx::new(i));
            for j in 0..sheet.instruments[i].staves.len() {
                let _last =
                    sheet.source_measure(this).get_last_source_staff_entry_for_instrument(sheet, first + j, true);
            }
            instruments_durations.push(instrument_duration);
        }
        for d in instruments_durations {
            if max_duration.lt(&d) {
                max_duration = d;
            }
        }
        Fraction::max(max_duration, max_inst_duration)
    }

    /// Per instrument: the end of its last staff entry, at least its longest tie note.
    pub fn calculate_instruments_duration(
        sheet: &MusicSheet,
        this: SourceMeasureIx,
        instrument_max_tie_note_fractions: &[Fraction],
    ) -> Vec<Fraction> {
        let mut instruments_durations = Vec::new();
        for i in 0..sheet.instruments.len() {
            let mut instrument_duration = Fraction::of(0.0, 1.0);
            let first = sheet.get_global_staff_index_of_first_staff(InstrumentIx::new(i));
            for j in 0..sheet.instruments[i].staves.len() {
                let last =
                    sheet.source_measure(this).get_last_source_staff_entry_for_instrument(sheet, first + j, true);
                if let Some(last) = last {
                    let sse = sheet.source_staff_entry(last);
                    if let Some(ts) = sse.timestamp(sheet) {
                        // untilEndOfTie = false: the tie may end in the next measure
                        let d = sse.calculate_max_note_length(sheet, false);
                        if instrument_duration.lt(&Fraction::plus(ts, d)) {
                            instrument_duration = Fraction::plus(ts, d);
                        }
                    }
                }
            }
            if instrument_duration.lt(&instrument_max_tie_note_fractions[i]) {
                instrument_duration = instrument_max_tie_note_fractions[i];
            }
            instruments_durations.push(instrument_duration);
        }
        instruments_durations
    }

    pub fn get_entries_per_staff(&self, sheet: &MusicSheet, staff_index: usize) -> Vec<SourceStaffEntryIx> {
        self.vertical_source_staff_entry_containers
            .iter()
            .filter_map(|&c| sheet.vertical_container(c).get(staff_index))
            .collect()
    }

    /// Some measure-begin instruction exists on at least one staff.
    pub fn has_begin_instructions(&self, sheet: &MusicSheet) -> bool {
        self.first_instructions_staff_entries
            .iter()
            .flatten()
            .any(|&sse| !sheet.source_staff_entry(sse).instructions.is_empty())
    }

    pub fn begins_with_repetition(&self, sheet: &MusicSheet) -> bool {
        self.begins_with_line_repetition(sheet) || self.begins_with_word_repetition(sheet)
    }

    pub fn begins_with_line_repetition(&self, sheet: &MusicSheet) -> bool {
        for &ix in &self.first_repetition_instructions {
            let instr = sheet.repetition_instruction(ix);
            let parent = instr.parent_repetition.map(|r| sheet.repetition(r));
            if instr.type_ == RepetitionInstructionEnum::StartLine {
                // virtual "overall repetition" markers from the RepetitionCalculator draw no barline
                if parent.is_some_and(|p| p.from_words()) {
                    continue;
                }
                return true;
            }
            if let Some(p) = parent
                && p.start_marker == Some(ix)
                && !p.from_words()
                && instr.type_ != RepetitionInstructionEnum::None
            {
                return true;
            }
        }
        false
    }

    /// The measure ends a repetition.
    pub fn ends_with_line_repetition(&self, sheet: &MusicSheet) -> bool {
        for &ix in &self.last_repetition_instructions {
            let instruction = sheet.repetition_instruction(ix);
            if instruction.type_ == RepetitionInstructionEnum::BackJumpLine {
                return true;
            }
            let Some(rep) = instruction.parent_repetition.map(|r| sheet.repetition(r)) else { continue };
            if rep.from_words() {
                continue;
            }
            if rep.backward_jump_instructions().contains(&ix) {
                return true;
            }
        }
        false
    }

    /// A repetition starts at the next measure.
    pub fn begins_with_word_repetition(&self, sheet: &MusicSheet) -> bool {
        self.first_repetition_instructions.iter().any(|&ix| {
            sheet
                .repetition_instruction(ix)
                .parent_repetition
                .map(|r| sheet.repetition(r))
                .is_some_and(|p| p.start_marker == Some(ix) && p.from_words())
        })
    }

    /// The measure ends a repetition given by words.
    pub fn ends_with_word_repetition(&self, sheet: &MusicSheet) -> bool {
        for &ix in &self.last_repetition_instructions {
            let Some(rep) = sheet.repetition_instruction(ix).parent_repetition.map(|r| sheet.repetition(r)) else {
                continue;
            };
            if !rep.from_words() {
                continue;
            }
            if rep.backward_jump_instructions().contains(&ix) {
                return true;
            }
            if rep.forward_jump_instruction == Some(ix) {
                return true;
            }
        }
        false
    }

    pub fn begins_repetition_ending(&self, sheet: &MusicSheet) -> bool {
        self.first_repetition_instructions.iter().any(|&ix| {
            let i = sheet.repetition_instruction(ix);
            i.type_ == RepetitionInstructionEnum::Ending && i.alignment == AlignmentType::Begin
        })
    }

    pub fn ends_repetition_ending(&self, sheet: &MusicSheet) -> bool {
        self.last_repetition_instructions.iter().any(|&ix| {
            let i = sheet.repetition_instruction(ix);
            i.type_ == RepetitionInstructionEnum::Ending && i.alignment == AlignmentType::End
        })
    }

    pub fn get_key_instruction(&self, sheet: &MusicSheet, staff_index: usize) -> Option<InstructionIx> {
        let sse = self.first_instructions_staff_entries.get(staff_index).copied().flatten()?;
        sheet
            .source_staff_entry(sse)
            .instructions
            .iter()
            .copied()
            .find(|&i| matches!(sheet.instruction(i).kind, InstructionKind::Key(_)))
    }

    /// The last staff entry on the given global staff index (skipping chord-symbol-only
    /// entries when asked to).
    pub fn get_last_source_staff_entry_for_instrument(
        &self,
        sheet: &MusicSheet,
        instrument_index: usize,
        skip_chord_only_entry: bool,
    ) -> Option<SourceStaffEntryIx> {
        self.vertical_source_staff_entry_containers.iter().rev().find_map(|&c| {
            let entry = sheet.vertical_container(c).get(instrument_index)?;
            (!skip_chord_only_entry || !sheet.source_staff_entry(entry).voice_entries.is_empty()).then_some(entry)
        })
    }

    pub fn can_be_reduced_to_multi_rest(&self, sheet: &MusicSheet) -> bool {
        if !self.first_repetition_instructions.is_empty() || !self.last_repetition_instructions.is_empty() {
            return false;
        }
        let mut all_rests_or_invisible = true;
        let mut visible_lyrics = false;
        for &c in &self.vertical_source_staff_entry_containers {
            for sse in sheet.vertical_container(c).staff_entries.iter().flatten() {
                let staff_entry = sheet.source_staff_entry(*sse);
                let Some(staff) = staff_entry.parent_staff else { continue };
                if !sheet.staff(staff).is_visible(sheet) {
                    continue; // notes in instruments not shown
                }
                if !staff_entry.chord_symbol_containers.is_empty() {
                    return false;
                }
                if sheet.staff(staff).has_lyrics {
                    visible_lyrics = true;
                }
                for &ve in &staff_entry.voice_entries {
                    if sheet.voice_entry(ve).notes.iter().any(|&n| !sheet.note(n).is_rest()) {
                        all_rests_or_invisible = false;
                    }
                    if !all_rests_or_invisible {
                        break;
                    }
                }
            }
        }
        if !all_rests_or_invisible || visible_lyrics || self.has_mood_expressions || !self.tempo_expressions.is_empty()
        {
            return false;
        }
        if self.staff_linked_expressions.iter().any(|m| !m.is_empty()) {
            return false;
        }
        // a clef change for the next measure
        for sse in self.last_instructions_staff_entries.iter().flatten() {
            if sheet
                .source_staff_entry(*sse)
                .instructions
                .iter()
                .any(|&i| matches!(sheet.instruction(i).kind, InstructionKind::Clef(_)))
            {
                return false;
            }
        }
        // pickup measures that aren't whole measure rests stay
        Some(self.duration.real_value()) == self.active_time_signature.map(|t| t.real_value())
    }
}
