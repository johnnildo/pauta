//! Port of `src/MusicalScore/Graphical/MusicSystemBuilder.ts` (OSMD 1.9.7).
//!
//! Breaks the measures into systems, stretches each system to the page width and stacks the
//! systems on pages. The builder's own methods take the graphical sheet; the measure list it
//! gets is the calculator's visible-measure list (only visible measures, so no `undefined`
//! entries, but possibly empty rows after multi-rests).
//!
//! Instructions: clefs and rhythms are kept as source-instruction indices (OSMD compares the
//! rhythm by identity), keys as values (OSMD copies them). Left out: logging, and
//! `MusicSheetCalculator.transposeCalculator`, which OSMD leaves undefined unless a plugin sets
//! one (so `transposeKeyInstruction` never transposes here).

use crate::common::data_objects::PointF2D;
use crate::common::data_objects::fraction::js_round;
use crate::common::js::{js_max, js_min};
use crate::musical_score::graphical::drawing_enums::OutlineAndFillStyleEnum;
use crate::musical_score::graphical::graphical_line::GraphicalLine;
use crate::musical_score::graphical::graphical_measure::GraphicalMeasure;
use crate::musical_score::graphical::graphical_music_page::GraphicalMusicPage;
use crate::musical_score::graphical::graphical_music_sheet::GraphicalMusicSheet;
use crate::musical_score::graphical::ix::*;
use crate::musical_score::graphical::music_system::MusicSystem;
use crate::musical_score::graphical::system_line_position::SystemLinePosition;
use crate::musical_score::graphical::system_lines_enum::SystemLinesEnum;
use crate::musical_score::graphical::vex_flow::vex_flow_graphical_symbol_factory as symbol_factory;
use crate::musical_score::ix::*;
use crate::musical_score::voice_data::instructions::abstract_notation_instruction::InstructionKind;
use crate::musical_score::voice_data::instructions::clef_instruction::ClefInstruction;
use crate::musical_score::voice_data::instructions::key_instruction::KeyInstruction;

#[derive(Clone, Debug, Default)]
pub struct MusicSystemBuilder {
    pub measure_list: Vec<Vec<GraphicalMeasureIx>>,
    pub current_system_params: SystemBuildParameters,
    pub number_of_visible_staff_lines: usize,
    pub measure_list_index: usize,
    pub music_systems: Vec<MusicSystemIx>,
    /// Maps the visible staves to the global staff list of the sheet.
    pub visible_staff_indices: Vec<usize>,
    pub active_rhythm: Vec<Option<InstructionIx>>,
    pub active_keys: Vec<Option<KeyInstruction>>,
    pub active_clefs: Vec<Option<InstructionIx>>,
    pub global_system_index: usize,
    pub lead_sheet: bool,
}

#[derive(Clone, Debug, Default)]
pub struct SystemBuildParameters {
    /// Undefined after the last system was finalized.
    pub current_system: Option<MusicSystemIx>,
    pub system_measures: Vec<MeasureBuildParameters>,
    pub system_measure_index: usize,
    pub current_width: f64,
    pub current_system_fix_width: f64,
    pub current_system_var_width: f64,
    pub max_label_length: f64,
}

impl SystemBuildParameters {
    pub fn is_system_start_measure(&self) -> bool {
        self.system_measure_index == 0
    }

    fn system(&self) -> MusicSystemIx {
        self.current_system.expect("SystemBuildParameters.currentSystem is undefined")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MeasureBuildParameters {
    pub begin_line: SystemLinesEnum,
    pub end_line: SystemLinesEnum,
}

/// JS truthiness of a number.
fn truthy(x: Option<f64>) -> bool {
    x.is_some_and(|v| v != 0.0 && !v.is_nan())
}

fn clef_of(g: &GraphicalMusicSheet, ix: InstructionIx) -> ClefInstruction {
    g.sheet.instruction(ix).clef().expect("MusicSystemBuilder: instruction used as ClefInstruction").clone()
}

fn key_of(g: &GraphicalMusicSheet, ix: InstructionIx) -> KeyInstruction {
    g.sheet.instruction(ix).key().expect("MusicSystemBuilder: instruction used as KeyInstruction").clone()
}

impl MusicSystemBuilder {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn initialize(
        &mut self,
        g: &mut GraphicalMusicSheet,
        measure_list: Vec<Vec<GraphicalMeasureIx>>,
        number_of_staff_lines: usize,
    ) {
        self.lead_sheet = g.lead_sheet;
        self.measure_list = measure_list;
        self.number_of_visible_staff_lines = number_of_staff_lines;
        self.active_rhythm = vec![None; number_of_staff_lines];
        self.active_keys = vec![None; number_of_staff_lines];
        self.active_clefs = vec![None; number_of_staff_lines];
        let first = self.measure_list[0].clone();
        self.initialize_active_instructions(g, &first);
    }

    pub fn build_music_systems(&mut self, g: &mut GraphicalMusicSheet) -> Vec<MusicSystemIx> {
        let system_max_width = self.get_full_page_system_width(g);
        let mut prev_measure_ends_part = false;
        self.measure_list_index = 0;
        self.current_system_params = SystemBuildParameters::default();

        let system = self.init_music_system(g);
        self.current_system_params.current_system = Some(system);
        self.current_system_params.max_label_length = g[system].max_label_length;

        while self.measure_list_index < self.measure_list.len() {
            let graphical_measures = self.measure_list[self.measure_list_index].clone();
            if graphical_measures.is_empty() {
                self.measure_list_index += 1;
                continue; // previous measure was probably multi-rest
            }
            for &m in &graphical_measures {
                GraphicalMeasure::reset_layout(g, m);
            }
            let source_measure =
                g[graphical_measures[0]].parent_source_measure.expect("measure without parentSourceMeasure");
            let source_measure_ends_part = g.sheet.source_measures[source_measure.ix()].has_end_line;
            let source_measure_breaks_system =
                source_measure_ends_part && g.sheet.rules.new_part_and_system_after_final_barline;
            let is_system_start_measure = self.current_system_params.is_system_start_measure();
            g.sheet.source_measures[source_measure.ix()].is_system_start_measure = is_system_start_measure;
            let is_first_source_measure = Some(source_measure) == g.sheet.get_first_source_measure();
            let mut current_measure_begin_instructions_width = g.sheet.rules.measure_left_margin;
            let mut current_measure_end_instructions_width = 0.0;

            // measure width = begin instructions (clef, key, rhythm) + staff entries + end instructions
            let measure_start_line = self.get_measure_start_line(g);
            current_measure_begin_instructions_width +=
                self.get_line_width(g, graphical_measures[0], measure_start_line, is_system_start_measure);
            if !self.lead_sheet {
                let mut force_show_rhythm = false;
                if prev_measure_ends_part && g.sheet.rules.show_rhythm_again_after_part_end_or_final_barline {
                    force_show_rhythm = true;
                }
                current_measure_begin_instructions_width += self.add_begin_instructions(
                    g,
                    &graphical_measures,
                    is_system_start_measure,
                    is_first_source_measure || force_show_rhythm,
                );
                current_measure_end_instructions_width += self.add_end_instructions(g, &graphical_measures);
            }
            let mut current_measure_var_width: f64 = 0.0;
            for i in 0..self.number_of_visible_staff_lines {
                current_measure_var_width =
                    js_max(current_measure_var_width, g[graphical_measures[i]].minimum_staff_entries_width);
            }

            let measure_end_line = self.get_measure_end_line(g);
            current_measure_end_instructions_width +=
                self.get_line_width(g, graphical_measures[0], measure_end_line, is_system_start_measure);
            let mut next_measure_begin_instruction_width = g.sheet.rules.measure_left_margin;

            // key or rhythm changes at the start of the next measure
            if self.measure_list_index + 1 < self.measure_list.len() {
                let next_graphical_measures = self.measure_list[self.measure_list_index + 1].clone();
                let next_source_measure = next_graphical_measures.first().and_then(|&m| g[m].parent_source_measure);
                if let Some(next) = next_source_measure
                    && g.sheet.source_measures[next.ix()].has_begin_instructions(&g.sheet)
                {
                    next_measure_begin_instruction_width +=
                        self.add_begin_instructions(g, &next_graphical_measures, false, false);
                }
            }
            let mut total_measure_width = current_measure_begin_instructions_width
                + current_measure_end_instructions_width
                + current_measure_var_width;
            if truthy(g.sheet.source_measures[source_measure.ix()].multiple_rest_measures) {
                current_measure_var_width = g.sheet.rules.multiple_rest_measure_default_width;
                total_measure_width = current_measure_begin_instructions_width
                    + current_measure_end_instructions_width
                    + current_measure_var_width;
                // stretchMusicSystem needs a real width, not the constructor's -1
                for i in 0..self.number_of_visible_staff_lines {
                    if let Some(&m) = graphical_measures.get(i) {
                        g[m].minimum_staff_entries_width = current_measure_var_width;
                    }
                }
            }
            let current_measure_number_in_system = self.current_system_params.system_measures.len();
            let label_width = if self.current_system_params.max_label_length > 0.0 {
                self.current_system_params.max_label_length + g.sheet.rules.system_labels_right_margin
            } else {
                0.0
            };
            let measure_fits_in_system = self.current_system_params.current_width
                + total_measure_width
                + next_measure_begin_instruction_width
                + label_width
                < system_max_width;
            let rules = &g.sheet.rules;
            let sm = &g.sheet.source_measures[source_measure.ix()];
            let do_xml_page_break = rules.new_page_at_xml_new_page_attribute && sm.print_new_page_xml;
            let implied_system_break =
                do_xml_page_break || (rules.new_system_at_xml_new_page_attribute && sm.print_new_page_xml);
            let do_xml_line_break = implied_system_break
                || (rules.new_system_at_xml_new_system_attribute && sm.print_new_system_xml)
                || current_measure_number_in_system as f64 == rules.render_x_measures_per_line_aka_system
                    && current_measure_number_in_system > 0;
            let stretch_last_system_line = rules.stretch_last_system_line;
            if is_system_start_measure || (measure_fits_in_system && !do_xml_line_break) {
                self.add_measure_to_system(
                    g,
                    &graphical_measures,
                    measure_start_line,
                    measure_end_line,
                    total_measure_width,
                    current_measure_begin_instructions_width,
                    current_measure_var_width,
                    current_measure_end_instructions_width,
                );
                self.update_active_clefs(g, source_measure, &graphical_measures);
                self.measure_list_index += 1;
                if source_measure_breaks_system {
                    if self.max_system_to_draw_number_reached(g) {
                        self.finalize_current_system(g, &graphical_measures, !stretch_last_system_line, false, false);
                        return self.music_systems.clone();
                    }
                    self.finalize_current_and_create_new_system(
                        g,
                        &graphical_measures,
                        !stretch_last_system_line,
                        false,
                        false,
                    );
                }
                prev_measure_ends_part = source_measure_ends_part;
            } else {
                if self.max_system_to_draw_number_reached(g) {
                    self.finalize_current_system(g, &graphical_measures, false, true, do_xml_page_break);
                    return self.music_systems.clone();
                }
                self.finalize_current_and_create_new_system(g, &graphical_measures, false, true, do_xml_page_break);
                // the same measure is checked again, prevMeasureEndsPart stays
            }
        }
        if !self.current_system_params.system_measures.is_empty() {
            let last = self.measure_list[self.measure_list.len() - 1].clone();
            let stretch_last_system_line = g.sheet.rules.stretch_last_system_line;
            if self.max_system_to_draw_number_reached(g) {
                self.finalize_current_system(g, &last, !stretch_last_system_line, false, false);
                return self.music_systems.clone();
            }
            self.finalize_current_and_create_new_system(g, &last, !stretch_last_system_line, false, false);
        }
        self.music_systems.clone()
    }

    fn max_system_to_draw_number_reached(&self, g: &GraphicalMusicSheet) -> bool {
        g.sheet.rules.max_system_to_draw_number == self.music_systems.len() as f64
    }

    /// The y positions of the staff lines in each system, then of the systems on the pages.
    pub fn calculate_system_y_layout(&mut self, g: &mut GraphicalMusicSheet) {
        for i in 0..self.music_systems.len() {
            let system = self.music_systems[i];
            self.optimize_distance_between_staff_lines(g, system);
        }
        self.calculate_music_systems_relative_positions(g);
    }

    /// Sets the width of the staff measures of one source measure.
    pub fn set_measure_width(
        &self,
        g: &mut GraphicalMusicSheet,
        graphical_measures: &[GraphicalMeasureIx],
        width: f64,
        begin_instr_width: f64,
        end_instr_width: f64,
    ) {
        for &measure in graphical_measures {
            GraphicalMeasure::set_width(g, measure, width);
            if begin_instr_width > 0.0 {
                g[measure].begin_instructions_width = begin_instr_width;
            }
            if end_instr_width > 0.0 {
                g[measure].end_instructions_width = end_instr_width;
            }
        }
    }

    /// Finalizes the current system and opens a new empty one, which gets the measure that did
    /// not fit in the next iteration.
    pub fn finalize_current_and_create_new_system(
        &mut self,
        g: &mut GraphicalMusicSheet,
        measures: &[GraphicalMeasureIx],
        system_ends_part: bool,
        check_extra_instruction_measure: bool,
        start_new_page: bool,
    ) {
        self.finalize_current_system(g, measures, system_ends_part, check_extra_instruction_measure, start_new_page);
        self.current_system_params = SystemBuildParameters::default();
        if self.measure_list_index < self.measure_list.len() {
            let system = self.init_music_system(g);
            self.current_system_params.current_system = Some(system);
            self.current_system_params.max_label_length = g[system].max_label_length;
        }
    }

    pub fn finalize_current_system(
        &mut self,
        g: &mut GraphicalMusicSheet,
        measures: &[GraphicalMeasureIx],
        system_ends_part: bool,
        check_extra_instruction_measure: bool,
        start_new_page: bool,
    ) {
        let system = self.current_system_params.system();
        g[system].breaks_page = start_new_page;
        self.adapt_repetition_line_with_if_needed(g);
        if check_extra_instruction_measure {
            self.check_and_create_extra_instruction_measure(g, measures);
        }
        self.stretch_music_system(g, system_ends_part);
    }

    /// A line repetition ending where another starts at the system end: the combined `:||:` line
    /// becomes `:||` here; the next system starts with `||:`.
    pub fn adapt_repetition_line_with_if_needed(&mut self, g: &mut GraphicalMusicSheet) {
        if !self.current_system_params.system_measures.is_empty() {
            let system = self.current_system_params.system();
            let measures = g[system].graphical_measures.last().expect("system without measures").clone();
            let mut diff = 0.0;
            let measure_params = self.current_system_params.system_measures.last_mut().unwrap();
            if measure_params.end_line == SystemLinesEnum::DotsBoldBoldDots {
                measure_params.end_line = SystemLinesEnum::DotsThinBold;
                diff = GraphicalMeasure::get_line_width(g, measures[0], SystemLinesEnum::DotsBoldBoldDots) / 2.0
                    - GraphicalMeasure::get_line_width(g, measures[0], SystemLinesEnum::DotsThinBold);
            }
            self.current_system_params.current_system_fix_width -= diff;
            for &measure in &measures {
                g[measure].end_instructions_width -= diff;
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn add_measure_to_system(
        &mut self,
        g: &mut GraphicalMusicSheet,
        graphical_measures: &[GraphicalMeasureIx],
        measure_start_line: SystemLinesEnum,
        measure_end_line: SystemLinesEnum,
        total_measure_width: f64,
        current_measure_begin_instructions_width: f64,
        current_var_width: f64,
        current_measure_end_instructions_width: f64,
    ) {
        self.current_system_params
            .system_measures
            .push(MeasureBuildParameters { begin_line: measure_start_line, end_line: measure_end_line });
        self.set_measure_width(
            g,
            graphical_measures,
            total_measure_width,
            current_measure_begin_instructions_width,
            current_measure_end_instructions_width,
        );
        self.add_stave_measures_to_system(g, graphical_measures);
        let p = &mut self.current_system_params;
        p.current_width += total_measure_width;
        p.current_system_fix_width += current_measure_begin_instructions_width + current_measure_end_instructions_width;
        p.current_system_var_width += current_var_width;
        p.system_measure_index += 1;
    }

    /// `symbolFactory.createMusicSystem`, its staff lines and labels.
    pub fn init_music_system(&mut self, g: &mut GraphicalMusicSheet) -> MusicSystemIx {
        let music_system = symbol_factory::create_music_system(g, self.global_system_index);
        self.global_system_index += 1;
        self.music_systems.push(music_system);
        self.layout_system_staves(g, music_system);
        let rules = &g.sheet.rules;
        let (text_height, right_margin, factor) =
            (rules.instrument_label_text_height, rules.system_labels_right_margin, rules.label_margin_border_factor);
        let is_first_system = self.music_systems.len() == 1;
        MusicSystem::create_music_system_label(g, music_system, text_height, right_margin, factor, is_first_system);
        music_system
    }

    /// The system width for the page width.
    pub fn get_full_page_system_width(&self, g: &GraphicalMusicSheet) -> f64 {
        let rules = &g.sheet.rules;
        g.sheet.page_width
            - rules.page_left_margin
            - rules.page_right_margin
            - rules.system_left_margin
            - rules.system_right_margin
    }

    pub fn layout_system_staves(&mut self, g: &mut GraphicalMusicSheet, music_system: MusicSystemIx) {
        let system_width = self.get_full_page_system_width(g);
        let bb = g[music_system].position_and_shape;
        g.boxes[bb].set_border_left(0.0);
        g.boxes[bb].set_border_right(system_width);
        g.boxes[bb].set_border_top(0.0);
        let mut staff_list: Vec<StaffIx> = Vec::new();
        let sheet = &g.sheet;
        for instrument in &sheet.instruments {
            if !instrument.is_visible(sheet) || instrument.voices.is_empty() {
                continue;
            }
            for &staff in &instrument.staves {
                if !sheet.staff(staff).visible {
                    continue;
                }
                staff_list.push(staff);
            }
        }
        let mut multi_lyrics = false;
        if self.lead_sheet {
            for &staff in &staff_list {
                let instrument = sheet.staff(staff).parent_instrument;
                if sheet.instrument(instrument).lyric_verses_numbers.len() > 1 {
                    multi_lyrics = true;
                    break;
                }
            }
        }
        let mut y_offset_sum = 0.0;
        for i in 0..staff_list.len() {
            self.add_staff_line_to_music_system(g, Some(music_system), y_offset_sum, staff_list[i]);
            y_offset_sum += g.sheet.rules.staff_height;
            if i + 1 < staff_list.len() {
                let y_offset = if self.lead_sheet && !multi_lyrics {
                    2.5
                } else if g.sheet.staff(staff_list[i]).parent_instrument
                    == g.sheet.staff(staff_list[i + 1]).parent_instrument
                {
                    g.sheet.rules.between_staff_distance
                } else {
                    g.sheet.rules.staff_distance
                };
                y_offset_sum += y_offset;
            }
        }
        g.boxes[bb].set_border_bottom(y_offset_sum);
    }

    /// Creates the staff line of `staff` in the system.
    #[allow(clippy::needless_range_loop)]
    pub fn add_staff_line_to_music_system(
        &mut self,
        g: &mut GraphicalMusicSheet,
        music_system: Option<MusicSystemIx>,
        relative_y_position: f64,
        staff: StaffIx,
    ) {
        let Some(music_system) = music_system else {
            return;
        };
        let staff_line = symbol_factory::create_staff_line(g, music_system, staff);
        g[music_system].staff_lines.push(staff_line);
        let bb = g[staff_line].position_and_shape;
        let system_width = g.boxes[g[music_system].position_and_shape].size().width;
        let staff_height = g.sheet.rules.staff_height;
        let staff_line_width = g.sheet.rules.staff_line_width;
        let b = &mut g.boxes[bb];
        b.set_border_right(system_width);
        b.set_relative_position(PointF2D::new(0.0, relative_y_position));
        b.set_border_left(0.0);
        b.set_border_top(0.0);
        b.set_border_bottom(staff_height);
        let width = b.size().width;
        for i in 0..5 {
            let mut start = PointF2D::new(0.0, i as f64 * staff_height / 4.0);
            let mut end = PointF2D::new(width, i as f64 * staff_height / 4.0);
            if self.lead_sheet {
                start.y = 0.0;
                end.y = 0.0;
            }
            g[staff_line].staff_lines[i] =
                Some(GraphicalLine::new(start, end, staff_line_width, OutlineAndFillStyleEnum::BaseWritingColor, None));
        }
    }

    /// The active instructions from the first source measure, updated through the measures
    /// before the first drawn one (`drawFromMeasureNumber`).
    pub fn initialize_active_instructions(&mut self, g: &mut GraphicalMusicSheet, measure_list: &[GraphicalMeasureIx]) {
        let Some(first_source_measure) = g.sheet.get_first_source_measure() else {
            return;
        };
        self.visible_staff_indices = g.get_visible_staves_indices_from_source_measure(measure_list);
        for i in 0..self.visible_staff_indices.len() {
            let staff_index = self.visible_staff_indices[i];
            let graphical_measure = g
                .get_graphical_measure_from_source_measure_and_index(first_source_measure, staff_index)
                .expect("MusicSystemBuilder.initializeActiveInstructions: no graphical measure");
            let first_entry = g.sheet.source_measures[first_source_measure.ix()]
                .first_instructions_staff_entries
                .get(staff_index)
                .copied()
                .flatten()
                .expect("MusicSystemBuilder.initializeActiveInstructions: no first instructions entry");
            let instructions = g.sheet.source_staff_entry(first_entry).instructions.clone();
            self.active_clefs[i] = instructions.first().copied();
            g[graphical_measure].initially_active_clef = self.active_clefs[i].map(|c| clef_of(g, c));
            if let Some(&first_key_instruction) = instructions.get(1) {
                let key_instruction = KeyInstruction::copy(&key_of(g, first_key_instruction));
                let key_instruction = self.transpose_key_instruction(g, key_instruction, graphical_measure);
                self.active_keys[i] = Some(key_instruction);
            }
            self.active_rhythm[i] = instructions.get(2).copied();
        }

        let mut measure_idx = 0usize;
        while (measure_idx as f64) < g.sheet.rules.min_measure_to_draw_index {
            let Some(source_measure) = g.sheet.source_measures.get(measure_idx) else {
                measure_idx += 1;
                continue;
            };
            for vis_staff_idx in 0..self.visible_staff_indices.len() {
                let staff_index = self.visible_staff_indices[vis_staff_idx];
                if let Some(first_entry) =
                    source_measure.first_instructions_staff_entries.get(staff_index).copied().flatten()
                {
                    for &instruction in &g.sheet.source_staff_entry(first_entry).instructions {
                        match &g.sheet.instruction(instruction).kind {
                            InstructionKind::Clef(_) => self.active_clefs[vis_staff_idx] = Some(instruction),
                            InstructionKind::Key(k) => self.active_keys[vis_staff_idx] = Some(k.clone()),
                            InstructionKind::Rhythm(_) => self.active_rhythm[vis_staff_idx] = Some(instruction),
                        }
                    }
                }
                for entry in source_measure.get_entries_per_staff(&g.sheet, staff_index) {
                    for &instruction in &g.sheet.source_staff_entry(entry).instructions {
                        if let InstructionKind::Clef(_) = g.sheet.instruction(instruction).kind {
                            self.active_clefs[vis_staff_idx] = Some(instruction);
                        }
                    }
                }
                if let Some(last_entry) =
                    source_measure.last_instructions_staff_entries.get(staff_index).copied().flatten()
                {
                    for &instruction in &g.sheet.source_staff_entry(last_entry).instructions {
                        if let InstructionKind::Clef(_) = g.sheet.instruction(instruction).kind {
                            self.active_clefs[vis_staff_idx] = Some(instruction);
                        }
                    }
                }
            }
            measure_idx += 1;
        }
    }

    /// Without a transpose calculator (OSMD's default) the key is returned unchanged.
    pub fn transpose_key_instruction(
        &self,
        g: &GraphicalMusicSheet,
        key_instruction: KeyInstruction,
        graphical_measure: GraphicalMeasureIx,
    ) -> KeyInstruction {
        let _transpose_halftones = GraphicalMeasure::get_transposed_halftones(g, graphical_measure);
        // WAVE2: MusicSheetCalculator.transposeCalculator.transposeKey(keyInstruction, transposeHalftones) when
        // transposeHalftones !== keyInstruction.isTransposedBy and the instrument is not percussion.
        key_instruction
    }

    /// Width of the begin instructions (key, clef, rhythm, repetition) of the measures.
    pub fn add_begin_instructions(
        &mut self,
        g: &mut GraphicalMusicSheet,
        measures: &[GraphicalMeasureIx],
        is_system_first_measure: bool,
        is_first_source_measure: bool,
    ) -> f64 {
        let measure_count = measures.len();
        if measure_count == 0 {
            return 0.0;
        }
        let mut total_begin_instruction_length_x: f64 = 0.0;
        let source_measure = g[measures[0]].parent_source_measure.expect("measure without parentSourceMeasure");
        let mut staves = Vec::new();
        for (idx, &measure) in measures.iter().enumerate() {
            staves.push(GraphicalMeasure::get_vf_stave(g, measure));
            let staff_index = self.visible_staff_indices[idx];
            let begin_instructions_staff_entry = g.sheet.source_measures[source_measure.ix()]
                .first_instructions_staff_entries
                .get(staff_index)
                .copied()
                .flatten();
            let begin_instruction_length_x = self.add_instructions_at_measure_begin(
                g,
                begin_instructions_staff_entry,
                measure,
                idx,
                is_first_source_measure,
                is_system_first_measure,
            );
            total_begin_instruction_length_x = js_max(total_begin_instruction_length_x, begin_instruction_length_x);
        }
        // x-aligns the begin modifiers (e.g. time signatures of transposing instruments)
        pauta_engrave::stave::Stave::format_beg_modifiers(&mut g.vf, &staves);
        total_begin_instruction_length_x
    }

    /// Width of the end instructions (clef, repetition) of the measures.
    pub fn add_end_instructions(&mut self, g: &mut GraphicalMusicSheet, measures: &[GraphicalMeasureIx]) -> f64 {
        if measures.is_empty() {
            return 0.0;
        }
        let mut total_end_instruction_length_x: f64 = 0.5;
        let source_measure = g[measures[0]].parent_source_measure.expect("measure without parentSourceMeasure");
        for (idx, &measure) in measures.iter().enumerate() {
            let staff_index = self.visible_staff_indices[idx];
            let end_instructions_staff_entry = g.sheet.source_measures[source_measure.ix()]
                .last_instructions_staff_entries
                .get(staff_index)
                .copied()
                .flatten();
            let end_instruction_length_x =
                self.add_instructions_at_measure_end(g, end_instructions_staff_entry, measure, measures);
            total_end_instruction_length_x = js_max(total_end_instruction_length_x, end_instruction_length_x);
        }
        total_end_instruction_length_x
    }

    /// `AddInstructionsAtMeasureBegin`.
    pub fn add_instructions_at_measure_begin(
        &mut self,
        g: &mut GraphicalMusicSheet,
        first_entry: Option<SourceStaffEntryIx>,
        measure: GraphicalMeasureIx,
        visible_staff_idx: usize,
        is_first_source_measure: bool,
        is_system_start_measure: bool,
    ) -> f64 {
        let mut instructions_length_x = 0.0;
        let mut current_clef: Option<ClefInstruction> = None;
        let mut current_key: Option<KeyInstruction> = None;
        let mut current_rhythm: Option<InstructionIx> = None;
        if let Some(first_entry) = first_entry {
            for &instruction in &g.sheet.source_staff_entry(first_entry).instructions {
                match &g.sheet.instruction(instruction).kind {
                    InstructionKind::Clef(c) => current_clef = Some(c.clone()),
                    InstructionKind::Key(k) => current_key = Some(k.clone()),
                    InstructionKind::Rhythm(_) => current_rhythm = Some(instruction),
                }
            }
        }
        let active_clef = self.active_clefs[visible_staff_idx].map(|c| clef_of(g, c));
        g[measure].initially_active_clef = current_clef.clone().or_else(|| active_clef.clone());
        if is_system_start_measure {
            if current_clef.is_none() {
                current_clef = active_clef.clone();
            }
            if current_key.is_none() {
                let active_key = self.active_keys[visible_staff_idx]
                    .as_ref()
                    .expect("MusicSystemBuilder: KeyInstruction.copy(undefined)");
                current_key = Some(KeyInstruction::copy(active_key));
            }
            if is_first_source_measure && current_rhythm.is_none() {
                current_rhythm = self.active_rhythm[visible_staff_idx];
            }
        }
        let mut clef_added = false;
        let mut key_added = false;
        let mut rhythm_added = false;
        if let Some(clef) = &current_clef {
            GraphicalMeasure::add_clef_at_begin(g, measure, clef);
            clef_added = true;
        } else {
            current_clef = active_clef;
        }
        if let Some(key) = current_key {
            let key = self.transpose_key_instruction(g, key, measure);
            let previous_key = if is_system_start_measure { None } else { self.active_keys[visible_staff_idx].clone() };
            let current_clef = current_clef.as_ref().expect("MusicSystemBuilder: no active clef");
            GraphicalMeasure::add_key_at_begin(g, measure, &key, previous_key.as_ref(), current_clef);
            key_added = true;
        }
        if let Some(rhythm) = current_rhythm
            && g.sheet.instruction(rhythm).print_object
            && g.sheet.rules.render_time_signatures
        {
            let mut print_rhythm = true;
            // a previous pickup measure printed it already (not necessarily a pickup, see OSMD #1069)
            let measure_number = g[measure].measure_number as f64;
            let pickup_measure_index = measure_number - 1.0;
            let measure_index = pickup_measure_index - g.sheet.rules.min_measure_to_draw_index;
            let previous_measure_list = (measure_index >= 0.0 && measure_index.fract() == 0.0)
                .then(|| self.measure_list.get(measure_index as usize))
                .flatten();
            if measure_number - 1.0 >= 0.0
                && let Some(previous_measure_list) = previous_measure_list
            {
                let previous_measure = previous_measure_list.first().and_then(|&m| g[m].parent_source_measure);
                if let Some(previous) = previous_measure {
                    let previous = &g.sheet.source_measures[previous.ix()];
                    if previous.implicit_measure && previous.rhythm_printed.is_some() {
                        print_rhythm = false;
                    }
                }
            }
            if print_rhythm {
                let rhythm_instruction =
                    g.sheet.instruction(rhythm).rhythm().expect("MusicSystemBuilder: rhythm instruction").clone();
                GraphicalMeasure::add_rhythm_at_begin(g, measure, &rhythm_instruction);
                let source_measure = g[measure].parent_source_measure.expect("measure without parentSourceMeasure");
                g.sheet.source_measures[source_measure.ix()].rhythm_printed = Some(rhythm);
                rhythm_added = true;
            }
        }
        if clef_added || key_added || rhythm_added {
            instructions_length_x += g[measure].begin_instructions_width;
            if rhythm_added {
                instructions_length_x += g.sheet.rules.rhythm_right_margin;
            }
        }
        instructions_length_x
    }

    pub fn add_instructions_at_measure_end(
        &mut self,
        g: &mut GraphicalMusicSheet,
        last_entry: Option<SourceStaffEntryIx>,
        measure: GraphicalMeasureIx,
        measures: &[GraphicalMeasureIx],
    ) -> f64 {
        let Some(last_entry) = last_entry else {
            return 0.0;
        };
        let instructions = g.sheet.source_staff_entry(last_entry).instructions.clone();
        if instructions.is_empty() {
            return 0.0;
        }
        for instruction in instructions {
            if let InstructionKind::Clef(active_clef) = &g.sheet.instruction(instruction).kind {
                let active_clef = active_clef.clone();
                GraphicalMeasure::add_clef_at_end(g, measure, &active_clef, true);
                for &other_vertical_measure in measures {
                    if other_vertical_measure != measure {
                        GraphicalMeasure::add_clef_at_end(g, other_vertical_measure, &active_clef, false);
                    }
                }
            }
        }
        g.sheet.rules.measure_right_margin + g[measure].end_instructions_width
    }

    /// Updates the active clefs (and keys and rhythms) from the measure's instructions. Runs after
    /// the measure was added to a system, so that checking whether it fits changes nothing.
    pub fn update_active_clefs(
        &mut self,
        g: &GraphicalMusicSheet,
        measure: SourceMeasureIx,
        graphical_measures: &[GraphicalMeasureIx],
    ) {
        let sm = &g.sheet.source_measures[measure.ix()];
        for vis_staff_idx in 0..graphical_measures.len() {
            let staff_index = self.visible_staff_indices[vis_staff_idx];
            if let Some(first_entry) = sm.first_instructions_staff_entries.get(staff_index).copied().flatten() {
                for &instruction in &g.sheet.source_staff_entry(first_entry).instructions {
                    match &g.sheet.instruction(instruction).kind {
                        InstructionKind::Clef(_) => self.active_clefs[vis_staff_idx] = Some(instruction),
                        InstructionKind::Key(k) => self.active_keys[vis_staff_idx] = Some(k.clone()),
                        InstructionKind::Rhythm(_) => self.active_rhythm[vis_staff_idx] = Some(instruction),
                    }
                }
            }
            for entry in sm.get_entries_per_staff(&g.sheet, staff_index) {
                for &instruction in &g.sheet.source_staff_entry(entry).instructions {
                    if let InstructionKind::Clef(_) = g.sheet.instruction(instruction).kind {
                        self.active_clefs[vis_staff_idx] = Some(instruction);
                    }
                }
            }
            if let Some(last_entry) = sm.last_instructions_staff_entries.get(staff_index).copied().flatten() {
                for &instruction in &g.sheet.source_staff_entry(last_entry).instructions {
                    if let InstructionKind::Clef(_) = g.sheet.instruction(instruction).kind {
                        self.active_clefs[vis_staff_idx] = Some(instruction);
                    }
                }
            }
        }
    }

    /// Adds an extra measure for a key or rhythm change at the start of the next system's
    /// first measure, so the change shows at the end of this system.
    pub fn check_and_create_extra_instruction_measure(
        &mut self,
        g: &mut GraphicalMusicSheet,
        measures: &[GraphicalMeasureIx],
    ) {
        let source_measure = g[measures[0]].parent_source_measure.expect("measure without parentSourceMeasure");
        let first_staff_entries = g.sheet.source_measures[source_measure.ix()].first_instructions_staff_entries.clone();
        let mut visible_instruction_entries: Vec<Option<SourceStaffEntryIx>> = Vec::new();
        for &measure in measures {
            let staff = g[measure].parent_staff.expect("measure without ParentStaff");
            let id = g.sheet.staff(staff).id_in_music_sheet.expect("Staff.idInMusicSheet undefined");
            visible_instruction_entries.push(first_staff_entries.get(id).copied().flatten());
        }
        let mut max_measure_width: f64 = 0.0;
        for vis_staff_idx in 0..visible_instruction_entries.len() {
            let Some(sse) = visible_instruction_entries[vis_staff_idx] else {
                continue;
            };
            let mut key_instruction: Option<KeyInstruction> = None;
            let mut rhythm_instruction: Option<InstructionIx> = None;
            for &instruction in &g.sheet.source_staff_entry(sse).instructions {
                match &g.sheet.instruction(instruction).kind {
                    InstructionKind::Key(k) => {
                        let active = self.active_keys[vis_staff_idx].as_ref().expect("activeKeys entry undefined");
                        if k.key() != active.key() {
                            key_instruction = Some(k.clone());
                        }
                    }
                    InstructionKind::Rhythm(_) => {
                        if Some(instruction) != self.active_rhythm[vis_staff_idx] {
                            rhythm_instruction = Some(instruction);
                        }
                    }
                    InstructionKind::Clef(_) => {}
                }
            }
            if key_instruction.is_some() || rhythm_instruction.is_some() {
                let measure_width =
                    self.add_extra_instruction_measure(g, vis_staff_idx, key_instruction, rhythm_instruction);
                max_measure_width = js_max(max_measure_width, measure_width);
            }
        }
        if max_measure_width > 0.0 {
            self.current_system_params
                .system_measures
                .push(MeasureBuildParameters { begin_line: SystemLinesEnum::None, end_line: SystemLinesEnum::None });
            self.current_system_params.current_width += max_measure_width;
            self.current_system_params.current_system_fix_width += max_measure_width;
        }
    }

    pub fn add_extra_instruction_measure(
        &mut self,
        g: &mut GraphicalMusicSheet,
        vis_staff_idx: usize,
        key_instruction: Option<KeyInstruction>,
        rhythm_instruction: Option<InstructionIx>,
    ) -> f64 {
        let current_system = self.current_system_params.system();
        let staff_line = g[current_system].staff_lines[vis_staff_idx];
        let measure = symbol_factory::create_extra_graphical_measure(g, staff_line);
        if let Some(key) = &key_instruction {
            let active_key = self.active_keys[vis_staff_idx].clone();
            let active_clef = self.active_clefs[vis_staff_idx].map(|c| clef_of(g, c));
            let active_clef = active_clef.expect("MusicSystemBuilder: no active clef");
            GraphicalMeasure::add_key_at_begin(g, measure, key, active_key.as_ref(), &active_clef);
        }
        if let Some(rhythm) = rhythm_instruction
            && g.sheet.instruction(rhythm).print_object
        {
            let r = g.sheet.instruction(rhythm).rhythm().expect("rhythm instruction").clone();
            GraphicalMeasure::add_rhythm_at_begin(g, measure, &r);
        }
        let rules = &g.sheet.rules;
        let (staff_height, left, right) = (rules.staff_height, rules.measure_left_margin, rules.measure_right_margin);
        let width = left + g[measure].begin_instructions_width + right;
        let bb = g[measure].position_and_shape;
        let b = &mut g.boxes[bb];
        b.set_border_left(0.0);
        b.set_border_top(0.0);
        b.set_border_bottom(staff_height);
        b.set_border_right(width);
        g[staff_line].measures.push(measure);
        width
    }

    /// Adds the vertical measures to the current system.
    pub fn add_stave_measures_to_system(
        &mut self,
        g: &mut GraphicalMusicSheet,
        graphical_measures: &[GraphicalMeasureIx],
    ) {
        if graphical_measures.is_empty() {
            return;
        }
        let gmeasures: Vec<GraphicalMeasureIx> = graphical_measures.to_vec();
        let current_system = self.current_system_params.system();
        for vis_staff_idx in 0..self.number_of_visible_staff_lines {
            let measure = gmeasures[vis_staff_idx];
            let staff_line = g[current_system].staff_lines[vis_staff_idx];
            g[staff_line].measures.push(measure);
            GraphicalMeasure::set_parent_staff_line(g, measure, Some(staff_line));
        }
        MusicSystem::add_graphical_measures(g, current_system, gmeasures);
    }

    /// The line the current measure begins with.
    pub fn get_measure_start_line(&self, g: &GraphicalMusicSheet) -> SystemLinesEnum {
        let this_measure_begins_line_rep = self.this_measure_begins_line_repetition(g);
        if this_measure_begins_line_rep {
            let is_global_first_measure = self.measure_list_index == 0;
            if is_global_first_measure && g.sheet.rules.repetition_allow_first_measure_beginning_repeat_barline {
                return SystemLinesEnum::BoldThinDots;
            }
            let is_system_start_measure = self.current_system_params.is_system_start_measure();
            if self.previous_measure_ends_line_repetition(g) && !is_system_start_measure {
                return SystemLinesEnum::DotsBoldBoldDots;
            }
            if !is_global_first_measure {
                return SystemLinesEnum::BoldThinDots;
            }
        }
        SystemLinesEnum::None
    }

    /// The line the current measure ends with.
    pub fn get_measure_end_line(&self, g: &GraphicalMusicSheet) -> SystemLinesEnum {
        let mut source_measure = g[self.measure_list[self.measure_list_index][0]].parent_source_measure;
        if let Some(sm) = source_measure {
            let m = &g.sheet.source_measures[sm.ix()];
            if g.sheet.rules.render_multiple_rest_measures && m.multiple_rest_measures.is_some_and(|n| n > 1.0) {
                // the bar line of the last measure of the multi-rest
                let new_index = js_min(
                    (g.sheet.source_measures.len() - 1) as f64,
                    m.measure_list_index as f64 + m.multiple_rest_measures.unwrap() - 1.0,
                );
                source_measure = Some(SourceMeasureIx::new(new_index as usize));
            }
        }

        if self.next_measure_begins_line_repetition(g) && self.this_measure_ends_line_repetition(g) {
            return SystemLinesEnum::DotsBoldBoldDots;
        }
        if self.this_measure_ends_line_repetition(g) {
            return SystemLinesEnum::DotsThinBold;
        }
        if self.next_measure_has_key_instruction_change(g) {
            return SystemLinesEnum::DoubleThin;
        }
        match source_measure {
            None => SystemLinesEnum::SingleThin,
            Some(sm) => g.sheet.source_measures[sm.ix()].ending_bar_style_enum,
        }
    }

    /// The width of the line; a `:||:` counts half per measure.
    pub fn get_line_width(
        &self,
        g: &GraphicalMusicSheet,
        measure: GraphicalMeasureIx,
        system_line_enum: SystemLinesEnum,
        is_system_start_measure: bool,
    ) -> f64 {
        let mut width = GraphicalMeasure::get_line_width(g, measure, system_line_enum);
        if system_line_enum == SystemLinesEnum::DotsBoldBoldDots {
            width /= 2.0;
        }
        if is_system_start_measure && system_line_enum == SystemLinesEnum::BoldThinDots {
            width += g.sheet.rules.distance_between_last_instruction_and_repetition_barline;
        }
        width
    }

    pub fn previous_measure_ends_line_repetition(&self, g: &GraphicalMusicSheet) -> bool {
        if self.measure_list_index == 0 {
            return false;
        }
        self.measure_list[self.measure_list_index - 1]
            .iter()
            .any(|&m| GraphicalMeasure::ends_with_line_repetition(g, m))
    }

    pub fn this_measure_begins_line_repetition(&self, g: &GraphicalMusicSheet) -> bool {
        self.measure_list[self.measure_list_index].iter().any(|&m| GraphicalMeasure::begins_with_line_repetition(g, m))
    }

    pub fn next_measure_begins_line_repetition(&self, g: &GraphicalMusicSheet) -> bool {
        let next_measure_index = self.measure_list_index + 1;
        if next_measure_index >= g.sheet.source_measures.len() {
            return false;
        }
        let Some(next) = self.measure_list.get(next_measure_index) else {
            return false;
        };
        next.iter().any(|&m| GraphicalMeasure::begins_with_line_repetition(g, m))
    }

    #[allow(clippy::needless_range_loop)]
    pub fn this_measure_ends_line_repetition(&self, g: &GraphicalMusicSheet) -> bool {
        for &measure in &self.measure_list[self.measure_list_index] {
            if GraphicalMeasure::ends_with_line_repetition(g, measure) {
                return true;
            }
            let Some(parent) = g[measure].parent_source_measure else {
                continue;
            };
            if g.sheet.source_measures[parent.ix()].is_reduced_to_multi_rest {
                // whether the last measure of the multi-rest chain ends a repetition
                let sheet = &g.sheet;
                let mut current_multirest_measure = parent;
                let start_measure_index = parent.ix();
                let mut current_multirest_measure_number =
                    sheet.source_measures[current_multirest_measure.ix()].multiple_rest_measure_number;
                for i in start_measure_index + 1..sheet.source_measures.len() {
                    let next_multirest_measure = &sheet.source_measures[i];
                    if next_multirest_measure.multiple_rest_measure_number >= current_multirest_measure_number {
                        current_multirest_measure = SourceMeasureIx::new(i);
                        current_multirest_measure_number = next_multirest_measure.multiple_rest_measure_number;
                    } else {
                        break;
                    }
                }
                return sheet.source_measures[current_multirest_measure.ix()].ends_with_line_repetition(sheet);
            }
        }
        false
    }

    pub fn next_measure_begins_word_repetition(&self, g: &GraphicalMusicSheet) -> bool {
        let next_measure_index = self.measure_list_index + 1;
        if next_measure_index >= g.sheet.source_measures.len() || next_measure_index + 1 > self.measure_list.len() {
            return false;
        }
        self.measure_list[next_measure_index].iter().any(|&m| GraphicalMeasure::begins_with_word_repetition(g, m))
    }

    pub fn this_measure_ends_word_repetition(&self, g: &GraphicalMusicSheet) -> bool {
        self.measure_list[self.measure_list_index].iter().any(|&m| GraphicalMeasure::ends_with_word_repetition(g, m))
    }

    pub fn next_measure_has_key_instruction_change(&self, g: &GraphicalMusicSheet) -> bool {
        self.get_next_measure_key_instruction(g).is_some()
    }

    /// The key instruction of the next measure's first visible staff (OSMD only looks at the
    /// first one: the loop returns in its first iteration).
    pub fn get_next_measure_key_instruction(&self, g: &GraphicalMusicSheet) -> Option<InstructionIx> {
        if self.measure_list_index + 1 < self.measure_list.len()
            && !self.measure_list[self.measure_list_index].is_empty()
        {
            let vis_index = 0;
            let source_measure = self.measure_list[self.measure_list_index + 1]
                .get(vis_index)
                .and_then(|&m| g[m].parent_source_measure)?;
            return g.sheet.source_measures[source_measure.ix()]
                .get_key_instruction(&g.sheet, self.visible_staff_indices[vis_index]);
        }
        None
    }

    /// The x scaling factor that stretches the system to its full width.
    pub fn calculate_x_scaling_factor(
        &self,
        g: &GraphicalMusicSheet,
        system_fix_width: f64,
        system_var_width: f64,
    ) -> f64 {
        if (system_var_width - 0.0).abs() < 0.00001 || (system_fix_width - 0.0).abs() < 0.00001 {
            return 1.0;
        }
        let current_system = self.current_system_params.system();
        let system_end_x = g.boxes[g[g[current_system].staff_lines[0]].position_and_shape].size().width;
        (system_end_x - system_fix_width) / system_var_width
    }

    /// Stretches the system so no white space is left at its end.
    pub fn stretch_music_system(&mut self, g: &mut GraphicalMusicSheet, system_ends_part: bool) {
        let mut scaling_factor = self.calculate_x_scaling_factor(
            g,
            self.current_system_params.current_system_fix_width,
            self.current_system_params.current_system_var_width,
        );
        if system_ends_part {
            scaling_factor = js_min(scaling_factor, g.sheet.rules.last_system_max_scaling_factor);
        }
        let current_system = self.current_system_params.system();
        let system_measures = self.current_system_params.system_measures.clone();
        let staff_lines = g[current_system].staff_lines.clone();
        for staff_line in staff_lines {
            let mut current_x_position = 0.0;
            let measures = g[staff_line].measures.clone();
            for (measure_index, &measure) in measures.iter().enumerate() {
                GraphicalMeasure::set_position_in_staffline(g, measure, current_x_position);
                let begin_instructions_width = g[measure].begin_instructions_width;
                let width = begin_instructions_width
                    + g[measure].minimum_staff_entries_width * scaling_factor
                    + g[measure].end_instructions_width;
                GraphicalMeasure::set_width(g, measure, width);
                if measure_index < system_measures.len() {
                    let start_line = system_measures[measure_index].begin_line;
                    let line_width = GraphicalMeasure::get_line_width(g, measure, SystemLinesEnum::BoldThinDots);
                    if start_line == SystemLinesEnum::BoldThinDots {
                        let mut x_position = current_x_position;
                        if measure_index == 0 {
                            x_position = current_x_position + g[measure].begin_instructions_width - line_width;
                        }
                        MusicSystem::create_vertical_line_for_measure(
                            g,
                            current_system,
                            x_position,
                            line_width,
                            start_line,
                            SystemLinePosition::MeasureBegin,
                            measure_index,
                            measure,
                        );
                    }
                }
                g[measure].staff_entries_scale_factor = scaling_factor;
                GraphicalMeasure::layout_symbols(g, measure);
                let next_measure_has_rep_start_line = measure_index + 1 < system_measures.len()
                    && system_measures[measure_index + 1].begin_line == SystemLinesEnum::BoldThinDots;
                if !next_measure_has_rep_start_line {
                    let mut end_line = SystemLinesEnum::SingleThin;
                    if measure_index < system_measures.len() {
                        end_line = system_measures[measure_index].end_line;
                    }
                    let line_width = GraphicalMeasure::get_line_width(g, measure, end_line);
                    let bb = &g.boxes[g[measure].position_and_shape];
                    let mut x_pos = bb.relative_position().x + bb.border_right() - line_width;
                    if end_line == SystemLinesEnum::DotsBoldBoldDots {
                        x_pos -= line_width / 2.0;
                    }
                    MusicSystem::create_vertical_line_for_measure(
                        g,
                        current_system,
                        x_pos,
                        line_width,
                        end_line,
                        SystemLinePosition::MeasureEnd,
                        measure_index,
                        measure,
                    );
                }
                let bb = &g.boxes[g[measure].position_and_shape];
                current_x_position = bb.relative_position().x + bb.border_right();
            }
        }
        if system_ends_part {
            self.decrease_music_system_borders(g);
        }
    }

    /// Shrinks the system, its staff lines and their five lines to the measures' extent (for a
    /// last system that is not stretched).
    pub fn decrease_music_system_borders(&mut self, g: &mut GraphicalMusicSheet) {
        let current_system = self.current_system_params.system();
        let first_staff_line = g[current_system].staff_lines[0];
        let last_measure = *g[first_staff_line].measures.last().expect("staff line without measures");
        let bb = &g.boxes[g[last_measure].position_and_shape];
        let width = bb.relative_position().x + bb.size().width;
        for staff_line in g[current_system].staff_lines.clone() {
            let sl_bb = g[staff_line].position_and_shape;
            g.boxes[sl_bb].set_border_right(width);
            for line in &mut g[staff_line].staff_lines {
                let line = line.as_mut().expect("StaffLine.StaffLines entry undefined");
                line.end = PointF2D::new(width, line.end.y);
            }
        }
        let system_bb = g[current_system].position_and_shape;
        let right = width + self.current_system_params.max_label_length + g.sheet.rules.system_labels_right_margin;
        g.boxes[system_bb].set_border_right(right);
    }

    /// Sets the y of the system's staff lines from `index` on to `value`.
    pub fn update_staff_lines_relative_position(
        &self,
        g: &mut GraphicalMusicSheet,
        music_system: MusicSystemIx,
        index: usize,
        value: f64,
    ) {
        for i in index..g[music_system].staff_lines.len() {
            let bb = g[g[music_system].staff_lines[i]].position_and_shape;
            g.boxes[bb].set_relative_y(value);
        }
        let bb = g[music_system].position_and_shape;
        let bottom = g.boxes[bb].border_bottom() + value;
        g.boxes[bb].set_border_bottom(bottom);
    }

    /// A new page (page number = index + 1).
    pub fn create_music_page(&self, g: &mut GraphicalMusicSheet) -> GraphicalMusicPageIx {
        let page = GraphicalMusicPage::create(g);
        g.music_pages.push(page);
        g[page].page_number = Some(g.music_pages.len() as f64);
        let (page_width, page_height) = (g.sheet.page_width, g.sheet.rules.page_height);
        let bb = g[page].position_and_shape;
        let b = &mut g.boxes[bb];
        b.set_border_left(0.0);
        b.set_border_right(page_width);
        b.set_border_top(0.0);
        b.set_border_bottom(page_height);
        b.set_relative_position(PointF2D::new(0.0, 0.0));
        page
    }

    pub fn add_system_to_page(&self, g: &mut GraphicalMusicSheet, page: GraphicalMusicPageIx, system: MusicSystemIx) {
        g[page].music_systems.push(system);
        MusicSystem::set_parent(g, system, page);
    }

    /// Moves each staff line down far enough that its skyline clears the bottom line above.
    pub fn optimize_distance_between_staff_lines(&self, g: &mut GraphicalMusicSheet, music_system: MusicSystemIx) {
        // no y-spacing when both staff lines have a staff entry link
        if !MusicSystem::check_staff_entries_for_staff_entry_link(g, music_system) {
            for i in 0..g[music_system].staff_lines.len().saturating_sub(1) {
                let upper = g[music_system].staff_lines[i];
                let lower = g[music_system].staff_lines[i + 1];
                let upper_bottom_line = g[upper].bottom_line().expect("StaffLine.BottomLine undefined").clone();
                let lower_sky_line = g[lower].sky_line().expect("StaffLine.SkyLine undefined").clone();
                let mut max_distance: f64 = 0.0;
                for (j, &bottom_line_value) in upper_bottom_line.iter().enumerate() {
                    // +/- 6 samples, so objects are not too close in x either
                    let start_idx = j.saturating_sub(6);
                    let end_idx = (lower_sky_line.len() as i64 - 1).min(j as i64 + 6);
                    let mut skyline_value: f64 = 0.0;
                    let mut lower_idx = start_idx as i64;
                    while lower_idx <= end_idx {
                        skyline_value = js_min(skyline_value, lower_sky_line[lower_idx as usize]);
                        lower_idx += 1;
                    }
                    let distance = bottom_line_value - skyline_value;
                    max_distance = js_max(distance, max_distance);
                }
                let rules = &g.sheet.rules;
                max_distance += rules.min_sky_bottom_dist_between_staves;
                max_distance = js_max(max_distance, rules.staff_height + rules.minimum_staff_line_distance);
                let lower_staffline_y_pos = max_distance + g.boxes[g[upper].position_and_shape].relative_position().y;
                self.update_staff_lines_relative_position(g, music_system, i + 1, lower_staffline_y_pos);
            }
        }
        let first_bb = g[*g[music_system].staff_lines.first().expect("system without staff lines")].position_and_shape;
        let last_bb = g[*g[music_system].staff_lines.last().unwrap()].position_and_shape;
        let top = g.boxes[first_bb].relative_position().y + g.boxes[first_bb].border_top();
        let bottom = g.boxes[last_bb].relative_position().y + g.boxes[last_bb].border_bottom();
        let bb = g[music_system].position_and_shape;
        g.boxes[bb].set_border_top(top);
        g.boxes[bb].set_border_bottom(bottom);
    }

    /// Places the systems on pages, starting a new page when one does not fit.
    pub fn calculate_music_systems_relative_positions(&mut self, g: &mut GraphicalMusicSheet) {
        let mut current_page = self.create_music_page(g);
        let mut current_y_position = 0.0;
        let mut i = 0usize;
        while i < self.music_systems.len() {
            let current_system = self.music_systems[i];
            let rules = &g.sheet.rules;
            let left = rules.page_left_margin + rules.system_left_margin;
            if g[current_page].music_systems.is_empty() {
                // first system on the page: top margins
                self.add_system_to_page(g, current_page, current_system);
                let rules = &g.sheet.rules;
                current_y_position =
                    if rules.compact_mode { rules.page_top_margin_narrow } else { rules.page_top_margin };
                if g.music_pages.len() == 1 && rules.render_title {
                    // first system on the first page: title height and gaps
                    current_y_position +=
                        rules.title_top_distance + rules.sheet_title_height + rules.title_bottom_distance;
                }
                let bb = g[current_system].position_and_shape;
                g.boxes[bb].set_relative_position(PointF2D::new(left, current_y_position));
                // OSMD only logs a warning when the system does not fit on the page
            } else {
                // not the first system on the page: optimum distance between systems
                let previous_system = self.music_systems[i - 1];
                let prev_system_last_staffline = *g[previous_system].staff_lines.last().unwrap();
                let prev_system_last_staff_line_bb = g[prev_system_last_staffline].position_and_shape;
                let mut distance = self.find_required_distance_with_sky_bottom_line(g, previous_system, current_system);
                let rules = &g.sheet.rules;
                distance += rules.min_sky_bottom_dist_between_systems;
                distance = js_max(
                    distance,
                    rules.minimum_distance_between_systems + g[prev_system_last_staffline].staff_height,
                );
                let new_y_position =
                    current_y_position + g.boxes[prev_system_last_staff_line_bb].relative_position().y + distance;
                let curr_system_bottom_y_pos =
                    new_y_position + g.boxes[g[current_system].position_and_shape].border_margin_bottom();
                let do_xml_page_break = rules.new_page_at_xml_new_page_attribute && g[previous_system].breaks_page;
                if !do_xml_page_break && curr_system_bottom_y_pos < rules.page_height - rules.page_bottom_margin {
                    self.add_system_to_page(g, current_page, current_system);
                    current_y_position = new_y_position;
                    let bb = g[current_system].position_and_shape;
                    g.boxes[bb].set_relative_position(PointF2D::new(left, current_y_position));
                } else {
                    // new page, and check this system again
                    current_page = self.create_music_page(g);
                    continue;
                }
            }
            i += 1;
        }
    }

    /// The distance two systems need so the upper's bottom line clears the lower's skyline.
    fn find_required_distance_with_sky_bottom_line(
        &self,
        g: &GraphicalMusicSheet,
        upper_system: MusicSystemIx,
        lower_system: MusicSystemIx,
    ) -> f64 {
        let upper_system_last_staff_line = *g[upper_system].staff_lines.last().unwrap();
        let lower_system_first_staff_line = g[lower_system].staff_lines[0];
        let upper_bottom_line_array =
            g[upper_system_last_staff_line].bottom_line().expect("StaffLine.BottomLine undefined");
        let lower_sky_line_array = g[lower_system_first_staff_line].sky_line().expect("StaffLine.SkyLine undefined");
        let upper_staff_line_bb = &g.boxes[g[upper_system_last_staff_line].position_and_shape];
        let lower_staff_line_bb = &g.boxes[g[lower_system_first_staff_line].position_and_shape];
        let skyline_pixel_width = 1.0 / g.sheet.rules.sampling_unit;
        let mut max_distance: f64 = 0.0;
        for (upper_idx, &bottom_line_value) in upper_bottom_line_array.iter().enumerate() {
            // the same x in the lower skyline
            let lower_center_idx = upper_idx as f64
                + js_round(
                    (upper_staff_line_bb.relative_position().x - lower_staff_line_bb.relative_position().x)
                        * skyline_pixel_width,
                );
            if lower_center_idx < 0.0 {
                continue;
            }
            if lower_center_idx >= lower_sky_line_array.len() as f64 {
                // the lower system ends earlier (e.g. an unstretched last system)
                break;
            }
            let lower_center_idx = lower_center_idx as i64;
            let start_idx = 0.max(lower_center_idx - 6);
            let end_idx = (lower_sky_line_array.len() as i64 - 1).min(lower_center_idx + 6);
            let mut skyline_value: f64 = 0.0;
            for lower_idx in start_idx..=end_idx {
                skyline_value = js_min(skyline_value, lower_sky_line_array[lower_idx as usize]);
            }
            let distance = bottom_line_value - skyline_value;
            max_distance = js_max(distance, max_distance);
        }
        if max_distance == 0.0 {
            // no x overlap at all: fall back to the borders
            max_distance = upper_staff_line_bb.border_bottom() - lower_staff_line_bb.border_top();
        }
        max_distance
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::musical_score::graphical::graphical_measure::MeasureKind;
    use crate::musical_score::graphical::graphical_music_sheet::test_support::graphical_sheet_from_musicxml;

    /// A one-part score, one whole note per staff and measure; `extras[i]` goes at the start
    /// and at the end of measure `i + 1`.
    fn score(staves: usize, extras: &[(&str, &str)]) -> String {
        let mut measures = String::new();
        for (i, (begin, end)) in extras.iter().enumerate() {
            let mut attributes = String::new();
            if i == 0 {
                let staves_el = if staves > 1 { format!("<staves>{staves}</staves>") } else { String::new() };
                let clef2 = if staves > 1 { r#"<clef number="2"><sign>F</sign><line>4</line></clef>"# } else { "" };
                attributes = format!(
                    r#"<attributes><divisions>1</divisions><key><fifths>0</fifths></key><time><beats>4</beats><beat-type>4</beat-type></time>{staves_el}<clef number="1"><sign>G</sign><line>2</line></clef>{clef2}</attributes>"#
                );
            }
            let mut notes = String::new();
            for s in 1..=staves {
                if s > 1 {
                    notes += "<backup><duration>4</duration></backup>";
                }
                notes += &format!(
                    "<note><pitch><step>C</step><octave>4</octave></pitch><duration>4</duration><voice>{s}</voice><type>whole</type><staff>{s}</staff></note>"
                );
            }
            measures += &format!(r#"<measure number="{}">{begin}{attributes}{notes}{end}</measure>"#, i + 1);
        }
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?><score-partwise version="3.1"><part-list><score-part id="P1"><part-name>Piano</part-name></score-part></part-list><part id="P1">{measures}</part></score-partwise>"#
        )
    }

    fn plain(n: usize) -> Vec<(&'static str, &'static str)> {
        vec![("", ""); n]
    }

    fn sheet(staves: usize, extras: &[(&str, &str)]) -> GraphicalMusicSheet {
        let mut g = graphical_sheet_from_musicxml(&score(staves, extras));
        g.sheet.rules.render_part_names = false;
        g
    }

    /// Graphical measures of minimum width `min_width` for every source measure and staff, then
    /// the system builder over them.
    fn build(g: &mut GraphicalMusicSheet, min_width: f64) -> MusicSystemBuilder {
        let staves = g.sheet.staves.clone();
        let mut visible = Vec::new();
        for m in 0..g.sheet.source_measures.len() {
            let mut row = Vec::new();
            for &staff in &staves {
                let gm =
                    GraphicalMeasure::create(g, MeasureKind::Normal, Some(staff), Some(SourceMeasureIx::new(m)), None);
                g[gm].minimum_staff_entries_width = min_width;
                row.push(gm);
            }
            g.measure_list.push(row.iter().map(|&m| Some(m)).collect());
            visible.push(row);
        }
        let mut builder = MusicSystemBuilder::new();
        builder.initialize(g, visible, staves.len());
        builder.build_music_systems(g);
        builder
    }

    /// The source measure indices in each system.
    fn layout(g: &GraphicalMusicSheet, b: &MusicSystemBuilder) -> Vec<Vec<usize>> {
        b.music_systems
            .iter()
            .map(|&s| g[s].graphical_measures.iter().map(|row| g[row[0]].parent_source_measure.unwrap().ix()).collect())
            .collect()
    }

    fn width(g: &GraphicalMusicSheet, m: GraphicalMeasureIx) -> f64 {
        g.boxes[g[m].position_and_shape].border_right()
    }

    #[test]
    fn breaks_lines_when_the_next_measure_does_not_fit() {
        let mut g = sheet(1, &plain(7));
        let b = build(&mut g, 30.0);
        assert_eq!(layout(&g, &b), vec![vec![0, 1, 2], vec![3, 4, 5], vec![6]]);
        let starts: Vec<bool> = g.sheet.source_measures.iter().map(|m| m.is_system_start_measure).collect();
        assert_eq!(starts, vec![true, false, false, true, false, false, true]);
        let s1 = b.music_systems[1];
        let sl = g[s1].staff_lines[0];
        assert_eq!(g[sl].measures.len(), 3);
        assert!(g[sl].measures.iter().all(|&m| g[m].parent_staff_line == Some(sl)));
        assert!(g[sl].measures.iter().all(|&m| g[m].parent_music_system == Some(s1)));
        assert_eq!(g[s1].id, 1);
    }

    #[test]
    fn full_systems_are_stretched_to_the_system_width() {
        let mut g = sheet(1, &plain(7));
        let b = build(&mut g, 30.0);
        let system_width = b.get_full_page_system_width(&g);
        for &s in &b.music_systems[..2] {
            let sl = g[s].staff_lines[0];
            let measures = g[sl].measures.clone();
            let total: f64 = measures.iter().map(|&m| width(&g, m)).sum();
            assert!((total - system_width).abs() < 1e-9, "{total}");
            // the measures follow each other
            let mut x = 0.0;
            for &m in &measures {
                let bb = &g.boxes[g[m].position_and_shape];
                assert!((bb.relative_position().x - x).abs() < 1e-9);
                x += bb.border_right();
            }
        }
    }

    #[test]
    fn last_system_is_not_stretched_beyond_the_max_scaling_factor() {
        let mut g = sheet(1, &plain(7));
        let b = build(&mut g, 30.0);
        let last = *b.music_systems.last().unwrap();
        let m = g[g[last].staff_lines[0]].measures[0];
        let factor = g.sheet.rules.last_system_max_scaling_factor;
        assert_eq!(g[m].staff_entries_scale_factor, factor);
        let expected = g[m].begin_instructions_width + 30.0 * factor + g[m].end_instructions_width;
        assert!((width(&g, m) - expected).abs() < 1e-9);
        // the system shrinks to its measures
        let system_right = g.boxes[g[last].position_and_shape].border_right();
        assert!((system_right - (expected + g.sheet.rules.system_labels_right_margin)).abs() < 1e-9);
        let line = g[g[last].staff_lines[0]].staff_lines[4].clone().unwrap();
        assert!((line.end.x - expected).abs() < 1e-9);

        let mut g = sheet(1, &plain(7));
        g.sheet.rules.stretch_last_system_line = true;
        let b = build(&mut g, 30.0);
        let last = *b.music_systems.last().unwrap();
        let m = g[g[last].staff_lines[0]].measures[0];
        assert!((width(&g, m) - b.get_full_page_system_width(&g)).abs() < 1e-9);
    }

    #[test]
    fn xml_system_and_page_breaks() {
        let mut extras = plain(7);
        extras[2].0 = r#"<print new-system="yes"/>"#;
        let mut g = sheet(1, &extras);
        let b = build(&mut g, 30.0);
        // ignored by default
        assert_eq!(layout(&g, &b), vec![vec![0, 1, 2], vec![3, 4, 5], vec![6]]);
        let mut g = sheet(1, &extras);
        g.sheet.rules.new_system_at_xml_new_system_attribute = true;
        let b = build(&mut g, 30.0);
        assert_eq!(layout(&g, &b), vec![vec![0, 1], vec![2, 3, 4], vec![5, 6]]);

        let mut extras = plain(7);
        extras[1].0 = r#"<print new-page="yes"/>"#;
        let mut g = sheet(1, &extras);
        g.sheet.rules.new_page_at_xml_new_page_attribute = true;
        let mut b = build(&mut g, 30.0);
        assert_eq!(layout(&g, &b), vec![vec![0], vec![1, 2, 3], vec![4, 5, 6]]);
        assert!(g[b.music_systems[0]].breaks_page);
        assert!(!g[b.music_systems[1]].breaks_page);
        set_sky_bottom_lines(&mut g, 0.0, 0.0);
        b.calculate_system_y_layout(&mut g);
        assert_eq!(g.music_pages.len(), 2);
        assert_eq!(g[g.music_pages[0]].music_systems, vec![b.music_systems[0]]);
        assert_eq!(g[g.music_pages[1]].music_systems, vec![b.music_systems[1], b.music_systems[2]]);
        assert_eq!(g[g.music_pages[1]].page_number, Some(2.0));
        assert_eq!(g[b.music_systems[1]].parent, Some(g.music_pages[1]));
    }

    #[test]
    fn measures_per_system_and_max_systems() {
        let mut g = sheet(1, &plain(7));
        g.sheet.rules.render_x_measures_per_line_aka_system = 2.0;
        let b = build(&mut g, 10.0);
        assert_eq!(layout(&g, &b), vec![vec![0, 1], vec![2, 3], vec![4, 5], vec![6]]);

        let mut g = sheet(1, &plain(7));
        g.sheet.rules.max_system_to_draw_number = 2.0;
        let b = build(&mut g, 30.0);
        assert_eq!(layout(&g, &b), vec![vec![0, 1, 2], vec![3, 4, 5]]);
    }

    const FORWARD: &str =
        r#"<barline location="left"><bar-style>heavy-light</bar-style><repeat direction="forward"/></barline>"#;
    const BACKWARD: &str =
        r#"<barline location="right"><bar-style>light-heavy</bar-style><repeat direction="backward"/></barline>"#;

    fn system_lines(g: &GraphicalMusicSheet, s: MusicSystemIx) -> Vec<(SystemLinesEnum, SystemLinePosition)> {
        g[s].system_lines.iter().map(|&l| (g[l].line_type, g[l].line_position)).collect()
    }

    #[test]
    fn repetition_lines() {
        let mut extras = plain(7);
        extras[1].0 = FORWARD;
        extras[2].1 = BACKWARD;
        let mut g = sheet(1, &extras);
        let b = build(&mut g, 30.0);
        assert_eq!(layout(&g, &b), vec![vec![0, 1, 2], vec![3, 4, 5], vec![6]]);
        let lines = system_lines(&g, b.music_systems[0]);
        use SystemLinePosition::*;
        assert!(lines.contains(&(SystemLinesEnum::BoldThinDots, MeasureBegin)), "{lines:?}");
        assert!(lines.contains(&(SystemLinesEnum::DotsThinBold, MeasureEnd)), "{lines:?}");
        // the measure before a repetition start gets no end line of its own
        assert_eq!(lines.iter().filter(|l| l.1 == MeasureEnd).count(), 2, "{lines:?}");
        let m2 = g[g[b.music_systems[0]].staff_lines[0]].measures[1];
        assert!(g[m2].begin_instructions_width > g.sheet.rules.measure_left_margin);
    }

    #[test]
    fn repetition_end_and_start_at_a_system_break_is_split() {
        let mut extras = plain(7);
        extras[2].1 = BACKWARD;
        extras[3].0 = FORWARD;
        let mut g = sheet(1, &extras);
        let b = build(&mut g, 30.0);
        assert_eq!(layout(&g, &b), vec![vec![0, 1, 2], vec![3, 4, 5], vec![6]]);
        use SystemLinePosition::*;
        let first = system_lines(&g, b.music_systems[0]);
        assert_eq!(first.last(), Some(&(SystemLinesEnum::DotsThinBold, MeasureEnd)), "{first:?}");
        assert!(!first.iter().any(|l| l.0 == SystemLinesEnum::DotsBoldBoldDots));
        let second = system_lines(&g, b.music_systems[1]);
        assert_eq!(second[0], (SystemLinesEnum::BoldThinDots, MeasureBegin), "{second:?}");
        // the `:||:` half width was given back to the end instructions
        let m3 = g[g[b.music_systems[0]].staff_lines[0]].measures[2];
        let half = (1.0 + g.sheet.rules.repeat_end_start_padding) / 2.0;
        let diff = half - 1.0;
        assert!((g[m3].end_instructions_width - (0.5 + half - diff)).abs() < 1e-9, "{}", g[m3].end_instructions_width);
    }

    fn set_sky_bottom_lines(g: &mut GraphicalMusicSheet, sky: f64, bottom: f64) {
        for sl in 0..g.staff_lines.len() {
            let sbl = &mut g.staff_lines[sl].sky_bottom_line;
            sbl.sky_line = Some(vec![sky; 50]);
            sbl.bottom_line = Some(vec![bottom; 50]);
        }
    }

    #[test]
    fn staff_lines_are_spaced_by_their_sky_and_bottom_lines() {
        let mut g = sheet(2, &plain(2));
        let mut b = build(&mut g, 30.0);
        let s = b.music_systems[0];
        let lower = g[s].staff_lines[1];
        let rules = g.sheet.rules.clone();
        assert_eq!(
            g.boxes[g[lower].position_and_shape].relative_position().y,
            rules.staff_height + rules.between_staff_distance
        );
        set_sky_bottom_lines(&mut g, -2.0, 10.0);
        b.calculate_system_y_layout(&mut g);
        let expected = js_max(
            12.0 + rules.min_sky_bottom_dist_between_staves,
            rules.staff_height + rules.minimum_staff_line_distance,
        );
        assert_eq!(g.boxes[g[lower].position_and_shape].relative_position().y, expected);
        let bb = &g.boxes[g[s].position_and_shape];
        assert_eq!(bb.border_bottom(), expected + rules.staff_height);
    }

    #[test]
    fn systems_are_stacked_and_overflow_to_new_pages() {
        let mut g = sheet(1, &plain(7));
        g.sheet.rules.render_title = false;
        g.sheet.rules.page_height = 30.0;
        let mut b = build(&mut g, 30.0);
        set_sky_bottom_lines(&mut g, -2.0, 6.0);
        b.calculate_system_y_layout(&mut g);
        let rules = g.sheet.rules.clone();
        let y = |g: &GraphicalMusicSheet, s: MusicSystemIx| g.boxes[g[s].position_and_shape].relative_position();
        let s = b.music_systems.clone();
        assert_eq!(
            y(&g, s[0]),
            PointF2D::new(rules.page_left_margin + rules.system_left_margin, rules.page_top_margin)
        );
        let distance = js_max(
            8.0 + rules.min_sky_bottom_dist_between_systems,
            rules.minimum_distance_between_systems + rules.staff_height,
        );
        assert_eq!(y(&g, s[1]).y, rules.page_top_margin + distance);
        // the third system would end below the bottom margin
        assert_eq!(g.music_pages.len(), 2);
        assert_eq!(g[g.music_pages[0]].music_systems, vec![s[0], s[1]]);
        assert_eq!(g[g.music_pages[1]].music_systems, vec![s[2]]);
        assert_eq!(y(&g, s[2]).y, rules.page_top_margin);
        let page_bb = &g.boxes[g[g.music_pages[1]].position_and_shape];
        assert_eq!(page_bb.border_bottom(), 30.0);
        assert_eq!(g.boxes[g[s[2]].position_and_shape].parent(), Some(g[g.music_pages[1]].position_and_shape));
    }

    #[test]
    fn first_system_gets_the_title_space() {
        let mut g = sheet(1, &plain(2));
        let mut b = build(&mut g, 30.0);
        set_sky_bottom_lines(&mut g, 0.0, 0.0);
        b.calculate_system_y_layout(&mut g);
        let r = &g.sheet.rules;
        let expected = r.page_top_margin + r.title_top_distance + r.sheet_title_height + r.title_bottom_distance;
        assert_eq!(g.boxes[g[b.music_systems[0]].position_and_shape].relative_position().y, expected);
    }

    #[test]
    fn rhythm_is_printed_once_and_initial_clef_is_set() {
        let mut g = sheet(1, &plain(4));
        let b = build(&mut g, 30.0);
        assert!(g.sheet.source_measures[0].rhythm_printed.is_some());
        assert!(g.sheet.source_measures[1].rhythm_printed.is_none());
        let first = g[g[b.music_systems[0]].staff_lines[0]].measures[0];
        assert!(g[first].initially_active_clef.is_some());
        // the time signature and its right margin widen only the first measure's begin instructions
        let second = g[g[b.music_systems[0]].staff_lines[0]].measures[1];
        let r = &g.sheet.rules;
        assert!(g[first].begin_instructions_width > g[second].begin_instructions_width + r.rhythm_right_margin);
        assert!(g[second].begin_instructions_width >= r.measure_left_margin);
    }
}
