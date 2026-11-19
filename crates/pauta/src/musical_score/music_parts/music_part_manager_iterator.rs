//! Port of `src/MusicalScore/MusicParts/MusicPartManagerIterator.ts` (OSMD 1.9.7).
//!
//! The iterator does not hold the sheet; every method takes it. It mutates the sheet only
//! where OSMD does (`SheetPlaybackSetting.rhythm`). The constructor's try/catch only
//! guards against malformed sheets; a sheet without measures ends the iterator at once.

use crate::common::data_objects::{Fraction, PlaybackSettings};
use crate::musical_score::ix::*;
use crate::musical_score::music_sheet::MusicSheet;
use crate::musical_score::music_source::mapping_source_music_part::MappingSourceMusicPart;
use crate::musical_score::voice_data::helper_objects::dynamics_container::{DynamicExpressionRef, DynamicsContainer};
use crate::musical_score::voice_data::instructions::abstract_notation_instruction::InstructionKind;
use crate::musical_score::voice_data::notehead::NoteHeadShape;

#[derive(Clone, Debug)]
pub struct MusicPartManagerIterator {
    pub back_jump_occurred: bool,
    pub forward_jump_occurred: bool,
    pub current_mapping_part: Option<MappingSourceMusicPart>,
    current_measure: Option<SourceMeasureIx>,
    current_measure_index: usize,
    pub current_part_index: usize,
    current_voice_entry_index: i64,
    current_dynamic_entry_index: usize,
    current_tempo_entry_index: usize,
    current_voice_entries: Option<Vec<VoiceEntryIx>>,
    current_dynamic_changing_expressions: Vec<DynamicsContainer>,
    current_tempo_changing_expression: Option<MultiTempoExpressionIx>,
    /// OSMD's pair of key/value arrays standing in for a dictionary.
    repetition_iteration_count: Vec<(RepetitionIx, f64)>,
    current_repetition: Option<RepetitionIx>,
    end_reached: bool,
    front_reached: bool,
    pub current_time_stamp: Fraction,
    current_enrolled_measure_timestamp: Fraction,
    current_relative_in_measure_timestamp: Fraction,
    current_vertical_container_in_measure_timestamp: Fraction,
    jump_responsible_repetition: Option<RepetitionIx>,
    current_bpm: f64,
    active_dynamic_expressions: Vec<Option<DynamicExpressionRef>>,
    active_tempo_expression: Option<MultiTempoExpressionIx>,
    pub skip_invisible_notes: bool,
}

impl MusicPartManagerIterator {
    pub fn new(sheet: &mut MusicSheet, start_timestamp: Option<Fraction>, _end_timestamp: Option<Fraction>) -> Self {
        let mut it = MusicPartManagerIterator {
            back_jump_occurred: false,
            forward_jump_occurred: false,
            current_mapping_part: None,
            current_measure: None,
            current_measure_index: 0,
            current_part_index: 0,
            current_voice_entry_index: -1,
            current_dynamic_entry_index: 0,
            current_tempo_entry_index: 0,
            current_voice_entries: None,
            current_dynamic_changing_expressions: Vec::new(),
            current_tempo_changing_expression: None,
            repetition_iteration_count: Vec::new(),
            current_repetition: None,
            end_reached: false,
            front_reached: false,
            current_time_stamp: Fraction::of(0.0, 1.0),
            current_enrolled_measure_timestamp: Fraction::of(0.0, 1.0),
            current_relative_in_measure_timestamp: Fraction::of(0.0, 1.0),
            current_vertical_container_in_measure_timestamp: Fraction::of(0.0, 1.0),
            jump_responsible_repetition: None,
            current_bpm: sheet.user_start_tempo_in_bpm,
            active_dynamic_expressions: Vec::new(),
            active_tempo_expression: None,
            skip_invisible_notes: true,
        };
        for rep in sheet.repetitions.clone() {
            it.set_repetition_iteration_count(rep, 1.0);
        }
        it.active_dynamic_expressions = vec![None; sheet.get_complete_number_of_staves()];
        if sheet.source_measures.is_empty() {
            it.end_reached = true;
            return it;
        }
        it.current_measure = Some(SourceMeasureIx::new(0));
        let start_timestamp = start_timestamp.unwrap_or_default();
        loop {
            it.move_to_next(sheet);
            if !((it.current_voice_entries.is_none() || it.current_time_stamp.lt(&start_timestamp)) && !it.end_reached)
            {
                break;
            }
        }
        for (staff_index, active) in it.active_dynamic_expressions.iter().enumerate() {
            if let Some(expr) = *active {
                it.current_dynamic_changing_expressions.push(DynamicsContainer::new(expr, staff_index));
            }
        }
        it.current_tempo_changing_expression = it.active_tempo_expression;
        it
    }

    pub fn end_reached(&self) -> bool {
        self.end_reached
    }

    pub fn front_reached(&self) -> bool {
        self.front_reached
    }

    pub fn current_measure(&self) -> Option<SourceMeasureIx> {
        self.current_measure
    }

    pub fn current_repetition(&self) -> Option<RepetitionIx> {
        self.current_repetition
    }

    pub fn current_repetition_iteration(&self) -> f64 {
        match self.current_repetition {
            Some(r) => self.get_repetition_iteration_count(r).unwrap_or(f64::NAN),
            None => 0.0,
        }
    }

    pub fn current_jump_responsible_repetition_iteration_before_jump(&self) -> f64 {
        match self.jump_responsible_repetition {
            Some(r) => self.get_repetition_iteration_count(r).unwrap_or(f64::NAN) - 1.0,
            None => 0.0,
        }
    }

    pub fn current_bpm(&self) -> f64 {
        self.current_bpm
    }

    pub fn set_current_bpm(&mut self, value: f64) {
        self.current_bpm = value;
    }

    pub fn current_voice_entries(&self) -> Option<&[VoiceEntryIx]> {
        self.current_voice_entries.as_deref()
    }

    pub fn current_measure_index(&self) -> usize {
        self.current_measure_index
    }

    pub fn current_enrolled_timestamp(&self) -> Fraction {
        Fraction::plus(self.current_enrolled_measure_timestamp, self.current_vertical_container_in_measure_timestamp)
    }

    pub fn current_source_timestamp(&self) -> Fraction {
        self.current_time_stamp
    }

    pub fn current_relative_in_measure_timestamp(&self) -> Fraction {
        self.current_relative_in_measure_timestamp
    }

    pub fn jump_occurred(&self) -> bool {
        self.back_jump_occurred || self.forward_jump_occurred
    }

    pub fn active_tempo_expression(&self) -> Option<MultiTempoExpressionIx> {
        self.active_tempo_expression
    }

    pub fn active_dynamic_expressions(&self) -> &[Option<DynamicExpressionRef>] {
        &self.active_dynamic_expressions
    }

    pub fn current_tempo_changing_expression(&self) -> Option<MultiTempoExpressionIx> {
        self.current_tempo_changing_expression
    }

    pub fn jump_responsible_repetition(&self) -> Option<RepetitionIx> {
        self.jump_responsible_repetition
    }

    /// A new iterator at this one's position.
    pub fn clone_at(
        &self,
        sheet: &mut MusicSheet,
        start_time_stamp: Option<Fraction>,
        end_time_stamp: Option<Fraction>,
    ) -> Self {
        let mut ret = MusicPartManagerIterator::new(
            sheet,
            Some(start_time_stamp.unwrap_or(self.current_time_stamp)),
            end_time_stamp,
        );
        ret.current_voice_entry_index = self.current_voice_entry_index;
        ret.current_mapping_part = self.current_mapping_part.clone();
        ret.current_part_index = self.current_part_index;
        ret.current_voice_entries = self.current_voice_entries.clone();
        ret.end_reached = self.end_reached;
        ret.front_reached = self.front_reached;
        ret
    }

    /// The visible voice entries at the current position, optionally of one instrument.
    pub fn current_visible_voice_entries(
        &self,
        sheet: &MusicSheet,
        instrument: Option<InstrumentIx>,
    ) -> Vec<VoiceEntryIx> {
        let mut voice_entries = Vec::new();
        let Some(current) = &self.current_voice_entries else { return voice_entries };
        for &entry in current {
            if let Some(inst) = instrument {
                let parent = sheet.voice(sheet.voice_entry(entry).parent_voice).parent;
                if sheet.instrument(parent).id_string() != sheet.instrument(inst).id_string() {
                    continue;
                }
            }
            self.get_visible_entries(sheet, entry, &mut voice_entries);
        }
        voice_entries
    }

    /// The audible voice entries; with an instrument only the first matching entry's
    /// result (OSMD returns inside the loop).
    pub fn current_audible_voice_entries(
        &self,
        sheet: &MusicSheet,
        instrument: Option<InstrumentIx>,
    ) -> Vec<VoiceEntryIx> {
        let mut voice_entries = Vec::new();
        if let Some(current) = &self.current_voice_entries {
            for &entry in current {
                match instrument {
                    Some(inst) => {
                        let parent = sheet.voice(sheet.voice_entry(entry).parent_voice).parent;
                        if sheet.instrument(parent).id_string() == sheet.instrument(inst).id_string() {
                            Self::get_audible_entries(sheet, entry, &mut voice_entries);
                            return voice_entries;
                        }
                    }
                    None => Self::get_audible_entries(sheet, entry, &mut voice_entries),
                }
            }
        }
        voice_entries
    }

    pub fn get_current_dynamic_changing_expressions(&self) -> &[DynamicsContainer] {
        &self.current_dynamic_changing_expressions
    }

    pub fn current_score_following_voice_entries(
        &self,
        sheet: &MusicSheet,
        instrument: Option<InstrumentIx>,
    ) -> Vec<VoiceEntryIx> {
        let mut voice_entries = Vec::new();
        let Some(current) = &self.current_voice_entries else { return voice_entries };
        for &entry in current {
            match instrument {
                Some(inst) => {
                    let parent = sheet.voice(sheet.voice_entry(entry).parent_voice).parent;
                    if sheet.instrument(parent).id_string() == sheet.instrument(inst).id_string() {
                        Self::get_score_following_entries(sheet, entry, &mut voice_entries);
                        return voice_entries;
                    }
                }
                None => Self::get_score_following_entries(sheet, entry, &mut voice_entries),
            }
        }
        voice_entries
    }

    pub fn current_playback_settings<'a>(&self, sheet: &'a MusicSheet) -> &'a PlaybackSettings {
        &sheet.playback_settings
    }

    pub fn move_to_previous(&mut self, sheet: &mut MusicSheet) {
        if self.front_reached {
            return;
        }
        if self.current_voice_entries.is_some() {
            self.current_voice_entries = Some(Vec::new());
        }
        self.recursive_move_back(sheet);
    }

    pub fn move_to_previous_visible_voice_entry(&mut self, sheet: &mut MusicSheet, notes_only: bool) {
        while !self.front_reached {
            self.move_to_previous(sheet);
            if self.check_entries(sheet, notes_only) {
                return;
            }
        }
    }

    pub fn move_to_next(&mut self, sheet: &mut MusicSheet) {
        self.forward_jump_occurred = false;
        self.back_jump_occurred = false;
        if self.end_reached {
            return;
        }
        if self.front_reached {
            self.front_reached = false;
            self.current_voice_entry_index = -1;
        }
        if let Some(entries) = &mut self.current_voice_entries {
            entries.clear();
        }
        self.recursive_move(sheet);
        if self.current_measure.is_none() {
            self.current_time_stamp = Fraction::of(99999.0, 1.0);
            self.current_measure = sheet.get_last_source_measure();
        }
        if let Some(tempo) = self.current_tempo_changing_expression
            && !sheet.ignore_tempo_instructions
        {
            let mte = sheet.multi_tempo_expression(tempo);
            match mte.continuous_tempo {
                Some(ct) if sheet.rules.use_interpolated_tempo_for_accelerando_etc => {
                    let bpm = sheet
                        .continuous_tempo_expression(ct)
                        .get_interpolated_tempo(sheet, self.current_source_timestamp());
                    if bpm > 0.0 {
                        self.current_bpm = bpm;
                    }
                }
                _ => {
                    if let Some(it) = mte.instantaneous_tempo {
                        let bpm = sheet.instantaneous_tempo_expression(it).tempo_in_bpm();
                        if bpm != 0.0 && !bpm.is_nan() {
                            self.current_bpm = bpm;
                        }
                    }
                }
            }
        }
    }

    pub fn move_to_next_visible_voice_entry(&mut self, sheet: &mut MusicSheet, notes_only: bool) {
        while !self.end_reached {
            self.move_to_next(sheet);
            if self.check_entries(sheet, notes_only) {
                return;
            }
        }
    }

    fn reset_repetition_iteration_count(&mut self, repetition: RepetitionIx) -> f64 {
        self.set_repetition_iteration_count(repetition, 1.0);
        1.0
    }

    fn increment_repetition_iteration_count(&mut self, repetition: RepetitionIx) -> f64 {
        match self.get_repetition_iteration_count(repetition) {
            None => self.set_repetition_iteration_count(repetition, 1.0),
            Some(c) => self.set_repetition_iteration_count(repetition, c + 1.0),
        }
    }

    fn set_repetition_iteration_count(&mut self, repetition: RepetitionIx, iteration_count: f64) -> f64 {
        match self.repetition_iteration_count.iter_mut().find(|(r, _)| *r == repetition) {
            Some(entry) => entry.1 = iteration_count,
            None => self.repetition_iteration_count.push((repetition, iteration_count)),
        }
        iteration_count
    }

    fn get_repetition_iteration_count(&self, rep: RepetitionIx) -> Option<f64> {
        self.repetition_iteration_count.iter().find(|(r, _)| *r == rep).map(|&(_, c)| c)
    }

    fn handle_repetitions_at_measure_begin(&mut self, sheet: &MusicSheet) {
        let measure = sheet.source_measure(self.current_measure.expect("current measure"));
        for &ix in &measure.first_repetition_instructions {
            let Some(current_repetition) = sheet.repetition_instruction(ix).parent_repetition else { continue };
            self.current_repetition = Some(current_repetition);
            let rep = sheet.repetition(current_repetition);
            if rep.start_index(sheet) == self.current_measure_index
                && let Some(jr) = self.jump_responsible_repetition
            {
                let jump = sheet.repetition(jr);
                if current_repetition != jr
                    && rep.start_index(sheet) >= jump.start_index(sheet)
                    && rep.end_index(sheet) <= jump.end_index(sheet)
                {
                    self.reset_repetition_iteration_count(current_repetition);
                }
            }
        }
    }

    fn handle_repetitions_at_measure_end(&mut self, sheet: &MusicSheet) {
        let measure = sheet.source_measure(self.current_measure.expect("current measure"));
        for &ix in &measure.last_repetition_instructions {
            let Some(current_repetition) = sheet.repetition_instruction(ix).parent_repetition else { continue };
            let rep = sheet.repetition(current_repetition);
            if rep.backward_jump_instructions().contains(&ix)
                && self
                    .get_repetition_iteration_count(current_repetition)
                    .is_some_and(|c| c < rep.user_number_of_repetitions())
                && !rep.skip_repetition
                && !sheet.rules.cursor_ignore_repetitions
            {
                self.do_back_jump(sheet, current_repetition);
                return;
            }
            if rep.forward_jump_instruction == Some(ix) {
                if let Some(jr) = self.jump_responsible_repetition {
                    let jump = sheet.repetition(jr);
                    if current_repetition != jr
                        && rep.start_index(sheet) >= jump.start_index(sheet)
                        && rep.end_index(sheet) <= jump.end_index(sheet)
                    {
                        self.reset_repetition_iteration_count(current_repetition);
                    }
                }
                if let Some(count) = self.get_repetition_iteration_count(current_repetition) {
                    let target =
                        if count >= 1.0 { rep.get_forward_jump_target_for_iteration(count as usize) } else { -1 };
                    if target >= 0 {
                        self.current_measure_index = target as usize;
                        self.current_measure = Some(SourceMeasureIx::new(self.current_measure_index));
                        self.current_voice_entry_index = -1;
                        self.jump_responsible_repetition = Some(current_repetition);
                        self.forward_jump_occurred = true;
                        return;
                    }
                    if target == -2 {
                        self.end_reached = true;
                    }
                }
            }
        }
        self.current_measure_index += 1;
        if let Some(jr) = self.jump_responsible_repetition
            && self.current_measure_index > sheet.repetition(jr).end_index(sheet)
        {
            self.jump_responsible_repetition = None;
        }
    }

    fn do_back_jump(&mut self, sheet: &MusicSheet, current_repetition: RepetitionIx) {
        let rep = sheet.repetition(current_repetition);
        if rep.skip_repetition || sheet.rules.cursor_ignore_repetitions {
            return;
        }
        self.current_measure_index = rep.get_backward_jump_target(sheet);
        self.current_measure = Some(SourceMeasureIx::new(self.current_measure_index));
        self.current_voice_entry_index = -1;
        self.increment_repetition_iteration_count(current_repetition);
        self.jump_responsible_repetition = Some(current_repetition);
        self.back_jump_occurred = true;
    }

    fn activate_current_rhythm_instructions(&self, sheet: &mut MusicSheet) {
        let Some(m) = self.current_measure else { return };
        let Some(&Some(first)) = sheet.source_measure(m).first_instructions_staff_entries.first() else { return };
        let mut rhythm = None;
        for &i in &sheet.source_staff_entry(first).instructions {
            if let InstructionKind::Rhythm(r) = &sheet.instruction(i).kind {
                rhythm = Some(r.rhythm);
            }
        }
        if let Some(r) = rhythm {
            sheet.playback_settings.rhythm = r;
        }
    }

    fn activate_current_dynamic_or_tempo_instructions(&mut self, sheet: &MusicSheet) {
        let now = self.current_source_timestamp();
        let dynamics = &sheet.timestamp_sorted_dynamic_expressions_list;
        let ts = |i: usize| dynamics[i].par_absolute_timestamp(sheet);
        while self.current_dynamic_entry_index > 0
            && (self.current_dynamic_entry_index >= dynamics.len() || ts(self.current_dynamic_entry_index).gte(&now))
        {
            self.current_dynamic_entry_index -= 1;
        }
        while self.current_dynamic_entry_index < dynamics.len() && ts(self.current_dynamic_entry_index).lt(&now) {
            self.current_dynamic_entry_index += 1;
        }
        while self.current_dynamic_entry_index < dynamics.len() && ts(self.current_dynamic_entry_index).equals(&now) {
            let container = dynamics[self.current_dynamic_entry_index];
            let staff_index = container.staff_number;
            if let Some(c) = container.continuous_dynamic_expression {
                self.set_active_dynamic(staff_index, DynamicExpressionRef::Continuous(c));
            } else if let Some(i) = container.instantaneous_dynamic_expression {
                self.set_active_dynamic(staff_index, DynamicExpressionRef::Instantaneous(i));
            }
            self.current_dynamic_entry_index += 1;
        }
        self.current_dynamic_changing_expressions.clear();
        for (staff_index, active) in self.active_dynamic_expressions.iter().enumerate() {
            match *active {
                Some(DynamicExpressionRef::Continuous(c)) => {
                    let expr = sheet.continuous_dynamic_expression(c);
                    let start = sheet.multi_expression(expr.start_multi_expression).absolute_timestamp(sheet);
                    let end_me = expr.end_multi_expression.expect("ContinuousDynamicExpression.EndMultiExpression");
                    let end = sheet.multi_expression(end_me).absolute_timestamp(sheet);
                    if now.gte(&start) && now.lte(&end) {
                        self.current_dynamic_changing_expressions
                            .push(DynamicsContainer::new(DynamicExpressionRef::Continuous(c), staff_index));
                    }
                }
                Some(DynamicExpressionRef::Instantaneous(i)) => {
                    let me = sheet.instantaneous_dynamic_expression(i).parent_multi_expression;
                    if now.equals(&sheet.multi_expression(me).absolute_timestamp(sheet)) {
                        self.current_dynamic_changing_expressions
                            .push(DynamicsContainer::new(DynamicExpressionRef::Instantaneous(i), staff_index));
                    }
                }
                None => {}
            }
        }
        let tempos = &sheet.timestamp_sorted_tempo_expressions_list;
        let tts = |i: usize| sheet.multi_tempo_expression(tempos[i]).absolute_timestamp(sheet);
        while self.current_tempo_entry_index > 0
            && (self.current_tempo_entry_index >= tempos.len() || tts(self.current_tempo_entry_index).gte(&now))
        {
            self.current_tempo_entry_index -= 1;
        }
        while self.current_tempo_entry_index < tempos.len() && tts(self.current_tempo_entry_index).lt(&now) {
            self.current_tempo_entry_index += 1;
        }
        while self.current_tempo_entry_index < tempos.len() && tts(self.current_tempo_entry_index).equals(&now) {
            self.active_tempo_expression = Some(tempos[self.current_tempo_entry_index]);
            self.current_tempo_entry_index += 1;
        }
        self.current_tempo_changing_expression = None;
        if let Some(active) = self.active_tempo_expression {
            let mte = sheet.multi_tempo_expression(active);
            let start = mte.absolute_timestamp(sheet);
            let end_time = match mte.continuous_tempo {
                Some(ct) => sheet.continuous_tempo_expression(ct).absolute_end_timestamp(sheet),
                None => start,
            };
            if now.gte(&start) || now.lte(&end_time) {
                self.current_tempo_changing_expression = Some(active);
            }
        }
    }

    /// `activeDynamicExpressions[staffIndex] = …` (a JS array grows on assignment).
    fn set_active_dynamic(&mut self, staff_index: usize, value: DynamicExpressionRef) {
        if staff_index >= self.active_dynamic_expressions.len() {
            self.active_dynamic_expressions.resize(staff_index + 1, None);
        }
        self.active_dynamic_expressions[staff_index] = Some(value);
    }

    fn enter_container(&mut self, sheet: &MusicSheet, measure: SourceMeasureIx, container: VerticalContainerIx) {
        self.current_voice_entries = Some(Self::get_voice_entries(sheet, container));
        self.current_vertical_container_in_measure_timestamp = sheet.vertical_container(container).timestamp;
        self.current_relative_in_measure_timestamp = self.current_vertical_container_in_measure_timestamp;
        self.current_time_stamp = Fraction::plus(
            sheet.source_measure(measure).absolute_timestamp,
            self.current_vertical_container_in_measure_timestamp,
        );
    }

    fn recursive_move_back(&mut self, sheet: &mut MusicSheet) {
        if self.current_voice_entry_index > 0 {
            self.current_voice_entry_index -= 1;
            let measure = self.current_measure.expect("current measure");
            let container = sheet.source_measure(measure).vertical_source_staff_entry_containers
                [self.current_voice_entry_index as usize];
            self.enter_container(sheet, measure, container);
            self.activate_current_dynamic_or_tempo_instructions(sheet);
            if sheet.selection_end.is_some_and(|end| self.current_time_stamp.lt(&end)) {
                self.end_reached = false;
            }
            self.current_measure_index = measure.ix();
            return;
        } else if self.current_voice_entry_index == 0 && self.current_measure_index != 0 {
            let m = SourceMeasureIx::new(self.current_measure_index - 1);
            self.current_measure_index -= 1;
            self.current_measure = Some(m);
            let containers = &sheet.source_measure(m).vertical_source_staff_entry_containers;
            let container = *containers.last().expect("measure without containers");
            self.current_voice_entry_index = containers.len() as i64 - 1;
            self.enter_container(sheet, m, container);
            self.activate_current_dynamic_or_tempo_instructions(sheet);
            if sheet.selection_end.is_some_and(|end| self.current_time_stamp.lt(&end)) {
                self.end_reached = false;
            }
            return;
        }
        self.front_reached = true;
        self.current_time_stamp = Fraction::of(-1.0, 1.0);
    }

    fn recursive_move(&mut self, sheet: &mut MusicSheet) {
        loop {
            self.current_voice_entry_index += 1;
            if self.current_voice_entry_index == 0 {
                self.handle_repetitions_at_measure_begin(sheet);
                self.activate_current_rhythm_instructions(sheet);
            }
            let measure = self.current_measure.expect("current measure");
            let containers = &sheet.source_measure(measure).vertical_source_staff_entry_containers;
            if self.current_voice_entry_index >= 0 && (self.current_voice_entry_index as usize) < containers.len() {
                let container = containers[self.current_voice_entry_index as usize];
                self.enter_container(sheet, measure, container);
                if sheet.selection_end.is_some_and(|end| self.current_time_stamp.gte(&end)) {
                    self.end_reached = true;
                }
                self.activate_current_dynamic_or_tempo_instructions(sheet);
                return;
            }
            let duration = sheet.source_measure(measure).duration;
            self.current_enrolled_measure_timestamp.add(&duration);
            self.handle_repetitions_at_measure_end(sheet);
            if self.current_measure_index < sheet.source_measures.len() {
                let m = SourceMeasureIx::new(self.current_measure_index);
                self.current_measure = Some(m);
                self.current_time_stamp = Fraction::plus(
                    sheet.source_measure(m).absolute_timestamp,
                    self.current_vertical_container_in_measure_timestamp,
                );
                self.current_voice_entry_index = -1;
                continue;
            }
            self.current_vertical_container_in_measure_timestamp = Fraction::default();
            self.current_measure = None;
            self.current_voice_entries = None;
            self.end_reached = true;
            return;
        }
    }

    /// For the visible-entry moves: is there a (note, if `notes_only`) entry here?
    fn check_entries(&self, sheet: &MusicSheet, notes_only: bool) -> bool {
        let tlist = self.current_visible_voice_entries(sheet, None);
        if tlist.is_empty() {
            return false;
        }
        if !notes_only {
            return true;
        }
        tlist.iter().any(|&e| sheet.note(sheet.voice_entry(e).notes[0]).pitch.is_some())
    }

    fn get_visible_entries(&self, sheet: &MusicSheet, entry: VoiceEntryIx, visible_entries: &mut Vec<VoiceEntryIx>) {
        let ve = sheet.voice_entry(entry);
        if !sheet.voice(ve.parent_voice).visible {
            return;
        }
        let any_note_visible = ve.notes.iter().any(|&n| {
            let note = sheet.note(n);
            note.print_object && note.notehead.as_ref().map(|h| h.shape()) != Some(NoteHeadShape::None)
        });
        if !any_note_visible && self.skip_invisible_notes {
            return;
        }
        visible_entries.push(entry);
    }

    fn get_audible_entries(sheet: &MusicSheet, entry: VoiceEntryIx, audible_entries: &mut Vec<VoiceEntryIx>) {
        let ve = sheet.voice_entry(entry);
        if ve.has_tie(sheet) {
            // tied notes other than the start of their tie are not played
            let note = ve.notes[0];
            if let Some(tie) = sheet.note(note).tie
                && sheet.tie(tie).start_note() != note
            {
                return;
            }
        }
        let staff =
            sheet.source_staff_entry(ve.parent_source_staff_entry.expect("voice entry in a staff entry")).parent_staff;
        if sheet.voice(ve.parent_voice).audible && staff.is_some_and(|s| sheet.staff(s).audible) {
            audible_entries.push(entry);
        }
    }

    fn get_score_following_entries(sheet: &MusicSheet, entry: VoiceEntryIx, following_entries: &mut Vec<VoiceEntryIx>) {
        let voice = sheet.voice(sheet.voice_entry(entry).parent_voice);
        if voice.following && sheet.instrument(voice.parent).following(sheet) {
            following_entries.push(entry);
        }
    }

    fn get_voice_entries(sheet: &MusicSheet, container: VerticalContainerIx) -> Vec<VoiceEntryIx> {
        let mut entries = Vec::new();
        for sse in sheet.vertical_container(container).staff_entries.iter().flatten() {
            entries.extend(sheet.source_staff_entry(*sse).voice_entries.iter().copied());
        }
        entries
    }
}
