//! Port of `src/MusicalScore/Graphical/MusicSheetCalculator.ts` (OSMD 1.9.7).
//!
//! OSMD subclasses it as `VexFlowMusicSheetCalculator`; here it is one concrete type whose
//! abstract methods are hooks phase B fills in (marked `PHASE B`). Overrides of
//! `VexFlowMusicSheetCalculator` that touch no VexFlow object (`createGraphicalTie`,
//! `updateStaffLineBorders`, `initGraphicalMeasuresCreation`, `layoutArticulationMarks`) are
//! ported in place. `throw new Error("abstract, not implemented")` becomes an empty hook so the
//! flow runs without VexFlow. The graphical sheet the calculator holds in OSMD is an
//! argument; `rules` are `g.sheet.rules`. The static `symbolFactory` is the module
//! `vex_flow::vex_flow_graphical_symbol_factory`, the static `TextMeasurer` is
//! `GraphicalMusicSheet::text_measurer`; `transposeCalculator` and `stafflineNoteCalculator`
//! (unset by default / VexFlow) are not ported.
//!
//! OSMD exceptions nothing catches (`updateInRange` on an inverted range) panic here.

use std::collections::HashMap;

use crate::common::data_objects::{Fraction, PointF2D};
use crate::common::enums::{FontStyles, TextAlignmentEnum};
use crate::common::js::{js_max, js_min};
use crate::musical_score::graphical::abstract_graphical_expression::{GraphicalExpression, GraphicalExpressionKind};
use crate::musical_score::graphical::accidental_calculator::AccidentalCalculator;
use crate::musical_score::graphical::graphical_continuous_dynamic_expression::GraphicalContinuousDynamicExpression;
use crate::musical_score::graphical::graphical_instantaneous_tempo_expression::GraphicalInstantaneousTempoExpression;
use crate::musical_score::graphical::graphical_label::GraphicalLabel;
use crate::musical_score::graphical::graphical_music_sheet::GraphicalMusicSheet;
use crate::musical_score::graphical::graphical_object::GraphicalObjectRef;
use crate::musical_score::graphical::graphical_tie::GraphicalTie;
use crate::musical_score::graphical::graphical_unknown_expression::GraphicalUnknownExpression;
use crate::musical_score::graphical::graphical_voice_entry::GraphicalVoiceEntry;
use crate::musical_score::graphical::ix::*;
use crate::musical_score::graphical::music_system::MusicSystem;
use crate::musical_score::graphical::music_system_builder::MusicSystemBuilder;
use crate::musical_score::graphical::octave_shift_params::OctaveShiftParams;
use crate::musical_score::graphical::sky_bottom_line_calculator::SkyBottomLineCalculator;
use crate::musical_score::graphical::staff_line::StaffLine;
use crate::musical_score::ix::*;
use crate::musical_score::label::Label;
use crate::musical_score::voice_data::Articulation;
use crate::musical_score::voice_data::OrnamentContainer;
use crate::musical_score::voice_data::expressions::continuous_expressions::ContDynamicEnum;
use crate::musical_score::voice_data::expressions::{AbstractTempoExpressionRef, OctaveEnum, PlacementEnum, TempoType};
use crate::musical_score::voice_data::instructions::clef_instruction::{ClefEnum, ClefInstruction};

const NUMBER_MAX_SAFE_INTEGER: f64 = 9007199254740991.0;
const NUMBER_MIN_SAFE_INTEGER: f64 = -9007199254740991.0;

#[derive(Clone, Debug, Default)]
pub struct MusicSheetCalculator {
    pub staff_entries_with_graphical_ties: Vec<GraphicalStaffEntryIx>,
    pub staff_entries_with_ornaments: Vec<GraphicalStaffEntryIx>,
    pub staff_entries_with_chord_symbols: Vec<GraphicalStaffEntryIx>,
    pub staff_lines_with_lyric_words: Vec<StaffLineIx>,
    pub graphical_lyric_words: Vec<GraphicalLyricWordIx>,
    /// `musicSystems`: undefined until `calculateMusicSystems`.
    pub music_systems: Vec<MusicSystemIx>,
    /// `dynamicExpressionMap: Map<number, BoundingBox>`, keyed by [`map_key`] of the timestamp's
    /// real value (insertion order).
    pub dynamic_expression_map: indexmap::IndexMap<u64, BoundingBoxIx>,
}

/// A JS `Map` number key: `-0` is `0`, every `NaN` is the same key.
pub fn map_key(value: f64) -> u64 {
    if value == 0.0 {
        0.0f64.to_bits()
    } else if value.is_nan() {
        f64::NAN.to_bits()
    } else {
        value.to_bits()
    }
}

/// An OSMD exception that nothing catches.
fn throw(result: Result<(), String>) {
    if let Err(e) = result {
        panic!("{e}");
    }
}

impl MusicSheetCalculator {
    pub fn new() -> Self {
        Self::default()
    }

    /// `leadSheet`.
    pub fn lead_sheet(g: &GraphicalMusicSheet) -> bool {
        g.lead_sheet
    }

    pub fn set_measures_min_staff_entries_width(
        g: &mut GraphicalMusicSheet,
        measures: &[Option<GraphicalMeasureIx>],
        minimum_staff_entries_width: f64,
    ) {
        for &measure in measures.iter().flatten() {
            g[measure].minimum_staff_entries_width = minimum_staff_entries_width;
        }
    }

    pub fn initialize(&mut self, g: &mut GraphicalMusicSheet) {
        g.sheet.rules.clear_music_sheet_objects();
        self.prepare_graphical_music_sheet(g);
    }

    /// Builds the 2D measure list: graphical measures, staff entries and notes.
    pub fn prepare_graphical_music_sheet(&mut self, g: &mut GraphicalMusicSheet) {
        self.staff_entries_with_graphical_ties = Vec::new();
        self.staff_entries_with_ornaments = Vec::new();
        self.staff_entries_with_chord_symbols = Vec::new();
        self.staff_lines_with_lyric_words = Vec::new();

        g.initialize();
        let mut accidental_calculators: Vec<AccidentalCalculator> = self.create_accidental_calculators(g);
        let mut active_clefs: Vec<ClefInstruction> = g.initialize_active_clefs();
        let mut lyric_words: Vec<LyricsWordIx> = Vec::new();
        let complete_number_of_staves = g.sheet.get_complete_number_of_staves();
        let mut open_octave_shifts: Vec<Option<OctaveShiftParams>> = vec![None; complete_number_of_staves];

        let mut idx = 0;
        while idx < g.sheet.source_measures.len() {
            let source_measure = SourceMeasureIx::new(idx);
            let graphical_measures = self.create_graphical_measures_for_source_measure(
                g,
                source_measure,
                &mut accidental_calculators,
                &mut lyric_words,
                &mut open_octave_shifts,
                &mut active_clefs,
            );
            g.measure_list.push(graphical_measures);
            let multiple_rest_measures = g.sheet.source_measures[idx].multiple_rest_measures;
            if let Some(multiple_rest_measures) = multiple_rest_measures
                && multiple_rest_measures > 0.0
                && g.sheet.rules.render_multiple_rest_measures
            {
                let sm = &mut g.sheet.source_measures[idx];
                sm.is_reduced_to_multi_rest = true;
                sm.multiple_rest_measure_number = 1;
                let measures_to_skip = (multiple_rest_measures - 1.0) as usize;
                let source_measure_index = idx;
                idx += measures_to_skip;
                for idx2 in 1..=measures_to_skip {
                    let next_measure_index = source_measure_index + idx2;
                    if next_measure_index >= g.sheet.source_measures.len() {
                        break;
                    }
                    let next = &mut g.sheet.source_measures[next_measure_index];
                    next.multiple_rest_measure_number = idx2 + 1;
                    next.is_reduced_to_multi_rest = true;
                    // keeps measure list indices equal to source measure indices
                    g.measure_list.push(vec![None]);
                }
            }
            idx += 1;
        }

        if g.sheet.rules.auto_generate_multiple_rest_measures_from_rest_measures
            && g.sheet.rules.render_multiple_rest_measures
        {
            let mut begin_multi_rest_measure: Option<usize> = None;
            let mut multi_rest_count: usize = 0;
            for idx in 0..g.sheet.source_measures.len() {
                let reducible = {
                    let sm = &g.sheet.source_measures[idx];
                    !sm.is_reduced_to_multi_rest && sm.can_be_reduced_to_multi_rest(&g.sheet)
                };
                if reducible {
                    if multi_rest_count > 0 {
                        let begin = begin_multi_rest_measure.expect("multi rest sequence without begin");
                        g.sheet.source_measures[begin].is_reduced_to_multi_rest = true;
                        g.sheet.source_measures[begin].multiple_rest_measure_number = 1;
                        multi_rest_count += 1;
                        let sm = &mut g.sheet.source_measures[idx];
                        sm.multiple_rest_measure_number = multi_rest_count;
                        sm.is_reduced_to_multi_rest = true;
                        for slot in g.measure_list[idx].iter_mut() {
                            *slot = None;
                        }
                    } else {
                        begin_multi_rest_measure = Some(idx);
                        multi_rest_count = 1;
                    }
                } else if multi_rest_count > 1 {
                    let begin = begin_multi_rest_measure.expect("multi rest sequence without begin");
                    g.sheet.source_measures[begin].multiple_rest_measures = Some(multi_rest_count as f64);
                    let graphical_measures = self.create_graphical_measures_for_source_measure(
                        g,
                        SourceMeasureIx::new(begin),
                        &mut accidental_calculators,
                        &mut lyric_words,
                        &mut open_octave_shifts,
                        &mut active_clefs,
                    );
                    let list_index = g.sheet.source_measures[begin].measure_list_index;
                    g.measure_list[list_index] = graphical_measures;
                    multi_rest_count = 0;
                    begin_multi_rest_measure = None;
                } else {
                    multi_rest_count = 0;
                    begin_multi_rest_measure = None;
                }
            }
            if multi_rest_count > 1 {
                let begin = begin_multi_rest_measure.expect("multi rest sequence without begin");
                g.sheet.source_measures[begin].multiple_rest_measures = Some(multi_rest_count as f64);
                g.sheet.source_measures[begin].is_reduced_to_multi_rest = true;
                let graphical_measures = self.create_graphical_measures_for_source_measure(
                    g,
                    SourceMeasureIx::new(begin),
                    &mut accidental_calculators,
                    &mut lyric_words,
                    &mut open_octave_shifts,
                    &mut active_clefs,
                );
                let list_index = g.sheet.source_measures[begin].measure_list_index;
                g.measure_list[list_index] = graphical_measures;
            }
        }

        let staff_is_percussion_array: Vec<bool> =
            active_clefs.iter().map(|clef| clef.clef_type() == ClefEnum::Percussion).collect();
        self.handle_staff_entries(g, &staff_is_percussion_array);
        self.calculate_vertical_containers_list(g);
        self.set_indices_to_vertical_graphical_containers(g);
    }

    /// The main method: lays out the prepared sheet into pages, systems and staff lines.
    pub fn calculate(&mut self, g: &mut GraphicalMusicSheet) {
        self.music_systems = Vec::new();
        self.clear_systems_and_measures(g);
        self.clear_recreated_objects(g);
        self.create_graphical_ties(g);
        self.calculate_sheet_label_bounding_boxes(g);
        let max_instr_name_label_length = self.max_instr_name_label_length(g);
        self.calculate_x_layout(g, max_instr_name_label_length);
        g.music_pages.clear();
        self.calculate_music_systems(g);
        g.transform_relative_to_absolute_position();
    }

    /// Minimum staff entries widths of every vertical measure set (`_max_instr_name_label_length`
    /// is unused, as in OSMD).
    pub fn calculate_x_layout(&mut self, g: &mut GraphicalMusicSheet, _max_instr_name_label_length: f64) {
        if g.measure_list.is_empty() {
            return;
        }
        let mut max_width: f64 = 0.0;
        // declared outside the loop in OSMD: a factor carries over to later measures
        let mut measure_width_factor: f64 = 1.0;
        for i in 0..g.measure_list.len() {
            let measures = g.measure_list[i].clone();
            let mut minimum_staff_entries_width = self.calculate_measure_x_layout(g, &measures);
            minimum_staff_entries_width =
                self.calculate_measure_width_from_staff_entries(g, &measures, minimum_staff_entries_width);
            if minimum_staff_entries_width > max_width {
                max_width = minimum_staff_entries_width;
            }
            let global_width_factor = g.sheet.measure_width_factor;
            for vertical_measure in measures.iter().flatten() {
                let sm = g[*vertical_measure].parent_source_measure.expect("measure without parentSourceMeasure");
                let width_factor = g.sheet.source_measures[sm.ix()].width_factor;
                if width_factor != 0.0 && !width_factor.is_nan() {
                    measure_width_factor = width_factor;
                    break;
                }
            }
            minimum_staff_entries_width *= global_width_factor * measure_width_factor;
            Self::set_measures_min_staff_entries_width(g, &measures, minimum_staff_entries_width);
        }
        if g.sheet.rules.fixed_measure_width {
            let mut target_width = max_width;
            if let Some(v) = g.sheet.rules.fixed_measure_width_fixed_value
                && v != 0.0
                && !v.is_nan()
            {
                target_width = v;
            }
            for i in 0..g.measure_list.len() {
                let measures = g.measure_list[i].clone();
                if !g.sheet.rules.fixed_measure_width_use_for_pickup_measures
                    && let Some(Some(m0)) = measures.first()
                    && let Some(sm) = g[*m0].parent_source_measure
                    && g.sheet.source_measures[sm.ix()].implicit_measure
                {
                    continue;
                }
                Self::set_measures_min_staff_entries_width(g, &measures, target_width);
            }
        }
    }

    pub fn calculate_measure_width_from_staff_entries(
        &mut self,
        _g: &mut GraphicalMusicSheet,
        _measures_vertical: &[Option<GraphicalMeasureIx>],
        old_minimum_staff_entries_width: f64,
    ) -> f64 {
        // PHASE B: VexFlowMusicSheetCalculator.calculateMeasureWidthFromStaffEntries (elongation factors)
        old_minimum_staff_entries_width
    }

    pub fn format_measures(&mut self, _g: &mut GraphicalMusicSheet) {
        // PHASE B: VexFlowMusicSheetCalculator.formatMeasures (VF.Formatter per measure, staff entry x)
    }

    /// The x layout of the staff entries of one source measure; returns its minimum width.
    pub fn calculate_measure_x_layout(
        &mut self,
        _g: &mut GraphicalMusicSheet,
        _measures: &[Option<GraphicalMeasureIx>],
    ) -> f64 {
        // PHASE B: VexFlowMusicSheetCalculator.calculateMeasureXLayout (VF.Formatter.preFormat)
        0.0
    }

    /// Empty in `VexFlowMusicSheetCalculator`.
    pub fn init_graphical_measures_creation(&mut self, _g: &mut GraphicalMusicSheet) {}

    pub fn handle_beam(
        &mut self,
        _g: &mut GraphicalMusicSheet,
        _graphical_note: GraphicalNoteIx,
        _beam: BeamIx,
        _open_beams: &mut Vec<BeamIx>,
    ) {
        // PHASE B: VexFlowMusicSheetCalculator.handleBeam (VexFlowMeasure.handleBeam)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn handle_tied_graphical_note(
        &mut self,
        _g: &mut GraphicalMusicSheet,
        _tied_graphical_note: GraphicalNoteIx,
        _beams: &mut Vec<BeamIx>,
        _active_clef: &ClefInstruction,
        _octave_shift_value: OctaveEnum,
        _graphical_staff_entry: GraphicalStaffEntryIx,
        _duration: Fraction,
        _open_tie: TieIx,
        _is_last_tie_note: bool,
    ) {
        // PHASE B: VexFlowMusicSheetCalculator.handleTiedGraphicalNote (empty there)
    }

    pub fn handle_voice_entry_lyrics(
        &mut self,
        _g: &mut GraphicalMusicSheet,
        _voice_entry: VoiceEntryIx,
        _graphical_staff_entry: GraphicalStaffEntryIx,
        _open_lyric_words: &mut Vec<LyricsWordIx>,
    ) {
        // PHASE B: VexFlowMusicSheetCalculator.handleVoiceEntryLyrics (GraphicalLyricEntry/Word creation)
    }

    pub fn handle_voice_entry_ornaments(
        &mut self,
        _g: &mut GraphicalMusicSheet,
        _ornament_container: &OrnamentContainer,
        _voice_entry: VoiceEntryIx,
        _graphical_staff_entry: GraphicalStaffEntryIx,
    ) {
        // PHASE B: VexFlowMusicSheetCalculator.handleVoiceEntryOrnaments (VexFlowConverter / VF.Ornament)
    }

    pub fn handle_voice_entry_articulations(
        &mut self,
        _g: &mut GraphicalMusicSheet,
        _articulations: &[Articulation],
        _voice_entry: VoiceEntryIx,
        _staff_entry: GraphicalStaffEntryIx,
    ) {
        // PHASE B: VexFlowMusicSheetCalculator.handleVoiceEntryArticulations
    }

    pub fn handle_voice_entry_technical_instructions(
        &mut self,
        _g: &mut GraphicalMusicSheet,
        _technical_instructions: &[TechnicalInstructionIx],
        _voice_entry: VoiceEntryIx,
        _staff_entry: GraphicalStaffEntryIx,
    ) {
        // PHASE B: VexFlowMusicSheetCalculator.handleVoiceEntryTechnicalInstructions (fingerings, strings)
    }

    pub fn handle_tuplet(
        &mut self,
        _g: &mut GraphicalMusicSheet,
        _graphical_note: GraphicalNoteIx,
        _tuplet: TupletIx,
        _open_tuplets: &mut Vec<TupletIx>,
    ) {
        // PHASE B: VexFlowMusicSheetCalculator.handleTuplet (VexFlowMeasure.handleTuplet)
    }

    pub fn layout_voice_entry(
        &mut self,
        _g: &mut GraphicalMusicSheet,
        _voice_entry: VoiceEntryIx,
        _graphical_notes: &mut [GraphicalNoteIx],
        _graphical_staff_entry: GraphicalStaffEntryIx,
        _has_pitched_note: bool,
    ) {
        // PHASE B: VexFlowMusicSheetCalculator.layoutVoiceEntry (VexflowStafflineNoteCalculator.positionNote)
    }

    pub fn layout_staff_entry(&mut self, _g: &mut GraphicalMusicSheet, _graphical_staff_entry: GraphicalStaffEntryIx) {
        // PHASE B: VexFlowMusicSheetCalculator.layoutStaffEntry (VexFlowMeasure.layoutStaffEntry)
    }

    /// `VexFlowMusicSheetCalculator.createGraphicalTie`.
    pub fn create_graphical_tie(
        &mut self,
        g: &mut GraphicalMusicSheet,
        tie: TieIx,
        _start_gse: GraphicalStaffEntryIx,
        _end_gse: Option<GraphicalStaffEntryIx>,
        start_note: Option<GraphicalNoteIx>,
        end_note: Option<GraphicalNoteIx>,
    ) -> GraphicalTieIx {
        g.ties.push(GraphicalTie::new(tie, start_note, end_note));
        GraphicalTieIx::new(g.ties.len() - 1)
    }

    /// `VexFlowMusicSheetCalculator.updateStaffLineBorders`.
    pub fn update_staff_line_borders(&mut self, g: &mut GraphicalMusicSheet, staff_line: StaffLineIx) {
        SkyBottomLineCalculator::update_staff_line_borders(g, staff_line);
    }

    /// Measure number labels of a system.
    pub fn calculate_measure_number_placement(&mut self, g: &mut GraphicalMusicSheet, music_system: MusicSystemIx) {
        let Some(&staff_line) = g[music_system].staff_lines.first() else {
            return; // OSMD warns
        };
        let measures = g[staff_line].measures.clone();
        let Some(&first) = measures.first() else {
            return;
        };
        let source_measure_of = |g: &GraphicalMusicSheet, m: GraphicalMeasureIx| {
            g[m].parent_source_measure.expect("measure without parentSourceMeasure").ix()
        };
        let mut previous_measure_number = g[first].measure_number;
        for (i, &measure) in measures.iter().enumerate() {
            let mut skip = g.sheet.rules.render_measure_numbers_only_at_system_start && i > 1;
            if i == 1 && g.sheet.source_measures[source_measure_of(g, first)].implicit_measure {
                skip = false; // a pickup first measure must not skip number 1
            }
            if skip {
                return;
            }
            let measure_number = g[measure].measure_number;
            if measure_number == 0 || measure_number == 1 {
                previous_measure_number = measure_number;
            }
            let x_offset = g.sheet.rules.measure_number_label_x_offset;
            let label_offset_x = if measure != first && x_offset != 0.0 && !x_offset.is_nan() { x_offset } else { 0.0 };

            let sm = source_measure_of(g, measure);
            let printed = {
                let s = &mut g.sheet;
                s.source_measures[sm].get_printed_measure_number(&s.rules)
            };
            let is_first_measure_and_not_printed_one =
                g.sheet.rules.use_xml_measure_numbers && measure_number == 1 && printed != 1;
            let implicit = g.sheet.source_measures[sm].implicit_measure;
            if ((measure_number == previous_measure_number
                || measure_number as f64 >= previous_measure_number as f64 + g.sheet.rules.measure_number_label_offset)
                && !implicit)
                || is_first_measure_and_not_printed_one
            {
                if measure_number != 1 || measure != first || is_first_measure_and_not_printed_one {
                    Self::calculate_single_measure_number_placement(
                        g,
                        measure,
                        staff_line,
                        music_system,
                        label_offset_x,
                    );
                }
                previous_measure_number = measure_number;
            }
        }
    }

    /// One measure number label, added to the system's `MeasureNumberLabels`.
    fn calculate_single_measure_number_placement(
        g: &mut GraphicalMusicSheet,
        measure: GraphicalMeasureIx,
        staff_line: StaffLineIx,
        music_system: MusicSystemIx,
        label_offset_x: f64,
    ) {
        let sm = g[measure].parent_source_measure.expect("measure without parentSourceMeasure").ix();
        let label_number = {
            let s = &mut g.sheet;
            s.source_measures[sm].get_printed_measure_number(&s.rules).to_string()
        };
        let height = g.sheet.rules.measure_number_label_height;
        let graphical_label =
            GraphicalLabel::create(g, Label::from_text(label_number), height, TextAlignmentEnum::LeftBottom, None);
        GraphicalLabel::set_label_position_and_shape_borders(g, graphical_label);
        let label_box = g[graphical_label].position_and_shape;
        let system_box = g[music_system].position_and_shape;
        g.boxes.set_parent(label_box, system_box);

        let staff_line_x = g.boxes[g[staff_line].position_and_shape].relative_position().x;
        let measure_x = g.boxes[g[measure].position_and_shape].relative_position().x;
        let lb = &g.boxes[label_box];
        let relative_x = staff_line_x + measure_x - lb.border_margin_left() + label_offset_x;
        let mut start = relative_x;
        let mut end = relative_x - lb.border_left() + lb.border_right();
        start -= staff_line_x;
        end -= staff_line_x;
        // notes' skyline reaches a bit too far left and right
        let start_collision_check = start + 0.5;
        let end_collision_check = end - 0.5;
        let sky_line_min_value = SkyBottomLineCalculator::get_sky_line_min_in_range(
            g,
            staff_line,
            start_collision_check,
            end_collision_check,
        );

        let mut relative_y;
        if Some(&measure) == g[staff_line].measures.first() {
            let mut min_bracket_top_border: f64 = 0.0;
            if !g[music_system].group_brackets.is_empty() {
                for &group_bracket in &g[music_system].group_brackets {
                    let top = g.boxes[g[group_bracket].position_and_shape].border_top();
                    min_bracket_top_border = js_min(min_bracket_top_border, top);
                }
            } else {
                let staff = g[measure].parent_staff.expect("measure without parent staff");
                let instrument = g.sheet.staff(staff).parent_instrument;
                if g.sheet.instrument(instrument).group.parent().is_some() {
                    // group brackets are created after measure numbers: check the group instead
                    min_bracket_top_border = -1.0;
                }
            }
            relative_y = js_min(sky_line_min_value, min_bracket_top_border);
        } else {
            relative_y = sky_line_min_value;
        }
        relative_y = js_min(0.0, relative_y);
        g.boxes[label_box].set_relative_position(PointF2D::new(relative_x, relative_y));
        g[music_system].measure_number_labels.push(graphical_label);
    }

    /// Puts the measure number labels into the skyline (after the slurs).
    fn calculate_measure_number_skyline(&mut self, g: &mut GraphicalMusicSheet, music_system: MusicSystemIx) {
        let staff_line = g[music_system].staff_lines[0];
        let staff_line_x = g.boxes[g[staff_line].position_and_shape].relative_position().x;
        let labels = g[music_system].measure_number_labels.clone();
        for measure_number_label in labels {
            let b = &g.boxes[g[measure_number_label].position_and_shape];
            let mut start = b.relative_position().x;
            let mut end = start - b.border_left() + b.border_right();
            start -= staff_line_x;
            end -= staff_line_x;
            let value = b.relative_position().y + b.border_margin_top();
            throw(SkyBottomLineCalculator::update_sky_line_in_range(g, staff_line, start, end, value));
        }
    }

    pub fn layout_graphical_tie(
        &mut self,
        _g: &mut GraphicalMusicSheet,
        _tie: GraphicalTieIx,
        _tie_is_at_system_break: bool,
        _is_tab: bool,
    ) {
        // PHASE B: VexFlowMusicSheetCalculator.layoutGraphicalTie (VF.StaveTie)
    }

    /// The y positions of the lyrics of one staff line; returns the staff entries with lyrics.
    pub fn calculate_single_staff_line_lyrics_position(
        &mut self,
        g: &mut GraphicalMusicSheet,
        staff_line: StaffLineIx,
        lyric_verses_number: &[String],
    ) -> Vec<GraphicalStaffEntryIx> {
        let mut lyrics_start_y_position = g.sheet.rules.staff_height;
        // `relevantVerseNumbers` is a Map used as a plain object
        let mut relevant_verse_numbers: HashMap<String, bool> = HashMap::new();
        let mut lyrics_staff_entries_list: Vec<GraphicalStaffEntryIx> = Vec::new();

        for &measure in &g[staff_line].measures.clone() {
            let measure_relative_position = g.boxes[g[measure].position_and_shape].relative_position();
            for &staff_entry in &g[measure].staff_entries.clone() {
                let lyrics_entries = g[staff_entry].lyrics_entries.clone();
                for &le in &lyrics_entries {
                    let lyrics_entry = g.sheet.lyrics_entry(g[le].lyrics_entry);
                    relevant_verse_numbers.insert(lyrics_entry.verse_number().to_string(), lyrics_entry.is_chorus());
                }
                if !lyrics_entries.is_empty() {
                    lyrics_staff_entries_list.push(staff_entry);
                    let staff_entry_position_x =
                        g.boxes[g[staff_entry].position_and_shape].relative_position().x + measure_relative_position.x;
                    let mut min_margin_left = f64::MAX;
                    let mut max_margin_right = crate::common::js::NUMBER_MIN_VALUE;
                    for &le in &lyrics_entries {
                        let b = &g.boxes[g[g[le].graphical_label].position_and_shape];
                        min_margin_left = js_min(min_margin_left, staff_entry_position_x + b.border_margin_left());
                        max_margin_right = js_max(max_margin_right, staff_entry_position_x + b.border_margin_right());
                    }
                    let bottom_line_max = SkyBottomLineCalculator::get_bottom_line_max_in_range(
                        g,
                        staff_line,
                        min_margin_left,
                        max_margin_right,
                    );
                    lyrics_start_y_position =
                        js_max(lyrics_start_y_position, bottom_line_max + g.sheet.rules.lyrics_y_margin_to_bottom_line);
                }
            }
        }

        let mut max_position: f64 = 0.0;
        for &staff_entry in &lyrics_staff_entries_list {
            let lyrics_entries = g[staff_entry].lyrics_entries.clone();
            let mut is_chorus = true;
            for &le in &lyrics_entries {
                is_chorus = is_chorus && g.sheet.lyrics_entry(g[le].lyrics_entry).is_chorus();
            }
            let filtered_lyric_verses_number: Vec<&String> =
                lyric_verses_number.iter().filter(|v| relevant_verse_numbers.get(*v) == Some(&is_chorus)).collect();
            for &le in &lyrics_entries {
                let lyrics_entry = g.sheet.lyrics_entry(g[le].lyrics_entry);
                let verse_number = lyrics_entry.verse_number().to_string();
                let font_style = lyrics_entry.font_style();
                let sorted_lyric_verse_number_index =
                    filtered_lyric_verses_number.iter().position(|v| **v == verse_number).map_or(-1.0, |i| i as f64);
                let rules = &g.sheet.rules;
                let first_position = lyrics_start_y_position
                    + rules.lyrics_height
                    + rules.vertical_between_lyrics_distance
                    + rules.lyrics_y_offset_to_staff_height;
                let position = first_position
                    + (rules.vertical_between_lyrics_distance + rules.lyrics_height) * sorted_lyric_verse_number_index;
                let label = g[le].graphical_label;
                let label_box = g[label].position_and_shape;
                let previous_relative_x = g.boxes[label_box].relative_position().x;
                g.boxes[label_box].set_relative_position(PointF2D::new(previous_relative_x, position));
                g[label].label.font_style = Some(font_style);
                max_position = js_max(max_position, position);
            }
        }

        if let Some(&first) = lyrics_staff_entries_list.first() {
            let end_x = g.boxes[g[staff_line].position_and_shape].size().width;
            let fb = &g.boxes[g[first].position_and_shape];
            let mut start_x = fb.relative_position().x
                + fb.border_margin_left()
                + g.boxes[g[g[first].parent_measure].position_and_shape].relative_position().x;
            start_x = if start_x > end_x { end_x } else { start_x };
            throw(SkyBottomLineCalculator::update_bottom_line_in_range(g, staff_line, start_x, end_x, max_position));
        }
        lyrics_staff_entries_list
    }

    /// Dashes of lyric words and extender lines of syllables sung on several notes.
    pub fn calculate_lyrics_extends_and_dashes(
        &mut self,
        g: &mut GraphicalMusicSheet,
        lyrics_staff_entries: &[GraphicalStaffEntryIx],
    ) {
        for &staff_entry in lyrics_staff_entries {
            for le in g[staff_entry].lyrics_entries.clone() {
                if let Some(word) = g[le].graphical_lyric_word
                    && g[word].graphical_lyrics_entries.last().copied().flatten() != Some(le)
                {
                    self.calculate_single_lyric_word(g, le);
                }
                if g.sheet.lyrics_entry(g[le].lyrics_entry).extend {
                    self.calculate_lyric_extend(g, le);
                }
            }
        }
    }

    pub fn calculate_single_octave_shift(
        &mut self,
        _g: &mut GraphicalMusicSheet,
        _source_measure: SourceMeasureIx,
        _multi_expression: MultiExpressionIx,
        _measure_index: usize,
        _staff_index: usize,
    ) {
        // PHASE B: VexFlowMusicSheetCalculator.calculateSingleOctaveShift (VexFlowOctaveShift, VF.TextBracket)
    }

    pub fn calculate_single_pedal(
        &mut self,
        _g: &mut GraphicalMusicSheet,
        _source_measure: SourceMeasureIx,
        _multi_expression: MultiExpressionIx,
        _measure_index: usize,
        _staff_index: usize,
    ) {
        // PHASE B: VexFlowMusicSheetCalculator.calculateSinglePedal (VexFlowPedal, VF.PedalMarking)
    }

    pub fn calculate_word_repetition_instruction(
        &mut self,
        _g: &mut GraphicalMusicSheet,
        _repetition_instruction: RepetitionInstructionIx,
        _measure_index: usize,
    ) {
        // PHASE B: VexFlowMusicSheetCalculator.calculateWordRepetitionInstruction (VexFlowMeasure.addWordRepetition)
    }

    /// The label of a multi expression's mood and unknown (word) expressions.
    pub fn calculate_mood_and_unknown_expression(
        &mut self,
        g: &mut GraphicalMusicSheet,
        multi_expression: MultiExpressionIx,
        measure_index: usize,
        staff_index: usize,
    ) {
        let me = g.sheet.multi_expression(multi_expression).clone();
        let absolute_timestamp = me.absolute_timestamp(&g.sheet);
        let measures = g.measure_list[measure_index].clone();
        let default_y_xml = me.unknown_list.first().and_then(|&u| g.sheet.unknown_expression(u).default_y_xml);
        if me.mood_list.is_empty() && me.unknown_list.is_empty() {
            return;
        }
        let mut combined_expr_string = String::new();
        for entry in &me.expressions {
            if !entry.prefix.is_empty() {
                if combined_expr_string.is_empty() {
                    combined_expr_string += &entry.prefix;
                } else {
                    combined_expr_string += &format!(" {}", entry.prefix);
                }
            }
            if combined_expr_string.is_empty() {
                combined_expr_string += &entry.label;
            } else {
                combined_expr_string += &format!(" {}", entry.label);
            }
        }
        let measure = measures[staff_index].expect("calculateMoodAndUnknownExpression: measure undefined");
        let Some(staff_line) = g[measure].parent_staff_line else {
            return; // OSMD logs "staffLine undefined"
        };
        let multi_staff = StaffLine::is_part_of_multi_staff_instrument(g, staff_line);
        let mut relative = self.get_relative_position_in_staff_line_from_timestamp(
            g,
            absolute_timestamp,
            staff_index,
            staff_line,
            multi_staff,
            0.0,
            false,
        );
        if (relative.x - 0.0).abs() < 0.0001 {
            relative.x = g[measure].begin_instructions_width + g.sheet.rules.rhythm_right_margin;
        }
        let font_height = g.sheet.rules.unknown_text_height;
        let placement = me.get_placement_of_first_entry(&g.sheet);
        let font_style = me.get_fontstyle_of_first_entry(&g.sheet);
        let graph_label = self.calculate_label(
            g,
            staff_line,
            &mut relative,
            &combined_expr_string,
            font_style,
            placement,
            font_height,
            TextAlignmentEnum::CenterBottom,
            0.0,
        );
        let color_xml = me.get_color_xml_of_first_entry(&g.sheet);
        if g.sheet.rules.expressions_use_xml_color
            && let Some(color) = color_xml
            && !color.is_empty()
        {
            g[graph_label].color_xml = Some(color);
        }
        if g.sheet.rules.place_words_inside_staffline_from_xml
            && let Some(default_y_xml) = default_y_xml
            && default_y_xml < 0.0
            && default_y_xml > -50.0
        {
            let mut new_y = default_y_xml / 10.0;
            new_y += g.sheet.rules.place_words_inside_staffline_y_offset;
            let label_box = g[graph_label].position_and_shape;
            g.boxes[label_box].set_relative_y(new_y);
        }
        let parent_source_measure = g[measure].parent_source_measure;
        let gue = GraphicalUnknownExpression::create(
            g,
            staff_line,
            graph_label,
            placement,
            parent_source_measure,
            Some(multi_expression),
        );
        // the constructor already appended it: OSMD lists it twice
        g[staff_line].abstract_expressions.push(gue);
    }

    /// Clears the objects `calculate` recreates. Also `VexFlowMusicSheetCalculator`'s override.
    pub fn clear_recreated_objects(&mut self, g: &mut GraphicalMusicSheet) {
        for &se in &self.staff_entries_with_graphical_ties {
            g[se].graphical_ties.clear();
        }
        self.staff_entries_with_graphical_ties.clear();
        // PHASE B: overridden by VexFlowMusicSheetCalculator.clearRecreatedObjects: new
        // VexflowStafflineNoteCalculator, and VexFlowMeasure.clean() on every measure.
    }

    /// Not implemented in OSMD (logs only).
    pub fn handle_staff_entry_link(
        &mut self,
        _g: &mut GraphicalMusicSheet,
        _graphical_staff_entry: GraphicalStaffEntryIx,
        _staff_entry_links: &[StaffEntryLinkIx],
    ) {
    }

    /// Builds the music systems from the measure list and lays out everything in them.
    pub fn calculate_music_systems(&mut self, g: &mut GraphicalMusicSheet) {
        let all_measures_len = g.measure_list.len();
        if g.sheet.rules.min_measure_to_draw_index > all_measures_len as f64 - 1.0 {
            g.sheet.rules.min_measure_to_draw_index = all_measures_len as f64 - 1.0;
        }
        let mut visible_measure_list: Vec<Vec<GraphicalMeasureIx>> = Vec::new();
        let mut idx = g.sheet.rules.min_measure_to_draw_index;
        while idx < all_measures_len as f64 && idx <= g.sheet.rules.max_measure_to_draw_index {
            let graphical_measures = g.measure_list[idx as usize].clone();
            let mut visible_graphical_measures = Vec::new();
            for graphical_measure in graphical_measures.into_iter().flatten() {
                if crate::musical_score::graphical::graphical_measure::GraphicalMeasure::is_visible(
                    g,
                    graphical_measure,
                ) {
                    visible_graphical_measures.push(graphical_measure);
                    if g.sheet.rules.coloring_enabled {
                        for se in g[graphical_measure].staff_entries.clone() {
                            for gve in g[se].graphical_voice_entries.clone() {
                                GraphicalVoiceEntry::apply_custom_noteheads(g, gve);
                                GraphicalVoiceEntry::color(g, gve);
                            }
                        }
                    }
                }
            }
            visible_measure_list.push(visible_graphical_measures);
            idx += 1.0;
        }

        // OSMD breaks after the first list
        let number_of_staff_lines = visible_measure_list.first().map_or(0, Vec::len);
        if number_of_staff_lines == 0 {
            return;
        }

        let mut music_system_builder = MusicSystemBuilder::new();
        music_system_builder.initialize(g, visible_measure_list, number_of_staff_lines);
        self.music_systems = music_system_builder.build_music_systems(g);

        self.format_measures(g);

        let lead_sheet = Self::lead_sheet(g);
        if !lead_sheet {
            self.optimize_rest_placement(g);
            self.calculate_staff_entry_articulation_marks(g);
            if g.sheet.rules.render_slurs {
                self.calculate_tie_curves(g);
            }
        }
        self.calculate_sky_bottom_lines(g);
        self.calculate_tuplet_numbers(g);

        if g.sheet.rules.render_measure_numbers {
            for music_system in self.music_systems.clone() {
                self.calculate_measure_number_placement(g, music_system);
            }
        }
        if g.sheet.rules.render_fingerings {
            self.calculate_fingerings(g);
        }
        if !lead_sheet && g.sheet.rules.render_slurs {
            self.calculate_slurs(g);
        }
        self.calculate_glissandi(g);
        if g.sheet.rules.render_measure_numbers {
            for music_system in self.music_systems.clone() {
                self.calculate_measure_number_skyline(g, music_system);
            }
        }
        if !lead_sheet {
            self.calculate_ornaments(g);
        }
        self.calculate_chord_symbols(g);
        if !lead_sheet {
            self.calculate_dynamic_expressions(g);
            self.calculate_mood_and_unknown_expressions(g);
            self.calculate_expression_alignements(g);
            self.calculate_octave_shifts(g);
            if g.sheet.rules.render_pedals {
                self.calculate_pedals(g);
            }
            self.calculate_word_repetition_instructions(g);
        }
        self.calculate_repetition_endings(g);
        if !lead_sheet {
            self.calculate_tempo_expressions(g);
        }
        self.calculate_rehearsal_marks(g);
        self.calculate_lyrics_position(g);

        for music_system in self.music_systems.clone() {
            for staff_line in g[music_system].staff_lines.clone() {
                self.update_staff_line_borders(g, staff_line);
            }
        }

        music_system_builder.calculate_system_y_layout(g);
        self.calculate_comments(g);
        self.calculate_marked_areas(g);

        let instruments: Vec<InstrumentIx> = (0..g.sheet.instruments.len()).map(InstrumentIx::new).collect();
        let instrumental_groups = g.sheet.instrumental_groups.clone();
        for (idx, page) in g.music_pages.clone().into_iter().enumerate() {
            let systems = g[page].music_systems.clone();
            for (idx2, &music_system) in systems.iter().enumerate() {
                let is_first_system = idx == 0 && idx2 == 0;
                MusicSystem::set_music_system_labels_y_position(g, music_system);
                let rules = &g.sheet.rules;
                let (thin_line_width, labels_right_margin, staff_height) =
                    (rules.system_thin_line_width, rules.system_labels_right_margin, rules.staff_height);
                if !lead_sheet {
                    MusicSystem::set_y_positions_to_vertical_line_objects_and_create_lines(g, music_system);
                    MusicSystem::create_system_left_line(
                        g,
                        music_system,
                        thin_line_width,
                        labels_right_margin,
                        is_first_system,
                    );
                    MusicSystem::create_instrument_brackets(g, music_system, &instruments, staff_height);
                    MusicSystem::create_group_brackets(g, music_system, &instrumental_groups, staff_height, 0);
                    MusicSystem::align_begin_instructions(g, music_system);
                } else {
                    let parent = g[music_system].parent.expect("system without page");
                    if g[parent].music_systems.first() == Some(&music_system) {
                        MusicSystem::create_system_left_line(
                            g,
                            music_system,
                            thin_line_width,
                            labels_right_margin,
                            is_first_system,
                        );
                    }
                }
                MusicSystem::calculate_borders(g, music_system);
            }
            let distance = g.boxes[g[systems[0]].position_and_shape].border_top();
            for &music_system in &systems {
                let b = g[music_system].position_and_shape;
                let p = g.boxes[b].relative_position();
                g.boxes[b].set_relative_position(PointF2D::new(p.x, p.y - distance));
            }
            let page_box = g[page].position_and_shape;
            // needed for the page labels (composer) with high notes in the first system
            g.boxes.calculate_top_bottom_borders(page_box);
            if g.music_pages.first() == Some(&page) {
                self.calculate_page_labels(g, page);
            }
            g.boxes.calculate_top_bottom_borders(page_box);
        }
    }

    /// Empty in OSMD.
    pub fn calculate_marked_areas(&mut self, _g: &mut GraphicalMusicSheet) {}

    /// Empty in OSMD.
    pub fn calculate_comments(&mut self, _g: &mut GraphicalMusicSheet) {}

    /// Positions the chord symbols above (or below) their staff entries and updates the skyline.
    pub fn calculate_chord_symbols(&mut self, g: &mut GraphicalMusicSheet) {
        for music_system in self.music_systems.clone() {
            for staff_line in g[music_system].staff_lines.clone() {
                let mut minimum_offset = NUMBER_MAX_SAFE_INTEGER;
                let mut maximum_offset = NUMBER_MIN_SAFE_INTEGER;
                let y_alignment = g.sheet.rules.chord_symbol_y_alignment;
                let scope = g.sheet.rules.chord_symbol_y_alignment_scope.clone();
                if y_alignment && scope == "staffline" {
                    let mut alignment_scoped_staff_entries = Vec::new();
                    for &measure in &g[staff_line].measures {
                        alignment_scoped_staff_entries.extend(g[measure].staff_entries.iter().copied());
                    }
                    (minimum_offset, maximum_offset) =
                        Self::calculate_aligned_chord_symbols_offset(g, &alignment_scoped_staff_entries, staff_line);
                }
                let measures = g[staff_line].measures.clone();
                for (measure_staffline_index, &measure) in measures.iter().enumerate() {
                    if y_alignment && scope == "measure" {
                        let entries = g[measure].staff_entries.clone();
                        (minimum_offset, maximum_offset) =
                            Self::calculate_aligned_chord_symbols_offset(g, &entries, staff_line);
                    }
                    let mut previous_chord_container: Option<GraphicalChordSymbolContainerIx> = None;
                    for staff_entry in g[measure].staff_entries.clone() {
                        let containers = g[staff_entry].graphical_chord_containers.clone();
                        for (i, &graphical_chord_container) in containers.iter().enumerate() {
                            let rel_in_measure = g[staff_entry]
                                .rel_in_measure_timestamp
                                .expect("staff entry without relInMeasureTimestamp");
                            let gps = g[graphical_chord_container].position_and_shape;
                            if g[staff_entry].graphical_voice_entries.is_empty() && rel_in_measure.real_value() > 0.0 {
                                // a second chord symbol over a whole measure rest
                                let first_se = g[measure].staff_entries[0];
                                let mut first_note_start_x: f64 = 0.0;
                                let first_rel = g[first_se].rel_in_measure_timestamp.expect("relInMeasureTimestamp");
                                if first_rel.real_value() == 0.0 {
                                    first_note_start_x = g.boxes[g[first_se].position_and_shape].relative_position().x;
                                    if g[measure].measure_number == 1 {
                                        first_note_start_x +=
                                            g.sheet.rules.chord_symbol_whole_measure_rest_x_offset_measure1;
                                    }
                                }
                                let measure_end_x = g.boxes[g[measure].position_and_shape].size().width
                                    - g[measure].end_instructions_width;
                                let sm = g[measure].parent_source_measure.expect("measure without parentSourceMeasure");
                                let proportion_in_measure = rel_in_measure.real_value()
                                    / g.sheet.source_measures[sm.ix()].duration.real_value();
                                let mut new_start_x = first_note_start_x
                                    + (measure_end_x - first_note_start_x) * proportion_in_measure
                                    + g.boxes[gps].border_margin_left();
                                if let Some(previous) = previous_chord_container {
                                    let prev_x = g.boxes[g[previous].position_and_shape].relative_position().x;
                                    let prev_width =
                                        g.boxes[g[g[previous].graphical_label].position_and_shape].size().width;
                                    new_start_x =
                                        js_max(new_start_x, prev_x + prev_width + g.sheet.rules.chord_symbol_x_spacing);
                                }
                                g.boxes[gps].set_relative_x(new_start_x);
                                let new_parent = g.boxes[g[first_se].position_and_shape]
                                    .parent()
                                    .expect("staff entry box without parent");
                                g.boxes.set_parent(gps, new_parent);
                            }
                            let parent_bbox = g.boxes[gps].parent().expect("chord symbol box without parent");
                            if let Some(GraphicalObjectRef::Measure(_)) = g.boxes[parent_bbox].data_object()
                                && rel_in_measure.real_value() == 0.0
                            {
                                let x = js_max(g[measure].begin_instructions_width, g.boxes[gps].relative_position().x);
                                g.boxes[gps].set_relative_x(x);
                                if g[measure].measure_number == 1 && g.boxes[gps].relative_position().x > 3.0 {
                                    let x = g.boxes[gps].relative_position().x
                                        + g.sheet.rules.chord_symbol_whole_measure_rest_x_offset_measure1;
                                    g.boxes[gps].set_relative_x(x);
                                }
                            }
                            // x-align with a staff entry of the same timestamp in another staff
                            if g.boxes[g[staff_entry].position_and_shape].relative_position().x == 0.0 {
                                let vertical_measures =
                                    g[music_system].graphical_measures[measure_staffline_index].clone();
                                'outer: for vertical_measure in vertical_measures {
                                    for &vertical_se in &g[vertical_measure].staff_entries {
                                        let vx = g.boxes[g[vertical_se].position_and_shape].relative_position().x;
                                        if Self::same_rel_in_measure_timestamp(g, vertical_se, staff_entry) && vx != 0.0
                                        {
                                            g.boxes[gps].set_relative_x(vx);
                                            break 'outer;
                                        }
                                    }
                                }
                            }
                            let parent_abs_x = g.boxes[parent_bbox].absolute_position().x;
                            let gb = &g.boxes[gps];
                            let start = gb.border_margin_left() + parent_abs_x + gb.relative_position().x;
                            let end = gb.border_margin_right() + parent_abs_x + gb.relative_position().x;
                            let placement = g
                                .sheet
                                .chord_symbol_container(g[graphical_chord_container].chord_symbol_container)
                                .placement;
                            if placement == PlacementEnum::Below {
                                if !y_alignment || maximum_offset < 0.0 {
                                    maximum_offset = SkyBottomLineCalculator::get_bottom_line_max_in_range(
                                        g, staff_line, start, end,
                                    );
                                }
                            } else if placement == PlacementEnum::Above && (!y_alignment || minimum_offset > 0.0) {
                                minimum_offset =
                                    SkyBottomLineCalculator::get_sky_line_min_in_range(g, staff_line, start, end);
                            }
                            let mut y_shift: f64 = 0.0;
                            if i == 0 {
                                y_shift += g.sheet.rules.chord_symbol_y_offset;
                                y_shift += 0.1; // above is a bit closer to the notes than below
                            } else {
                                y_shift += g.sheet.rules.chord_symbol_y_padding;
                            }
                            if placement != PlacementEnum::Below {
                                y_shift *= -1.0;
                            }
                            let g_label = g[graphical_chord_container].graphical_label;
                            let label_box = g[g_label].position_and_shape;
                            if placement == PlacementEnum::Below {
                                g.boxes[label_box].set_relative_y(maximum_offset + y_shift);
                                GraphicalLabel::set_label_position_and_shape_borders(g, g_label);
                                g.boxes.calculate_bounding_box(label_box, None);
                                let value = maximum_offset
                                    + g.boxes[label_box].border_margin_bottom()
                                    + g.sheet.rules.chord_symbol_bottom_margin;
                                throw(SkyBottomLineCalculator::update_bottom_line_in_range(
                                    g, staff_line, start, end, value,
                                ));
                            } else {
                                g.boxes[label_box].set_relative_y(minimum_offset + y_shift);
                                GraphicalLabel::set_label_position_and_shape_borders(g, g_label);
                                g.boxes.calculate_bounding_box(label_box, None);
                                let value = minimum_offset + g.boxes[label_box].border_margin_top();
                                throw(SkyBottomLineCalculator::update_sky_line_in_range(
                                    g, staff_line, start, end, value,
                                ));
                            }
                            previous_chord_container = Some(graphical_chord_container);
                        }
                    }
                }
            }
        }
    }

    /// ALIAS: OSMD compares `relInMeasureTimestamp` objects by reference. They are the source
    /// staff entries' `Timestamp`, i.e. their vertical container's Fraction, so two staff entries
    /// match when their source staff entries share a vertical container (or are the same).
    fn same_rel_in_measure_timestamp(
        g: &GraphicalMusicSheet,
        a: GraphicalStaffEntryIx,
        b: GraphicalStaffEntryIx,
    ) -> bool {
        match (g[a].source_staff_entry, g[b].source_staff_entry) {
            (Some(sa), Some(sb)) => {
                sa == sb
                    || (g.sheet.source_staff_entry(sa).vertical_container_parent.is_some()
                        && g.sheet.source_staff_entry(sa).vertical_container_parent
                            == g.sheet.source_staff_entry(sb).vertical_container_parent)
            }
            // both `undefined`
            (None, None) => true,
            _ => false,
        }
    }

    /// The highest skyline (and lowest bottom line) under the chord symbols of the entries:
    /// `(minOffset, maxOffset)`.
    pub fn calculate_aligned_chord_symbols_offset(
        g: &GraphicalMusicSheet,
        staff_entries: &[GraphicalStaffEntryIx],
        staff_line: StaffLineIx,
    ) -> (f64, f64) {
        let mut min_offset = NUMBER_MAX_SAFE_INTEGER;
        let mut max_offset = NUMBER_MIN_SAFE_INTEGER;
        for &staff_entry in staff_entries {
            for &graphical_chord_container in &g[staff_entry].graphical_chord_containers {
                let gps = &g.boxes[g[graphical_chord_container].position_and_shape];
                let parent_bbox = &g.boxes[gps.parent().expect("chord symbol box without parent")];
                let mut start = gps.border_margin_left() + parent_bbox.absolute_position().x;
                let mut end = gps.border_margin_right() + parent_bbox.absolute_position().x;
                if let Some(GraphicalObjectRef::Measure(m)) = parent_bbox.data_object() {
                    start += g[m].begin_instructions_width;
                    end += g[m].begin_instructions_width;
                }
                let placement =
                    g.sheet.chord_symbol_container(g[graphical_chord_container].chord_symbol_container).placement;
                if placement == PlacementEnum::Above {
                    min_offset = js_min(
                        min_offset,
                        SkyBottomLineCalculator::get_sky_line_min_in_range(g, staff_line, start, end),
                    );
                } else if placement == PlacementEnum::Below {
                    max_offset = js_max(
                        max_offset,
                        SkyBottomLineCalculator::get_bottom_line_max_in_range(g, staff_line, start, end),
                    );
                }
            }
        }
        (min_offset, max_offset)
    }

    /// Empty in OSMD.
    pub fn layout_measure_with_whole_rest(
        &mut self,
        _g: &mut GraphicalMusicSheet,
        _rest: GraphicalNoteIx,
        _gse: GraphicalStaffEntryIx,
        _measure: GraphicalMeasureIx,
    ) {
    }

    /// Empty in OSMD.
    pub fn layout_beams(&mut self, _g: &mut GraphicalMusicSheet, _staff_entry: GraphicalStaffEntryIx) {}

    /// Empty in OSMD and `VexFlowMusicSheetCalculator`.
    pub fn layout_articulation_marks(
        &mut self,
        _g: &mut GraphicalMusicSheet,
        _articulations: &[Articulation],
        _voice_entry: VoiceEntryIx,
        _graphical_staff_entry: GraphicalStaffEntryIx,
    ) {
    }

    /// Empty in OSMD.
    pub fn layout_ornament(
        &mut self,
        _g: &mut GraphicalMusicSheet,
        _ornaments: &OrnamentContainer,
        _voice_entry: VoiceEntryIx,
        _graphical_staff_entry: GraphicalStaffEntryIx,
    ) {
    }

    /// Empty in OSMD.
    pub fn calculate_rest_note_placement_within_graphical_beam(
        &mut self,
        _g: &mut GraphicalMusicSheet,
        _graphical_staff_entry: GraphicalStaffEntryIx,
        _rest_note: GraphicalNoteIx,
        _previous_note: GraphicalNoteIx,
        _next_staff_entry: GraphicalStaffEntryIx,
        _next_note: GraphicalNoteIx,
    ) {
    }

    /// Hides the numbers of unbracketed tuplets repeated more than
    /// `TupletNumberMaxConsecutiveRepetitions` times in a row (writes `Tuplet.RenderTupletNumber`).
    pub fn calculate_tuplet_numbers(&mut self, g: &mut GraphicalMusicSheet) {
        if !g.sheet.rules.tuplet_number_limit_consecutive_repetitions {
            return;
        }
        let mut current_tuplet_number: f64 = -1.0;
        let mut current_type_length: Option<Fraction> = None;
        let mut consecutive_tuplet_count: f64;
        let mut current_tuplet: Option<TupletIx> = None;
        let mut skip_tuplet: Option<TupletIx> = None;
        // `{[voiceId]: {[tupletLabelNumber]: {[typeLength.RealValue]: true}}}` (object keys)
        let mut disabled_per_voice: HashMap<u64, HashMap<u64, HashMap<u64, bool>>> = HashMap::new();
        let (use_xml, bracketed, triplets) = {
            let r = &g.sheet.rules;
            (r.tuplets_bracketed_use_xml_value, r.tuplets_bracketed, r.triplets_bracketed)
        };
        let max_repetitions = g.sheet.rules.tuplet_number_max_consecutive_repetitions;
        let always_disable = g.sheet.rules.tuplet_number_always_disable_after_first_max;
        for instrument in 0..g.sheet.instruments.len() {
            for voice in g.sheet.instruments[instrument].voices.clone() {
                consecutive_tuplet_count = 0.0;
                let voice_id = map_key(g.sheet.voice(voice).voice_id());
                disabled_per_voice.insert(voice_id, HashMap::new());
                for ve in g.sheet.voice(voice).voice_entries.clone() {
                    let Some(&first_note) = g.sheet.voice_entry(ve).notes.first() else {
                        continue;
                    };
                    let note_tuplet = g.sheet.note(first_note).tuplet;
                    let Some(tuplet) = note_tuplet else {
                        current_tuplet_number = -1.0;
                        consecutive_tuplet_count = 0.0;
                        current_tuplet = None;
                        current_type_length = None;
                        continue;
                    };
                    if g.sheet.tuplet(tuplet).should_be_bracketed(&g.sheet, use_xml, bracketed, triplets, false, false)
                    {
                        current_tuplet_number = -1.0;
                        consecutive_tuplet_count = 0.0;
                        current_tuplet = None;
                        current_type_length = None;
                        continue;
                    }
                    if Some(tuplet) == skip_tuplet {
                        continue;
                    }
                    let type_length = match g.sheet.note(first_note).type_length {
                        Some(t) => t,
                        // OSMD warns "note missing TypeLength"
                        None => g.sheet.tuplet(tuplet).fractions[0].expect("tuplet without fractions"),
                    };
                    let label_number = g.sheet.tuplet(tuplet).tuplet_label_number;
                    if Some(tuplet) != current_tuplet
                        && let Some(by_label) = disabled_per_voice[&voice_id].get(&map_key(label_number))
                        && by_label.get(&map_key(type_length.real_value())).copied().unwrap_or(false)
                    {
                        g.sheet.tuplet_mut(tuplet).render_tuplet_number = false;
                        skip_tuplet = Some(tuplet);
                        continue;
                    }
                    // `Fraction.Equals(undefined)` is false
                    let same_type_length = current_type_length.is_some_and(|c| type_length.equals(&c));
                    if label_number != current_tuplet_number || !same_type_length || g.sheet.tuplet(tuplet).bracket {
                        current_tuplet_number = label_number;
                        current_type_length = Some(type_length);
                        consecutive_tuplet_count = 0.0;
                    }
                    current_tuplet = Some(tuplet);
                    consecutive_tuplet_count += 1.0;
                    if consecutive_tuplet_count <= max_repetitions {
                        g.sheet.tuplet_mut(tuplet).render_tuplet_number = true; // re-activate after a re-render
                    }
                    if consecutive_tuplet_count > max_repetitions {
                        g.sheet.tuplet_mut(tuplet).render_tuplet_number = false;
                        if always_disable {
                            disabled_per_voice
                                .get_mut(&voice_id)
                                .expect("voice entry inserted above")
                                .entry(map_key(current_tuplet_number))
                                .or_default()
                                .insert(map_key(type_length.real_value()), true);
                        }
                    }
                    skip_tuplet = current_tuplet;
                }
            }
        }
    }

    pub fn calculate_slurs(&mut self, _g: &mut GraphicalMusicSheet) {
        // PHASE B: VexFlowMusicSheetCalculator.calculateSlurs (GraphicalSlur creation per staff line,
        // VexFlowSlur); the base class does nothing
    }

    pub fn calculate_glissandi(&mut self, _g: &mut GraphicalMusicSheet) {
        // PHASE B: VexFlowMusicSheetCalculator.calculateGlissandi (VexFlowGlissando); the base class
        // does nothing
    }

    pub fn calculate_dynamic_expressions_for_multi_expression(
        &mut self,
        _g: &mut GraphicalMusicSheet,
        _multi_expression: MultiExpressionIx,
        _measure_index: usize,
        _staff_index: usize,
    ) {
        // PHASE B: VexFlowMusicSheetCalculator.calculateDynamicExpressionsForMultiExpression (creates the
        // VexFlow dynamic expressions and calls the calculateGraphical*Dynamic methods below); the
        // base class does nothing
    }

    /// The position of a verbal continuous dynamic ("cresc.").
    pub fn calculate_graphical_verbal_continuous_dynamic(
        &mut self,
        g: &mut GraphicalMusicSheet,
        graphical_continuous_dynamic: GraphicalExpressionIx,
        start_pos_in_staffline: PointF2D,
    ) {
        let graph_label = g[graphical_continuous_dynamic].label.expect("verbal continuous dynamic without label");
        let label_box = g[graph_label].position_and_shape;
        let left = start_pos_in_staffline.x + g.boxes[label_box].border_margin_left();
        let right = start_pos_in_staffline.x + g.boxes[label_box].border_margin_right();
        let placement = Self::continuous_dynamic_source(g, graphical_continuous_dynamic).base.placement;
        let staff_line = g[graphical_continuous_dynamic].parent_staff_line;
        if placement == PlacementEnum::Below {
            let drawing_height = SkyBottomLineCalculator::get_bottom_line_max_in_range(g, staff_line, left, right);
            let y = drawing_height - g.boxes[label_box].border_margin_top();
            g.boxes[label_box].set_relative_position(PointF2D::new(start_pos_in_staffline.x, y));
        } else {
            let drawing_height = SkyBottomLineCalculator::get_sky_line_min_in_range(g, staff_line, left, right);
            let y = drawing_height - g.boxes[label_box].border_margin_bottom();
            g.boxes[label_box].set_relative_position(PointF2D::new(start_pos_in_staffline.x, y));
        }
    }

    fn continuous_dynamic_source(
        g: &GraphicalMusicSheet,
        expression: GraphicalExpressionIx,
    ) -> &crate::musical_score::voice_data::expressions::ContinuousDynamicExpression {
        match &g[expression].kind {
            GraphicalExpressionKind::ContinuousDynamic(c) => g.sheet.continuous_dynamic_expression(c.expression),
            _ => panic!("not a GraphicalContinuousDynamicExpression"),
        }
    }

    fn continuous_dynamic_payload(
        g: &mut GraphicalMusicSheet,
        expression: GraphicalExpressionIx,
    ) -> &mut GraphicalContinuousDynamicExpression {
        match &mut g[expression].kind {
            GraphicalExpressionKind::ContinuousDynamic(c) => c,
            _ => panic!("not a GraphicalContinuousDynamicExpression"),
        }
    }

    /// The wedge lines of a continuous dynamic, split over staff lines where needed.
    /// `start_pos_in_staffline` is changed in place, as in OSMD.
    pub fn calculate_graphical_continuous_dynamic(
        &mut self,
        g: &mut GraphicalMusicSheet,
        graphical_continuous_dynamic: GraphicalExpressionIx,
        start_pos_in_staffline: &mut PointF2D,
    ) {
        let gcd = graphical_continuous_dynamic;
        let is_soft_accent = Self::continuous_dynamic_payload(g, gcd).is_soft_accent;
        let staff_line = g[gcd].parent_staff_line;
        let staff_index =
            g.sheet.staff(g[staff_line].parent_staff).id_in_music_sheet.expect("staff without idInMusicSheet");
        let cd = Self::continuous_dynamic_source(g, gcd).clone();
        let end_multi_expression = cd.end_multi_expression.expect("continuous dynamic without EndMultiExpression");
        let end_me = g.sheet.multi_expression(end_multi_expression).clone();
        let Some(end_measure) =
            g.get_graphical_measure_from_source_measure_and_index(end_me.source_measure, staff_index)
        else {
            return; // OSMD warns "No endMeasure found"
        };
        Self::continuous_dynamic_payload(g, gcd).end_measure = Some(end_measure);
        let end_staff_line = g[end_measure].parent_staff_line;
        let same_staff_line = end_staff_line == Some(staff_line);
        let is_part_of_multi_staff_instrument = match end_staff_line {
            Some(esl) => StaffLine::is_part_of_multi_staff_instrument(g, esl),
            None => StaffLine::is_part_of_multi_staff_instrument(g, staff_line),
        };

        let end_absolute_timestamp = Fraction::create_from_fraction(&end_me.absolute_timestamp(&g.sheet));
        let container = g
            .get_vertical_container_from_timestamp(end_absolute_timestamp, 0)
            .expect("calculateGraphicalContinuousDynamic: no vertical container at the end timestamp");
        let first_non_null = g[container].get_first_non_null_staff_entry().expect("empty vertical container");
        let parent_measure = g[first_non_null].parent_measure;
        let pmb = &g.boxes[g[parent_measure].position_and_shape];
        let end_of_measure = pmb.absolute_position().x + pmb.border_right();
        let mut max_note_length = Fraction::new(0.0, 0.0, 0.0, true);
        let parent_staff = g[staff_line].parent_staff;
        for staff_entry in g[container].staff_entries.clone() {
            let Some(staff_entry) = staff_entry else { continue };
            let sse = g[staff_entry].source_staff_entry.expect("staff entry without sourceStaffEntry");
            if g.sheet.source_staff_entry(sse).parent_staff != Some(parent_staff) {
                continue; // notes in other staffs don't change the wedge length (#1477)
            }
            let current_max_length = g.sheet.source_staff_entry(sse).calculate_max_note_length(&g.sheet, false);
            if current_max_length.gt(&max_note_length) {
                max_note_length = current_max_length;
            }
        }
        let end_staff_line =
            end_staff_line.expect("calculateGraphicalContinuousDynamic: end measure without staff line");
        let use_staff_entry_border_left = !is_soft_accent && cd.dynamic_type == Some(ContDynamicEnum::Diminuendo);
        let mut end_pos_in_staff_line = self.get_relative_position_in_staff_line_from_timestamp(
            g,
            end_absolute_timestamp,
            staff_index,
            end_staff_line,
            is_part_of_multi_staff_instrument,
            0.0,
            use_staff_entry_border_left,
        );
        let begin_of_next_note = Fraction::plus(end_absolute_timestamp, max_note_length);
        let mut placement_fraction = begin_of_next_note;
        if let Some(end_offset_fraction) = end_me.end_offset_fraction
            && g.sheet.rules.use_end_offset_for_expressions
        {
            placement_fraction.add(&end_offset_fraction);
        }
        let next_note_pos_in_staff_line = self.get_relative_position_in_staff_line_from_timestamp(
            g,
            placement_fraction,
            staff_index,
            end_staff_line,
            is_part_of_multi_staff_instrument,
            0.0,
            cd.dynamic_type == Some(ContDynamicEnum::Diminuendo),
        );
        let wedge_padding = g.sheet.rules.soft_accent_wedge_padding;
        let staff_entry_width = g.boxes[g[first_non_null].position_and_shape].size().width;
        let size_factor = g.sheet.rules.soft_accent_size_factor;

        if is_soft_accent {
            start_pos_in_staffline.x -= staff_entry_width / 2.0 * size_factor + wedge_padding;
            end_pos_in_staff_line.x = start_pos_in_staffline.x + staff_entry_width / 2.0 * size_factor;
        } else if next_note_pos_in_staff_line.x > end_pos_in_staff_line.x
            && next_note_pos_in_staff_line.x < end_of_measure
        {
            end_pos_in_staff_line.x += (next_note_pos_in_staff_line.x - end_pos_in_staff_line.x)
                / g.sheet.rules.wedge_end_distance_between_timestamps_factor;
        } else {
            end_pos_in_staff_line.x = end_of_measure - g.sheet.rules.wedge_horizontal_margin;
        }

        let start_me = g.sheet.multi_expression(cd.start_multi_expression).absolute_timestamp(&g.sheet);
        if let Some(&start_collide_box) = self.dynamic_expression_map.get(&map_key(start_me.real_value())) {
            let collide_staff_line = match g.boxes[start_collide_box].data_object() {
                Some(GraphicalObjectRef::Expression(e)) => Some(g[e].parent_staff_line),
                _ => None,
            };
            // the map doesn't tell staff lines apart
            if collide_staff_line == Some(staff_line) {
                let b = &g.boxes[start_collide_box];
                start_pos_in_staffline.x = b.relative_position().x + g.sheet.rules.wedge_horizontal_margin;
                start_pos_in_staffline.x += b.border_margin_right();
            }
        }
        let music_system = g[staff_line].parent_music_system;
        let system_staff_lines = g[music_system].staff_lines.clone();
        let current_staff_line_index =
            system_staff_lines.iter().position(|&s| s == staff_line).map_or(-1, |i| i as i64);
        let placement = cd.base.placement;
        let mut end_graphical_continuous_dynamic: Option<GraphicalExpressionIx> = None;

        let rules = g.sheet.rules.clone();
        if same_staff_line
            && end_pos_in_staff_line.x - start_pos_in_staffline.x < rules.wedge_min_length
            && !is_soft_accent
        {
            end_pos_in_staff_line.x = start_pos_in_staffline.x + rules.wedge_min_length;
        }

        // the first wedge starts at the given position, the others at the measure begin
        let upper_start_x = start_pos_in_staffline.x;
        let end_first_measure = g[end_staff_line].measures[0];
        let mut lower_start_x = g[end_first_measure].begin_instructions_width - rules.wedge_horizontal_margin - 2.0;
        let upper_end_x: f64;
        let mut lower_end_x: f64 = 0.0;

        let mut inbetween_wedges: Vec<GraphicalExpressionIx> = Vec::new();
        if !same_staff_line {
            upper_end_x = g.boxes[g[staff_line].position_and_shape].size().width;
            lower_end_x = end_pos_in_staff_line.x;
            let mut stafflines_covered: Vec<StaffLineIx> = vec![staff_line, end_staff_line];
            let start_measure =
                Self::continuous_dynamic_payload(g, gcd).start_measure.expect("wedge without StartMeasure");
            let mut next_measure = start_measure;
            let mut iterations = 0;
            let start_sm = g[start_measure].parent_source_measure.expect("measure without parentSourceMeasure");
            let mut source_measure_index = g.sheet.source_measures[start_sm.ix()].measure_list_index;
            while next_measure != end_measure && iterations < 1000 {
                // past the last source measure OSMD looks up `undefined` and finds nothing
                let potential_next_measure = if source_measure_index < g.sheet.source_measures.len() {
                    g.get_graphical_measure_from_source_measure_and_index(
                        SourceMeasureIx::new(source_measure_index),
                        staff_index,
                    )
                } else {
                    None
                };
                if let Some(potential) = potential_next_measure {
                    next_measure = potential;
                    let next_staffline = g[next_measure].parent_staff_line.expect("measure without staff line");
                    if !stafflines_covered.contains(&next_staffline) {
                        stafflines_covered.push(next_staffline);
                        let first_sm = g[g[next_staffline].measures[0]].parent_source_measure;
                        let cd_ix = Self::continuous_dynamic_payload(g, gcd).expression;
                        let new_wedge =
                            GraphicalContinuousDynamicExpression::create(g, cd_ix, next_staffline, first_sm, None);
                        Self::continuous_dynamic_payload(g, new_wedge).is_splitted_part = true;
                        inbetween_wedges.push(new_wedge);
                    }
                }
                source_measure_index += 1;
                iterations += 1;
            }
            let end_sm = g[end_measure].parent_source_measure;
            let cd_ix = Self::continuous_dynamic_payload(g, gcd).expression;
            let end_wedge = GraphicalContinuousDynamicExpression::create(g, cd_ix, end_staff_line, end_sm, None);
            Self::continuous_dynamic_payload(g, end_wedge).is_splitted_part = true;
            Self::continuous_dynamic_payload(g, gcd).is_splitted_part = true;
            end_graphical_continuous_dynamic = Some(end_wedge);
        } else {
            upper_end_x = end_pos_in_staff_line.x;
        }
        if is_soft_accent {
            lower_start_x = end_pos_in_staff_line.x + wedge_padding;
            lower_end_x = lower_start_x + staff_entry_width / 2.0 * size_factor;
        }

        let mut ideal_y: f64 = 0.0;
        let mut end_ideal_y: f64 = 0.0;
        let staff_line_y = g.boxes[g[staff_line].position_and_shape].relative_position().y;
        if placement == PlacementEnum::Below {
            let mut next_staff_line_index: i64 = 0;
            if current_staff_line_index < system_staff_lines.len() as i64 - 1 {
                next_staff_line_index = current_staff_line_index + 1;
            }
            if next_staff_line_index > current_staff_line_index {
                let next_staff_line = system_staff_lines[next_staff_line_index as usize];
                let distance_between_staff_lines = g.boxes[g[next_staff_line].position_and_shape].relative_position().y
                    - staff_line_y
                    - rules.staff_height;
                ideal_y = rules.staff_height + distance_between_staff_lines / 2.0;
            } else {
                ideal_y = rules.wedge_placement_below_y;
            }
            ideal_y -= rules.wedge_opening_length / 2.0;
            if !same_staff_line {
                end_ideal_y = ideal_y;
            }
            let mut max_bottom_line_value_for_expression_length =
                SkyBottomLineCalculator::get_bottom_line_max_in_range(g, staff_line, upper_start_x, upper_end_x);
            if max_bottom_line_value_for_expression_length > ideal_y {
                ideal_y = max_bottom_line_value_for_expression_length;
            }
            // OSMD's crossed-beam special case is never taken (`withinCrossedBeam` is always false)
            if !same_staff_line {
                max_bottom_line_value_for_expression_length = SkyBottomLineCalculator::get_bottom_line_max_in_range(
                    g,
                    end_staff_line,
                    lower_start_x,
                    lower_end_x,
                );
                if max_bottom_line_value_for_expression_length > end_ideal_y {
                    end_ideal_y = max_bottom_line_value_for_expression_length;
                }
                end_ideal_y += rules.wedge_opening_length / 2.0;
                end_ideal_y += rules.wedge_vertical_margin;
            }
            ideal_y += rules.wedge_opening_length / 2.0;
            ideal_y += rules.wedge_vertical_margin;
        } else if placement == PlacementEnum::Above {
            let instrument = g.sheet.staff(parent_staff).parent_instrument;
            if g.sheet.instrument(instrument).staves.len() == 1 {
                ideal_y = rules.wedge_placement_above_y;
            } else {
                let mut previous_staff_line_index: i64 = 0;
                if current_staff_line_index > 0 {
                    previous_staff_line_index = current_staff_line_index - 1;
                }
                let previous_staff_line = system_staff_lines[previous_staff_line_index as usize];
                let distance_between_staff_lines = staff_line_y
                    - g.boxes[g[previous_staff_line].position_and_shape].relative_position().y
                    - rules.staff_height;
                ideal_y = -distance_between_staff_lines / 2.0;
            }
            ideal_y += rules.wedge_opening_length / 2.0;
            if !same_staff_line {
                end_ideal_y = ideal_y;
            }
            let mut min_sky_line_value_for_expression_length =
                SkyBottomLineCalculator::get_sky_line_min_in_range(g, staff_line, upper_start_x, upper_end_x);
            if min_sky_line_value_for_expression_length < ideal_y {
                ideal_y = min_sky_line_value_for_expression_length;
            }
            // crossed-beam special case never taken, as below
            if !same_staff_line {
                min_sky_line_value_for_expression_length =
                    SkyBottomLineCalculator::get_sky_line_min_in_range(g, end_staff_line, lower_start_x, lower_end_x);
                if min_sky_line_value_for_expression_length < end_ideal_y {
                    end_ideal_y = min_sky_line_value_for_expression_length;
                }
                end_ideal_y -= rules.wedge_opening_length / 2.0;
            }
            ideal_y -= rules.wedge_opening_length / 2.0;
            ideal_y -= rules.wedge_vertical_margin;
            if !same_staff_line {
                end_ideal_y -= rules.wedge_vertical_margin;
            }
        }

        GraphicalContinuousDynamicExpression::clean_up(g, gcd);
        type Gcde = GraphicalContinuousDynamicExpression;
        if is_soft_accent {
            Gcde::create_first_half_crescendo_lines(g, gcd, upper_start_x, upper_end_x, ideal_y, None, None);
            Gcde::create_second_half_diminuendo_lines(g, gcd, lower_start_x, lower_end_x, ideal_y, None, None);
            Gcde::calc_psi(g, gcd);
        } else if same_staff_line {
            Gcde::create_lines(g, gcd, upper_start_x, upper_end_x, ideal_y, None, None);
            Gcde::calc_psi(g, gcd);
        } else {
            Gcde::create_first_half_lines(g, gcd, upper_start_x, upper_end_x, ideal_y, None, None, None);
            Gcde::calc_psi(g, gcd);
            for &inbetween_wedge in &inbetween_wedges {
                let inbetween_staffline = g[inbetween_wedge].parent_staff_line;
                let mut between_ideal_y = end_ideal_y;
                if placement == PlacementEnum::Below {
                    // OSMD reads the end staff line's bottom line here
                    let max_bottom_line_value_for_expression_length =
                        SkyBottomLineCalculator::get_bottom_line_max_in_range(
                            g,
                            end_staff_line,
                            lower_start_x,
                            upper_end_x,
                        );
                    if max_bottom_line_value_for_expression_length > between_ideal_y {
                        between_ideal_y = max_bottom_line_value_for_expression_length;
                    }
                    between_ideal_y += rules.wedge_opening_length / 2.0;
                    between_ideal_y += rules.wedge_vertical_margin;
                } else if placement == PlacementEnum::Above {
                    let min_sky_line_value_for_expression_length = SkyBottomLineCalculator::get_sky_line_min_in_range(
                        g,
                        inbetween_staffline,
                        lower_start_x,
                        lower_end_x,
                    );
                    if min_sky_line_value_for_expression_length < end_ideal_y {
                        between_ideal_y = min_sky_line_value_for_expression_length;
                    }
                    between_ideal_y -= rules.wedge_opening_length / 2.0;
                }
                let width = g.boxes[g[inbetween_staffline].position_and_shape].size().width;
                if cd.dynamic_type == Some(ContDynamicEnum::Crescendo) {
                    Gcde::create_second_half_crescendo_lines(
                        g,
                        inbetween_wedge,
                        0.0,
                        width,
                        between_ideal_y,
                        None,
                        None,
                        None,
                    );
                } else {
                    Gcde::create_first_half_diminuendo_lines(
                        g,
                        inbetween_wedge,
                        0.0,
                        width,
                        between_ideal_y,
                        None,
                        None,
                        None,
                    );
                }
                Gcde::calc_psi(g, inbetween_wedge);
            }
            let end_wedge = end_graphical_continuous_dynamic.expect("set above for split wedges");
            Gcde::create_second_half_lines(g, end_wedge, lower_start_x, lower_end_x, end_ideal_y, None, None, None);
            Gcde::calc_psi(g, end_wedge);
        }
        let psi = g[gcd].position_and_shape;
        self.dynamic_expression_map.insert(map_key(end_absolute_timestamp.real_value()), psi);
    }

    /// The position of an instantaneous dynamic (p, mf, ...), then the sky/bottom line update.
    pub fn calculate_graphical_instantaneous_dynamic_expression(
        &mut self,
        g: &mut GraphicalMusicSheet,
        graphical_instantaneous_dynamic: GraphicalExpressionIx,
        start_pos_in_staffline: PointF2D,
        _timestamp: Fraction,
    ) {
        let gid = graphical_instantaneous_dynamic;
        let staff_line = g[gid].parent_staff_line;
        let psi = g[gid].position_and_shape;
        let left = start_pos_in_staffline.x + g.boxes[psi].border_margin_left();
        let right = start_pos_in_staffline.x + g.boxes[psi].border_margin_right();
        let staff_height = g.sheet.rules.staff_height;
        let parent_staff = g[staff_line].parent_staff;
        let instrument_staves = g.sheet.instrument(g.sheet.staff(parent_staff).parent_instrument).staves.clone();
        let system_staff_lines = g[g[staff_line].parent_music_system].staff_lines.clone();
        let index_in_system = system_staff_lines.iter().position(|&s| s == staff_line).map_or(-1, |i| i as i64);
        let staff_line_y = g.boxes[g[staff_line].position_and_shape].relative_position().y;
        let multi_staff = StaffLine::is_part_of_multi_staff_instrument(g, staff_line);
        let mut y_position: f64 = 0.0;
        match GraphicalExpression::placement(g, gid) {
            PlacementEnum::Above => {
                let sky_line_value = SkyBottomLineCalculator::get_sky_line_min_in_range(g, staff_line, left, right);
                if multi_staff && Some(&parent_staff) != instrument_staves.first() {
                    let former = usize::try_from(index_in_system - 1).ok().and_then(|i| system_staff_lines.get(i));
                    // undefined when a staff is invisible (e.g. piano)
                    if let Some(&former_staff_line) = former {
                        let difference = staff_line_y
                            - g.boxes[g[former_staff_line].position_and_shape].relative_position().y
                            - staff_height;
                        if sky_line_value > -difference / 2.0 {
                            y_position = -difference / 2.0;
                        } else {
                            y_position = sky_line_value - g.boxes[psi].border_margin_bottom();
                        }
                    }
                } else {
                    y_position = sky_line_value - g.boxes[psi].border_margin_bottom();
                }
                g.boxes[psi].set_relative_position(PointF2D::new(start_pos_in_staffline.x, y_position));
            }
            PlacementEnum::Below => {
                let bottom_line_value =
                    SkyBottomLineCalculator::get_bottom_line_max_in_range(g, staff_line, left, right);
                let last_staff = instrument_staves.last().copied();
                if multi_staff && Some(parent_staff) != last_staff {
                    let next = usize::try_from(index_in_system + 1).ok().and_then(|i| system_staff_lines.get(i));
                    if let Some(&next_staff_line) = next {
                        let difference = g.boxes[g[next_staff_line].position_and_shape].relative_position().y
                            - staff_line_y
                            - staff_height;
                        let border = g.boxes[psi].border_margin_bottom();
                        if bottom_line_value + border < staff_height + difference / 2.0 {
                            y_position = staff_height + difference / 2.0;
                        } else {
                            y_position = bottom_line_value - g.boxes[psi].border_margin_top();
                        }
                    }
                } else {
                    y_position = bottom_line_value - g.boxes[psi].border_margin_top();
                }
                g.boxes[psi].set_relative_position(PointF2D::new(start_pos_in_staffline.x, y_position));
            }
            _ => {}
        }
        throw(GraphicalExpression::update_sky_bottom_line(g, gid));
    }

    /// Empty in OSMD.
    pub fn calc_graphical_repetition_endings_recursively(
        &mut self,
        _g: &mut GraphicalMusicSheet,
        _repetition: RepetitionIx,
    ) {
    }

    /// Empty in OSMD.
    #[allow(clippy::too_many_arguments)]
    pub fn layout_single_repetition_ending(
        &mut self,
        _g: &mut GraphicalMusicSheet,
        _start: GraphicalMeasureIx,
        _end: GraphicalMeasureIx,
        _number_text: &str,
        _offset: f64,
        _left_open: bool,
        _right_open: bool,
    ) {
    }

    /// A text label placed above or below a staff line clear of the sky/bottom line, which it then
    /// updates. `relative` is changed in place, as in OSMD.
    #[allow(clippy::too_many_arguments)]
    pub fn calculate_label(
        &mut self,
        g: &mut GraphicalMusicSheet,
        staff_line: StaffLineIx,
        relative: &mut PointF2D,
        combined_string: &str,
        style: FontStyles,
        placement: PlacementEnum,
        font_height: f64,
        text_alignment: TextAlignmentEnum,
        y_padding: f64,
    ) -> GraphicalLabelIx {
        let mut label = Label::new(combined_string, text_alignment, None, true);
        label.font_style = Some(style);
        label.font_height = Some(font_height);
        let staff_line_box = g[staff_line].position_and_shape;
        let alignment = label.text_alignment;
        let graph_label = GraphicalLabel::create(g, label, font_height, alignment, Some(staff_line_box));
        let margin_factor = 1.1;
        if placement == PlacementEnum::Below {
            g[graph_label].label.text_alignment = TextAlignmentEnum::LeftTop;
        }
        GraphicalLabel::set_label_position_and_shape_borders(g, graph_label);
        let lb = g[graph_label].position_and_shape;
        {
            let b = &mut g.boxes[lb];
            b.set_border_margin_bottom(b.border_margin_bottom() * margin_factor);
            b.set_border_margin_top(b.border_margin_top() * margin_factor);
            b.set_border_margin_left(b.border_margin_left() * margin_factor);
            b.set_border_margin_right(b.border_margin_right() * margin_factor);
        }
        let mut left = relative.x + g.boxes[lb].border_margin_left();
        let mut right = relative.x + g.boxes[lb].border_margin_right();
        let staff_line_width = g.boxes[staff_line_box].size().width;
        if right > staff_line_width {
            right = staff_line_width - g.sheet.rules.measure_right_margin;
            left = right - g.boxes[lb].margin_size().width;
            relative.x = left - g.boxes[lb].border_margin_left();
        }
        let staff_line_margin_left = g.boxes[staff_line_box].border_margin_left();
        if left < staff_line_margin_left {
            let right_shift =
                staff_line_margin_left - left + g.sheet.rules.label_x_offset_for_staffline_left_overflow_check;
            left += right_shift;
            right += right_shift;
            relative.x += right_shift;
        }
        let drawing_height = if placement == PlacementEnum::Below {
            SkyBottomLineCalculator::get_bottom_line_max_in_range(g, staff_line, left, right) + y_padding
        } else {
            SkyBottomLineCalculator::get_sky_line_min_in_range(g, staff_line, left, right) - y_padding
        };
        g.boxes[lb].set_relative_position(PointF2D::new(relative.x, drawing_height));
        if placement == PlacementEnum::Below {
            let value = g.boxes[lb].border_margin_bottom() + drawing_height;
            throw(SkyBottomLineCalculator::update_bottom_line_in_range(g, staff_line, left, right, value));
        } else {
            let value = g.boxes[lb].border_margin_top() + drawing_height;
            throw(SkyBottomLineCalculator::update_sky_line_in_range(g, staff_line, left, right, value));
        }
        graph_label
    }

    /// Labels of a multi tempo expression, always on the first visible staff line.
    pub fn calculate_tempo_expressions_for_multi_tempo_expression(
        &mut self,
        g: &mut GraphicalMusicSheet,
        source_measure: SourceMeasureIx,
        multi_tempo_expression: MultiTempoExpressionIx,
        measure_index: usize,
    ) {
        let mte = g.sheet.multi_tempo_expression(multi_tempo_expression).clone();
        let absolute_timestamp =
            Fraction::plus(g.sheet.source_measures[source_measure.ix()].absolute_timestamp, mte.timestamp);
        let measures = g.measure_list[measure_index].clone();
        if mte.continuous_tempo.is_none() && mte.instantaneous_tempo.is_none() {
            return;
        }
        if g.sheet.rules.min_measure_to_draw_index > 0.0 {
            return; // the tempo is assumed to be in measure 1, which is not drawn
        }
        let Some(Some(m0)) = measures.first().copied() else {
            return;
        };
        let mut staff_line = g[m0].parent_staff_line;
        let mut first_visible_measure_x = g.boxes[g[m0].position_and_shape].relative_position().x;
        let mut vertical_index = 0;
        for (j, m) in measures.iter().enumerate() {
            let m = m.expect("calculateTempoExpressionsForMultiTempoExpression: measure undefined");
            let Some(sl) = g[m].parent_staff_line else { continue };
            if g[sl].measures.is_empty() {
                continue;
            }
            staff_line = Some(sl);
            first_visible_measure_x = g.boxes[g[m].position_and_shape].relative_position().x;
            vertical_index = j;
            break;
        }
        let staff_line = staff_line.expect("tempo expression without staff line");
        let multi_staff = StaffLine::is_part_of_multi_staff_instrument(g, staff_line);
        let mut relative = self.get_relative_position_in_staff_line_from_timestamp(
            g,
            absolute_timestamp,
            vertical_index,
            staff_line,
            multi_staff,
            first_visible_measure_x,
            false,
        );

        if let Some(AbstractTempoExpressionRef::Instantaneous(it)) = mte.expressions.first().map(|e| e.expression) {
            g.sheet.instantaneous_tempo_expression_mut(it).base.base.placement = PlacementEnum::Above;
            let first_measure = g[staff_line].measures[0];
            if let Some(&first_se) = g[first_measure].staff_entries.first()
                && (relative.x - g.boxes[g[first_se].position_and_shape].relative_position().x).abs() == 0.0
                && self.music_systems.first() == Some(&g[staff_line].parent_music_system)
            {
                if g[first_measure].first_instruction_staff_entry.is_some() {
                    // `GraphicalInstructions` is never filled: `.last()` is undefined and OSMD throws
                    panic!("MusicSheetCalculator: FirstInstructionStaffEntry without graphical instructions");
                }
                if g.sheet.rules.compact_mode {
                    relative.x = g.boxes[g[staff_line].position_and_shape].relative_position().x
                        + g.boxes[g[first_measure].position_and_shape].relative_position().x;
                }
            }
        }

        let font_style = mte.get_fontstyle_of_first_entry();
        for entry in &mte.expressions {
            let mut text_alignment = g.sheet.rules.tempo_expression_text_alignment;
            if g.sheet.rules.compact_mode {
                text_alignment = TextAlignmentEnum::LeftBottom;
            }
            // `new Label(undefined)` would throw in setLabelPositionAndShapeBorders
            let text = entry.label.clone().expect("tempo expression entry without label");
            let base = entry.expression.base(&g.sheet).base.clone();
            let (height, spacing) = (g.sheet.rules.unknown_text_height, g.sheet.rules.tempo_y_spacing);
            let graph_label = self.calculate_label(
                g,
                staff_line,
                &mut relative,
                &text,
                font_style,
                base.placement,
                height,
                text_alignment,
                spacing,
            );
            if let Some(color) = base.color_xml
                && !color.is_empty()
                && g.sheet.rules.expressions_use_xml_color
            {
                g[graph_label].color_xml = Some(color);
            }
            // OSMD's "already added?" loops only `continue` themselves: no effect
            match entry.expression {
                AbstractTempoExpressionRef::Instantaneous(it) => {
                    GraphicalInstantaneousTempoExpression::create(g, entry.expression, graph_label);
                    if g.sheet.rules.metronome_marks_drawn
                        && g.sheet.instantaneous_tempo_expression(it).tempo_type == Some(TempoType::MetronomeMark)
                    {
                        self.create_metronome_mark(g, it);
                        continue;
                    }
                }
                AbstractTempoExpressionRef::Continuous(_) => {
                    let e = GraphicalInstantaneousTempoExpression::create(g, entry.expression, graph_label);
                    // the constructor already appended it: OSMD lists it twice
                    g[staff_line].abstract_expressions.push(e);
                }
            }
        }
    }

    pub fn create_metronome_mark(
        &mut self,
        _g: &mut GraphicalMusicSheet,
        _metronome_expression: InstantaneousTempoExpressionIx,
    ) {
        // PHASE B: VexFlowMusicSheetCalculator.createMetronomeMark (VF.StaveTempo on the measure's stave)
    }

    pub fn graphical_measure_created_calculations(
        &mut self,
        _g: &mut GraphicalMusicSheet,
        _measure: GraphicalMeasureIx,
    ) {
        // PHASE B: VexFlowMusicSheetCalculator.graphicalMeasureCreatedCalculations
        // (VexFlowMeasure.graphicalMeasureCreatedCalculations: VF notes, beams, tuplets per voice)
    }

    /// Detaches all measures from the previous layout's pages, systems and staff lines.
    pub fn clear_systems_and_measures(&mut self, g: &mut GraphicalMusicSheet) {
        for page in g.music_pages.clone() {
            for music_system in g[page].music_systems.clone() {
                for staff_line in g[music_system].staff_lines.clone() {
                    if !g.sheet.staff(g[staff_line].parent_staff).visible {
                        g[staff_line].measures.clear();
                    }
                    for graphical_measure in g[staff_line].measures.clone() {
                        let measure_box = g[graphical_measure].position_and_shape;
                        if let Some(first) = g[graphical_measure].first_instruction_staff_entry {
                            let first_box = g[first].position_and_shape;
                            let mut children = g.boxes[measure_box].child_elements().to_vec();
                            if let Some(index) = children.iter().position(|&c| c == first_box) {
                                children.remove(index);
                            }
                            g.boxes[measure_box].set_child_elements(children);
                            g[graphical_measure].first_instruction_staff_entry = None;
                            g[graphical_measure].begin_instructions_width = 0.0;
                        }
                        if let Some(last) = g[graphical_measure].last_instruction_staff_entry {
                            let last_box = g[last].position_and_shape;
                            let mut children = g.boxes[measure_box].child_elements().to_vec();
                            if let Some(index) = children.iter().position(|&c| c == last_box) {
                                children.remove(index);
                            }
                            g.boxes[measure_box].set_child_elements(children);
                            g[graphical_measure].last_instruction_staff_entry = None;
                            g[graphical_measure].end_instructions_width = 0.0;
                        }
                    }
                    g[staff_line].measures = Vec::new();
                    let sl_box = g[staff_line].position_and_shape;
                    g.boxes[sl_box].set_child_elements(Vec::new());
                }
                g[music_system].staff_lines.clear();
                let sys_box = g[music_system].position_and_shape;
                g.boxes[sys_box].set_child_elements(Vec::new());
            }
            g[page].music_systems = Vec::new();
            let page_box = g[page].position_and_shape;
            g.boxes[page_box].set_child_elements(Vec::new());
        }
        g.music_pages = Vec::new();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::musical_score::graphical::graphical_measure::{GraphicalMeasure, MeasureKind};
    use crate::musical_score::graphical::graphical_music_page::GraphicalMusicPage;
    use crate::musical_score::graphical::graphical_music_sheet::test_support::*;

    fn score(measures: &str) -> String {
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<score-partwise version="3.1"><part-list><score-part id="P1"><part-name>P</part-name></score-part></part-list>
<part id="P1">{measures}</part></score-partwise>"#
        )
    }

    fn whole_note_measures(n: usize) -> String {
        let mut s = String::new();
        for i in 1..=n {
            let attributes = if i == 1 {
                "<attributes><divisions>1</divisions><time><beats>4</beats><beat-type>4</beat-type></time>\
                 <clef><sign>G</sign><line>2</line></clef></attributes>"
            } else {
                ""
            };
            s += &format!(
                "<measure number=\"{i}\">{attributes}<note><pitch><step>C</step><octave>5</octave></pitch>\
                 <duration>4</duration><type>whole</type></note></measure>"
            );
        }
        s
    }

    struct Laid {
        g: GraphicalMusicSheet,
        system: MusicSystemIx,
        staff_line: StaffLineIx,
        measures: Vec<GraphicalMeasureIx>,
    }

    /// One page, one system, one staff line, 10 units per measure; sky line at -1, bottom line at 5.
    fn laid_out(xml: &str) -> Laid {
        let mut g = graphical_sheet_from_musicxml(xml);
        let staff = g.sheet.staves[0];
        let page = GraphicalMusicPage::create(&mut g);
        g.music_pages.push(page);
        let system = MusicSystem::create(&mut g, 0);
        g[system].parent = Some(page);
        g[page].music_systems.push(system);
        let (page_bb, system_bb) = (g[page].position_and_shape, g[system].position_and_shape);
        g.boxes.set_parent(system_bb, page_bb);
        let staff_line = StaffLine::create(&mut g, system, staff);
        g[system].staff_lines.push(staff_line);
        let n = g.sheet.source_measures.len();
        let sl_bb = g[staff_line].position_and_shape;
        g.boxes[sl_bb].set_border_right(10.0 * n as f64);
        let mut measures = Vec::new();
        for i in 0..n {
            let m = GraphicalMeasure::create(
                &mut g,
                MeasureKind::Normal,
                Some(staff),
                Some(SourceMeasureIx::new(i)),
                Some(staff_line),
            );
            let m_bb = g[m].position_and_shape;
            g.boxes[m_bb].set_relative_position(PointF2D::new(10.0 * i as f64, 0.0));
            g.boxes[m_bb].set_border_right(10.0);
            g[staff_line].measures.push(m);
            g[system].graphical_measures.push(vec![m]);
            measures.push(m);
        }
        let len = (10.0 * n as f64 * g.sheet.rules.sampling_unit) as usize;
        g[staff_line].sky_bottom_line.sky_line = Some(vec![-1.0; len]);
        g[staff_line].sky_bottom_line.bottom_line = Some(vec![5.0; len]);
        g.transform_relative_to_absolute_position();
        Laid { g, system, staff_line, measures }
    }

    fn label_texts(g: &GraphicalMusicSheet, system: MusicSystemIx) -> Vec<String> {
        g[system].measure_number_labels.iter().map(|&l| g[l].label.text.clone()).collect()
    }

    #[test]
    fn map_key_is_same_value_zero() {
        assert_eq!(map_key(0.0), map_key(-0.0));
        assert_eq!(map_key(f64::NAN), map_key(-f64::NAN));
        assert_ne!(map_key(0.5), map_key(0.25));
    }

    #[test]
    fn measure_numbers_follow_the_label_offset() {
        let mut l = laid_out(&score(&whole_note_measures(5)));
        l.g.sheet.rules.render_measure_numbers_only_at_system_start = false;
        l.g.sheet.rules.measure_number_label_offset = 2.0;
        l.g.sheet.rules.measure_number_label_x_offset = 0.0;
        let mut calc = MusicSheetCalculator::new();
        calc.calculate_measure_number_placement(&mut l.g, l.system);
        // measure 1 starts the system (no label), then every second number
        assert_eq!(label_texts(&l.g, l.system), vec!["3", "5"]);
        let label = l.g[l.system].measure_number_labels[0];
        let b = &l.g.boxes[l.g[label].position_and_shape];
        assert_eq!(b.parent(), Some(l.g[l.system].position_and_shape));
        let h = l.g.sheet.rules.measure_number_label_height;
        assert!((b.relative_position().x - (20.0 + h * 0.1)).abs() < 1e-12);
        assert_eq!(b.relative_position().y, -1.0);

        calc.calculate_measure_number_skyline(&mut l.g, l.system);
        let b = &l.g.boxes[l.g[label].position_and_shape];
        let top = b.relative_position().y + b.border_margin_top();
        let x = b.relative_position().x + 0.5;
        let sky = SkyBottomLineCalculator::get_sky_line_min_in_range(&l.g, l.staff_line, x, x + 0.5);
        assert!((sky - top).abs() < 1e-12, "{sky} {top}");
    }

    #[test]
    fn measure_numbers_only_at_system_start() {
        let mut l = laid_out(&score(&whole_note_measures(4)));
        l.g.sheet.rules.render_measure_numbers_only_at_system_start = true;
        l.g.sheet.rules.measure_number_label_offset = 1.0;
        let mut calc = MusicSheetCalculator::new();
        calc.calculate_measure_number_placement(&mut l.g, l.system);
        // i > 1 stops the loop: only the second measure gets a label
        assert_eq!(label_texts(&l.g, l.system), vec!["2"]);
    }

    #[test]
    fn label_above_avoids_and_updates_the_skyline() {
        let mut l = laid_out(&score(&whole_note_measures(4)));
        let mut calc = MusicSheetCalculator::new();
        let mut relative = PointF2D::new(5.0, 0.0);
        let label = calc.calculate_label(
            &mut l.g,
            l.staff_line,
            &mut relative,
            "abcd",
            FontStyles::Regular,
            PlacementEnum::Above,
            2.0,
            TextAlignmentEnum::CenterBottom,
            0.0,
        );
        let b = &l.g.boxes[l.g[label].position_and_shape];
        // width 4, height 2, margins 0.2 scaled by 1.1
        assert!((b.border_margin_left() - -2.42).abs() < 1e-12);
        assert!((b.border_margin_top() - -2.42).abs() < 1e-12);
        assert_eq!(b.relative_position(), PointF2D::new(5.0, -1.0));
        let sky = SkyBottomLineCalculator::get_sky_line_min_in_range(&l.g, l.staff_line, 3.0, 7.0);
        assert!((sky - -3.42).abs() < 1e-12, "{sky}");
        assert_eq!(relative, PointF2D::new(5.0, 0.0));

        // overflowing the staff line's right end moves the label (and `relative`) left
        let mut relative = PointF2D::new(39.0, 0.0);
        let label = calc.calculate_label(
            &mut l.g,
            l.staff_line,
            &mut relative,
            "abcd",
            FontStyles::Regular,
            PlacementEnum::Below,
            2.0,
            TextAlignmentEnum::CenterBottom,
            0.5,
        );
        assert_eq!(l.g[label].label.text_alignment, TextAlignmentEnum::LeftTop);
        let b = &l.g.boxes[l.g[label].position_and_shape];
        let right = 40.0 - l.g.sheet.rules.measure_right_margin;
        let left = right - b.margin_size().width;
        assert!((relative.x - (left - b.border_margin_left())).abs() < 1e-12);
        assert_eq!(b.relative_position().y, 5.5);
    }

    #[test]
    fn x_layout_sets_min_widths_and_fixed_width() {
        let mut l = laid_out(&score(&whole_note_measures(3)));
        l.g.measure_list = l.measures.iter().map(|&m| vec![Some(m)]).collect();
        l.g.measure_list.push(vec![None]);
        let mut calc = MusicSheetCalculator::new();
        calc.calculate_x_layout(&mut l.g, 0.0);
        // the VexFlow hooks report 0 until phase B
        assert!(l.measures.iter().all(|&m| l.g[m].minimum_staff_entries_width == 0.0));
        l.g.sheet.rules.fixed_measure_width = true;
        l.g.sheet.rules.fixed_measure_width_fixed_value = Some(7.0);
        calc.calculate_x_layout(&mut l.g, 0.0);
        assert!(l.measures.iter().all(|&m| l.g[m].minimum_staff_entries_width == 7.0));
    }

    #[test]
    fn clear_systems_and_measures_detaches_everything() {
        let mut hb = hand_built_sheet();
        let mut calc = MusicSheetCalculator::new();
        calc.clear_systems_and_measures(&mut hb.g);
        assert!(hb.g.music_pages.is_empty());
        assert!(hb.g[hb.page].music_systems.is_empty());
        assert!(hb.g[hb.system].staff_lines.is_empty());
        assert!(hb.g[hb.staff_line].measures.is_empty());
        let boxes = [
            hb.g[hb.page].position_and_shape,
            hb.g[hb.system].position_and_shape,
            hb.g[hb.staff_line].position_and_shape,
        ];
        for bb in boxes {
            assert!(hb.g.boxes[bb].child_elements().is_empty());
        }
    }

    #[test]
    fn instantaneous_dynamic_sits_on_the_sky_or_bottom_line() {
        use crate::musical_score::graphical::graphical_instantaneous_dynamic_expression::GraphicalInstantaneousDynamicExpression;
        use crate::musical_score::voice_data::expressions::InstantaneousDynamicExpression;
        let mut l = laid_out(&score(&whole_note_measures(2)));
        let mut calc = MusicSheetCalculator::new();
        for (placement, text) in [(PlacementEnum::Below, "MF"), (PlacementEnum::Above, "P")] {
            let d = l.g.sheet.push_instantaneous_dynamic_expression(InstantaneousDynamicExpression::new(
                text,
                0.0,
                placement,
                0.0,
                SourceMeasureIx(0),
                MultiExpressionIx(0),
            ));
            let e = GraphicalInstantaneousDynamicExpression::create(&mut l.g, d, l.staff_line, l.measures[0]);
            calc.calculate_graphical_instantaneous_dynamic_expression(
                &mut l.g,
                e,
                PointF2D::new(5.0, 0.0),
                Fraction::of(0.0, 1.0),
            );
            let psi = &l.g.boxes[l.g[e].position_and_shape];
            let (x, y) = (psi.relative_position().x, psi.relative_position().y);
            let (left, right) = (x + psi.border_margin_left(), x + psi.border_margin_right());
            assert_eq!(x, 5.0);
            if placement == PlacementEnum::Below {
                assert_eq!(y, 5.0 - psi.border_margin_top());
                let bottom = SkyBottomLineCalculator::get_bottom_line_max_in_range(&l.g, l.staff_line, left, right);
                assert!((bottom - (y + psi.border_margin_bottom())).abs() < 1e-12);
            } else {
                assert_eq!(y, -1.0 - psi.border_margin_bottom());
                let sky = SkyBottomLineCalculator::get_sky_line_min_in_range(&l.g, l.staff_line, left, right);
                assert!((sky - (y + psi.border_margin_top())).abs() < 1e-12);
            }
        }
    }

    fn triplet_measure(groups: usize, bracket: &str) -> String {
        let mut notes = String::new();
        for _ in 0..groups {
            for k in 0..3 {
                let notation = match k {
                    0 => format!("<notations><tuplet type=\"start\" bracket=\"{bracket}\"/></notations>"),
                    2 => "<notations><tuplet type=\"stop\"/></notations>".to_string(),
                    _ => String::new(),
                };
                // unbeamed tuplets are always bracketed
                let beam = ["begin", "continue", "end"][k];
                notes += &format!(
                    "<note><pitch><step>C</step><octave>5</octave></pitch><duration>1</duration><type>eighth</type>\
                     <time-modification><actual-notes>3</actual-notes><normal-notes>2</normal-notes></time-modification>\
                     <beam number=\"1\">{beam}</beam>{notation}</note>"
                );
            }
        }
        format!(
            "<measure number=\"1\"><attributes><divisions>3</divisions><time><beats>{groups}</beats>\
             <beat-type>4</beat-type></time><clef><sign>G</sign><line>2</line></clef></attributes>{notes}</measure>"
        )
    }

    fn rendered_numbers(g: &GraphicalMusicSheet) -> Vec<bool> {
        g.sheet.tuplets.iter().map(|t| t.render_tuplet_number).collect()
    }

    #[test]
    fn tuplet_numbers_limit_consecutive_repetitions() {
        let mut g = graphical_sheet_from_musicxml(&score(&triplet_measure(4, "no")));
        let r = &mut g.sheet.rules;
        r.tuplet_number_limit_consecutive_repetitions = true;
        r.tuplet_number_max_consecutive_repetitions = 2.0;
        r.tuplets_bracketed_use_xml_value = false;
        r.tuplets_bracketed = false;
        r.triplets_bracketed = false;
        r.tuplet_number_always_disable_after_first_max = true;
        assert_eq!(g.sheet.tuplets.len(), 4);
        let mut calc = MusicSheetCalculator::new();
        calc.calculate_tuplet_numbers(&mut g);
        assert_eq!(rendered_numbers(&g), vec![true, true, false, false]);

        // bracketed tuplets are never touched
        let mut g = graphical_sheet_from_musicxml(&score(&triplet_measure(4, "yes")));
        let r = &mut g.sheet.rules;
        r.tuplet_number_limit_consecutive_repetitions = true;
        r.tuplet_number_max_consecutive_repetitions = 1.0;
        r.tuplets_bracketed_use_xml_value = true;
        for t in &mut g.sheet.tuplets {
            t.render_tuplet_number = false;
        }
        calc.calculate_tuplet_numbers(&mut g);
        assert_eq!(rendered_numbers(&g), vec![false; 4]);
    }
}
