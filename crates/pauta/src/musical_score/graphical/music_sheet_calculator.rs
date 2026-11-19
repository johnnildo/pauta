//! Port of `src/MusicalScore/Graphical/MusicSheetCalculator.ts` (OSMD 1.9.7).
//!
//! OSMD subclasses it as `VexFlowMusicSheetCalculator` (`VexFlow/VexFlowMusicSheetCalculator.ts`);
//! here it is one concrete type: the VexFlow overrides replace the base methods in place, with
//! the base bodies where VexFlow keeps them. `throw new Error("abstract, not implemented")` of
//! methods VexFlow does not override becomes an empty method. The VexFlow constructor's font
//! stack choice has no effect in VexFlow 1.x and is left out. The graphical sheet the calculator holds in OSMD is an
//! argument; `rules` are `g.sheet.rules`. The static `symbolFactory` is the module
//! `vex_flow::vex_flow_graphical_symbol_factory`, the static `TextMeasurer` is
//! `GraphicalMusicSheet::text_measurer`; `transposeCalculator` is the `transpose_calculator`
//! field (unset by default); `stafflineNoteCalculator` is `GraphicalMusicSheet::staffline_note_calculator`.
//!
//! OSMD exceptions nothing catches (`updateInRange` on an inverted range) panic here.

use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;

use pauta_engrave::formatter::Formatter;
use pauta_engrave::stavetie::{StaveTie, TieNotes};

use crate::common::data_objects::{Fraction, PointF2D};
use crate::common::enums::{FontStyles, TextAlignmentEnum};
use crate::common::js::{js_max, js_min};
use crate::musical_score::graphical::abstract_graphical_expression::{GraphicalExpression, GraphicalExpressionKind};
use crate::musical_score::graphical::accidental_calculator::AccidentalCalculator;
use crate::musical_score::graphical::graphical_continuous_dynamic_expression::GraphicalContinuousDynamicExpression;
use crate::musical_score::graphical::graphical_instantaneous_tempo_expression::GraphicalInstantaneousTempoExpression;
use crate::musical_score::graphical::graphical_label::GraphicalLabel;
use crate::musical_score::graphical::graphical_measure::GraphicalMeasure;
use crate::musical_score::graphical::graphical_music_sheet::GraphicalMusicSheet;
use crate::musical_score::graphical::graphical_object::GraphicalObjectRef;
use crate::musical_score::graphical::graphical_staff_entry::GraphicalStaffEntry;
use crate::musical_score::graphical::graphical_tie::GraphicalTie;
use crate::musical_score::graphical::graphical_unknown_expression::GraphicalUnknownExpression;
use crate::musical_score::graphical::graphical_voice_entry::GraphicalVoiceEntry;
use crate::musical_score::graphical::ix::*;
use crate::musical_score::graphical::music_system::MusicSystem;
use crate::musical_score::graphical::music_system_builder::MusicSystemBuilder;
use crate::musical_score::graphical::octave_shift_params::OctaveShiftParams;
use crate::musical_score::graphical::sky_bottom_line_calculator::SkyBottomLineCalculator;
use crate::musical_score::graphical::staff_line::StaffLine;
use crate::musical_score::graphical::vex_flow::vexflow_staffline_note_calculator::VexflowStafflineNoteCalculator;
use crate::musical_score::interfaces::ITransposeCalculator;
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
    /// OSMD's static `MusicSheetCalculator.transposeCalculator`: unset unless a transpose plugin
    /// is installed (`osmd.TransposeCalculator`).
    pub transpose_calculator: Option<Rc<dyn ITransposeCalculator>>,
    /// `dashSpace`: space for a lyrics dash, set once.
    pub dash_space: Option<f64>,
    pub beams_need_update: bool,
}

/// A lyric entry or chord symbol whose width can elongate a measure.
#[derive(Clone, Copy, Debug, PartialEq)]
enum ElongationContainer {
    Lyric(GraphicalLyricEntryIx),
    Chord(GraphicalChordSymbolContainerIx),
}

/// The fields of `calculateElongationFactor`'s `lastEntryDict` entries that are read.
#[derive(Clone, Copy, Debug)]
struct ElongationEntryInfo {
    cumulative_overlap: f64,
    label_width: f64,
    x_position: f64,
    /// `false` for chord symbols.
    source_note_duration: Option<Fraction>,
}

fn is_center_aligned(alignment: TextAlignmentEnum) -> bool {
    matches!(
        alignment,
        TextAlignmentEnum::CenterBottom | TextAlignmentEnum::CenterCenter | TextAlignmentEnum::CenterTop
    )
}

fn is_left(alignment: TextAlignmentEnum) -> bool {
    matches!(alignment, TextAlignmentEnum::LeftBottom | TextAlignmentEnum::LeftCenter | TextAlignmentEnum::LeftTop)
}

const UNIT_IN_PIXELS: f64 = crate::musical_score::graphical::vex_flow::vex_flow_converter::UNIT_IN_PIXELS;

/// The measure of a graphical note (`note.parentVoiceEntry.parentStaffEntry.parentMeasure`).
fn measure_of_note(g: &GraphicalMusicSheet, note: GraphicalNoteIx) -> GraphicalMeasureIx {
    let gve = g[note].parent_voice_entry;
    let gse = g[gve].parent_staff_entry.expect("voice entry without parentStaffEntry");
    g[gse].parent_measure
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

    /// The minimum staff entries width stretched so lyrics and chord symbols fit.
    pub fn calculate_measure_width_from_staff_entries(
        &mut self,
        g: &mut GraphicalMusicSheet,
        measures_vertical: &[Option<GraphicalMeasureIx>],
        old_minimum_staff_entries_width: f64,
    ) -> f64 {
        let mut elongation_factor_for_measure_width = 1.0;
        for &measure in measures_vertical {
            let Some(measure) = measure else { continue };
            if g[measure].staff_entries.is_empty() || !GraphicalMeasure::is_visible(g, measure) {
                continue;
            }
            let staff_entries = g[measure].staff_entries.clone();
            let measure_number = g[measure].measure_number;
            elongation_factor_for_measure_width = self.calculate_elongation_factor_from_staff_entries(
                g,
                &staff_entries,
                old_minimum_staff_entries_width,
                elongation_factor_for_measure_width,
                measure_number,
            );
        }
        elongation_factor_for_measure_width =
            js_min(elongation_factor_for_measure_width, g.sheet.rules.maximum_lyrics_elongation_factor);
        old_minimum_staff_entries_width * elongation_factor_for_measure_width
    }

    pub fn calculate_elongation_factor_from_staff_entries(
        &mut self,
        g: &GraphicalMusicSheet,
        staff_entries: &[GraphicalStaffEntryIx],
        old_minimum_staff_entries_width: f64,
        elongation_factor_for_measure_width: f64,
        measure_number: i64,
    ) -> f64 {
        let mut new_elongation_factor_for_measure_width = elongation_factor_for_measure_width;
        let mut last_lyric_entry_dict: HashMap<usize, ElongationEntryInfo> = HashMap::new();
        let mut last_chord_entry_dict: HashMap<usize, ElongationEntryInfo> = HashMap::new();
        for &staff_entry in staff_entries {
            let rules = &g.sheet.rules;
            if !g[staff_entry].lyrics_entries.is_empty() && rules.render_lyrics {
                let containers: Vec<ElongationContainer> =
                    g[staff_entry].lyrics_entries.iter().map(|&l| ElongationContainer::Lyric(l)).collect();
                new_elongation_factor_for_measure_width = self.calculate_elongation_factor(
                    g,
                    &containers,
                    staff_entry,
                    &mut last_lyric_entry_dict,
                    old_minimum_staff_entries_width,
                    new_elongation_factor_for_measure_width,
                    measure_number,
                    rules.horizontal_between_lyrics_distance,
                    rules.lyric_overlap_allowed_into_next_measure,
                );
            }
            if !g[staff_entry].graphical_chord_containers.is_empty() && rules.render_chord_symbols {
                let containers: Vec<ElongationContainer> =
                    g[staff_entry].graphical_chord_containers.iter().map(|&c| ElongationContainer::Chord(c)).collect();
                new_elongation_factor_for_measure_width = self.calculate_elongation_factor(
                    g,
                    &containers,
                    staff_entry,
                    &mut last_chord_entry_dict,
                    old_minimum_staff_entries_width,
                    new_elongation_factor_for_measure_width,
                    measure_number,
                    rules.chord_symbol_x_spacing,
                    rules.chord_overlap_allowed_into_next_measure,
                );
            }
        }
        new_elongation_factor_for_measure_width
    }

    /// How much the measure must be stretched for the labels of `containers`; undefined numbers
    /// of the JS are NaN here (they propagate the same way through `Math.max`).
    #[allow(clippy::too_many_arguments)]
    fn calculate_elongation_factor(
        &mut self,
        g: &GraphicalMusicSheet,
        containers: &[ElongationContainer],
        staff_entry: GraphicalStaffEntryIx,
        last_entry_dict: &mut HashMap<usize, ElongationEntryInfo>,
        old_minimum_staff_entries_width: f64,
        elongation_factor_for_measure_width: f64,
        _measure_number: i64,
        old_min_spacing: f64,
        next_measure_overlap: f64,
    ) -> f64 {
        let mut new_elongation_factor_for_measure_width = elongation_factor_for_measure_width;
        for (current_container_index, &container) in containers.iter().enumerate() {
            let label = match container {
                ElongationContainer::Lyric(l) => g[l].graphical_label,
                ElongationContainer::Chord(c) => g[c].graphical_label,
            };
            let alignment = g[label].label.text_alignment;
            let mut min_spacing = old_min_spacing;
            let mut overlap_allowed_into_next_measure = next_measure_overlap;

            if let ElongationContainer::Lyric(l) = container
                && let Some(word) = g[l].graphical_lyric_word
            {
                let entry = g.sheet.lyrics_entry(g[l].lyrics_entry);
                if entry.syllable_index().is_some_and(|i| i > 0) {
                    min_spacing = g.sheet.rules.between_syllable_minimum_distance;
                    if is_center_aligned(alignment) {
                        min_spacing += 1.0;
                    }
                }
                let syllables = &g.sheet.lyrics_word(g[word].lyric_word).syllables;
                if syllables.len() > 1 && entry.syllable_index().is_some_and(|i| i + 1 < syllables.len()) {
                    let dash_space = *self.dash_space.get_or_insert(1.5);
                    overlap_allowed_into_next_measure -= dash_space;
                }
            }

            let b_box = match container {
                ElongationContainer::Lyric(_) => g[label].position_and_shape,
                ElongationContainer::Chord(c) => g[c].position_and_shape,
            };
            let bb = &g.boxes[b_box];
            let label_width = bb.size().width;
            let staff_entry_x_position = g.boxes[g[staff_entry].position_and_shape].relative_position().x;
            let mut x_position = staff_entry_x_position + bb.border_left();
            if let ElongationContainer::Chord(c) = container
                && let Some(parent) = g.boxes[g[c].position_and_shape].parent()
                && let Some(GraphicalObjectRef::Measure(measure)) = g.boxes[parent].data_object()
            {
                // whole measure rests: chord symbols start near the measure start
                x_position = g.sheet.rules.chord_symbol_whole_measure_rest_x_offset
                    + bb.border_margin_left()
                    + g[measure].begin_instructions_width;
            }

            let last = last_entry_dict.get(&current_container_index).copied();
            let mut spacing_needed_to_last_container = f64::NAN;
            let mut current_spacing_to_last_container = f64::NAN;
            if let Some(last) = last {
                current_spacing_to_last_container = x_position - last.x_position;
            }
            let mut current_spacing_to_measure_end = f64::NAN;
            let mut spacing_needed_to_measure_end = f64::NAN;
            let max_x_in_measure = old_minimum_staff_entries_width * elongation_factor_for_measure_width;

            if is_center_aligned(alignment) {
                overlap_allowed_into_next_measure /= 4.0;
                current_spacing_to_measure_end = max_x_in_measure - x_position;
                spacing_needed_to_measure_end = (label_width / 2.0) - overlap_allowed_into_next_measure;
                if let Some(last) = last {
                    spacing_needed_to_last_container = last.label_width / 2.0 + label_width / 2.0 + min_spacing;
                }
            } else if is_left(alignment) {
                current_spacing_to_measure_end = max_x_in_measure - x_position;
                spacing_needed_to_measure_end = label_width - overlap_allowed_into_next_measure;
                if let Some(last) = last {
                    spacing_needed_to_last_container = last.label_width + min_spacing;
                }
            }

            let elongation_factor_needed_for_measure_end =
                spacing_needed_to_measure_end / current_spacing_to_measure_end;
            let mut elongation_factor_needed_for_last_container = 1.0;
            match container {
                ElongationContainer::Lyric(_) => {
                    if let Some(last) = last {
                        let last_note_duration =
                            last.source_note_duration.expect("lyric entry without the note duration");
                        elongation_factor_needed_for_last_container =
                            spacing_needed_to_last_container / current_spacing_to_last_container;
                        if last_note_duration.denominator() > 4.0 {
                            elongation_factor_needed_for_last_container *= 1.1;
                        }
                    }
                }
                ElongationContainer::Chord(_) => {
                    if last.is_some() {
                        elongation_factor_needed_for_last_container =
                            spacing_needed_to_last_container / current_spacing_to_last_container;
                    }
                }
            }
            let elongation_factor_for_measure_width_for_current_container =
                js_max(elongation_factor_needed_for_measure_end, elongation_factor_needed_for_last_container);
            new_elongation_factor_for_measure_width = js_max(
                new_elongation_factor_for_measure_width,
                elongation_factor_for_measure_width_for_current_container,
            );

            // `(a - b) || 0`: NaN and 0 are falsy
            let difference = spacing_needed_to_last_container - current_spacing_to_last_container;
            let mut overlap = js_max(if difference.is_nan() { 0.0 } else { difference }, 0.0);
            if let Some(last) = last {
                overlap += last.cumulative_overlap;
            }
            let source_note_duration = match container {
                ElongationContainer::Lyric(l) => {
                    let voice_entry = g.sheet.lyrics_entry(g[l].lyrics_entry).parent;
                    let first_note = g.sheet.voice_entry(voice_entry).notes[0];
                    Some(g.sheet.note(first_note).length)
                }
                ElongationContainer::Chord(_) => None,
            };
            last_entry_dict.insert(
                current_container_index,
                ElongationEntryInfo { cumulative_overlap: overlap, label_width, x_position, source_note_duration },
            );
        }
        new_elongation_factor_for_measure_width
    }

    /// Formats every source measure's voices and sets the staff entry positions.
    pub fn format_measures(&mut self, g: &mut GraphicalMusicSheet) {
        for i in 0..g.measure_list.len() {
            let vertical_measure_list = g.measure_list[i].clone();
            if vertical_measure_list.first().copied().flatten().is_none() {
                continue;
            }
            let first_visible_measure = vertical_measure_list
                .iter()
                .flatten()
                .copied()
                .find(|&m| GraphicalMeasure::is_visible(g, m))
                .expect("formatMeasures: no visible measure (undefined.format())");
            // the first visible measure's format function formats all measures of the slice
            GraphicalMeasure::format(g, first_visible_measure);
            for measure in vertical_measure_list {
                let measure = measure.expect("formatMeasures: undefined measure");
                for staff_entry in g[measure].staff_entries.clone() {
                    GraphicalStaffEntry::calculate_x_position(g, staff_entry);
                }
                // `if (true || this.beamsNeedUpdate)`
                GraphicalMeasure::finalize_beams(g, measure);
            }
        }
        self.beams_need_update = false;
    }

    /// The x layout of the staff entries of one source measure: joins the voices of all
    /// visible measures in one formatter, sets every measure's minimum staff entries width and
    /// format function, formats the first; returns the minimum width.
    pub fn calculate_measure_x_layout(
        &mut self,
        g: &mut GraphicalMusicSheet,
        measures: &[Option<GraphicalMeasureIx>],
    ) -> f64 {
        use crate::musical_score::graphical::graphical_measure::FormatVoices;
        use crate::musical_score::graphical::system_lines_enum::SystemLinesEnum;
        use crate::open_sheet_music_display::osmd_options::AlignRestOption;

        // invisible parts must not affect the layout (#1444)
        let measures: Vec<GraphicalMeasureIx> =
            measures.iter().flatten().copied().filter(|&m| GraphicalMeasure::is_visible(g, m)).collect();
        if measures.is_empty() {
            return 0.0;
        }

        let mut all_voices = Vec::new();
        // `softmaxFactor` only applies from VexFlow 3
        let formatter = Rc::new(std::cell::RefCell::new(Formatter::new()));
        let mut max_staff_entries = g[measures[0]].staff_entries.len() as f64;
        let mut max_staff_entries_plus_accidentals = 1.0;
        for &measure in &measures {
            let mut measure_accidentals = 0.0;
            for staff_entry in g[measure].staff_entries.clone() {
                measure_accidentals += GraphicalStaffEntry::set_max_accidentals(g, staff_entry);
            }
            let source_measure = g[measure].parent_source_measure.expect("measure without parentSourceMeasure");
            if g.sheet.source_measures[source_measure.ix()].implicit_measure {
                let n = g[measure].staff_entries.len() as f64;
                max_staff_entries = js_max(n, max_staff_entries);
                max_staff_entries_plus_accidentals =
                    js_max(n + measure_accidentals, max_staff_entries_plus_accidentals);
            }
            let mvoices: Vec<_> = g[measure].vf.vf_voices.values().copied().collect();
            let mut voices = Vec::new();
            for mvoice in mvoices {
                if g[measure].has_only_rests && !g.vf[mvoice].ticks_used.equals(g.vf[mvoice].total_ticks) {
                    // whole measure rests in one staff and notes in another (#1187)
                    g.vf[mvoice].ticks_used = g.vf[mvoice].total_ticks;
                }
                voices.push(mvoice);
                all_voices.push(mvoice);
            }
            if voices.is_empty() {
                continue;
            }
            formatter.borrow_mut().join_voices(&mut g.vf, &voices).expect("VF.Formatter.joinVoices");
        }

        let mut min_staff_entries_width = 12.0;
        let parent_source_measure = g[measures[0]].parent_source_measure;
        let staff_entry_factor = 0.3;

        if !all_voices.is_empty() {
            let min_total_width = formatter
                .borrow_mut()
                .pre_calculate_min_total_width(&mut g.vf, Some(&all_voices))
                .expect("VF.Formatter.preCalculateMinTotalWidth");
            let rules = &g.sheet.rules;
            min_staff_entries_width = min_total_width / UNIT_IN_PIXELS * rules.voice_spacing_multiplier_vexflow
                + rules.voice_spacing_addend_vexflow
                + max_staff_entries * staff_entry_factor;
            if let Some(psm) = parent_source_measure
                && g.sheet.source_measures[psm.ix()].implicit_measure
            {
                let sm = &g.sheet.source_measures[psm.ix()];
                // a pickup measure gets the share of a full measure its duration has
                #[allow(clippy::assign_op_pattern)]
                {
                    min_staff_entries_width = sm.duration.real_value()
                        / sm.active_time_signature.expect("pickup measure without ActiveTimeSignature").real_value()
                        * min_staff_entries_width;
                }
                let mut barline_spacing = 0.0;
                let measure_list_index = sm.measure_list_index;
                if measure_list_index > 1 {
                    for g_measure in g.measure_list[measure_list_index - 1].iter().flatten() {
                        let previous =
                            g[*g_measure].parent_source_measure.expect("measure without parentSourceMeasure");
                        let ending_bar_style_enum = g.sheet.source_measures[previous.ix()].ending_bar_style_enum;
                        if ending_bar_style_enum == SystemLinesEnum::ThinBold
                            || ending_bar_style_enum == SystemLinesEnum::DotsThinBold
                        {
                            barline_spacing = rules.pickup_measure_repetition_spacing;
                            break;
                        }
                    }
                }
                min_staff_entries_width += barline_spacing;
                if max_staff_entries > 1.0 {
                    min_staff_entries_width += max_staff_entries_plus_accidentals * staff_entry_factor * 1.5;
                } else if measure_list_index > 1 && max_staff_entries == 1.0 {
                    min_staff_entries_width += rules.pickup_measure_spacing_single_note_addend;
                }
                min_staff_entries_width *= rules.pickup_measure_width_multiplier;
            }

            let optional: Vec<Option<GraphicalMeasureIx>> = measures.iter().map(|&m| Some(m)).collect();
            Self::set_measures_min_staff_entries_width(g, &optional, min_staff_entries_width);

            for (k, &measure) in measures.iter().enumerate() {
                let align_rests = match g.sheet.rules.align_rests {
                    AlignRestOption::Never => Some(false),
                    AlignRestOption::Always => Some(true),
                    AlignRestOption::Auto => Some(Self::measure_needs_rest_alignment(g, measure)),
                };
                if let Some(align_rests) = align_rests {
                    g[measure].vf.format_voices = Some(FormatVoices {
                        formatter: formatter.clone(),
                        all_voices: all_voices.clone(),
                        align_rests,
                    });
                }
                if k == 0 {
                    // format now for the minimum width; the measure width comes later
                    let format_voices = g[measure]
                        .vf
                        .format_voices
                        .clone()
                        .expect("calculateMeasureXLayout: formatVoices is undefined");
                    format_voices.call(g, measure, min_staff_entries_width * UNIT_IN_PIXELS);
                }
            }
        }

        for &measure in &measures {
            // the measure modifiers are not set yet: the begin instructions width is empty
            for staff_entry in g[measure].staff_entries.clone() {
                GraphicalStaffEntry::calculate_x_position(g, staff_entry);
            }
        }
        // OSMD joins the voices again: the first and later renders differ without it
        for &measure in &measures {
            let voices: Vec<_> = g[measure].vf.vf_voices.values().copied().collect();
            if voices.is_empty() {
                continue;
            }
            formatter.borrow_mut().join_voices(&mut g.vf, &voices).expect("VF.Formatter.joinVoices");
        }
        min_staff_entries_width
    }

    /// `AlignRestOption.Auto`: some staff entry has a printed rest and another printed,
    /// non-grace voice entry.
    fn measure_needs_rest_alignment(g: &GraphicalMusicSheet, measure: GraphicalMeasureIx) -> bool {
        for &staff_entry in &g[measure].staff_entries {
            let mut collidable_voice_entries = 0;
            let mut number_of_rests = 0;
            for &voice_entry in &g[staff_entry].graphical_voice_entries {
                let first_note = g[voice_entry].notes.first().map(|&n| g.sheet.note(g[n].source_note));
                if !g.sheet.voice_entry(g[voice_entry].parent_voice_entry).is_grace
                    && let Some(note) = first_note
                    && note.print_object
                {
                    collidable_voice_entries += 1;
                }
                if let Some(note) = first_note
                    && note.is_rest()
                    && note.print_object
                {
                    number_of_rests += 1;
                }
                if collidable_voice_entries > 1 && number_of_rests >= 1 {
                    return true;
                }
            }
        }
        false
    }

    /// Empty in `VexFlowMusicSheetCalculator`.
    pub fn init_graphical_measures_creation(&mut self, _g: &mut GraphicalMusicSheet) {}

    pub fn handle_beam(
        &mut self,
        g: &mut GraphicalMusicSheet,
        graphical_note: GraphicalNoteIx,
        beam: BeamIx,
        _open_beams: &mut Vec<BeamIx>,
    ) {
        let measure = measure_of_note(g, graphical_note);
        GraphicalMeasure::handle_beam(g, measure, graphical_note, beam);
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
        // empty in VexFlowMusicSheetCalculator
    }

    /// Creates the graphical lyric entries of a voice entry and links them to their words.
    pub fn handle_voice_entry_lyrics(
        &mut self,
        g: &mut GraphicalMusicSheet,
        voice_entry: VoiceEntryIx,
        graphical_staff_entry: GraphicalStaffEntryIx,
        lyric_words: &mut Vec<LyricsWordIx>,
    ) {
        use crate::musical_score::graphical::graphical_lyric_entry::GraphicalLyricEntry;
        use crate::musical_score::graphical::graphical_lyric_word::GraphicalLyricWord;
        let lyrics_entries: Vec<LyricsEntryIx> =
            g.sheet.voice_entry(voice_entry).lyrics_entries.values().copied().collect();
        for lyrics_entry in lyrics_entries {
            let (lyrics_height, staff_height) = (g.sheet.rules.lyrics_height, g.sheet.rules.staff_height);
            let graphical_lyric_entry =
                GraphicalLyricEntry::create(g, lyrics_entry, graphical_staff_entry, lyrics_height, staff_height);
            g[graphical_staff_entry].lyrics_entries.push(graphical_lyric_entry);
            let graphical_label = g[graphical_lyric_entry].graphical_label;
            GraphicalLabel::set_label_position_and_shape_borders(g, graphical_label);

            let Some(word) = g.sheet.lyrics_entry(lyrics_entry).word() else { continue };
            // `indexOf` is -1 for an entry missing from its word: JS then sets a property "-1"
            let lyrics_entry_index = g.sheet.lyrics_word(word).syllables.iter().position(|&e| e == lyrics_entry);
            let index = match lyric_words.iter().position(|&w| w == word) {
                Some(i) => i,
                None => {
                    lyric_words.push(word);
                    lyric_words.len() - 1
                }
            };
            if self.graphical_lyric_words.is_empty() || index + 1 > self.graphical_lyric_words.len() {
                let graphical_lyric_word = GraphicalLyricWordIx::new(g.lyric_words.len());
                let new_word = GraphicalLyricWord::new(&g.sheet, word);
                g.lyric_words.push(new_word);
                g[graphical_lyric_entry].graphical_lyric_word = Some(graphical_lyric_word);
                if let Some(i) = lyrics_entry_index {
                    g[graphical_lyric_word].graphical_lyrics_entries[i] = Some(graphical_lyric_entry);
                }
                self.graphical_lyric_words.push(graphical_lyric_word);
            } else {
                let graphical_lyric_word = self.graphical_lyric_words[index];
                g[graphical_lyric_entry].graphical_lyric_word = Some(graphical_lyric_word);
                if let Some(i) = lyrics_entry_index {
                    g[graphical_lyric_word].graphical_lyrics_entries[i] = Some(graphical_lyric_entry);
                }
                if g[graphical_lyric_word].is_filled() {
                    lyric_words.remove(index);
                    let position = self
                        .graphical_lyric_words
                        .iter()
                        .position(|&w| w == graphical_lyric_word)
                        .expect("graphical lyric word in the list");
                    self.graphical_lyric_words.remove(position);
                }
            }
        }
    }

    pub fn handle_voice_entry_ornaments(
        &mut self,
        _g: &mut GraphicalMusicSheet,
        _ornament_container: &OrnamentContainer,
        _voice_entry: VoiceEntryIx,
        _graphical_staff_entry: GraphicalStaffEntryIx,
    ) {
        // empty in VexFlowMusicSheetCalculator (ornaments are created with the stave notes)
    }

    pub fn handle_voice_entry_articulations(
        &mut self,
        _g: &mut GraphicalMusicSheet,
        _articulations: &[Articulation],
        _voice_entry: VoiceEntryIx,
        _staff_entry: GraphicalStaffEntryIx,
    ) {
        // empty in VexFlowMusicSheetCalculator (articulations are created with the stave notes)
    }

    pub fn handle_voice_entry_technical_instructions(
        &mut self,
        _g: &mut GraphicalMusicSheet,
        _technical_instructions: &[TechnicalInstructionIx],
        _voice_entry: VoiceEntryIx,
        _staff_entry: GraphicalStaffEntryIx,
    ) {
        // empty in VexFlowMusicSheetCalculator
    }

    pub fn handle_tuplet(
        &mut self,
        g: &mut GraphicalMusicSheet,
        graphical_note: GraphicalNoteIx,
        tuplet: TupletIx,
        _open_tuplets: &mut Vec<TupletIx>,
    ) {
        let measure = measure_of_note(g, graphical_note);
        GraphicalMeasure::handle_tuplet(g, measure, graphical_note, tuplet);
    }

    /// `VexFlowMusicSheetCalculator.layoutVoiceEntry`: percussion notes onto their staff line.
    pub fn layout_voice_entry(
        &mut self,
        g: &mut GraphicalMusicSheet,
        _voice_entry: VoiceEntryIx,
        graphical_notes: &mut [GraphicalNoteIx],
        _graphical_staff_entry: GraphicalStaffEntryIx,
        _has_pitched_note: bool,
    ) {
        for note in graphical_notes.iter_mut() {
            *note = VexflowStafflineNoteCalculator::position_note(g, *note);
        }
    }

    /// `VexFlowMeasure.layoutStaffEntry`, which is empty.
    pub fn layout_staff_entry(&mut self, _g: &mut GraphicalMusicSheet, _graphical_staff_entry: GraphicalStaffEntryIx) {}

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

            // `&&`/`||` short-circuit: extra measures have no source measure and never get that far
            let is_first_measure_and_not_printed_one =
                g.sheet.rules.use_xml_measure_numbers && measure_number == 1 && {
                    let sm = source_measure_of(g, measure);
                    let s = &mut g.sheet;
                    s.source_measures[sm].get_printed_measure_number(&s.rules) != 1
                };
            if ((measure_number == previous_measure_number
                || measure_number as f64 >= previous_measure_number as f64 + g.sheet.rules.measure_number_label_offset)
                && !g.sheet.source_measures[source_measure_of(g, measure)].implicit_measure)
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

    /// The VexFlow tie (two halves at a system break, a tab tie or slide on tab staves).
    pub fn layout_graphical_tie(
        &mut self,
        g: &mut GraphicalMusicSheet,
        tie: GraphicalTieIx,
        tie_is_at_system_break: bool,
        is_tab: bool,
    ) {
        use crate::common::enums::TieTypes;
        use pauta_engrave::tabslide::TabSlide;
        use pauta_engrave::tabtie::TabTie;
        let start_note = g[tie].start_note;
        let end_note = g[tie].end_note;
        let (vf_start_note, start_note_index_in_tie) =
            start_note.and_then(|n| g[n].vf.vfnote).map_or((None, 0), |(note, index)| (Some(note), index));
        let (vf_end_note, end_note_index_in_tie) =
            end_note.and_then(|n| g[n].vf.vfnote).map_or((None, 0), |(note, index)| (Some(note), index));

        if tie_is_at_system_break {
            if let Some(vf_start_note) = vf_start_note {
                let vf_tie1 = StaveTie::new(
                    TieNotes {
                        first_note: Some(vf_start_note),
                        last_note: None,
                        first_indices: vec![start_note_index_in_tie],
                        last_indices: Vec::new(),
                    },
                    None,
                );
                let measure1 = measure_of_note(g, start_note.expect("vfnote without note"));
                GraphicalMeasure::add_stave_tie(g, measure1, vf_tie1, tie);
            }
            if let Some(vf_end_note) = vf_end_note {
                let vf_tie2 = StaveTie::new(
                    TieNotes {
                        first_note: None,
                        last_note: Some(vf_end_note),
                        first_indices: Vec::new(),
                        last_indices: vec![end_note_index_in_tie],
                    },
                    None,
                );
                let measure2 = measure_of_note(g, end_note.expect("vfnote without note"));
                GraphicalMeasure::add_stave_tie(g, measure2, vf_tie2, tie);
            }
        } else if vf_start_note.is_some() || vf_end_note.is_some() {
            let notes = TieNotes {
                first_note: vf_start_note,
                last_note: vf_end_note,
                first_indices: vec![start_note_index_in_tie],
                last_indices: vec![end_note_index_in_tie],
            };
            let source_tie = g[tie].tie;
            let vf_tie = if is_tab {
                let tie_type = g.sheet.tie(source_tie).type_();
                if tie_type == TieTypes::Slide {
                    let fret = |n: Option<GraphicalNoteIx>| {
                        let note = g[n.expect("tab slide without note")].source_note;
                        g.sheet.note(note).tab.as_ref().expect("tab slide on a note that is no TabNote").fret_number
                    };
                    let slide_direction = if fret(start_note) > fret(end_note) { -1.0 } else { 1.0 };
                    TabSlide::new(notes, slide_direction)
                } else {
                    TabTie::new(notes, Some(tie_type.as_str()))
                }
            } else {
                let mut vf_tie = StaveTie::new(notes, None);
                let start_source_note = g[start_note.expect("tie without start note")].source_note;
                match g.sheet.tie(source_tie).get_tie_direction(Some(start_source_note)) {
                    PlacementEnum::Below => {
                        vf_tie.set_direction(Some(1.0));
                    }
                    PlacementEnum::Above => {
                        vf_tie.set_direction(Some(-1.0));
                    }
                    _ => {}
                }
                vf_tie
            };
            let measure = measure_of_note(g, end_note.expect("tie without end note"));
            GraphicalMeasure::add_stave_tie(g, measure, vf_tie, tie);
        }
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

    /// The octave shift (`VexFlowOctaveShift`) starting in this multi expression, split over the
    /// staff lines it spans.
    pub fn calculate_single_octave_shift(
        &mut self,
        g: &mut GraphicalMusicSheet,
        _source_measure: SourceMeasureIx,
        multi_expression: MultiExpressionIx,
        measure_index: usize,
        staff_index: usize,
    ) {
        use crate::musical_score::graphical::graphical_octave_shift::GraphicalOctaveShift;
        let octave_shift = g.sheet.multi_expression(multi_expression).octave_shift_start.expect("no OctaveShiftStart");
        let start_multi = g.sheet.octave_shift(octave_shift).start_multi_expression;
        let end_multi = g.sheet.octave_shift(octave_shift).end_multi_expression;
        let start_time_stamp =
            g.sheet.multi_expression(start_multi.expect("octave shift without ParentStartMultiExpression")).timestamp;
        let end_time_stamp = end_multi.map(|e| g.sheet.multi_expression(e).timestamp);

        let min_measure_to_draw_index = g.sheet.rules.min_measure_to_draw_index;
        let max_measure_to_draw_index = g.sheet.rules.max_measure_to_draw_index;
        let measure_at = |g: &GraphicalMusicSheet, i: usize| g.measure_list[i][staff_index];

        let mut start_staff_line = g
            [measure_at(g, measure_index).expect("MeasureList[measureIndex][staffIndex] is undefined")]
        .parent_staff_line;
        if start_staff_line.is_none() {
            let first = measure_at(g, min_measure_to_draw_index as usize).expect("first rendered measure undefined");
            start_staff_line = g[first].parent_staff_line;
        }

        let mut end_measure = match end_multi {
            Some(e) => {
                let sm = g.sheet.multi_expression(e).source_measure;
                g.get_graphical_measure_from_source_measure_and_index(sm, staff_index)
            }
            None => g.get_last_graphical_measure_from_index(staff_index, true),
        }
        .expect("octave shift end measure is undefined");
        if g[end_measure].measure_number as f64 > max_measure_to_draw_index + 1.0 {
            end_measure = g.get_last_graphical_measure_from_index(staff_index, true).expect("no last rendered measure");
        }
        let mut start_measure = match start_multi {
            Some(s) => {
                let sm = g.sheet.multi_expression(s).source_measure;
                g.get_graphical_measure_from_source_measure_and_index(sm, staff_index)
            }
            None => measure_at(g, min_measure_to_draw_index as usize),
        }
        .expect("octave shift start measure is undefined");
        if (g[start_measure].measure_number as f64) < min_measure_to_draw_index + 1.0 {
            start_measure =
                measure_at(g, min_measure_to_draw_index as usize).expect("first rendered measure undefined");
        }

        let (start_number, end_number) = (g[start_measure].measure_number as f64, g[end_measure].measure_number as f64);
        if start_number < min_measure_to_draw_index + 1.0
            || start_number > max_measure_to_draw_index + 1.0
            || end_number < min_measure_to_draw_index + 1.0
            || end_number > max_measure_to_draw_index + 1.0
        {
            return; // completely outside the drawing range
        }

        let end_staff_line = g[end_measure].parent_staff_line.or(start_staff_line);
        let (Some(start_staff_line), Some(end_staff_line)) = (start_staff_line, end_staff_line) else {
            return; // OSMD logs a warning
        };

        let parent = g[start_staff_line].position_and_shape;
        let graphical_octave_shift = GraphicalOctaveShift::create(g, octave_shift, parent);
        if g[graphical_octave_shift].vf.start_note.is_none() {
            // fix for a rendering range
            let Some(start_gse) = g[start_measure].staff_entries.first().copied() else { return };
            GraphicalOctaveShift::set_start_note(g, graphical_octave_shift, start_gse);
            if g[graphical_octave_shift].vf.start_note.is_none() {
                return;
            }
        }
        if g[graphical_octave_shift].vf.end_note.is_none() {
            // OSMD's backwards search counts up (`i++`), so only the last entry is ever looked at
            let Some(end_gse) = g[end_measure].staff_entries.last().copied() else {
                g[graphical_octave_shift].graphical_end_at_measure_end = true;
                return;
            };
            GraphicalOctaveShift::set_end_note(g, graphical_octave_shift, end_gse);
            if g[graphical_octave_shift].vf.end_note.is_none() {
                return;
            }
        }

        let mut start_staff_entry =
            GraphicalMeasure::find_graphical_staff_entry_from_timestamp(g, start_measure, &start_time_stamp);
        if start_staff_entry.is_none() {
            start_staff_entry = g[start_measure].staff_entries.first().copied();
        }
        let mut end_staff_entry = end_time_stamp
            .and_then(|ts| GraphicalMeasure::find_graphical_staff_entry_from_timestamp(g, end_measure, &ts));
        if end_staff_entry.is_none() {
            // the latest staff entry at or before the end timestamp
            for &entry in g[end_measure].staff_entries.iter().rev() {
                if let Some(rel) = g[entry].rel_in_measure_timestamp
                    && rel.lte(&end_time_stamp.expect("Fraction.lte(undefined)"))
                {
                    end_staff_entry = Some(entry);
                    break;
                }
            }
        }
        if end_staff_entry.is_none() {
            end_staff_entry = g[end_measure].staff_entries.last().copied();
        }
        let start_staff_entry = start_staff_entry.expect("octave shift without start staff entry");
        GraphicalOctaveShift::set_start_note(g, graphical_octave_shift, start_staff_entry);

        if end_staff_line != start_staff_line {
            g[graphical_octave_shift].ends_on_different_staff_line = true;
            let last_measure_of_first_shift =
                Self::find_last_staffline_measure(g, start_staff_line).unwrap_or(end_measure);
            let last_note_of_first_shift = g[last_measure_of_first_shift].staff_entries.last().copied();
            GraphicalOctaveShift::set_end_note(
                g,
                graphical_octave_shift,
                last_note_of_first_shift.expect("measure without staff entries"),
            );
            g[graphical_octave_shift].graphical_end_at_measure_end = true;
            g[graphical_octave_shift].end_measure = Some(last_measure_of_first_shift);

            let start_system_id = g[g[start_staff_line].parent_music_system].id;
            let end_system_id = g[g[end_staff_line].parent_music_system].id;
            if end_system_id > start_system_id {
                for i in start_system_id..end_system_id {
                    let next_shift_music_system = self.music_systems[i + 1];
                    // not always StaffLines[staffIndex], e.g. when the first instrument is invisible
                    let next_shift_staffline = g[next_shift_music_system]
                        .staff_lines
                        .iter()
                        .copied()
                        .find(|&sl| g.sheet.staff(g[sl].parent_staff).id_in_music_sheet == Some(staff_index));
                    let Some(next_shift_staffline) = next_shift_staffline else { continue };
                    let next_shift_first_measure = g[next_shift_staffline].measures[0];
                    let parent = g[next_shift_first_measure].position_and_shape;
                    let next_octave_shift = GraphicalOctaveShift::create(g, octave_shift, parent);
                    let mut next_shift_last_measure = Self::find_last_staffline_measure(g, next_shift_staffline)
                        .expect("findLastStafflineMeasure returned undefined");
                    if i < end_system_id - 1 {
                        // a staff line in between: the shift goes to its end
                        g[next_octave_shift].ends_on_different_staff_line = true;
                        g[next_octave_shift].graphical_end_at_measure_end = true;
                        g[next_octave_shift].end_measure = Some(next_shift_last_measure);
                    }
                    let first_note = g[next_shift_first_measure].staff_entries.first().copied();
                    let mut last_note = g[next_shift_last_measure].staff_entries.last().copied();
                    if g[end_measure].parent_staff_line == Some(next_shift_staffline) {
                        next_shift_last_measure = end_measure;
                        last_note = end_staff_entry;
                    }
                    let last = last_note.expect("octave shift without last note");
                    let gves = &g[last].graphical_voice_entries;
                    if gves.len() == 1 && g[gves[0]].notes.len() == 1 {
                        let source = g[g[gves[0]].notes[0]].source_note;
                        if g.sheet.note(source).is_whole_measure_note(&g.sheet) {
                            // a whole note over the whole measure: draw to the measure end
                            g[next_octave_shift].graphical_end_at_measure_end = true;
                            g[next_octave_shift].end_measure = Some(next_shift_last_measure);
                        }
                    }
                    let first = first_note.expect("octave shift without first note");
                    GraphicalOctaveShift::set_start_note(g, next_octave_shift, first);
                    GraphicalOctaveShift::set_end_note(g, next_octave_shift, last);
                    g[next_shift_staffline].octave_shifts.push(next_octave_shift);
                    self.calculate_octave_shift_sky_bottom_line(
                        g,
                        first,
                        Some(last),
                        next_octave_shift,
                        next_shift_staffline,
                    );
                }
            }
            self.calculate_octave_shift_sky_bottom_line(
                g,
                start_staff_entry,
                last_note_of_first_shift,
                graphical_octave_shift,
                start_staff_line,
            );
        } else {
            let end = end_staff_entry.expect("octave shift without end staff entry");
            GraphicalOctaveShift::set_end_note(g, graphical_octave_shift, end);
            self.calculate_octave_shift_sky_bottom_line(
                g,
                start_staff_entry,
                Some(end),
                graphical_octave_shift,
                start_staff_line,
            );
        }
        g[start_staff_line].octave_shifts.push(graphical_octave_shift);
    }

    /// The last measure of the staff line that has staff entries (extra measures have none).
    pub fn find_last_staffline_measure(g: &GraphicalMusicSheet, staffline: StaffLineIx) -> Option<GraphicalMeasureIx> {
        g[staffline].measures.iter().rev().copied().find(|&m| !g[m].staff_entries.is_empty())
    }

    /// The pedal (`VexFlowPedal`) starting in this multi expression, split over the staff lines
    /// it spans.
    pub fn calculate_single_pedal(
        &mut self,
        g: &mut GraphicalMusicSheet,
        _source_measure: SourceMeasureIx,
        multi_expression: MultiExpressionIx,
        measure_index: usize,
        staff_index: usize,
    ) {
        use crate::musical_score::graphical::graphical_pedal::GraphicalPedal;
        use crate::musical_score::graphical::music_symbol::MusicSymbol;
        let pedal = g.sheet.multi_expression(multi_expression).pedal_start.expect("no PedalStart");
        let start_multi = g.sheet.pedal(pedal).parent_start_multi_expression;
        let end_multi = g.sheet.pedal(pedal).parent_end_multi_expression;
        let start_time_stamp =
            g.sheet.multi_expression(start_multi.expect("pedal without ParentStartMultiExpression")).timestamp;
        let end_time_stamp = end_multi.map(|e| g.sheet.multi_expression(e).timestamp);

        let min_measure_to_draw_index = g.sheet.rules.min_measure_to_draw_index;
        let max_measure_to_draw_index = g.sheet.rules.max_measure_to_draw_index;
        let measure_at = |g: &GraphicalMusicSheet, i: usize| g.measure_list[i][staff_index];

        let mut start_staff_line = g
            [measure_at(g, measure_index).expect("MeasureList[measureIndex][staffIndex] is undefined")]
        .parent_staff_line;
        if start_staff_line.is_none() {
            let first = measure_at(g, min_measure_to_draw_index as usize).expect("first rendered measure undefined");
            start_staff_line = g[first].parent_staff_line;
        }
        let mut end_measure = match end_multi {
            Some(e) => {
                let sm = g.sheet.multi_expression(e).source_measure;
                g.get_graphical_measure_from_source_measure_and_index(sm, staff_index)
            }
            None => g.get_last_graphical_measure_from_index(staff_index, true),
        }
        .expect("pedal end measure is undefined");
        if g[end_measure].measure_number as f64 > max_measure_to_draw_index + 1.0 {
            end_measure = g.get_last_graphical_measure_from_index(staff_index, true).expect("no last rendered measure");
        }
        let start_source_measure = g.sheet.multi_expression(start_multi.expect("checked")).source_measure;
        let mut start_measure =
            g.get_graphical_measure_from_source_measure_and_index(start_source_measure, staff_index);
        if end_multi.is_none() && start_measure.is_none() {
            start_measure = measure_at(g, min_measure_to_draw_index as usize);
        }
        let mut start_measure = start_measure.expect("pedal start measure is undefined");
        if (g[start_measure].measure_number as f64) < min_measure_to_draw_index + 1.0 {
            start_measure =
                measure_at(g, min_measure_to_draw_index as usize).expect("first rendered measure undefined");
        }

        let list_index = |g: &GraphicalMusicSheet, m: GraphicalMeasureIx| {
            let sm = g[m].parent_source_measure.expect("measure without parentSourceMeasure");
            g.sheet.source_measures[sm.ix()].measure_list_index as f64
        };
        let (start_index, end_index) = (list_index(g, start_measure), list_index(g, end_measure));
        if start_index < min_measure_to_draw_index
            || start_index > max_measure_to_draw_index
            || end_index < min_measure_to_draw_index
            || end_index > max_measure_to_draw_index
        {
            return; // completely outside the drawing range
        }

        let end_staff_line = g[end_measure].parent_staff_line.or(start_staff_line);
        let (Some(start_staff_line), Some(end_staff_line)) = (start_staff_line, end_staff_line) else {
            return; // OSMD logs a warning
        };
        let open_end = start_staff_line != end_staff_line;
        let parent = g[start_staff_line].position_and_shape;
        let graphical_pedal = GraphicalPedal::create(g, pedal, parent, false, open_end);
        GraphicalPedal::set_ends_stave(g, graphical_pedal, end_measure, end_time_stamp);
        let mut start_staff_entry =
            GraphicalMeasure::find_graphical_staff_entry_from_timestamp(g, start_measure, &start_time_stamp);
        if start_staff_entry.is_none() {
            start_staff_entry = g[start_measure].staff_entries.first().copied();
        }
        let mut end_staff_entry = end_time_stamp
            .and_then(|ts| GraphicalMeasure::find_graphical_staff_entry_from_timestamp(g, end_measure, &ts));
        if end_staff_entry.is_none() {
            end_staff_entry = g[end_measure].staff_entries.last().copied();
        }
        if !GraphicalPedal::set_start_note(g, graphical_pedal, start_staff_entry) {
            return;
        }
        let start_note_is_rest = {
            let gve = g[graphical_pedal].start_vf_voice_entry.expect("set by setStartNote");
            Self::vf_stave_note_is_rest(g, gve)
        };
        GraphicalPedal::set_begins_stave(g, graphical_pedal, start_note_is_rest, start_time_stamp);

        if end_staff_line != start_staff_line {
            if g[graphical_pedal].pedal_symbol == MusicSymbol::PEDAL_SYMBOL {
                GraphicalPedal::set_end_note(g, graphical_pedal, end_staff_entry);
                g[graphical_pedal].set_end_measure(end_measure);
                g[graphical_pedal].release_text = Some(" ".to_string());
                g[graphical_pedal].calculate_bounding_box();
                self.calculate_pedal_sky_bottom_line(g, graphical_pedal, start_staff_line);

                let next_pedal_first_measure = g[end_staff_line].measures[0];
                let parent = g[next_pedal_first_measure].position_and_shape;
                let next_pedal = GraphicalPedal::create(g, pedal, parent, false, false);
                GraphicalPedal::set_ends_stave(g, graphical_pedal, end_measure, end_time_stamp);
                let first_note = g[next_pedal_first_measure].staff_entries.first().copied();
                if !GraphicalPedal::set_start_note(g, next_pedal, first_note) {
                    return;
                }
                GraphicalPedal::set_end_note(g, next_pedal, end_staff_entry);
                g[next_pedal].set_end_measure(end_measure);
                g[graphical_pedal].set_end_measure(end_measure);
                g[end_staff_line].pedals.push(next_pedal);
                g[next_pedal].calculate_bounding_box();
                g[next_pedal].depress_text = Some(" ".to_string());
                self.calculate_pedal_sky_bottom_line(g, next_pedal, end_staff_line);
            } else {
                let last_measure_of_first_shift =
                    Self::find_last_staffline_measure(g, start_staff_line).unwrap_or(end_measure);
                let last_note_of_first_shift = g[last_measure_of_first_shift].staff_entries.last().copied();
                GraphicalPedal::set_end_note(g, graphical_pedal, last_note_of_first_shift);
                g[graphical_pedal].set_end_measure(end_measure);
                g[graphical_pedal].change_end = false;

                let start_system_id = g[g[start_staff_line].parent_music_system].id;
                let end_system_id = g[g[end_staff_line].parent_music_system].id;
                if end_system_id > start_system_id {
                    let systems_in_between_count = end_system_id - start_system_id;
                    for (current_count, i) in (1..).zip(start_system_id..end_system_id) {
                        let next_pedal_music_system = self.music_systems[i + 1];
                        let next_pedal_staffline = g[next_pedal_music_system].staff_lines[staff_index];
                        let next_pedal_first_measure = g[next_pedal_staffline].measures[0];
                        let mut next_open_end = false;
                        let mut next_change_end_from_parent = false;
                        if current_count < systems_in_between_count {
                            next_open_end = true;
                        } else {
                            next_change_end_from_parent = true;
                        }
                        let parent = g[next_pedal_first_measure].position_and_shape;
                        let next_pedal = GraphicalPedal::create(g, pedal, parent, true, next_open_end);
                        GraphicalPedal::set_ends_stave(g, graphical_pedal, end_measure, end_time_stamp);
                        g[next_pedal].change_begin = false;
                        g[next_pedal].change_end =
                            if next_change_end_from_parent { g.sheet.pedal(pedal).change_end } else { false };
                        let next_pedal_last_measure = Self::find_last_staffline_measure(g, next_pedal_staffline)
                            .expect("findLastStafflineMeasure returned undefined");
                        let first_note = g[next_pedal_first_measure].staff_entries.first().copied();
                        let mut last_note = g[next_pedal_last_measure].staff_entries.last().copied();
                        if g[end_measure].parent_staff_line == Some(next_pedal_staffline) {
                            g[next_pedal].set_end_measure(end_measure);
                            last_note = end_staff_entry;
                        } else {
                            let last = *g[next_pedal_staffline].measures.last().expect("staff line without measures");
                            g[next_pedal].set_end_measure(last);
                        }
                        if !GraphicalPedal::set_start_note(g, next_pedal, first_note) {
                            break;
                        }
                        GraphicalPedal::set_end_note(g, next_pedal, last_note);
                        g[graphical_pedal].set_end_measure(end_measure);
                        g[next_pedal_staffline].pedals.push(next_pedal);
                        g[next_pedal].calculate_bounding_box();
                        self.calculate_pedal_sky_bottom_line(g, next_pedal, next_pedal_staffline);
                    }
                }
                g[graphical_pedal].calculate_bounding_box();
                self.calculate_pedal_sky_bottom_line(g, graphical_pedal, start_staff_line);
            }
        } else {
            GraphicalPedal::set_end_note(g, graphical_pedal, end_staff_entry);
            g[graphical_pedal].set_end_measure(end_measure);
            g[graphical_pedal].calculate_bounding_box();
            self.calculate_pedal_sky_bottom_line(g, graphical_pedal, start_staff_line);
        }
        g[start_staff_line].pedals.push(graphical_pedal);
    }

    /// `graphicalPedal.startNote.isRest()`: the VexFlow note's rest flag.
    fn vf_stave_note_is_rest(g: &GraphicalMusicSheet, gve: GraphicalVoiceEntryIx) -> bool {
        let note = g[gve].vf.vf_stave_note.expect("voice entry without vfStaveNote");
        g.vf[note].is_rest()
    }

    /// The bottom line under a pedal marking, and the common line of all pedals of the staff
    /// line. `startVfVoiceEntry`/`endVfVoiceEntry` are the pedal's own.
    fn calculate_pedal_sky_bottom_line(
        &mut self,
        g: &mut GraphicalMusicSheet,
        vf_pedal: crate::musical_score::graphical::ix::GraphicalPedalIx,
        parent_staffline: StaffLineIx,
    ) {
        use crate::musical_score::graphical::graphical_pedal::GraphicalPedal;
        use pauta_engrave::pedalmarking::PedalStyle;
        let start_vf_voice_entry = g[vf_pedal].start_vf_voice_entry;
        let end_vf_voice_entry = g[vf_pedal].end_vf_voice_entry;
        let end_bbox = match end_vf_voice_entry {
            Some(gve) => g[gve].position_and_shape,
            None => g[g[vf_pedal].end_measure.expect("pedal without endMeasure")].position_and_shape,
        };
        let pedal_marking = GraphicalPedal::get_pedal_marking(g, vf_pedal);
        let num_staff_lines = g[parent_staffline].staff_lines.len() as f64;
        // VexFlow adds 3 lines and measures from the bottom line; OSMD's from the top line
        let y_line_for_pedal_marking = pedal_marking.line + 3.0 + (num_staff_lines - 1.0);
        let pedal_marking_margin_x_offset = pedal_marking.render_options.text_margin_right / 10.0;
        let start_gve = start_vf_voice_entry.expect("pedal without startVfVoiceEntry");
        let mut start_x =
            g.boxes[g[start_gve].position_and_shape].absolute_position().x - pedal_marking_margin_x_offset;
        if matches!(pedal_marking.style, Some(PedalStyle::Mixed | PedalStyle::MixedOpenEnd | PedalStyle::Text)) {
            start_x -= 1.0; // room for the Ped. sign
        }
        let mut stop_x;
        let mut footroom = num_staff_lines - 1.0;
        for &other_pedal in &g[parent_staffline].pedals {
            let other_marking = GraphicalPedal::get_pedal_marking(g, other_pedal);
            let y_line_for_other_pedal_marking = other_marking.line + 3.0 + (num_staff_lines - 1.0);
            footroom = js_max(y_line_for_other_pedal_marking, footroom);
        }
        if g[vf_pedal].end_symbol_position_and_shape.is_some() {
            let symbol_half_height = pedal_marking.render_options.glyph_point_size / 20.0;
            stop_x = start_x + 3.4; // width of the Ped. symbol
            let start_x2 = g.boxes[end_bbox].absolute_position().x - pedal_marking_margin_x_offset;
            let stop_x2 = start_x2 + 1.5; // width of the * symbol
            footroom = js_max(
                SkyBottomLineCalculator::get_bottom_line_max_in_range(g, parent_staffline, start_x, stop_x),
                footroom,
            );
            footroom = js_max(y_line_for_pedal_marking + symbol_half_height * 2.0, footroom);
            let footroom2 =
                SkyBottomLineCalculator::get_bottom_line_max_in_range(g, parent_staffline, start_x2, stop_x2);
            // with a depress text only the end label is drawn
            if g[vf_pedal].depress_text.as_deref().is_none_or(str::is_empty) {
                footroom = js_max(footroom, footroom2);
            }
            g[vf_pedal].set_line(footroom - 3.0 - (num_staff_lines - 1.0));
            throw(SkyBottomLineCalculator::update_bottom_line_in_range(
                g,
                parent_staffline,
                start_x,
                stop_x,
                footroom + symbol_half_height,
            ));
            throw(SkyBottomLineCalculator::update_bottom_line_in_range(
                g,
                parent_staffline,
                start_x2,
                stop_x2,
                footroom + symbol_half_height,
            ));
        } else {
            let bracket_height = pedal_marking.render_options.bracket_height / 10.0;
            if pedal_marking.ends_stave {
                if let Some(end_gve) = end_vf_voice_entry {
                    let end_measure =
                        g[g[end_gve].parent_staff_entry.expect("voice entry without staff entry")].parent_measure;
                    let mb = &g.boxes[g[end_measure].position_and_shape];
                    stop_x = mb.absolute_position().x + mb.size().width - pedal_marking_margin_x_offset;
                } else {
                    stop_x = g.boxes[end_bbox].absolute_position().x + g.boxes[end_bbox].size().width;
                }
            } else {
                let eb = &g.boxes[end_bbox];
                stop_x = match pedal_marking.style {
                    Some(PedalStyle::BracketOpenEnd | PedalStyle::BracketOpenBoth | PedalStyle::MixedOpenEnd) => {
                        eb.absolute_position().x + eb.border_right() - pedal_marking_margin_x_offset
                    }
                    _ => eb.absolute_position().x + eb.border_left() - pedal_marking_margin_x_offset,
                };
            }
            // in-staff clefs of the end staff entry move its box
            if let Some(end_gve) = end_vf_voice_entry
                && let Some(gse) = g[end_gve].parent_staff_entry
                && let Some(clef) = g[gse].vf.vf_clef_before
            {
                stop_x += g.vf[clef].get_width(&g.vf) / 10.0;
            }
            footroom = js_max(
                SkyBottomLineCalculator::get_bottom_line_max_in_range(g, parent_staffline, start_x, stop_x),
                footroom,
            );
            if footroom == f64::INFINITY {
                return; // would make VexFlow fail
            }
            footroom = js_max(footroom, y_line_for_pedal_marking + bracket_height);
            g[vf_pedal].set_line(footroom - 3.0 - (num_staff_lines - 1.0));
            if start_x > stop_x {
                std::mem::swap(&mut start_x, &mut stop_x);
            }
            throw(SkyBottomLineCalculator::update_bottom_line_in_range(
                g,
                parent_staffline,
                start_x,
                stop_x,
                footroom + bracket_height,
            ));
        }
        // a lower pedal moves all other pedals of the staff line down to it
        for other_pedal in g[parent_staffline].pedals.clone() {
            let other_marking = GraphicalPedal::get_pedal_marking(g, other_pedal);
            let y_line_for_other_pedal_marking = other_marking.line + 3.0 + (num_staff_lines - 1.0);
            if footroom <= y_line_for_other_pedal_marking {
                continue;
            }
            let other_margin_x_offset = other_marking.render_options.text_margin_right / 10.0;
            let other_start_gve = g[other_pedal].start_vf_voice_entry.expect("pedal without startVfVoiceEntry");
            let mut other_start_x =
                g.boxes[g[other_start_gve].position_and_shape].absolute_position().x - other_margin_x_offset;
            let mut other_stop_x;
            g[other_pedal].set_line(footroom - 3.0 - (num_staff_lines - 1.0));
            let other_end_bbox = match g[other_pedal].end_vf_voice_entry {
                Some(gve) => g[gve].position_and_shape,
                None => g[g[other_pedal].end_measure.expect("pedal without endMeasure")].position_and_shape,
            };
            if g[other_pedal].end_symbol_position_and_shape.is_some() {
                // OSMD takes the glyph size of the current pedal's marking
                let other_symbol_half_height = pedal_marking.render_options.glyph_point_size / 20.0;
                other_stop_x = other_start_x + 3.4;
                let other_start_x2 = g.boxes[other_end_bbox].absolute_position().x - other_margin_x_offset;
                let other_stop_x2 = other_start_x2 + 1.5;
                throw(SkyBottomLineCalculator::update_bottom_line_in_range(
                    g,
                    parent_staffline,
                    other_start_x,
                    other_stop_x,
                    footroom + other_symbol_half_height,
                ));
                throw(SkyBottomLineCalculator::update_bottom_line_in_range(
                    g,
                    parent_staffline,
                    other_start_x2,
                    other_stop_x2,
                    footroom + other_symbol_half_height,
                ));
            } else {
                let other_bracket_height = other_marking.render_options.bracket_height / 10.0;
                let eb = &g.boxes[other_end_bbox];
                if other_marking.ends_stave {
                    other_stop_x = eb.absolute_position().x + eb.size().width - other_margin_x_offset;
                } else {
                    // OSMD switches on the current pedal's style here
                    other_stop_x = match pedal_marking.style {
                        Some(PedalStyle::BracketOpenEnd | PedalStyle::BracketOpenBoth | PedalStyle::MixedOpenEnd) => {
                            eb.absolute_position().x + eb.border_right() - other_margin_x_offset
                        }
                        _ => eb.absolute_position().x + eb.border_left() - other_margin_x_offset,
                    };
                }
                if let Some(end_gve) = g[other_pedal].end_vf_voice_entry
                    && let Some(gse) = g[end_gve].parent_staff_entry
                    && let Some(clef) = g[gse].vf.vf_clef_before
                {
                    other_stop_x += g.vf[clef].get_width(&g.vf) / 10.0;
                }
                if other_start_x > other_stop_x {
                    std::mem::swap(&mut other_start_x, &mut other_stop_x);
                }
                throw(SkyBottomLineCalculator::update_bottom_line_in_range(
                    g,
                    parent_staffline,
                    other_start_x,
                    other_stop_x,
                    footroom + other_bracket_height,
                ));
            }
        }
    }

    /// The sky or bottom line under an octave bracket; also sets the text position on the start
    /// note's stave.
    fn calculate_octave_shift_sky_bottom_line(
        &mut self,
        g: &mut GraphicalMusicSheet,
        start_staff_entry: GraphicalStaffEntryIx,
        end_staff_entry: Option<GraphicalStaffEntryIx>,
        vf_octave_shift: GraphicalOctaveShiftIx,
        parent_staffline: StaffLineIx,
    ) {
        use crate::common::data_objects::SizeF2D;
        use crate::musical_score::graphical::graphical_octave_shift::GraphicalOctaveShift;
        use pauta_engrave::textbracket::TextBracketPosition;
        let Some(end_staff_entry) = end_staff_entry else {
            return; // OSMD logs a warning
        };
        let end_at_measure_end = g[vf_octave_shift].graphical_end_at_measure_end;
        let end_bbox = if end_at_measure_end {
            g[g[end_staff_entry].parent_measure].position_and_shape
        } else {
            g[end_staff_entry].position_and_shape
        };
        let start_bbox = g[start_staff_entry].position_and_shape;
        let mut start_x_offset = g.boxes[start_bbox].size().width;
        let mut end_x_offset = g.boxes[end_bbox].size().width;
        // VexFlow places rests differently
        if GraphicalStaffEntry::has_only_rests(g, start_staff_entry) {
            start_x_offset = -start_x_offset;
        } else {
            start_x_offset /= 2.0;
        }
        if !end_at_measure_end {
            if !GraphicalStaffEntry::has_only_rests(g, end_staff_entry) {
                end_x_offset /= 2.0;
            } else {
                end_x_offset *= 2.0;
            }
            if start_staff_entry == end_staff_entry {
                end_x_offset *= 2.0;
            }
        }
        let mut start_x = g.boxes[start_bbox].absolute_position().x - start_x_offset;
        let mut stop_x = g.boxes[end_bbox].absolute_position().x + end_x_offset;
        if start_x > stop_x {
            std::mem::swap(&mut start_x, &mut stop_x); // #1281
        }
        // `PositionAndShape.Size.width = ...` writes into the size object
        let psi = g[vf_octave_shift].position_and_shape;
        let height = g.boxes[psi].size().height;
        g.boxes[psi].set_size(SizeF2D::new(stop_x - start_x, height));

        let text_bracket =
            GraphicalOctaveShift::get_text_bracket(g, vf_octave_shift).expect("octave shift without start note");
        let font_size = text_bracket.font.size / 10.0;
        let stave = g.vf[text_bracket.start].get_stave().expect("TextBracket start note without stave");
        if text_bracket.position == TextBracketPosition::Top {
            let headroom =
                SkyBottomLineCalculator::get_sky_line_min_in_range(g, parent_staffline, start_x, stop_x).ceil();
            if headroom == f64::INFINITY {
                return; // would make VexFlow fail
            }
            g.vf[stave].options.top_text_position = headroom.abs();
            throw(SkyBottomLineCalculator::update_sky_line_in_range(
                g,
                parent_staffline,
                start_x,
                stop_x,
                headroom - font_size * 2.0,
            ));
        } else {
            let footroom = SkyBottomLineCalculator::get_bottom_line_max_in_range(g, parent_staffline, start_x, stop_x);
            if footroom == f64::INFINITY {
                return;
            }
            g.vf[stave].options.bottom_text_position = footroom;
            throw(SkyBottomLineCalculator::update_bottom_line_in_range(
                g,
                parent_staffline,
                start_x,
                stop_x,
                footroom + font_size * 1.5,
            ));
        }
    }

    /// Word repetitions (D.S., Coda, ...) go to the uppermost visible measure.
    pub fn calculate_word_repetition_instruction(
        &mut self,
        g: &mut GraphicalMusicSheet,
        repetition_instruction: RepetitionInstructionIx,
        measure_index: usize,
    ) {
        let uppermost_measure = g.measure_list[measure_index]
            .iter()
            .flatten()
            .copied()
            .find(|&m| g[m].parent_staff_line.is_some() && GraphicalMeasure::is_visible(g, m));
        if let Some(measure) = uppermost_measure {
            GraphicalMeasure::add_word_repetition(g, measure, repetition_instruction);
        }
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
        // VexFlowMusicSheetCalculator.clearRecreatedObjects
        g.staffline_note_calculator = VexflowStafflineNoteCalculator::default();
        for i in 0..g.measure_list.len() {
            for j in 0..g.measure_list[i].len() {
                if let Some(measure) = g.measure_list[i][j] {
                    GraphicalMeasure::clean(g, measure);
                }
            }
        }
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

    /// Creates the graphical slurs per staff line (a slur over a system break gets one per
    /// staff line), collects their staff entries and calculates their curves.
    pub fn calculate_slurs(&mut self, g: &mut GraphicalMusicSheet) {
        use crate::musical_score::graphical::graphical_slur::GraphicalSlur;
        let mut open_slurs_dict: HashMap<usize, Vec<GraphicalSlurIx>> = HashMap::new();
        for measure in g.measure_list[0].clone() {
            let measure = measure.expect("MeasureList[0] has an undefined measure");
            let staff = g[measure].parent_staff.expect("measure without parentStaff");
            open_slurs_dict.insert(g.sheet.staff(staff).id_in_music_sheet.expect("staff without id"), Vec::new());
        }
        let new_slur = |g: &mut GraphicalMusicSheet, slur: SlurIx| {
            g.slurs.push(GraphicalSlur::new(slur));
            GraphicalSlurIx::new(g.slurs.len() - 1)
        };

        for music_system in self.music_systems.clone() {
            for staff_line in g[music_system].staff_lines.clone() {
                let staff_id = g.sheet.staff(g[staff_line].parent_staff).id_in_music_sheet.expect("staff without id");
                let mut open_graphical_slurs =
                    open_slurs_dict.remove(&staff_id).expect("no open slur list for the staff (undefined.length)");
                // a slur reaching out of the last system continues in this one
                for open_slur in open_graphical_slurs.iter_mut() {
                    let new_g_slur = new_slur(g, g[*open_slur].slur);
                    g[staff_line].add_slur_to_staffline(new_g_slur);
                    *open_slur = new_g_slur;
                }
                for graphical_measure in g[staff_line].measures.clone() {
                    for graphical_staff_entry in g[graphical_measure].staff_entries.clone() {
                        for graphical_voice_entry in g[graphical_staff_entry].graphical_voice_entries.clone() {
                            for graphical_note in g[graphical_voice_entry].notes.clone() {
                                let source_note = g[graphical_note].source_note;
                                for slur in g.sheet.note(source_note).slurs.clone() {
                                    let (start_note, end_note) =
                                        (g.sheet.slur(slur).start_note, g.sheet.slur(slur).end_note);
                                    // open slurs, e.g. of files with only the first page
                                    let (Some(start_note), Some(end_note)) = (start_note, end_note) else {
                                        continue;
                                    };
                                    if start_note == source_note {
                                        let g_slur = new_slur(g, slur);
                                        open_graphical_slurs.push(g_slur);
                                        g[staff_line].add_slur_to_staffline(g_slur);
                                    }
                                    if end_note == source_note
                                        && let Some(index) =
                                            open_graphical_slurs.iter().position(|&s| g[s].slur == slur)
                                    {
                                        let g_slur = open_graphical_slurs[index];
                                        if !g[g_slur].staff_entries.contains(&graphical_staff_entry) {
                                            g[g_slur].staff_entries.push(graphical_staff_entry);
                                        }
                                        open_graphical_slurs.remove(index);
                                    }
                                }
                            }
                        }
                        for &g_slur in &open_graphical_slurs {
                            if !g[g_slur].staff_entries.contains(&graphical_staff_entry) {
                                g[g_slur].staff_entries.push(graphical_staff_entry);
                            }
                        }
                    }
                }
                open_slurs_dict.insert(staff_id, open_graphical_slurs);
            }
        }

        for music_system in self.music_systems.clone() {
            for staff_line in g[music_system].staff_lines.clone() {
                // `staffLine.GraphicalSlurs.sort(GraphicalSlur.Compare)` sorts in place
                let mut sorted_g_slurs = g[staff_line].graphical_slurs.clone();
                let compare = |a: &GraphicalSlurIx, b: &GraphicalSlurIx| match GraphicalSlur::compare(g, *a, *b) {
                    std::cmp::Ordering::Less => -1.0,
                    std::cmp::Ordering::Equal => 0.0,
                    std::cmp::Ordering::Greater => 1.0,
                };
                if sorted_g_slurs.len() < 64 {
                    crate::open_sheet_music_display::cursor::v8_sort_small(&mut sorted_g_slurs, compare);
                } else {
                    // DIVERGENCE: V8's TimSort merges are not reproduced; the stable sort gives the same
                    // order for a consistent comparator (GraphicalSlur.Compare is not one for empty slurs)
                    sorted_g_slurs.sort_by(|a, b| compare(a, b).partial_cmp(&0.0).expect("comparator result"));
                }
                g[staff_line].graphical_slurs = sorted_g_slurs.clone();
                for g_slur in sorted_g_slurs {
                    // crossed slurs are handled later
                    if g.sheet.slur(g[g_slur].slur).is_crossed(&g.sheet) {
                        continue;
                    }
                    GraphicalSlur::calculate_curve(g, g_slur);
                }
            }
        }
    }

    /// Creates the glissandi per staff line like `calculate_slurs`; on tab staves they become
    /// VexFlow tab slides.
    pub fn calculate_glissandi(&mut self, g: &mut GraphicalMusicSheet) {
        use crate::musical_score::graphical::graphical_glissando::GraphicalGlissando;
        use pauta_engrave::tabslide::TabSlide;
        let mut open_gliss_dict: HashMap<usize, Vec<GraphicalGlissandoIx>> = HashMap::new();
        for measure in g.measure_list[0].clone() {
            let measure = measure.expect("MeasureList[0] has an undefined measure");
            let staff = g[measure].parent_staff.expect("measure without parentStaff");
            open_gliss_dict.insert(g.sheet.staff(staff).id_in_music_sheet.expect("staff without id"), Vec::new());
        }
        let new_gliss = |g: &mut GraphicalMusicSheet, glissando: GlissandoIx| {
            g.glissandi.push(GraphicalGlissando::new(glissando));
            GraphicalGlissandoIx::new(g.glissandi.len() - 1)
        };

        for music_system in self.music_systems.clone() {
            for staff_line in g[music_system].staff_lines.clone() {
                let staff_id = g.sheet.staff(g[staff_line].parent_staff).id_in_music_sheet.expect("staff without id");
                let mut open_glissandi =
                    open_gliss_dict.remove(&staff_id).expect("no open glissando list for the staff (undefined.length)");
                for open_gliss in open_glissandi.iter_mut() {
                    let new_g = new_gliss(g, g[*open_gliss].glissando);
                    StaffLine::add_glissando_to_staffline(g, staff_line, new_g);
                    *open_gliss = new_g;
                }
                for graphical_measure in g[staff_line].measures.clone() {
                    for graphical_staff_entry in g[graphical_measure].staff_entries.clone() {
                        for graphical_voice_entry in g[graphical_staff_entry].graphical_voice_entries.clone() {
                            for graphical_note in g[graphical_voice_entry].notes.clone() {
                                let source_note = g[graphical_note].source_note;
                                let Some(gliss) = g.sheet.note(source_note).glissando else { continue };
                                let (start_note, end_note) =
                                    (g.sheet.glissando(gliss).start_note, g.sheet.glissando(gliss).end_note);
                                let Some(end_note) = end_note else { continue };
                                if start_note == source_note {
                                    let g_gliss = new_gliss(g, gliss);
                                    open_glissandi.push(g_gliss);
                                    StaffLine::add_glissando_to_staffline(g, staff_line, g_gliss);
                                }
                                if end_note == source_note
                                    && let Some(index) = open_glissandi.iter().position(|&x| g[x].glissando == gliss)
                                {
                                    let g_gliss = open_glissandi[index];
                                    if !g[g_gliss].staff_entries.contains(&graphical_staff_entry) {
                                        g[g_gliss].staff_entries.push(graphical_staff_entry);
                                    }
                                    open_glissandi.remove(index);
                                }
                            }
                        }
                        for &g_gliss in &open_glissandi {
                            if !g[g_gliss].staff_entries.contains(&graphical_staff_entry) {
                                g[g_gliss].staff_entries.push(graphical_staff_entry);
                            }
                        }
                    }
                }
                open_gliss_dict.insert(staff_id, open_glissandi);
            }
        }

        for music_system in self.music_systems.clone() {
            for staff_line in g[music_system].staff_lines.clone() {
                let is_tab = g.sheet.staff(g[staff_line].parent_staff).is_tab;
                for g_gliss in g[staff_line].graphical_glissandi.clone() {
                    if !is_tab {
                        continue; // the line is calculated elsewhere
                    }
                    let gliss = g[g_gliss].glissando;
                    let start_note = g.sheet.glissando(gliss).start_note;
                    let end_note = g.sheet.glissando(gliss).end_note.expect("glissando without end note");
                    let first_entry = *g[g_gliss].staff_entries.first().expect("glissando without staff entries");
                    let last_entry = *g[g_gliss].staff_entries.last().expect("glissando without staff entries");
                    let vf_start_note =
                        GraphicalStaffEntry::find_graphical_note_from_note(g, first_entry, Some(start_note));
                    let vf_end_note = GraphicalStaffEntry::find_graphical_note_from_note(g, last_entry, Some(end_note));
                    if vf_start_note.is_none() && vf_end_note.is_none() {
                        return; // would make VexFlow fail
                    }
                    let fret =
                        |n: NoteIx| g.sheet.note(n).tab.as_ref().expect("tab glissando on a non-TabNote").fret_number;
                    let slide_direction = if fret(start_note) > fret(end_note) { -1.0 } else { 1.0 };
                    let start_stemmable = vf_start_note.and_then(|n| g[n].vf.vfnote).map(|(note, _)| note);
                    let end_stemmable = vf_end_note.and_then(|n| g[n].vf.vfnote).map(|(note, _)| note);
                    if start_stemmable.is_none() && end_stemmable.is_none() {
                        // graphical notes without VexFlow notes (VexFlow throws); OSMD always has them
                        continue;
                    }
                    let vf_tie = TabSlide::new(
                        TieNotes {
                            first_note: start_stemmable,
                            last_note: end_stemmable,
                            first_indices: if start_stemmable.is_some() { vec![0] } else { Vec::new() },
                            last_indices: if end_stemmable.is_some() { vec![0] } else { Vec::new() },
                        },
                        slide_direction,
                    );
                    // ALIAS: OSMD pushes the same TabSlide into both measures' vfTies (drawn twice)
                    if let Some(n) = vf_start_note {
                        let start_measure = measure_of_note(g, n);
                        g[start_measure].vf.vf_ties.push(vf_tie.clone());
                        g[g_gliss].vf.vf_tie = Some(vf_tie.clone());
                    }
                    if let Some(n) = vf_end_note {
                        let end_measure = measure_of_note(g, n);
                        g[end_measure].vf.vf_ties.push(vf_tie.clone());
                        g[g_gliss].vf.vf_tie = Some(vf_tie);
                    }
                }
            }
        }
    }

    /// The instantaneous and continuous dynamics of a multi expression.
    pub fn calculate_dynamic_expressions_for_multi_expression(
        &mut self,
        g: &mut GraphicalMusicSheet,
        multi_expression: MultiExpressionIx,
        measure_index: usize,
        staff_index: usize,
    ) {
        use crate::musical_score::graphical::graphical_instantaneous_dynamic_expression::GraphicalInstantaneousDynamicExpression;
        let rules = &g.sheet.rules;
        if (measure_index as f64) < rules.min_measure_to_draw_index
            || (measure_index as f64) > rules.max_measure_to_draw_index
        {
            return;
        }
        let me = g.sheet.multi_expression(multi_expression);
        let absolute_timestamp = me.absolute_timestamp(&g.sheet);
        let instantaneous_dynamic = me.instantaneous_dynamic;
        let continuous_dynamic = me.starting_continuous_dynamic;
        let start_measure = g.measure_list[measure_index][staff_index].expect("MeasureList[measureIndex][staffIndex]");
        let staff_line = g[start_measure].parent_staff_line.expect("measure without ParentStaffLine");

        let use_staff_entry_border_left =
            continuous_dynamic.is_some_and(|cd| !g.sheet.continuous_dynamic_expression(cd).is_start_of_soft_accent);
        let multi_staff = StaffLine::is_part_of_multi_staff_instrument(g, staff_line);
        let mut dynamic_start_position = self.get_relative_position_in_staff_line_from_timestamp(
            g,
            absolute_timestamp,
            staff_index,
            staff_line,
            multi_staff,
            f64::NAN, // undefined
            use_staff_entry_border_left,
        );
        if dynamic_start_position.x <= 0.0 {
            dynamic_start_position.x = g[start_measure].begin_instructions_width + g.sheet.rules.rhythm_right_margin;
        }

        if let Some(instantaneous_dynamic) = instantaneous_dynamic {
            let graphical_instantaneous_dynamic =
                GraphicalInstantaneousDynamicExpression::create(g, instantaneous_dynamic, staff_line, start_measure);
            self.calculate_graphical_instantaneous_dynamic_expression(
                g,
                graphical_instantaneous_dynamic,
                dynamic_start_position,
                absolute_timestamp,
            );
            let psi = g[graphical_instantaneous_dynamic].position_and_shape;
            self.dynamic_expression_map.insert(map_key(absolute_timestamp.real_value()), psi);
        }
        if let Some(continuous_dynamic) = continuous_dynamic {
            let parent_source_measure = g[start_measure].parent_source_measure;
            let graphical_continuous_dynamic = GraphicalContinuousDynamicExpression::create(
                g,
                continuous_dynamic,
                staff_line,
                parent_source_measure,
                None,
            );
            let source = g.sheet.continuous_dynamic_expression(continuous_dynamic);
            let (is_soft_accent, has_end) = (source.is_start_of_soft_accent, source.end_multi_expression.is_some());
            {
                let payload = Self::continuous_dynamic_payload(g, graphical_continuous_dynamic);
                payload.start_measure = Some(start_measure);
                payload.is_soft_accent = is_soft_accent;
            }
            let is_verbal = GraphicalContinuousDynamicExpression::is_verbal(g, graphical_continuous_dynamic);
            if !is_verbal && has_end {
                // OSMD catches and ignores errors here (e.g. a draw range that cuts the wedge)
                let mut start = dynamic_start_position;
                let _ = catch_unwind(AssertUnwindSafe(|| {
                    self.calculate_graphical_continuous_dynamic(g, graphical_continuous_dynamic, &mut start);
                    GraphicalContinuousDynamicExpression::update_sky_bottom_line(g, graphical_continuous_dynamic)
                }));
            } else if is_verbal {
                self.calculate_graphical_verbal_continuous_dynamic(
                    g,
                    graphical_continuous_dynamic,
                    dynamic_start_position,
                );
            }
            // else: OSMD logs a warning
        }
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
            // metronome marks have no label: `new Label(undefined)` takes the default text ""
            let text = entry.label.clone().unwrap_or_default();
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

    /// A metronome mark as `VF.StaveTempo` on the measure's stave.
    pub fn create_metronome_mark(
        &mut self,
        g: &mut GraphicalMusicSheet,
        metronome_expression: InstantaneousTempoExpressionIx,
    ) {
        use crate::musical_score::graphical::vex_flow::vex_flow_converter;
        use crate::musical_score::voice_data::note_type::NoteTypeHandler;
        use pauta_engrave::stavemodifier::StaveModifierKind;
        use pauta_engrave::stavetempo::Tempo;
        let expression = g.sheet.instantaneous_tempo_expression(metronome_expression).clone();
        // the measure number is 0 for a pickup measure
        let multi_tempo = g.sheet.multi_tempo_expression(expression.base.parent_multi_tempo_expression);
        let measure_number = g.sheet.source_measures[multi_tempo.source_measure.ix()].measure_number as i64;
        let staff_number = js_max(expression.base.staff_number - 1.0, 0.0) as usize;
        let vf_measure = g
            .find_graphical_measure_by_measure_number(measure_number, staff_number)
            .expect("createMetronomeMark: no measure with that number");
        let first_metronome_mark = g.measure_list[0][0] == Some(vf_measure);
        if g[vf_measure].has_metronome_mark {
            return; // one metronome mark per measure
        }
        let vf_stave = GraphicalMeasure::get_vf_stave(g, vf_measure);
        let mut vexflow_duration = "q".to_string();
        if let Some(beat_unit) = expression.beat_unit.as_deref().filter(|b| !b.is_empty()) {
            let duration = NoteTypeHandler::get_note_duration_from_type(beat_unit).expect("unknown beat unit");
            vexflow_duration = vex_flow_converter::durations(&duration, false).swap_remove(0);
        }

        let mut y_shift = g.sheet.rules.metronome_mark_y_shift;
        let parent_measure = expression.base.base.parent_measure.expect("tempo expression without parentMeasure");
        let mut has_expressions_above_staffline = false;
        for &tempo_expression in &g.sheet.source_measures[parent_measure.ix()].tempo_expressions {
            let mte = g.sheet.multi_tempo_expression(tempo_expression);
            let is_metronome_expression = mte.instantaneous_tempo.is_some_and(|it| {
                g.sheet.instantaneous_tempo_expression(it).tempo_type == Some(TempoType::MetronomeMark)
            });
            if mte.get_placement_of_first_entry(&g.sheet) == PlacementEnum::Above && !is_metronome_expression {
                has_expressions_above_staffline = true;
                break;
            }
        }
        if has_expressions_above_staffline {
            y_shift -= 1.4;
        }
        let skyline_staff_line = g.measure_list[0][0].and_then(|m| g[m].parent_staff_line);
        let tempo = Tempo {
            name: None,
            duration: Some(vexflow_duration),
            dots: if expression.dotted { 1.0 } else { 0.0 },
            bpm: Some(expression.tempo_in_bpm()),
        };
        g.vf[vf_stave].set_tempo(tempo, y_shift * UNIT_IN_PIXELS);
        let x_shift = if first_metronome_mark { g.sheet.rules.metronome_mark_x_shift * UNIT_IN_PIXELS } else { 0.0 };
        if let Some(last) = g.vf[vf_stave].modifiers.last_mut()
            && let StaveModifierKind::StaveTempo(stave_tempo) = &mut last.kind
        {
            stave_tempo.set_shift_x(x_shift);
        }
        g[vf_measure].has_metronome_mark = true;
        // instead of a box for the metronome mark: keep the lyricist clear of it
        if let Some(staff_line) = skyline_staff_line
            && let Some(skyline) = g[staff_line].sky_bottom_line.sky_line.as_mut()
        {
            let first = skyline.first().copied().unwrap_or(f64::NAN);
            let value = js_min(first, -4.5 + y_shift);
            if skyline.is_empty() {
                skyline.push(value);
            } else {
                skyline[0] = value;
            }
        }
    }

    /// `VexFlowMeasure.graphicalMeasureCreatedCalculations`: the VexFlow notes, voices, beams and
    /// tuplets of the measure.
    pub fn graphical_measure_created_calculations(&mut self, g: &mut GraphicalMusicSheet, measure: GraphicalMeasureIx) {
        GraphicalMeasure::graphical_measure_created_calculations(g, measure);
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
    fn lyrics_link_their_word_and_elongate_the_measure() {
        use crate::musical_score::graphical::graphical_staff_entry::GraphicalStaffEntry;
        let lyric = |syllabic: &str, text: &str| {
            format!(
                "<note><pitch><step>C</step><octave>5</octave></pitch><duration>1</duration><type>quarter</type>                 <lyric number=\"1\"><syllabic>{syllabic}</syllabic><text>{text}</text></lyric></note>"
            )
        };
        let measure = format!(
            "<measure number=\"1\"><attributes><divisions>1</divisions><time><beats>2</beats><beat-type>4</beat-type>             </time><clef><sign>G</sign><line>2</line></clef></attributes>{}{}</measure>",
            lyric("begin", "Wonderful"),
            lyric("end", "ly")
        );
        let mut l = laid_out(&score(&measure));
        let m = l.measures[0];
        let mut calc = MusicSheetCalculator::new();
        let mut open_words = Vec::new();
        let containers = l.g.sheet.source_measures[0].vertical_source_staff_entry_containers.clone();
        let mut entries = Vec::new();
        for (k, vc) in containers.into_iter().enumerate() {
            let sse = l.g.sheet.vertical_container(vc).staff_entries[0].unwrap();
            let gse = GraphicalStaffEntry::create(&mut l.g, m, Some(sse), None);
            l.g[m].staff_entries.push(gse);
            let bb = l.g[gse].position_and_shape;
            l.g.boxes[bb].set_relative_x(1.0 + 2.0 * k as f64);
            let ve = l.g.sheet.source_staff_entry(sse).voice_entries[0];
            calc.handle_voice_entry_lyrics(&mut l.g, ve, gse, &mut open_words);
            entries.push(gse);
        }
        // both syllables found their word, which then left the open lists
        let (first, second) = (l.g[entries[0]].lyrics_entries[0], l.g[entries[1]].lyrics_entries[0]);
        let word = l.g[first].graphical_lyric_word.expect("word");
        assert_eq!(l.g[second].graphical_lyric_word, Some(word));
        assert!(l.g[word].is_filled());
        assert!(open_words.is_empty() && calc.graphical_lyric_words.is_empty());

        let width =
            |l: &Laid, e: GraphicalLyricEntryIx| l.g.boxes[l.g[l.g[e].graphical_label].position_and_shape].size().width;
        let rules = &l.g.sheet.rules;
        // "Won..." (left aligned) at x 1 must end before 10 * factor, minus the allowed overlap less the dash
        let first_needed = (width(&l, first) - (rules.lyric_overlap_allowed_into_next_measure - 1.5)) / (10.0 - 1.0);
        let second_needed = (width(&l, first) + rules.between_syllable_minimum_distance) / 2.0;
        let second_end = (width(&l, second) - rules.lyric_overlap_allowed_into_next_measure) / (10.0 - 3.0);
        let expected = first_needed.max(second_needed).max(second_end).max(1.0);
        let factor = calc.calculate_elongation_factor_from_staff_entries(&l.g, &entries, 10.0, 1.0, 1);
        assert!((factor - expected).abs() < 1e-12, "{factor} {expected}");
        assert!(factor > 1.0);
        let widened = calc.calculate_measure_width_from_staff_entries(&mut l.g, &[Some(m)], 10.0);
        assert_eq!(widened, 10.0 * factor.min(l.g.sheet.rules.maximum_lyrics_elongation_factor));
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

/// `MusicSheetCalculator.ts` from `handleVoiceEntry` to the end (lines 2131-3974).
mod part2 {
    use super::MusicSheetCalculator;
    use crate::common::data_objects::fraction::js_round;
    use crate::common::data_objects::{Fraction, PointF2D};
    use crate::common::enums::TextAlignmentEnum;
    use crate::common::js::{js_max, js_min};
    use crate::musical_score::graphical::accidental_calculator::AccidentalCalculator;
    use crate::musical_score::graphical::bounding_box::ColDirEnum;
    use crate::musical_score::graphical::graphical_label::GraphicalLabel;
    use crate::musical_score::graphical::graphical_line::GraphicalLine;
    use crate::musical_score::graphical::graphical_measure::GraphicalMeasure;
    use crate::musical_score::graphical::graphical_music_sheet::GraphicalMusicSheet;
    use crate::musical_score::graphical::graphical_note::GraphicalNote;
    use crate::musical_score::graphical::graphical_object::GraphicalObjectRef;
    use crate::musical_score::graphical::graphical_staff_entry::GraphicalStaffEntry;
    use crate::musical_score::graphical::ix::*;
    use crate::musical_score::graphical::octave_shift_params::OctaveShiftParams;
    use crate::musical_score::graphical::sky_bottom_line_calculator::SkyBottomLineCalculator;
    use crate::musical_score::graphical::vex_flow::vex_flow_graphical_symbol_factory as symbol_factory;
    use crate::musical_score::graphical::vex_flow::vexflow_staffline_note_calculator::VexflowStafflineNoteCalculator;
    use crate::musical_score::ix::*;
    use crate::musical_score::label::Label;
    use crate::musical_score::voice_data::expressions::{OctaveEnum, PlacementEnum};
    use crate::musical_score::voice_data::instructions::clef_instruction::{ClefEnum, ClefInstruction, MidiInstrument};
    use crate::musical_score::voice_data::instructions::key_instruction::KeyInstruction;
    use crate::musical_score::voice_data::instructions::repetition_instruction::{
        AlignmentType, RepetitionInstruction, RepetitionInstructionEnum,
    };
    use crate::musical_score::voice_data::instructions::technical_instruction::TechnicalInstructionType;
    use crate::musical_score::voice_data::notehead::NoteHeadShape;
    use crate::musical_score::voice_data::voice_entry::StemDirectionType;
    use crate::musical_score::voice_data::{
        Note, SourceStaffEntry, VerticalSourceStaffEntryContainer, Voice, VoiceEntry,
    };
    use crate::open_sheet_music_display::osmd_options::FillEmptyMeasuresWithWholeRests;

    /// The debug form of the transpose plugin (so the calculator stays `Debug`).
    impl std::fmt::Debug for dyn crate::musical_score::interfaces::ITransposeCalculator {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("ITransposeCalculator")
        }
    }

    /// `Number.MAX_SAFE_INTEGER`.
    const MAX_SAFE_INTEGER: f64 = 9007199254740991.0;

    fn instrument_is_percussion(g: &GraphicalMusicSheet, staff: StaffIx) -> bool {
        let instrument = g.sheet.staff(staff).parent_instrument;
        g.sheet.instrument(instrument).midi_instrument_id() == Some(MidiInstrument::Percussion)
    }

    fn label_box(g: &GraphicalMusicSheet, label: GraphicalLabelIx) -> BoundingBoxIx {
        g[label].position_and_shape
    }

    /// The parent staff line of a staff entry's measure.
    fn staff_line_of(g: &GraphicalMusicSheet, gse: GraphicalStaffEntryIx) -> Option<StaffLineIx> {
        g[g[gse].parent_measure].parent_staff_line
    }

    fn rel(g: &GraphicalMusicSheet, bb: BoundingBoxIx) -> PointF2D {
        g.boxes[bb].relative_position()
    }

    impl MusicSheetCalculator {
        #[allow(clippy::too_many_arguments)]
        pub fn handle_voice_entry(
            &mut self,
            g: &mut GraphicalMusicSheet,
            voice_entry: VoiceEntryIx,
            graphical_staff_entry: GraphicalStaffEntryIx,
            accidental_calculator: &mut AccidentalCalculator,
            open_lyric_words: &mut Vec<LyricsWordIx>,
            active_clef: &ClefInstruction,
            open_tuplets: &mut Vec<TupletIx>,
            open_beams: &mut Vec<BeamIx>,
            octave_shift_value: OctaveEnum,
            staff_index: usize,
            linked_notes: Option<&[NoteIx]>,
            source_staff_entry: Option<SourceStaffEntryIx>,
        ) -> OctaveEnum {
            let _ = staff_index;
            let ve = g.sheet.voice_entry(voice_entry);
            if ve.stem_direction_xml != StemDirectionType::Undefined && g.sheet.rules.set_wanted_stem_direction_by_xml {
                let xml = ve.stem_direction_xml;
                g.sheet.voice_entry_mut(voice_entry).wanted_stem_direction = xml;
            } else {
                Self::calculate_stem_direction_from_voices(g, voice_entry);
            }
            let gve = GraphicalStaffEntry::find_or_create_graphical_voice_entry(g, graphical_staff_entry, voice_entry);
            g[gve].octave_shift_value = Some(octave_shift_value);
            let tab_staff_entry = g[graphical_staff_entry].tab_staff_entry;
            let graphical_tab_voice_entry = tab_staff_entry
                .map(|tse| GraphicalStaffEntry::find_or_create_graphical_voice_entry(g, tse, voice_entry));

            let notes = g.sheet.voice_entry(voice_entry).notes.clone();
            let is_grace = g.sheet.voice_entry(voice_entry).is_grace;
            for note in notes {
                if let Some(sse) = source_staff_entry
                    && g.sheet.source_staff_entry(sse).staff_entry_link.is_some()
                    && let Some(linked) = linked_notes
                    && linked.contains(&note)
                {
                    continue;
                }
                let graphical_note = if is_grace {
                    symbol_factory::create_grace_note(g, note, gve, active_clef.clone(), octave_shift_value)
                } else {
                    let gn = symbol_factory::create_note(g, note, gve, active_clef.clone(), octave_shift_value, None);
                    Self::staffline_note_calculator_track_note(g, gn);
                    gn
                };
                if g.sheet.note(note).pitch.is_some() {
                    self.check_note_for_accidental(
                        g,
                        graphical_note,
                        accidental_calculator,
                        active_clef,
                        octave_shift_value,
                    );
                }
                let bb = g[graphical_note].position_and_shape;
                Self::reset_y_position_for_lead_sheet(g, bb);
                GraphicalStaffEntry::add_graphical_note_to_list_at_correct_y_position(g, gve, graphical_note);
                g.boxes.calculate_bounding_box(bb, None);
                if !g.lead_sheet {
                    let n = g.sheet.note(note);
                    let (beam, tuplet, print_object, is_tab) = (n.beam, n.tuplet, n.print_object, n.tab.is_some());
                    if let Some(beam) = beam
                        && print_object
                        && (!is_tab || g.sheet.rules.tab_beams_rendered)
                    {
                        self.handle_beam(g, graphical_note, beam, open_beams);
                    }
                    if let Some(tuplet) = tuplet
                        && print_object
                    {
                        self.handle_tuplet(g, graphical_note, tuplet, open_tuplets);
                    }
                }

                if let (Some(tab_gve), Some(tse)) = (graphical_tab_voice_entry, tab_staff_entry) {
                    let graphical_tab_note =
                        symbol_factory::create_note(g, note, tab_gve, active_clef.clone(), octave_shift_value, None);
                    let _ = tse;
                    GraphicalStaffEntry::add_graphical_note_to_list_at_correct_y_position(
                        g,
                        tab_gve,
                        graphical_tab_note,
                    );
                    let tbb = g[graphical_tab_note].position_and_shape;
                    g.boxes.calculate_bounding_box(tbb, None);
                    if !g.lead_sheet
                        && let Some(tuplet) = g.sheet.note(note).tuplet
                    {
                        self.handle_tuplet(g, graphical_tab_note, tuplet, open_tuplets);
                    }
                }
            }
            let ve = g.sheet.voice_entry(voice_entry);
            if !ve.articulations.is_empty() {
                let articulations = ve.articulations.clone();
                self.handle_voice_entry_articulations(g, &articulations, voice_entry, graphical_staff_entry);
            }
            let ve = g.sheet.voice_entry(voice_entry);
            if !ve.technical_instructions.is_empty() {
                let technical_instructions = ve.technical_instructions.clone();
                self.handle_voice_entry_technical_instructions(
                    g,
                    &technical_instructions,
                    voice_entry,
                    graphical_staff_entry,
                );
            }
            if !g.sheet.voice_entry(voice_entry).lyrics_entries.is_empty() {
                self.handle_voice_entry_lyrics(g, voice_entry, graphical_staff_entry, open_lyric_words);
            }
            if let Some(ornament_container) = g.sheet.voice_entry(voice_entry).ornament_container.clone() {
                self.handle_voice_entry_ornaments(g, &ornament_container, voice_entry, graphical_staff_entry);
            }
            octave_shift_value
        }

        /// `MusicSheetCalculator.stafflineNoteCalculator.trackNote(graphicalNote)`.
        pub fn staffline_note_calculator_track_note(g: &mut GraphicalMusicSheet, graphical_note: GraphicalNoteIx) {
            VexflowStafflineNoteCalculator::track_note(g, graphical_note);
        }

        /// `MusicSheetCalculator.stafflineNoteCalculator.getStafflineUniquePositionCount(staffIndex)`.
        pub fn staffline_note_calculator_get_staffline_unique_position_count(
            g: &GraphicalMusicSheet,
            staff_index: usize,
        ) -> f64 {
            g.staffline_note_calculator.get_staffline_unique_position_count(staff_index) as f64
        }

        pub fn reset_y_position_for_lead_sheet(g: &mut GraphicalMusicSheet, psi: BoundingBoxIx) {
            if g.lead_sheet {
                let x = g.boxes[psi].relative_position().x;
                g.boxes[psi].set_relative_position(PointF2D::new(x, 0.0));
            }
        }

        pub fn layout_voice_entries(
            &mut self,
            g: &mut GraphicalMusicSheet,
            graphical_staff_entry: GraphicalStaffEntryIx,
            staff_index: usize,
        ) {
            let _ = staff_index;
            let bb = g[graphical_staff_entry].position_and_shape;
            g.boxes[bb].set_relative_position(PointF2D::new(0.0, 0.0));
            if !g.lead_sheet {
                let gves = g[graphical_staff_entry].graphical_voice_entries.clone();
                for gve in gves {
                    let mut graphical_notes = g[gve].notes.clone();
                    if graphical_notes.is_empty() {
                        continue;
                    }
                    let first = g.sheet.note(g[graphical_notes[0]].source_note);
                    let voice_entry = first.voice_entry;
                    let has_pitched_note = first.pitch.is_some();
                    self.layout_voice_entry(
                        g,
                        voice_entry,
                        &mut graphical_notes,
                        graphical_staff_entry,
                        has_pitched_note,
                    );
                    // ALIAS: OSMD passes `gve.notes` itself, so element replacements land in the entry
                    g[gve].notes = graphical_notes;
                }
            }
        }

        pub fn max_instr_name_label_length(&mut self, g: &mut GraphicalMusicSheet) -> f64 {
            let mut max_label_length: f64 = 0.0;
            for i in 0..g.sheet.instruments.len() {
                let instrument = &g.sheet.instruments[i];
                let first_voice_visible = instrument.voices.first().is_some_and(|&v| g.sheet.voice(v).visible);
                if instrument.name_label.print && !instrument.voices.is_empty() && first_voice_visible {
                    let mut rendered_label = instrument.name_label.clone();
                    if !g.sheet.rules.render_part_names {
                        rendered_label = Label::new("", rendered_label.text_alignment, rendered_label.font, true);
                    }
                    let height = g.sheet.rules.instrument_label_text_height;
                    let graphical_label =
                        GraphicalLabel::create(g, rendered_label, height, TextAlignmentEnum::LeftCenter, None);
                    GraphicalLabel::set_label_position_and_shape_borders(g, graphical_label);
                    let width = g.boxes[label_box(g, graphical_label)].margin_size().width;
                    max_label_length = js_max(max_label_length, width);
                }
            }
            if !g.sheet.rules.render_part_names {
                return 0.0;
            }
            max_label_length
        }

        pub fn calculate_sheet_label_bounding_boxes(&mut self, g: &mut GraphicalMusicSheet) {
            let default_color_title = g.sheet.rules.default_color_title.clone();
            let rules = &g.sheet.rules;
            let specs = [
                (g.sheet.title.clone(), rules.render_title, rules.sheet_title_height, TextAlignmentEnum::CenterBottom),
                (
                    g.sheet.subtitle.clone(),
                    rules.render_subtitle,
                    rules.sheet_subtitle_height,
                    TextAlignmentEnum::CenterCenter,
                ),
                (
                    g.sheet.composer.clone(),
                    rules.render_composer,
                    rules.sheet_composer_height,
                    TextAlignmentEnum::RightCenter,
                ),
                (
                    g.sheet.lyricist.clone(),
                    rules.render_lyricist,
                    rules.sheet_author_height,
                    TextAlignmentEnum::LeftCenter,
                ),
                (
                    g.sheet.copyright.clone(),
                    rules.render_copyright,
                    rules.sheet_copyright_height,
                    TextAlignmentEnum::CenterBottom,
                ),
            ];
            for (i, (label, render, height, alignment)) in specs.into_iter().enumerate() {
                let result = match label {
                    Some(label) if render => {
                        let graphical_label = GraphicalLabel::create(g, label, height, alignment, None);
                        g[graphical_label].label.is_credit_label = true;
                        g[graphical_label].label.color_default = default_color_title.clone();
                        Some(Some(graphical_label))
                    }
                    _ if !render => Some(None),
                    _ => None,
                };
                let Some(value) = result else { continue };
                match i {
                    0 => g.title = value,
                    1 => g.subtitle = value,
                    2 => g.composer = value,
                    3 => g.lyricist = value,
                    _ => g.copyright = value,
                }
                if let Some(graphical_label) = value {
                    GraphicalLabel::set_label_position_and_shape_borders(g, graphical_label);
                }
            }
        }

        pub fn check_measures_for_whole_rest_notes(&mut self, g: &mut GraphicalMusicSheet) {
            for system in self.music_systems.clone() {
                for staff_line in g[system].staff_lines.clone() {
                    for measure in g[staff_line].measures.clone() {
                        if g[measure].staff_entries.len() == 1 {
                            let gse = g[measure].staff_entries[0];
                            let gves = &g[gse].graphical_voice_entries;
                            if !gves.is_empty() && g[gves[0]].notes.len() == 1 {
                                let graphical_note = g[gves[0]].notes[0];
                                let note = g.sheet.note(g[graphical_note].source_note);
                                if note.pitch.is_none() && Fraction::of(1.0, 2.0).lt(&note.length) {
                                    self.layout_measure_with_whole_rest(g, graphical_note, gse, measure);
                                }
                            }
                        }
                    }
                }
            }
        }

        pub fn optimize_rest_note_placement(
            &mut self,
            g: &mut GraphicalMusicSheet,
            graphical_staff_entry: GraphicalStaffEntryIx,
            measure: GraphicalMeasureIx,
        ) {
            let gves = g[graphical_staff_entry].graphical_voice_entries.clone();
            if gves.is_empty() {
                return;
            }
            let voice1_notes = g[gves[0]].notes.clone();
            if voice1_notes.is_empty() {
                return;
            }
            let voice1_note1 = voice1_notes[0];
            let is_rest = |g: &GraphicalMusicSheet, n: GraphicalNoteIx| g.sheet.note(g[n].source_note).is_rest();
            let voice1_note1_is_rest = is_rest(g, voice1_note1);
            let entries = g[measure].staff_entries.clone();
            if gves.len() == 2 {
                let mut voice2_note1_is_rest = false;
                if let Some(&voice2_note1) = g[gves[1]].notes.first() {
                    voice2_note1_is_rest = is_rest(g, voice2_note1);
                }
                if voice1_note1_is_rest && voice2_note1_is_rest {
                    self.calculate_two_rest_notes_placement_with_collision_detection(g, graphical_staff_entry);
                } else if voice1_note1_is_rest || voice2_note1_is_rest {
                    self.calculate_rest_note_placement_with_collision_detection_from_graphical_note(
                        g,
                        graphical_staff_entry,
                    );
                }
            } else if voice1_note1_is_rest
                && entries.first() != Some(&graphical_staff_entry)
                && entries.last() != Some(&graphical_staff_entry)
            {
                let staff_entry_index =
                    entries.iter().position(|&e| e == graphical_staff_entry).expect("staff entry in its measure");
                let previous_staff_entry = entries[staff_entry_index - 1];
                let next_staff_entry = entries[staff_entry_index + 1];
                if g[previous_staff_entry].graphical_voice_entries.len() == 1 {
                    let pgve = g[previous_staff_entry].graphical_voice_entries[0];
                    let previous_note =
                        *g[pgve].notes.first().expect("optimizeRestNotePlacement: undefined previousNote");
                    let previous_beam = g.sheet.note(g[previous_note].source_note).beam;
                    if previous_beam.is_some() && g[next_staff_entry].graphical_voice_entries.len() == 1 {
                        let ngve = g[next_staff_entry].graphical_voice_entries[0];
                        let next_note = *g[ngve].notes.first().expect("optimizeRestNotePlacement: undefined nextNote");
                        let next_beam = g.sheet.note(g[next_note].source_note).beam;
                        if next_beam.is_some() && previous_beam == next_beam {
                            self.calculate_rest_note_placement_within_graphical_beam(
                                g,
                                graphical_staff_entry,
                                voice1_note1,
                                previous_note,
                                next_staff_entry,
                                next_note,
                            );
                            let bb = g[graphical_staff_entry].position_and_shape;
                            g.boxes.calculate_bounding_box(bb, None);
                        }
                    }
                }
            }
        }

        #[allow(clippy::too_many_arguments)]
        pub fn get_relative_position_in_staff_line_from_timestamp(
            &self,
            g: &GraphicalMusicSheet,
            timestamp: Fraction,
            vertical_index: usize,
            staff_line: StaffLineIx,
            multi_staff_instrument: bool,
            first_visible_measure_relative_x: f64,
            use_left_staff_entry_border: bool,
        ) -> PointF2D {
            let mut relative = PointF2D::default();
            let num_entries = g.vertical_graphical_staff_entry_containers.len() as f64;
            let index = g.get_interpolated_index_in_vertical_containers(timestamp);
            let left_index = js_min(index.floor(), num_entries - 1.0);
            let right_index = js_min(index.ceil(), num_entries - 1.0);
            if left_index < 0.0 {
                return relative;
            }
            let left_staff_entry = self.get_first_left_not_null_staff_entry_from_container(
                g,
                left_index as usize,
                vertical_index,
                multi_staff_instrument,
            );
            let right_staff_entry = self.get_first_right_not_null_staff_entry_from_container(
                g,
                right_index as usize,
                vertical_index,
                multi_staff_instrument,
            );
            if let (Some(left), Some(right)) = (left_staff_entry, right_staff_entry) {
                let left_bb = g[left].position_and_shape;
                let right_bb = g[right].position_and_shape;
                let left_measure_bb = g[g[left].parent_measure].position_and_shape;
                let right_measure_bb = g[g[right].parent_measure].position_and_shape;
                let mut measure_relative_x = rel(g, left_measure_bb).x;
                if first_visible_measure_relative_x > 0.0 {
                    measure_relative_x = first_visible_measure_relative_x;
                }
                let mut left_x = rel(g, left_bb).x + measure_relative_x;
                let mut right_x = rel(g, right_bb).x + rel(g, right_measure_bb).x;
                let right_ts = GraphicalStaffEntry::get_absolute_timestamp(g, right);
                let left_ts = GraphicalStaffEntry::get_absolute_timestamp(g, left);
                let end_after_right_staff_entry = timestamp.real_value() > right_ts.real_value();
                if first_visible_measure_relative_x > 0.0 {
                    right_x = rel(g, right_bb).x + measure_relative_x;
                } else if use_left_staff_entry_border
                    && (left_ts.real_value() == timestamp.real_value() || end_after_right_staff_entry)
                {
                    left_x = rel(g, left_bb).x + g.boxes[left_bb].border_left() + measure_relative_x;
                    right_x = left_x;
                }
                let mut timestamp_quotient = 0.0;
                if left != right {
                    let left_difference = Fraction::minus(timestamp, left_ts);
                    timestamp_quotient = left_difference.real_value() / Fraction::minus(right_ts, left_ts).real_value();
                }
                let left_line = staff_line_of(g, left);
                if left_line != staff_line_of(g, right) {
                    let staff_line_bb = g[staff_line].position_and_shape;
                    if left_line == Some(staff_line) {
                        right_x = g.boxes[staff_line_bb].size().width;
                    } else {
                        left_x = rel(g, staff_line_bb).x;
                    }
                }
                relative = PointF2D::new(left_x + (right_x - left_x) * timestamp_quotient, 0.0);
            }
            relative
        }

        pub fn get_relative_x_position_from_timestamp(&self, g: &GraphicalMusicSheet, timestamp: Fraction) -> f64 {
            let num_entries = g.vertical_graphical_staff_entry_containers.len() as f64;
            let index = g.get_interpolated_index_in_vertical_containers(timestamp);
            let discrete_index = js_max(0.0, js_min(js_round(index), num_entries - 1.0));
            let container = g.vertical_graphical_staff_entry_containers[discrete_index as usize];
            let gse = g[container]
                .get_first_non_null_staff_entry()
                .expect("getRelativeXPositionFromTimestamp: container without staff entry");
            rel(g, g[gse].position_and_shape).x + rel(g, g[g[gse].parent_measure].position_and_shape).x
        }

        pub fn calculate_page_labels(&mut self, g: &mut GraphicalMusicSheet, page: GraphicalMusicPageIx) {
            let page_bb = g[page].position_and_shape;
            let ignore_measures = |o: GraphicalObjectRef| matches!(o, GraphicalObjectRef::Measure(_));
            if g.sheet.rules.render_single_horizontal_staffline {
                g.boxes.calculate_bounding_box(page_bb, Some(&ignore_measures));
                g.sheet.page_width = g.boxes[page_bb].size().width;
            }

            let mut first_system_absolute_top_margin = 10.0;
            let mut last_system_absolute_bottom_margin = -1.0;
            if let (Some(&first), Some(&last)) = (g[page].music_systems.first(), g[page].music_systems.last()) {
                let fb = g[first].position_and_shape;
                first_system_absolute_top_margin = rel(g, fb).y + g.boxes[fb].border_top();
                let lb = g[last].position_and_shape;
                last_system_absolute_bottom_margin = rel(g, lb).y + g.boxes[lb].border_bottom();
            }
            let title = g.title;
            if let Some(title) = title
                && g.sheet.rules.render_title
            {
                let bb = label_box(g, title);
                g.boxes.set_parent(bb, page_bb);
                let mut relative = PointF2D::new(
                    g.sheet.page_width / 2.0,
                    g.sheet.rules.title_top_distance + g.sheet.rules.sheet_title_height,
                );
                if g.sheet.rules.render_single_horizontal_staffline {
                    relative.x = js_max(relative.x, g.boxes[bb].size().width);
                }
                g.boxes[bb].set_relative_position(relative);
                g[page].labels.push(title);
            }
            if let Some(subtitle) = g.subtitle
                && g.sheet.rules.render_title
                && g.sheet.rules.render_subtitle
            {
                let bb = label_box(g, subtitle);
                g.boxes.set_parent(bb, page_bb);
                let mut relative = PointF2D::new(g.sheet.page_width / 2.0, 0.0);
                if g.sheet.rules.render_single_horizontal_staffline {
                    let title =
                        title.expect("calculatePageLabels: subtitle without title (undefined.PositionAndShape)");
                    relative.x = rel(g, label_box(g, title)).x;
                }
                let rules = &g.sheet.rules;
                relative.y = rules.title_top_distance
                    + rules.sheet_title_height
                    + rules.sheet_minimum_distance_between_title_and_subtitle;
                if let Some(lines) = g[subtitle].text_lines.as_ref().map(Vec::len)
                    && lines > 1
                {
                    let lines = lines as f64;
                    relative.y += g.boxes[bb].border_bottom() * (lines - 1.0) / lines;
                }
                g.boxes[bb].set_relative_position(relative);
                g[page].labels.push(subtitle);
            }
            let mut composer_relative_y: Option<f64> = None;
            if let Some(composer) = g.composer
                && g.sheet.rules.render_composer
            {
                let bb = label_box(g, composer);
                g.boxes.set_parent(bb, page_bb);
                GraphicalLabel::set_label_position_and_shape_borders(g, composer);
                let mut relative = PointF2D::new(
                    g.sheet.page_width - g.sheet.rules.page_right_margin,
                    first_system_absolute_top_margin,
                );
                relative.y -= g.sheet.rules.system_composer_distance;
                if let Some(lines) = g[composer].text_lines.as_ref().map(Vec::len)
                    && lines > 1
                {
                    let lines = lines as f64;
                    relative.y -= g.boxes[bb].border_bottom() * (lines - 1.0) / lines;
                }
                composer_relative_y = Some(relative.y);
                g.boxes[bb].set_relative_position(relative);
                g[page].labels.push(composer);
            }
            if let Some(lyricist) = g.lyricist
                && g.sheet.rules.render_lyricist
            {
                let bb = label_box(g, lyricist);
                g.boxes.set_parent(bb, page_bb);
                GraphicalLabel::set_label_position_and_shape_borders(g, lyricist);
                let mut relative = PointF2D::new(g.sheet.rules.page_left_margin, first_system_absolute_top_margin);
                relative.y -= g.sheet.rules.system_lyricist_distance;
                relative.y += g.boxes[bb].border_bottom();
                relative.y = js_min(relative.y, composer_relative_y.unwrap_or(MAX_SAFE_INTEGER));
                g.boxes[bb].set_relative_position(relative);
                g[page].labels.push(lyricist);
            }
            if let Some(copyright) = g.copyright
                && g.sheet.rules.render_copyright
            {
                let bb = label_box(g, copyright);
                g.boxes.set_parent(bb, page_bb);
                GraphicalLabel::set_label_position_and_shape_borders(g, copyright);
                let mut relative = PointF2D::new(
                    g.boxes[page_bb].size().width / 2.0,
                    last_system_absolute_bottom_margin + g.sheet.rules.sheet_copyright_margin,
                );
                relative.y -= g.boxes[bb].border_top();
                g.boxes[bb].set_relative_position(relative);
                g[page].labels.push(copyright);
            }
            if g.sheet.rules.render_single_horizontal_staffline {
                g.boxes.calculate_bounding_box(page_bb, Some(&ignore_measures));
                g.sheet.page_width = g.boxes[page_bb].size().width;
            }
        }

        pub fn create_graphical_ties(&mut self, g: &mut GraphicalMusicSheet) {
            for measure_index in 0..g.sheet.source_measures.len() {
                let source_measure = &g.sheet.source_measures[measure_index];
                let complete_number_of_staves = source_measure.complete_number_of_staves();
                let containers = source_measure.vertical_source_staff_entry_containers.clone();
                for staff_index in 0..complete_number_of_staves {
                    for &container in &containers {
                        let Some(source_staff_entry) =
                            g.sheet.vertical_container(container).staff_entries.get(staff_index).copied().flatten()
                        else {
                            continue;
                        };
                        let start_staff_entry = g.find_graphical_staff_entry_from_measure_list(
                            staff_index,
                            measure_index,
                            source_staff_entry,
                        );
                        if let Some(start) = start_staff_entry {
                            // don't duplicate ties when calling render() again
                            g[start].graphical_ties.clear();
                            g[start].ties.clear();
                        }
                        let voice_entries = g.sheet.source_staff_entry(source_staff_entry).voice_entries.clone();
                        for voice_entry in voice_entries {
                            let notes = g.sheet.voice_entry(voice_entry).notes.clone();
                            for note in notes {
                                if let Some(tie) = g.sheet.note(note).tie {
                                    if g.sheet.tie(tie).notes.last() == Some(&note) {
                                        continue;
                                    }
                                    // OSMD's check for an already handled tie only `continue`s its own
                                    // inner loop, so it has no effect.
                                    self.handle_tie(g, tie, start_staff_entry, staff_index, measure_index);
                                }
                            }
                        }
                        self.set_tie_directions(g, start_staff_entry);
                    }
                }
            }
        }

        fn handle_tie(
            &mut self,
            g: &mut GraphicalMusicSheet,
            tie: TieIx,
            start_graphical_staff_entry: Option<GraphicalStaffEntryIx>,
            _staff_index: usize,
            _measure_index: usize,
        ) {
            let Some(start_graphical_staff_entry) = start_graphical_staff_entry else {
                return;
            };
            g[start_graphical_staff_entry].ties.push(tie);
            let mut start_gse = start_graphical_staff_entry;
            let tie_notes = g.sheet.tie(tie).notes.clone();
            for i in 1..tie_notes.len() {
                let start_note = GraphicalStaffEntry::find_tie_graphical_note_from_note(g, start_gse, tie_notes[i - 1]);
                let parent = g.sheet.note(tie_notes[i]).parent_staff_entry.expect("tie note without ParentStaffEntry");
                let Some(end_gse) = g.get_graphical_from_source_staff_entry(parent) else {
                    continue;
                };
                let end_note = GraphicalStaffEntry::find_tie_graphical_note_from_note(g, end_gse, tie_notes[i]);
                if let (Some(start_note), Some(end_note)) = (start_note, end_note) {
                    if !g.sheet.note(g[start_note].source_note).print_object
                        || !g.sheet.note(g[end_note].source_note).print_object
                    {
                        continue;
                    }
                    let graphical_tie =
                        self.create_graphical_tie(g, tie, start_gse, Some(end_gse), Some(start_note), Some(end_note));
                    g[start_gse].graphical_ties.push(graphical_tie);
                    // OSMD's inverted check: only pushes entries that are already in the list
                    if self.staff_entries_with_graphical_ties.contains(&start_gse) {
                        self.staff_entries_with_graphical_ties.push(start_gse);
                    }
                }
                start_gse = end_gse;
            }
        }

        fn set_tie_directions(&mut self, g: &mut GraphicalMusicSheet, staff_entry: Option<GraphicalStaffEntryIx>) {
            let Some(staff_entry) = staff_entry else {
                return;
            };
            let ties = g[staff_entry].ties.clone();
            if ties.len() == 1 {
                let tie = ties[0];
                if g.sheet.tie(tie).tie_direction == PlacementEnum::NotYetDefined {
                    let first = g.sheet.tie(tie).notes[0];
                    let voice = g.sheet.voice_entry(g.sheet.note(first).voice_entry).parent_voice;
                    let voice_id = g.sheet.voice(voice).voice_id();
                    if voice_id == 2.0 || voice_id == 6.0 {
                        g.sheet.tie_mut(tie).tie_direction = PlacementEnum::Below;
                    }
                }
            }
            if ties.len() > 1 {
                let half_tone = |g: &GraphicalMusicSheet, n: NoteIx| {
                    g.sheet.note(n).pitch.as_ref().expect("setTieDirections: tie note without Pitch").get_half_tone()
                };
                let mut highest_note: Option<NoteIx> = None;
                for &tie in &ties {
                    let tie_note = g.sheet.tie(tie).notes[0];
                    if highest_note.is_none_or(|h| half_tone(g, tie_note) > half_tone(g, h)) {
                        highest_note = Some(tie_note);
                    }
                }
                for &tie in &ties {
                    if g.sheet.tie(tie).tie_direction == PlacementEnum::NotYetDefined {
                        let first = g.sheet.tie(tie).notes[0];
                        g.sheet.tie_mut(tie).tie_direction =
                            if Some(first) == highest_note { PlacementEnum::Above } else { PlacementEnum::Below };
                    }
                }
            }
        }

        pub fn create_accidental_calculators(&mut self, g: &mut GraphicalMusicSheet) -> Vec<AccidentalCalculator> {
            let mut accidental_calculators = Vec::new();
            if let Some(first_source_measure) = g.sheet.get_first_source_measure() {
                let transpose_halftones = g.sheet.transpose;
                let staves = g.sheet.source_measure(first_source_measure).complete_number_of_staves();
                for i in 0..staves {
                    let mut accidental_calculator = AccidentalCalculator::new();
                    accidental_calculator.transpose = Some(transpose_halftones);
                    let first_entries = &g.sheet.source_measure(first_source_measure).first_instructions_staff_entries;
                    if let Some(Some(entry)) = first_entries.get(i).copied() {
                        for &instruction in &g.sheet.source_staff_entry(entry).instructions.clone() {
                            if let Some(original_key) = g.sheet.instruction(instruction).key() {
                                // a fresh key from keyTypeOriginal, so a previous transposition is undone (#1383)
                                let mut key = KeyInstruction::new(original_key.key_type_original, original_key.mode());
                                let staff_is_percussion =
                                    g.sheet.staves.get(i).is_some_and(|&s| instrument_is_percussion(g, s));
                                if transpose_halftones != 0.0
                                    && !staff_is_percussion
                                    && let Some(calc) = self.transpose_calculator.as_deref()
                                {
                                    calc.transpose_key(&mut key, transpose_halftones);
                                }
                                accidental_calculator.set_active_key_instruction(key);
                            }
                        }
                    }
                    accidental_calculators.push(accidental_calculator);
                }
            }
            accidental_calculators
        }

        pub fn calculate_vertical_containers_list(&mut self, g: &mut GraphicalMusicSheet) {
            let number_of_entries = g.measure_list[0].len();
            for i in 0..g.measure_list.len() {
                for j in 0..number_of_entries {
                    let Some(measure) = g.measure_list[i].get(j).copied().flatten() else {
                        continue;
                    };
                    for graphical_staff_entry in g[measure].staff_entries.clone() {
                        let ts = GraphicalStaffEntry::get_absolute_timestamp(g, graphical_staff_entry);
                        if let Some(vertical_container) = g.get_or_create_vertical_container(ts) {
                            let entries = &mut g[vertical_container].staff_entries;
                            if entries.len() <= j {
                                entries.resize(j + 1, None);
                            }
                            entries[j] = Some(graphical_staff_entry);
                            g[graphical_staff_entry].parent_vertical_container = Some(vertical_container);
                        }
                    }
                }
            }
        }

        pub fn set_indices_to_vertical_graphical_containers(&mut self, g: &mut GraphicalMusicSheet) {
            for i in 0..g.vertical_graphical_staff_entry_containers.len() {
                let c = g.vertical_graphical_staff_entry_containers[i];
                g[c].index = Some(i);
            }
        }

        /// Writes `SourceMeasure.allRests` and `VerticalMeasureList` (`g.vertical_measure_lists`).
        pub fn create_graphical_measures_for_source_measure(
            &mut self,
            g: &mut GraphicalMusicSheet,
            source_measure: SourceMeasureIx,
            accidental_calculators: &mut [AccidentalCalculator],
            open_lyric_words: &mut Vec<LyricsWordIx>,
            open_octave_shifts: &mut Vec<Option<OctaveShiftParams>>,
            active_clefs: &mut [ClefInstruction],
        ) -> Vec<Option<GraphicalMeasureIx>> {
            self.init_graphical_measures_creation(g);
            let mut vertical_measure_list = Vec::new();
            let mut open_beams: Vec<BeamIx> = Vec::new();
            let mut open_tuplets: Vec<TupletIx> = Vec::new();
            let mut staff_entry_links: Vec<StaffEntryLinkIx> = Vec::new();
            let mut rest_in_all_graphical_measures = true;
            let staves = g.sheet.source_measure(source_measure).complete_number_of_staves();
            #[allow(clippy::needless_range_loop)]
            for staff_index in 0..staves {
                let measure = self.create_graphical_measure(
                    g,
                    source_measure,
                    &mut open_tuplets,
                    &mut open_beams,
                    &mut accidental_calculators[staff_index],
                    active_clefs,
                    open_octave_shifts,
                    open_lyric_words,
                    staff_index,
                    &mut staff_entry_links,
                );
                rest_in_all_graphical_measures = rest_in_all_graphical_measures
                    && g[measure.expect("createGraphicalMeasuresForSourceMeasure: undefined.hasOnlyRests")]
                        .has_only_rests;
                vertical_measure_list.push(measure);
            }
            g.sheet.source_measure_mut(source_measure).all_rests = rest_in_all_graphical_measures;
            let index = source_measure.ix();
            if g.vertical_measure_lists.len() <= index {
                g.vertical_measure_lists.resize(index + 1, Vec::new());
            }
            g.vertical_measure_lists[index] = vertical_measure_list.clone();
            vertical_measure_list
        }

        #[allow(clippy::too_many_arguments)]
        fn create_graphical_measure(
            &mut self,
            g: &mut GraphicalMusicSheet,
            source_measure: SourceMeasureIx,
            open_tuplets: &mut Vec<TupletIx>,
            open_beams: &mut Vec<BeamIx>,
            accidental_calculator: &mut AccidentalCalculator,
            active_clefs: &mut [ClefInstruction],
            open_octave_shifts: &mut Vec<Option<OctaveShiftParams>>,
            open_lyric_words: &mut Vec<LyricsWordIx>,
            staff_index: usize,
            staff_entry_links: &mut [StaffEntryLinkIx],
        ) -> Option<GraphicalMeasureIx> {
            let staff = g.sheet.get_staff_from_index(staff_index).expect("createGraphicalMeasure: no staff");
            let sm = g.sheet.source_measure(source_measure);
            let measure = if active_clefs[staff_index].clef_type() == ClefEnum::Tab || g.sheet.staff(staff).is_tab {
                g.sheet.staff_mut(staff).is_tab = true;
                symbol_factory::create_tab_staff_measure(g, source_measure, staff)
            } else if sm.multiple_rest_measures.is_some_and(|n| n != 0.0 && !n.is_nan())
                && g.sheet.rules.render_multiple_rest_measures
            {
                symbol_factory::create_multi_rest_measure(g, source_measure, staff, None)
            } else if sm.multiple_rest_measure_number > 1 {
                return None;
            } else {
                symbol_factory::create_graphical_measure(g, source_measure, staff, false)
            };
            g[measure].has_error = g.sheet.source_measure(source_measure).get_error_in_measure(staff_index);
            if let Some(Some(entry)) =
                g.sheet.source_measure(source_measure).first_instructions_staff_entries.get(staff_index).copied()
            {
                for instruction in g.sheet.source_staff_entry(entry).instructions.clone() {
                    let Some(original) = g.sheet.instruction(instruction).key() else { continue };
                    let mut key = KeyInstruction::new(original.key_type_original, original.mode());
                    let transpose_halftones = GraphicalMeasure::get_transposed_halftones(g, measure);
                    let parent_staff = g[measure].parent_staff.expect("measure without ParentStaff");
                    if transpose_halftones != 0.0
                        && !instrument_is_percussion(g, parent_staff)
                        && let Some(calc) = self.transpose_calculator.as_deref()
                    {
                        calc.transpose_key(&mut key, transpose_halftones);
                    }
                    accidental_calculator.set_active_key_instruction(key);
                }
            }
            // octave shifts starting here, or ending here after starting in an earlier measure
            let mut octave_shifts: Vec<MultiExpressionIx> = Vec::new();
            let expressions = g.sheet.source_measure(source_measure).staff_linked_expressions[staff_index].clone();
            for &multi_expression in &expressions {
                let me = g.sheet.multi_expression(multi_expression);
                let target_octave_shift = me.octave_shift_start.or(me.octave_shift_end);
                if let Some(open_octave_shift) = target_octave_shift {
                    octave_shifts.push(multi_expression);
                    let os = g.sheet.octave_shift(open_octave_shift);
                    let absolute_end = match os.end_multi_expression {
                        Some(end) => g.sheet.multi_expression(end).absolute_timestamp(&g.sheet),
                        None => {
                            let sm = g.sheet.source_measure(source_measure);
                            Fraction::plus(sm.absolute_timestamp, sm.duration)
                        }
                    };
                    let start = os.start_multi_expression.expect("octave shift without ParentStartMultiExpression");
                    let absolute_start = g.sheet.multi_expression(start).absolute_timestamp(&g.sheet);
                    if open_octave_shifts.len() <= staff_index {
                        open_octave_shifts.resize(staff_index + 1, None);
                    }
                    open_octave_shifts[staff_index] =
                        Some(OctaveShiftParams::new(open_octave_shift, absolute_start, absolute_end));
                }
            }
            let containers = g.sheet.source_measure(source_measure).vertical_source_staff_entry_containers.clone();
            for (entry_index, &container) in containers.iter().enumerate() {
                let Some(source_staff_entry) =
                    g.sheet.vertical_container(container).staff_entries.get(staff_index).copied().flatten()
                else {
                    continue;
                };
                for instruction in g.sheet.source_staff_entry(source_staff_entry).instructions.clone() {
                    if let Some(clef) = g.sheet.instruction(instruction).clef()
                        && active_clefs[staff_index].clef_type() != ClefEnum::Tab
                    {
                        // a TAB clef stays, or the tab measure would look like a classical one (#1592)
                        active_clefs[staff_index] = clef.clone();
                    }
                }
                let graphical_staff_entry = symbol_factory::create_staff_entry(g, source_staff_entry, measure);
                if entry_index < g[measure].staff_entries.len() {
                    // a staff entry was inserted here already (from a tie)
                    GraphicalMeasure::add_graphical_staff_entry_at_timestamp(g, measure, Some(graphical_staff_entry));
                } else {
                    g[measure].add_graphical_staff_entry(graphical_staff_entry);
                }

                let mut linked_notes: Vec<NoteIx> = Vec::new();
                if g.sheet.source_staff_entry(source_staff_entry).staff_entry_link.is_some() {
                    SourceStaffEntry::find_linked_notes(&g.sheet, source_staff_entry, &mut linked_notes);
                    self.handle_staff_entry_link(g, graphical_staff_entry, staff_entry_links);
                }
                let sse_ts = g
                    .sheet
                    .source_staff_entry(source_staff_entry)
                    .absolute_timestamp(&g.sheet)
                    .expect("source staff entry without AbsoluteTimestamp");
                let mut octave_shift_value = OctaveEnum::None;
                if let Some(Some(open)) = open_octave_shifts.get(staff_index)
                    && open.get_absolute_start_timestamp.lte(&sse_ts)
                    && sse_ts.lte(&open.get_absolute_end_timestamp)
                {
                    octave_shift_value = g.sheet.octave_shift(open.get_open_octave_shift).octave_value;
                }
                if octave_shift_value == OctaveEnum::None {
                    for &octave_shift in &octave_shifts {
                        let me = g.sheet.multi_expression(octave_shift);
                        let Some(target) = me.octave_shift_start.or(me.octave_shift_end) else { continue };
                        let os = g.sheet.octave_shift(target);
                        let starts_before = os
                            .start_multi_expression
                            .is_some_and(|s| g.sheet.multi_expression(s).absolute_timestamp(&g.sheet).lte(&sse_ts));
                        let ends_before = os
                            .end_multi_expression
                            .is_some_and(|e| g.sheet.multi_expression(e).absolute_timestamp(&g.sheet).lt(&sse_ts));
                        if starts_before && !ends_before {
                            octave_shift_value = os.octave_value;
                            break;
                        }
                    }
                }
                for voice_entry in g.sheet.source_staff_entry(source_staff_entry).voice_entries.clone() {
                    let active_clef = active_clefs[staff_index].clone();
                    octave_shift_value = self.handle_voice_entry(
                        g,
                        voice_entry,
                        graphical_staff_entry,
                        accidental_calculator,
                        open_lyric_words,
                        &active_clef,
                        open_tuplets,
                        open_beams,
                        octave_shift_value,
                        staff_index,
                        Some(&linked_notes),
                        Some(source_staff_entry),
                    );
                }
                for instruction in g.sheet.source_staff_entry(source_staff_entry).instructions.clone() {
                    if let Some(clef) = g.sheet.instruction(instruction).clef() {
                        let clef = clef.clone();
                        symbol_factory::create_in_staff_clef(g, graphical_staff_entry, &clef);
                        break;
                    }
                }
                let sse = g.sheet.source_staff_entry(source_staff_entry);
                if g.sheet.rules.render_chord_symbols && !sse.chord_symbol_containers.is_empty() {
                    let staff = sse.parent_staff.expect("source staff entry without ParentStaff");
                    let instrument = g.sheet.staff(staff).parent_instrument;
                    g.sheet.instrument_mut(instrument).has_chord_symbols = true;
                    let key = accidental_calculator.active_key_instruction().cloned();
                    let transpose = g.sheet.transpose;
                    symbol_factory::create_chord_symbols(
                        g,
                        source_staff_entry,
                        graphical_staff_entry,
                        key.as_ref(),
                        transpose,
                    );
                }
            }

            accidental_calculator.do_calculations_at_end_of_measure();
            if let Some(Some(last_staff_entry)) =
                g.sheet.source_measure(source_measure).last_instructions_staff_entries.get(staff_index).copied()
            {
                for instruction in g.sheet.source_staff_entry(last_staff_entry).instructions.clone() {
                    if let Some(clef) = g.sheet.instruction(instruction).clef()
                        && active_clefs[staff_index].clef_type() != ClefEnum::Tab
                    {
                        active_clefs[staff_index] = clef.clone();
                    }
                }
            }
            for &multi_expression in &expressions {
                let end = g.sheet.multi_expression(multi_expression).octave_shift_end;
                if let Some(end) = end
                    && let Some(Some(open)) = open_octave_shifts.get(staff_index)
                    && end == open.get_open_octave_shift
                {
                    open_octave_shifts[staff_index] = None;
                }
            }
            // stem directions of beam notes at the end of the measure (e.g. beams with grace notes)
            for staff_entry in g[measure].staff_entries.clone() {
                for voice_entry in g[staff_entry].graphical_voice_entries.clone() {
                    let parent = g[voice_entry].parent_voice_entry;
                    Self::set_beam_notes_wanted_stem_directions(g, parent);
                }
            }
            let fill = g.sheet.rules.fill_empty_measures_with_whole_rest;
            if fill != FillEmptyMeasuresWithWholeRests::No && g[measure].staff_entries.is_empty() {
                self.fill_empty_measure_with_whole_rest(g, measure, source_measure, staff, fill);
            }

            g[measure].has_only_rests = true;
            for graphical_staff_entry in g[measure].staff_entries.clone() {
                let has_only_rests = GraphicalStaffEntry::has_only_rests(g, graphical_staff_entry);
                g[measure].has_only_rests = has_only_rests;
                if !has_only_rests {
                    break;
                }
            }
            Some(measure)
        }

        /// The `FillEmptyMeasuresWithWholeRest` part of `createGraphicalMeasure`: creates model
        /// objects (staff entry, voice entry, whole-measure rest, and a voice if the staff has none).
        fn fill_empty_measure_with_whole_rest(
            &mut self,
            g: &mut GraphicalMusicSheet,
            measure: GraphicalMeasureIx,
            source_measure: SourceMeasureIx,
            staff: StaffIx,
            fill: FillEmptyMeasuresWithWholeRests,
        ) {
            let parent_source_measure = g[measure].parent_source_measure.expect("measure without parentSourceMeasure");
            let psm = g.sheet.source_measure(parent_source_measure);
            let container = VerticalSourceStaffEntryContainer::new(
                parent_source_measure,
                psm.absolute_timestamp,
                psm.complete_number_of_staves(),
            );
            let container = g.sheet.push_vertical_container(container);
            let source_staff_entry =
                g.sheet.push_source_staff_entry(SourceStaffEntry::new(Some(container), Some(staff)));
            if g.sheet.staff(staff).voices.is_empty() {
                // the MusicXML voice ids are unknown here; only happens for an empty first measure
                let instrument =
                    g.sheet.staff(g[measure].parent_staff.expect("measure without ParentStaff")).parent_instrument;
                let new_voice = g.sheet.push_voice(Voice::new(instrument, -1.0));
                g.sheet.staff_mut(staff).voices.push(new_voice);
            }
            let voice = g.sheet.staff(staff).voices[0];
            let voice_entry = VoiceEntry::create(
                &mut g.sheet,
                Fraction::of(0.0, 1.0),
                voice,
                Some(source_staff_entry),
                false,
                false,
                false,
            );
            let sm = g.sheet.source_measure(source_measure);
            let mut duration = sm.duration;
            if duration.real_value() == 0.0 {
                duration = sm.active_time_signature.expect("createGraphicalMeasure: ActiveTimeSignature undefined");
            }
            let mut note = Note::new(voice_entry, Some(source_staff_entry), duration, None, source_measure, true);
            note.is_whole_measure_rest = true;
            note.print_object = fill == FillEmptyMeasuresWithWholeRests::YesVisible;
            let note = g.sheet.push_note(note);
            g.sheet.voice_entry_mut(voice_entry).notes.push(note);
            let graphical_staff_entry = symbol_factory::create_staff_entry(g, source_staff_entry, measure);
            g[measure].add_graphical_staff_entry(graphical_staff_entry);
            g[graphical_staff_entry].rel_in_measure_timestamp = Some(g.sheet.voice_entry(voice_entry).timestamp);
            let gve = symbol_factory::create_voice_entry(g, voice_entry, graphical_staff_entry);
            g[graphical_staff_entry].graphical_voice_entries.push(gve);
            let graphical_note =
                symbol_factory::create_note(g, note, gve, ClefInstruction::default(), OctaveEnum::None, None);
            Self::staffline_note_calculator_track_note(g, graphical_note);
            g[gve].notes.push(graphical_note);
        }

        /// Writes `Note.TransposedPitch` and `Note.halfTone` (the transposed half tone).
        fn check_note_for_accidental(
            &mut self,
            g: &mut GraphicalMusicSheet,
            graphical_note: GraphicalNoteIx,
            accidental_calculator: &mut AccidentalCalculator,
            active_clef: &ClefInstruction,
            octave_enum: OctaveEnum,
        ) {
            let source_note = g[graphical_note].source_note;
            let mut pitch = g.sheet.note(source_note).pitch.clone();
            let gse =
                g[g[graphical_note].parent_voice_entry].parent_staff_entry.expect("voice entry without staff entry");
            let transpose_halftones = GraphicalMeasure::get_transposed_halftones(g, g[gse].parent_measure);
            let note_staff = g.sheet.note(source_note).parent_staff(&g.sheet).expect("note without ParentStaff");
            if transpose_halftones != 0.0 && !instrument_is_percussion(g, note_staff) {
                pitch = GraphicalNote::transpose(
                    g,
                    graphical_note,
                    accidental_calculator.active_key_instruction(),
                    active_clef,
                    transpose_halftones,
                    octave_enum,
                    self.transpose_calculator.as_deref(),
                );
                g.sheet.note_mut(source_note).transposed_pitch = pitch.clone();
            } else {
                // no stale transposition from an earlier render (#1383)
                g.sheet.note_mut(source_note).transposed_pitch = None;
            }
            let pitch = pitch.expect("checkNoteForAccidental: pitch.getHalfTone of undefined");
            g.sheet.note_mut(source_note).half_tone = pitch.get_half_tone();
            accidental_calculator.check_accidental(g, graphical_note, Some(&pitch));
        }

        pub fn handle_staff_entries(&mut self, g: &mut GraphicalMusicSheet, staff_is_percussion_array: &[bool]) {
            for idx in 0..g.measure_list.len() {
                for idx2 in 0..g.measure_list[idx].len() {
                    let Some(measure) = g.measure_list[idx][idx2] else {
                        continue;
                    };
                    let rules = &g.sheet.rules;
                    if rules.percussion_one_line_cutoff > 0.0
                        && !rules.percussion_use_cajon2_note_system
                        && staff_is_percussion_array.get(idx2).copied().unwrap_or(false)
                        && (rules.percussion_one_line_cutoff == -1.0
                            || Self::staffline_note_calculator_get_staffline_unique_position_count(g, idx2)
                                < rules.percussion_one_line_cutoff)
                    {
                        let staff = g[measure].parent_staff.expect("measure without ParentStaff");
                        g.sheet.staff_mut(staff).staffline_count = 1.0;
                    }
                    for graphical_staff_entry in g[measure].staff_entries.clone() {
                        let gves = &g[graphical_staff_entry].graphical_voice_entries;
                        if !gves.is_empty() && !g[gves[0]].notes.is_empty() {
                            self.layout_voice_entries(g, graphical_staff_entry, idx2);
                            self.layout_staff_entry(g, graphical_staff_entry);
                        }
                    }
                    self.graphical_measure_created_calculations(g, measure);
                }
            }
        }

        pub fn calculate_sky_bottom_lines(&mut self, g: &mut GraphicalMusicSheet) {
            // VexFlowMusicSheetCalculator.calculateSkyBottomLines: the measures drawn on a canvas
            use crate::musical_score::graphical::sky_bottom_line_batch_calculator::SkyBottomLineBatchCalculator;
            use crate::musical_score::graphical::sky_bottom_line_calculator::SkyBottomLineCanvas;
            use crate::musical_score::graphical::vex_flow::canvas_vex_flow_backend::SkyBottomLineCanvasBackend;
            let staff_lines: Vec<StaffLineIx> =
                self.music_systems.iter().flat_map(|&s| g[s].staff_lines.clone()).collect();
            let num_measures: usize = staff_lines.iter().map(|&sl| g[sl].measures.len()).sum();
            if g.sheet.rules.always_set_preferred_sky_bottom_line_backend_automatically {
                g.sheet.rules.set_preferred_sky_bottom_line_backend_automatically(num_measures as f64);
            }
            if num_measures as f64 >= g.sheet.rules.sky_bottom_line_batch_min_measures {
                let rules = g.sheet.rules.clone();
                let mut new_canvas =
                    || -> Box<dyn SkyBottomLineCanvas> { Box::new(SkyBottomLineCanvasBackend::new(&rules)) };
                let preferred = g.sheet.rules.preferred_sky_bottom_line_batch_calculator_backend;
                let mut calculator = SkyBottomLineBatchCalculator::new(g, &staff_lines, preferred, &mut new_canvas);
                calculator.calculate_lines(g);
            } else {
                for staff_line in staff_lines {
                    let mut canvas = SkyBottomLineCanvasBackend::new(&g.sheet.rules);
                    SkyBottomLineCalculator::calculate_lines(g, staff_line, &mut canvas);
                }
            }
        }

        /// Re-adjusts the x positions of expressions.
        pub fn calculate_expression_alignements(&mut self, g: &mut GraphicalMusicSheet) {
            use crate::musical_score::graphical::abstract_graphical_expression::GraphicalExpression;
            use crate::musical_score::graphical::vex_flow::alignment_manager::AlignmentManager;
            for music_system in self.music_systems.clone() {
                for staff_line in g[music_system].staff_lines.clone() {
                    // OSMD catches and ignores any error of a staff line here
                    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Result<(), String> {
                        AlignmentManager::align_dynamic_expressions(g, staff_line);
                        for expression in g[staff_line].abstract_expressions.clone() {
                            GraphicalExpression::update_sky_bottom_line(g, expression)?;
                        }
                        Ok(())
                    }));
                }
            }
        }

        /// The staff entries of every measure in the calculated systems.
        fn system_staff_entries(
            &self,
            g: &GraphicalMusicSheet,
        ) -> Vec<(StaffLineIx, GraphicalMeasureIx, GraphicalStaffEntryIx)> {
            let mut result = Vec::new();
            for &system in &self.music_systems {
                for &line in &g[system].staff_lines {
                    for &measure in &g[line].measures {
                        for &gse in &g[measure].staff_entries {
                            result.push((line, measure, gse));
                        }
                    }
                }
            }
            result
        }

        pub fn calculate_staff_entry_articulation_marks(&mut self, g: &mut GraphicalMusicSheet) {
            for (_, _, gse) in self.system_staff_entries(g) {
                let sse = g[gse].source_staff_entry.expect("calculateStaffEntryArticulationMarks: no sourceStaffEntry");
                for voice_entry in g.sheet.source_staff_entry(sse).voice_entries.clone() {
                    if !g.sheet.voice_entry(voice_entry).articulations.is_empty() {
                        let articulations = g.sheet.voice_entry(voice_entry).articulations.clone();
                        self.layout_articulation_marks(g, &articulations, voice_entry, gse);
                    }
                }
            }
        }

        pub fn calculate_ornaments(&mut self, g: &mut GraphicalMusicSheet) {
            for (_, _, gse) in self.system_staff_entries(g) {
                let sse = g[gse].source_staff_entry.expect("calculateOrnaments: no sourceStaffEntry");
                for voice_entry in g.sheet.source_staff_entry(sse).voice_entries.clone() {
                    let Some(ornament_container) = g.sheet.voice_entry(voice_entry).ornament_container.clone() else {
                        continue;
                    };
                    let rel_ts = g[gse].rel_in_measure_timestamp.expect("staff entry without relInMeasureTimestamp");
                    if g.sheet.voice_entry(voice_entry).has_tie(&g.sheet)
                        && !rel_ts.equals(&g.sheet.voice_entry(voice_entry).timestamp)
                    {
                        continue;
                    }
                    self.layout_ornament(g, &ornament_container, voice_entry, gse);
                    if !self.staff_entries_with_ornaments.contains(&gse) {
                        self.staff_entries_with_ornaments.push(gse);
                    }
                }
            }
        }

        fn get_fingering_placement(&self, g: &GraphicalMusicSheet, measure: GraphicalMeasureIx) -> PlacementEnum {
            let mut placement = g.sheet.rules.fingering_position;
            if placement == PlacementEnum::NotYetDefined || placement == PlacementEnum::AboveOrBelow {
                placement = if GraphicalMeasure::is_upper_staff_of_instrument(g, measure) {
                    PlacementEnum::Above
                } else {
                    PlacementEnum::Below
                };
            }
            placement
        }

        pub fn calculate_fingerings(&mut self, g: &mut GraphicalMusicSheet) {
            let position = g.sheet.rules.fingering_position;
            if position == PlacementEnum::Left || position == PlacementEnum::Right {
                return;
            }
            for system in self.music_systems.clone() {
                for line in g[system].staff_lines.clone() {
                    for measure in g[line].measures.clone() {
                        if g[measure].is_tab_measure && !g.sheet.rules.tab_fingerings_rendered {
                            continue; // tab notes already show them
                        }
                        let placement = self.get_fingering_placement(g, measure);
                        for gse in g[measure].staff_entries.clone() {
                            self.calculate_staff_entry_fingerings(g, line, measure, gse, placement);
                        }
                    }
                }
            }
        }

        /// The body of `calculateFingerings`' staff entry loop.
        fn calculate_staff_entry_fingerings(
            &mut self,
            g: &mut GraphicalMusicSheet,
            line: StaffLineIx,
            measure: GraphicalMeasureIx,
            gse: GraphicalStaffEntryIx,
            placement: PlacementEnum,
        ) {
            g[gse].fingering_entries = Vec::new();
            let staff_entry_position_x = rel(g, g[gse].position_and_shape).x + rel(g, g[measure].position_and_shape).x;
            let mut fingerings: Vec<TechnicalInstructionIx> = Vec::new();
            for &gve in &g[gse].graphical_voice_entries {
                let ve = g.sheet.voice_entry(g[gve].parent_voice_entry);
                if ve.is_grace {
                    continue;
                }
                // Sibelius can give several fingerings per note: read the voice entry's instructions
                for &instruction in &ve.technical_instructions {
                    if g.sheet.technical_instruction(instruction).type_ == TechnicalInstructionType::Fingering {
                        fingerings.push(instruction);
                    }
                }
            }
            if !fingerings.is_empty() {
                if placement == PlacementEnum::Below {
                    fingerings.reverse();
                }
                let mut top_note: Option<NoteIx> = None;
                for &gve in &g[gse].graphical_voice_entries {
                    for &note in &g[gve].notes {
                        let source = g[note].source_note;
                        let half_tone = |n: NoteIx| g.sheet.note(n).pitch.as_ref().map(|p| p.get_half_tone());
                        // `undefined > x` is false
                        let higher = match top_note {
                            None => true,
                            Some(top) => matches!((half_tone(source), half_tone(top)), (Some(a), Some(b)) if a > b),
                        };
                        if higher {
                            top_note = Some(source);
                        }
                    }
                }
                if g.sheet.technical_instruction(fingerings[0]).source_note == top_note
                    && placement == PlacementEnum::Above
                {
                    fingerings.reverse();
                }
            }
            for (i, &fingering) in fingerings.iter().enumerate() {
                let fingering = g.sheet.technical_instruction(fingering).clone();
                let alignment = if placement == PlacementEnum::Above {
                    TextAlignmentEnum::CenterBottom
                } else {
                    TextAlignmentEnum::CenterTop
                };
                let label = Label::new(fingering.value.clone(), alignment, None, true);
                let line_bb = g[line].position_and_shape;
                let text_size = g.sheet.rules.fingering_text_size;
                let g_label = GraphicalLabel::create(g, label, text_size, alignment, Some(line_bb));
                if let Some(font_family) = fingering.font_family.as_ref().filter(|f| !f.is_empty()) {
                    g[g_label].label.font_family = Some(font_family.clone());
                }
                let bb = label_box(g, g_label);
                let margin_left = staff_entry_position_x + g.boxes[bb].border_margin_left();
                let margin_right = staff_entry_position_x + g.boxes[bb].border_margin_right();
                let skybottom_furthest = if placement == PlacementEnum::Above {
                    SkyBottomLineCalculator::get_sky_line_min_in_range(g, line, margin_left, margin_right)
                } else {
                    SkyBottomLineCalculator::get_bottom_line_max_in_range(g, line, margin_left, margin_right)
                };
                let mut y_shift = 0.0;
                if i == 0 {
                    y_shift += g.sheet.rules.fingering_offset_y;
                    if placement == PlacementEnum::Above {
                        y_shift += 0.1; // above fingerings sit a bit closer to the notes
                    }
                } else {
                    y_shift += g.sheet.rules.fingering_padding_y;
                }
                if placement == PlacementEnum::Above {
                    y_shift *= -1.0;
                }
                let y = g.boxes[bb].relative_position().y + skybottom_furthest + y_shift;
                g.boxes[bb].set_relative_y(y);
                g.boxes[bb].set_relative_x(staff_entry_position_x);
                GraphicalLabel::set_label_position_and_shape_borders(g, g_label);
                g.boxes.calculate_bounding_box(bb, None);
                g[gse].fingering_entries.push(g_label);
                let b = &g.boxes[bb];
                let start = b.relative_position().x + b.border_left();
                let end = start - b.border_left() + b.border_right();
                if placement == PlacementEnum::Above {
                    let value = b.relative_position().y + b.border_top();
                    SkyBottomLineCalculator::update_sky_line_in_range(g, line, start, end, value)
                        .expect("calculateFingerings: updateSkyLineInRange threw");
                } else if placement == PlacementEnum::Below {
                    let value = b.relative_position().y + b.border_bottom();
                    SkyBottomLineCalculator::update_bottom_line_in_range(g, line, start, end, value)
                        .expect("calculateFingerings: updateBottomLineInRange threw");
                }
            }
        }

        pub fn optimize_rest_placement(&mut self, g: &mut GraphicalMusicSheet) {
            for (_, measure, gse) in self.system_staff_entries(g) {
                self.optimize_rest_note_placement(g, gse, measure);
            }
        }

        fn calculate_two_rest_notes_placement_with_collision_detection(
            &mut self,
            g: &mut GraphicalMusicSheet,
            graphical_staff_entry: GraphicalStaffEntryIx,
        ) {
            let gves = g[graphical_staff_entry].graphical_voice_entries.clone();
            let first_rest_note = g[gves[0]].notes[0];
            let second_rest_note = g[gves[1]].notes[0];
            let second_bb = g[second_rest_note].position_and_shape;
            g.boxes[second_bb].set_relative_position(PointF2D::new(0.0, 2.5));
            let gse_bb = g[graphical_staff_entry].position_and_shape;
            g.boxes.calculate_absolute_positions_recursive_without_topelement(gse_bb);
            let first_bb = g[first_rest_note].position_and_shape;
            let y = rel(g, second_bb).y;
            g.boxes.compute_non_overlapping_position_with_margin(
                first_bb,
                gse_bb,
                ColDirEnum::Up,
                PointF2D::new(0.0, y),
            );
            let mut relative = rel(g, first_bb);
            relative.y -= 1.0;
            g.boxes[first_bb].set_relative_position(relative);
            g.boxes.calculate_bounding_box(gse_bb, None);
        }

        fn calculate_rest_note_placement_with_collision_detection_from_graphical_note(
            &mut self,
            g: &mut GraphicalMusicSheet,
            graphical_staff_entry: GraphicalStaffEntryIx,
        ) {
            let gves = g[graphical_staff_entry].graphical_voice_entries.clone();
            let (rest_note, graphical_notes) = if g.sheet.note(g[g[gves[0]].notes[0]].source_note).is_rest() {
                (g[gves[0]].notes[0], g[gves[1]].notes.clone())
            } else {
                (g[gves[1]].notes[0], g[gves[0]].notes.clone())
            };
            let mut collision = false;
            let gse_bb = g[graphical_staff_entry].position_and_shape;
            g.boxes.calculate_absolute_positions_recursive_without_topelement(gse_bb);
            let rest_bb = g[rest_note].position_and_shape;
            for &graphical_note in &graphical_notes {
                if g.boxes[rest_bb].margin_collision_detection(&g.boxes[g[graphical_note].position_and_shape]) {
                    collision = true;
                    break;
                }
            }
            let is_linked_voice = |g: &GraphicalMusicSheet, n: GraphicalNoteIx| {
                let ve = g.sheet.note(g[n].source_note).voice_entry;
                g.sheet.voice(g.sheet.voice_entry(ve).parent_voice).master.is_some()
            };
            if collision {
                let first_bb = g[graphical_notes[0]].position_and_shape;
                let rest = &g.boxes[rest_bb];
                let new_y = if is_linked_voice(g, rest_note) {
                    let bottom_border = g.boxes[first_bb].border_margin_bottom() + rel(g, first_bb).y;
                    bottom_border - rest.border_margin_top() + 0.5
                } else {
                    let last_bb = g[*graphical_notes.last().expect("notes")].position_and_shape;
                    let top_border = g.boxes[last_bb].border_margin_top() + rel(g, last_bb).y;
                    if is_linked_voice(g, graphical_notes[0]) {
                        top_border - rest.border_margin_bottom() - 0.5
                    } else {
                        let bottom_border = g.boxes[first_bb].border_margin_bottom() + rel(g, first_bb).y;
                        if bottom_border < 2.0 {
                            bottom_border - rest.border_margin_top() + 0.5
                        } else {
                            top_border - rest.border_margin_bottom() - 0.0
                        }
                    }
                };
                g.boxes[rest_bb].set_relative_position(PointF2D::new(0.0, new_y));
            }
            g.boxes.calculate_bounding_box(gse_bb, None);
        }

        pub fn calculate_tie_curves(&mut self, g: &mut GraphicalMusicSheet) {
            for (staff_line, measure, staff_entry) in self.system_staff_entries(g) {
                let _ = staff_line;
                for graphical_tie in g[staff_entry].graphical_ties.clone() {
                    let Some(start_note) = g[graphical_tie].start_note else { continue };
                    let start_gse = g[g[start_note].parent_voice_entry].parent_staff_entry;
                    if start_gse != Some(staff_entry) {
                        continue;
                    }
                    let end_note = g[graphical_tie].end_note.expect("calculateTieCurves: EndNote undefined");
                    let end_gse =
                        g[g[end_note].parent_voice_entry].parent_staff_entry.expect("voice entry without staff entry");
                    let tie_is_at_system_break = staff_line_of(g, staff_entry) != staff_line_of(g, end_gse);
                    let staff = g[measure].parent_staff.expect("measure without ParentStaff");
                    let is_tab = g.sheet.staff(staff).is_tab;
                    self.layout_graphical_tie(g, graphical_tie, tie_is_at_system_break, is_tab);
                }
            }
        }

        /// The `Dictionary<StaffLine, ...>` OSMD keys by `toString()`, which StaffLine doesn't
        /// define: every staff line is the same key, so the second pass sees only the last staff
        /// line's entries (for every staff line). Also sorts `Instrument.LyricVersesNumbers`.
        pub fn calculate_lyrics_position(&mut self, g: &mut GraphicalMusicSheet) {
            for instrument in &mut g.sheet.instruments {
                if instrument.has_lyrics && !instrument.lyric_verses_numbers.is_empty() {
                    // JS default sort: by UTF-16 code units
                    instrument.lyric_verses_numbers.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
                }
            }
            let mut last_entries: Option<Vec<GraphicalStaffEntryIx>> = None;
            for system in self.music_systems.clone() {
                for staff_line in g[system].staff_lines.clone() {
                    let instrument = g.sheet.staff(g[staff_line].parent_staff).parent_instrument;
                    let verses = g.sheet.instrument(instrument).lyric_verses_numbers.clone();
                    let lyrics_staff_entries = self.calculate_single_staff_line_lyrics_position(g, staff_line, &verses);
                    last_entries = Some(lyrics_staff_entries.clone());
                    self.calculate_lyrics_extends_and_dashes(g, &lyrics_staff_entries);
                }
            }
            for system in self.music_systems.clone() {
                for _staff_line in g[system].staff_lines.clone() {
                    let entries = last_entries.clone().expect("set in the first pass");
                    self.calculate_lyrics_extends_and_dashes(g, &entries);
                }
            }
        }

        /// The dashes between the syllables of a lyric word.
        pub fn calculate_single_lyric_word(&mut self, g: &mut GraphicalMusicSheet, lyric_entry: GraphicalLyricEntryIx) {
            let graphical_lyric_word =
                g[lyric_entry].graphical_lyric_word.expect("calculateSingleLyricWord: no ParentLyricWord");
            let entries = &g[graphical_lyric_word].graphical_lyrics_entries;
            let next_lyric_entry = entries
                .iter()
                .position(|&e| e == Some(lyric_entry))
                .and_then(|index| entries.get(index + 1).copied().flatten());
            let Some(next_lyric_entry) = next_lyric_entry else {
                return;
            };
            let start_staff_entry = g[lyric_entry].graphical_staff_entry;
            let end_staffentry = g[next_lyric_entry].graphical_staff_entry;
            let start_staff_line =
                staff_line_of(g, start_staff_entry).expect("calculateSingleLyricWord: no staff line");
            let next_staff_line = staff_line_of(g, end_staffentry);
            let label_bb = label_box(g, g[lyric_entry].graphical_label);
            let next_label_bb = label_box(g, g[next_lyric_entry].graphical_label);
            let start_measure_x = rel(g, g[g[start_staff_entry].parent_measure].position_and_shape).x;
            let start_entry_x = rel(g, g[start_staff_entry].position_and_shape).x;
            let end_measure_x = rel(g, g[g[end_staffentry].parent_measure].position_and_shape).x;
            let end_entry_x = rel(g, g[end_staffentry].position_and_shape).x;

            if Some(start_staff_line) == next_staff_line {
                let start_x =
                    start_measure_x + start_entry_x + rel(g, label_bb).x + g.boxes[label_bb].border_margin_right()
                        - g[g[lyric_entry].graphical_label].centering_x_shift;
                // OSMD adds the first label's x here, not the next one's
                let end_x =
                    end_measure_x + end_entry_x + rel(g, label_bb).x + g.boxes[next_label_bb].border_margin_left();
                let y = rel(g, label_bb).y;
                let mut number_of_dashes = 1.0;
                let min_distance = g.sheet.rules.minimum_distance_between_dashes;
                if (end_x - start_x) > min_distance * 3.0 {
                    number_of_dashes = ((end_x - start_x) / min_distance).floor() - 1.0;
                }
                if number_of_dashes == 1.0 {
                    self.calculate_single_dash_for_lyric_word(g, start_staff_line, start_x, end_x, y);
                } else {
                    self.calculate_dashes(g, start_staff_line, start_x, end_x, y);
                }
            } else {
                let start_x = start_measure_x + start_entry_x + g.boxes[label_bb].border_margin_right();
                let last_measure = *g[start_staff_line].measures.last().expect("staff line without measures");
                let last_bb = g[last_measure].position_and_shape;
                let end_x = rel(g, last_bb).x + g.boxes[last_bb].size().width;
                let y = rel(g, label_bb).y;
                self.calculate_dashes(g, start_staff_line, start_x, end_x, y);

                // the second staff line, unless the end entry starts it
                if let Some(next_staff_line) = next_staff_line
                    && let Some(&next_first_measure) = g[next_staff_line].measures.first()
                {
                    let end_measure = g[end_staffentry].parent_measure;
                    let end_line = g[end_measure].parent_staff_line.expect("checked: same as next_staff_line");
                    let is_first = g[end_measure].staff_entries.first() == Some(&end_staffentry)
                        && g[end_line].measures.first() == Some(&end_measure);
                    if !is_first {
                        let first_entry = *g[next_first_measure]
                            .staff_entries
                            .first()
                            .expect("calculateSingleLyricWord: first measure without staff entries");
                        let second_start_x = rel(g, g[first_entry].position_and_shape).x;
                        let second_end_x = end_measure_x + end_entry_x + g.boxes[next_label_bb].border_margin_left();
                        let y = rel(g, next_label_bb).y;
                        self.calculate_dashes(g, next_staff_line, second_start_x, second_end_x, y);
                    }
                }
            }
        }

        fn calculate_dashes(
            &mut self,
            g: &mut GraphicalMusicSheet,
            staff_line: StaffLineIx,
            mut start_x: f64,
            mut end_x: f64,
            y: f64,
        ) {
            let mut distance = end_x - start_x;
            let min_distance = g.sheet.rules.minimum_distance_between_dashes;
            if distance < min_distance * 3.0 {
                self.calculate_single_dash_for_lyric_word(g, staff_line, start_x, end_x, y);
            } else {
                let number_of_dashes = (distance / min_distance).floor() - 1.0;
                let distance_between_dashes = distance / (number_of_dashes + 1.0);
                let mut counter = 0.0;
                start_x += distance_between_dashes;
                end_x -= distance_between_dashes;
                while counter <= (number_of_dashes / 2.0).floor() && end_x > start_x {
                    distance = self.calculate_right_and_left_dashes_for_lyric_word(g, staff_line, start_x, end_x, y);
                    start_x += distance_between_dashes;
                    end_x -= distance_between_dashes;
                    counter += 1.0;
                }
                // not enough room for two more dashes, but for one in the middle
                if distance > distance_between_dashes * 2.0 {
                    self.calculate_single_dash_for_lyric_word(g, staff_line, start_x, end_x, y);
                }
            }
        }

        fn calculate_single_dash_for_lyric_word(
            &mut self,
            g: &mut GraphicalMusicSheet,
            staff_line: StaffLineIx,
            start_x: f64,
            end_x: f64,
            mut y: f64,
        ) {
            let mut label = Label::from_text("-");
            label.color_default = g.sheet.rules.default_color_lyrics.clone();
            let mut text_height = g.sheet.rules.lyrics_height;
            if end_x - start_x < 0.8 {
                text_height *= 0.8;
                y -= 0.1 * text_height; // a smaller dash moves down
            }
            let dash = GraphicalLabel::create(g, label, text_height, TextAlignmentEnum::CenterBottom, None);
            GraphicalLabel::set_label_position_and_shape_borders(g, dash);
            g[staff_line].lyrics_dashes.push(dash);
            if !self.staff_lines_with_lyric_words.contains(&staff_line) {
                self.staff_lines_with_lyric_words.push(staff_line);
            }
            let (bb, line_bb) = (label_box(g, dash), g[staff_line].position_and_shape);
            g.boxes.set_parent(bb, line_bb);
            g.boxes[bb].set_relative_position(PointF2D::new(start_x + (end_x - start_x) / 2.0, y));
        }

        /// The underscore line of a lyric entry marked as extend.
        pub fn calculate_lyric_extend(&mut self, g: &mut GraphicalMusicSheet, lyric_entry: GraphicalLyricEntryIx) {
            let label_bb = label_box(g, g[lyric_entry].graphical_label);
            let mut start_y = rel(g, label_bb).y;
            let start_staff_entry = g[lyric_entry].graphical_staff_entry;
            let start_staff_line = staff_line_of(g, start_staff_entry);
            let mut end_staff_entry: Option<GraphicalStaffEntryIx> = None;
            let mut end_staff_line: Option<StaffLineIx> = None;
            let staff = g[g[start_staff_entry].parent_measure].parent_staff.expect("measure without ParentStaff");
            let staff_index = g.sheet.staff(staff).id_in_music_sheet.expect("staff without idInMusicSheet");
            let container =
                g[start_staff_entry].parent_vertical_container.expect("staff entry without vertical container");
            let start_index = g[container].index.expect("vertical container without Index") + 1;
            for index in start_index..g.vertical_graphical_staff_entry_containers.len() {
                let c = g.vertical_graphical_staff_entry_containers[index];
                let Some(gse) = g[c].staff_entries.get(staff_index).copied().flatten() else {
                    continue;
                };
                if GraphicalStaffEntry::has_only_rests(g, gse) {
                    break;
                }
                if !g[gse].lyrics_entries.is_empty() {
                    break;
                }
                end_staff_entry = Some(gse);
                end_staff_line = staff_line_of(g, gse).or(start_staff_line);
            }
            let (Some(end_staff_entry), Some(end_staff_line)) = (end_staff_entry, end_staff_line) else {
                return;
            };
            let start_staff_line = start_staff_line.expect("calculateLyricExtend: start entry without staff line");
            let start_x = rel(g, g[g[start_staff_entry].parent_measure].position_and_shape).x
                + rel(g, g[start_staff_entry].position_and_shape).x
                + g.boxes[label_bb].border_margin_right();
            let end_measure = g[end_staff_entry].parent_measure;
            let end_entry_bb = g[end_staff_entry].position_and_shape;
            let end_entry_right = rel(g, g[end_measure].position_and_shape).x
                + rel(g, end_entry_bb).x
                + g.boxes[end_entry_bb].border_margin_right();
            // line the underscore up with the label's text bottom
            start_y -= g.boxes[label_bb].size().height / 4.0;
            if start_staff_line == end_staff_line && g[end_measure].parent_staff_line.is_some() {
                self.calculate_single_lyric_word_with_underscore(
                    g,
                    start_staff_line,
                    start_x,
                    end_entry_right,
                    start_y,
                );
            } else {
                let last_measure = *g[start_staff_line].measures.last().expect("staff line without measures");
                let last_measure_bb = g[last_measure].position_and_shape;
                let end_x = rel(g, last_measure_bb).x + g.boxes[last_measure_bb].size().width;
                self.calculate_single_lyric_word_with_underscore(g, start_staff_line, start_x, end_x, start_y);
                // the second underscore, unless the end entry starts its staff line
                if let Some(end_line) = g[end_measure].parent_staff_line {
                    let is_first = g[end_measure].staff_entries.first() == Some(&end_staff_entry)
                        && g[end_line].measures.first() == Some(&end_measure);
                    if !is_first {
                        let first_measure = g[end_staff_line].measures[0];
                        let first_entry = g[first_measure].staff_entries[0];
                        let second_start_x = rel(g, g[first_entry].position_and_shape).x;
                        self.calculate_single_lyric_word_with_underscore(
                            g,
                            end_staff_line,
                            second_start_x,
                            end_entry_right,
                            start_y,
                        );
                    }
                }
            }
        }

        fn calculate_single_lyric_word_with_underscore(
            &mut self,
            g: &mut GraphicalMusicSheet,
            staff_line: StaffLineIx,
            start_x: f64,
            end_x: f64,
            y: f64,
        ) {
            let mut graphical_line = GraphicalLine::new(
                PointF2D::new(start_x, y),
                PointF2D::new(end_x, y),
                g.sheet.rules.lyric_underscore_line_width,
                crate::musical_score::graphical::drawing_enums::OutlineAndFillStyleEnum::BaseWritingColor,
                None,
            );
            graphical_line.color_hex = g.sheet.rules.default_color_lyrics.clone();
            g[staff_line].lyric_lines.push(graphical_line);
            if !self.staff_lines_with_lyric_words.contains(&staff_line) {
                self.staff_lines_with_lyric_words.push(staff_line);
            }
        }

        /// Two dashes at the ends of the given range; returns the distance between them.
        fn calculate_right_and_left_dashes_for_lyric_word(
            &mut self,
            g: &mut GraphicalMusicSheet,
            staff_line: StaffLineIx,
            start_x: f64,
            end_x: f64,
            y: f64,
        ) -> f64 {
            let line_bb = g[staff_line].position_and_shape;
            let lyrics_height = g.sheet.rules.lyrics_height;
            let mut left_label = Label::from_text("-");
            left_label.color_default = g.sheet.rules.default_color_lyrics.clone();
            let left_dash = GraphicalLabel::create(g, left_label, lyrics_height, TextAlignmentEnum::CenterBottom, None);
            GraphicalLabel::set_label_position_and_shape_borders(g, left_dash);
            g[staff_line].lyrics_dashes.push(left_dash);
            if !self.staff_lines_with_lyric_words.contains(&staff_line) {
                self.staff_lines_with_lyric_words.push(staff_line);
            }
            let left_bb = label_box(g, left_dash);
            g.boxes.set_parent(left_bb, line_bb);
            g.boxes[left_bb].set_relative_position(PointF2D::new(start_x, y));

            // OSMD doesn't colour the right dash
            let right_label = Label::from_text("-");
            let right_dash =
                GraphicalLabel::create(g, right_label, lyrics_height, TextAlignmentEnum::CenterBottom, None);
            GraphicalLabel::set_label_position_and_shape_borders(g, right_dash);
            g[staff_line].lyrics_dashes.push(right_dash);
            let right_bb = label_box(g, right_dash);
            g.boxes.set_parent(right_bb, line_bb);
            g.boxes[right_bb].set_relative_position(PointF2D::new(end_x, y));
            rel(g, right_bb).x - rel(g, left_bb).x
        }

        /// The measure range `calculateDynamicExpressions` and `calculateTempoExpressions` walk:
        /// `i` from `min` to `max` inclusive (JS numbers; MaxMeasureToDrawIndex can be huge).
        fn draw_range(g: &GraphicalMusicSheet, clamp_min: bool) -> std::ops::RangeInclusive<f64> {
            let len = g.sheet.source_measures.len() as f64;
            let max_index = js_min(len - 1.0, g.sheet.rules.max_measure_to_draw_index);
            let min_index = if clamp_min {
                js_min(g.sheet.rules.min_measure_to_draw_index, len)
            } else {
                g.sheet.rules.min_measure_to_draw_index
            };
            min_index..=max_index
        }

        fn measure_at(g: &GraphicalMusicSheet, i: usize, j: usize) -> Option<GraphicalMeasureIx> {
            g.measure_list.get(i).and_then(|list| list.get(j).copied().flatten())
        }

        fn measure_staff_is_visible(g: &GraphicalMusicSheet, measure: GraphicalMeasureIx) -> bool {
            let staff = g[measure].parent_staff.expect("measure without ParentStaff");
            g.sheet.staff(staff).is_visible(&g.sheet)
        }

        pub fn calculate_dynamic_expressions(&mut self, g: &mut GraphicalMusicSheet) {
            let range = Self::draw_range(g, true);
            let mut i = *range.start();
            while i <= *range.end() {
                let index = i as usize;
                self.dynamic_expression_map.clear();
                let expressions = g.sheet.source_measures[index].staff_linked_expressions.clone();
                for (j, staff_expressions) in expressions.iter().enumerate() {
                    let Some(measure) = Self::measure_at(g, index, j) else { continue };
                    if !Self::measure_staff_is_visible(g, measure) {
                        continue;
                    }
                    for &multi_expression in staff_expressions {
                        let me = g.sheet.multi_expression(multi_expression);
                        let starts_continuous = me.starting_continuous_dynamic.is_some_and(|cd| {
                            g.sheet.continuous_dynamic_expression(cd).start_multi_expression == multi_expression
                        }) && me.unknown_list.is_empty();
                        if me.instantaneous_dynamic.is_some() || starts_continuous {
                            self.calculate_dynamic_expressions_for_multi_expression(g, multi_expression, index, j);
                        }
                    }
                }
                i += 1.0;
            }
            self.dynamic_expression_map.clear();
        }

        pub fn calculate_octave_shifts(&mut self, g: &mut GraphicalMusicSheet) {
            for i in 0..g.sheet.source_measures.len() {
                let expressions = g.sheet.source_measures[i].staff_linked_expressions.clone();
                for (j, staff_expressions) in expressions.iter().enumerate() {
                    let Some(measure) = Self::measure_at(g, i, j) else { continue };
                    if !Self::measure_staff_is_visible(g, measure) {
                        continue;
                    }
                    for &multi_expression in staff_expressions {
                        if g.sheet.multi_expression(multi_expression).octave_shift_start.is_some() {
                            self.calculate_single_octave_shift(g, SourceMeasureIx::new(i), multi_expression, i, j);
                        }
                    }
                }
            }
        }

        pub fn calculate_pedals(&mut self, g: &mut GraphicalMusicSheet) {
            for i in 0..g.sheet.source_measures.len() {
                let expressions = g.sheet.source_measures[i].staff_linked_expressions.clone();
                for (j, staff_expressions) in expressions.iter().enumerate() {
                    let Some(measure) = Self::measure_at(g, i, j) else { continue };
                    if !Self::measure_staff_is_visible(g, measure) {
                        continue;
                    }
                    for &multi_expression in staff_expressions {
                        if g.sheet.multi_expression(multi_expression).pedal_start.is_some() {
                            self.calculate_single_pedal(g, SourceMeasureIx::new(i), multi_expression, i, j);
                        }
                    }
                }
            }
        }

        pub fn get_first_left_not_null_staff_entry_from_container(
            &self,
            g: &GraphicalMusicSheet,
            horizontal_index: usize,
            vertical_index: usize,
            _multi_staff_instrument: bool,
        ) -> Option<GraphicalStaffEntryIx> {
            let containers = &g.vertical_graphical_staff_entry_containers;
            (0..=horizontal_index)
                .rev()
                .find_map(|i| g[containers[i]].staff_entries.get(vertical_index).copied().flatten())
        }

        pub fn get_first_right_not_null_staff_entry_from_container(
            &self,
            g: &GraphicalMusicSheet,
            horizontal_index: usize,
            vertical_index: usize,
            _multi_staff_instrument: bool,
        ) -> Option<GraphicalStaffEntryIx> {
            let containers = &g.vertical_graphical_staff_entry_containers;
            (horizontal_index..containers.len())
                .find_map(|i| g[containers[i]].staff_entries.get(vertical_index).copied().flatten())
        }

        pub fn calculate_word_repetition_instructions(&mut self, g: &mut GraphicalMusicSheet) {
            // active volta spans: (start measure, ending indices)
            let mut active_volta_spans: Vec<(usize, Option<Vec<f64>>)> = Vec::new();
            for i in 0..g.sheet.source_measures.len() {
                let first = g.sheet.source_measures[i].first_repetition_instructions.clone();
                let last = g.sheet.source_measures[i].last_repetition_instructions.clone();
                let mut has_begin_ending = false;
                let mut has_end_ending = false;
                let mut begin_ending_indices: Option<Vec<f64>> = None;
                for &instruction in &first {
                    let ins = g.sheet.repetition_instruction(instruction);
                    if ins.type_ == RepetitionInstructionEnum::Ending && ins.alignment == AlignmentType::Begin {
                        has_begin_ending = true;
                        begin_ending_indices = ins.ending_indices.clone();
                    }
                }
                for &instruction in &last {
                    let ins = g.sheet.repetition_instruction(instruction);
                    if ins.type_ == RepetitionInstructionEnum::Ending
                        && (ins.alignment == AlignmentType::End || ins.alignment == AlignmentType::Discontinue)
                    {
                        has_end_ending = true;
                    }
                }
                if has_begin_ending {
                    active_volta_spans.push((i, begin_ending_indices));
                }
                for &instruction in first.iter().chain(last.iter()) {
                    self.calculate_word_repetition_instruction(g, instruction, i);
                }
                // a measure inside a volta span gets a continuing (mid) volta line
                if !has_begin_ending
                    && !has_end_ending
                    && let Some((start_measure, ending_indices)) = active_volta_spans.last()
                    && i > *start_measure
                {
                    let mid_instruction = RepetitionInstruction::new(
                        i,
                        RepetitionInstructionEnum::Ending,
                        AlignmentType::Mid,
                        None,
                        ending_indices.as_deref(),
                    );
                    // OSMD's new instruction is referenced by nothing; here it is an extra arena entry
                    let mid_instruction = g.sheet.push_repetition_instruction(mid_instruction);
                    self.calculate_word_repetition_instruction(g, mid_instruction, i);
                }
                if has_end_ending && !active_volta_spans.is_empty() {
                    active_volta_spans.pop();
                }
            }
        }

        pub fn calculate_repetition_endings(&mut self, g: &mut GraphicalMusicSheet) {
            for repetition in g.sheet.repetitions.clone() {
                self.calc_graphical_repetition_endings_recursively(g, repetition);
            }
        }

        pub fn calculate_tempo_expressions(&mut self, g: &mut GraphicalMusicSheet) {
            let range = Self::draw_range(g, false);
            let mut i = *range.start();
            while i <= *range.end() {
                let index = i as usize;
                let source_measure = SourceMeasureIx::new(index);
                let tempo_expressions = g.sheet.source_measures[index].tempo_expressions.clone();
                for multi_tempo_expression in tempo_expressions {
                    self.calculate_tempo_expressions_for_multi_tempo_expression(
                        g,
                        source_measure,
                        multi_tempo_expression,
                        index,
                    );
                }
                i += 1.0;
            }
        }

        pub fn calculate_rehearsal_marks(&mut self, g: &mut GraphicalMusicSheet) {
            if !g.sheet.rules.render_rehearsal_marks {
                return;
            }
            for i in 0..g.sheet.source_measures.len() {
                self.calculate_rehearsal_mark(g, SourceMeasureIx::new(i));
            }
        }

        /// The rehearsal mark as a stave section on the first visible staff.
        pub fn calculate_rehearsal_mark(&mut self, g: &mut GraphicalMusicSheet, measure: SourceMeasureIx) {
            let Some(rehearsal_expression) = g.sheet.source_measures[measure.ix()].rehearsal_expression.clone() else {
                return;
            };
            let first_measure = g.measure_list[0][0].expect("MeasureList[0][0] is undefined");
            let first_measure_number = g[first_measure].measure_number as f64; // 0 for a pickup
            let measure_number =
                js_max(g.sheet.source_measures[measure.ix()].measure_number as f64 - first_measure_number, 0.0)
                    as usize;
            for g_measure in g.measure_list[measure_number].clone() {
                let Some(g_measure) = g_measure else { continue };
                let Some(vf_stave) = g[g_measure].vf.stave else { continue };
                if !GraphicalMeasure::is_visible(g, g_measure) {
                    continue; // potentially a multi measure rest
                }
                let rules = &g.sheet.rules;
                let mut y_offset = -rules.rehearsal_mark_y_offset_default - rules.rehearsal_mark_y_offset;
                let parent = g[g_measure].parent_source_measure.expect("measure without parentSourceMeasure");
                if g.sheet.source_measures[parent.ix()].is_reduced_to_multi_rest {
                    y_offset += rules.rehearsal_mark_y_offset_added_for_rehearsal_marks;
                }
                let mut x_offset = rules.rehearsal_mark_x_offset_default + rules.rehearsal_mark_x_offset;
                if g.sheet.source_measures[measure.ix()].is_system_start_measure {
                    x_offset += rules.rehearsal_mark_x_offset_system_start_measure;
                }
                let font_size = rules.rehearsal_mark_font_size;
                g.vf[vf_stave].set_section(&rehearsal_expression.label, y_offset, Some(x_offset), Some(font_size));
                return; // only one rehearsal mark, at the top visible instrument
            }
        }

        pub fn calculate_mood_and_unknown_expressions(&mut self, g: &mut GraphicalMusicSheet) {
            for i in 0..g.sheet.source_measures.len() {
                let expressions = g.sheet.source_measures[i].staff_linked_expressions.clone();
                for (j, staff_expressions) in expressions.iter().enumerate() {
                    let Some(measure) = Self::measure_at(g, i, j) else { continue };
                    let mut staff_index_to_use = j;
                    if !Self::measure_staff_is_visible(g, measure) {
                        if j == 0 {
                            // a hidden first staff: words go on the first visible staff (#1621)
                            let row_len = g.measure_list[i].len();
                            let visible = (0..row_len).find(|&s| {
                                Self::measure_at(g, i, s).is_some_and(|m| Self::measure_staff_is_visible(g, m))
                            });
                            match visible {
                                Some(s) => staff_index_to_use = s,
                                None => continue,
                            }
                        } else {
                            continue;
                        }
                    }
                    for &multi_expression in staff_expressions {
                        let me = g.sheet.multi_expression(multi_expression);
                        if !me.mood_list.is_empty() || !me.unknown_list.is_empty() {
                            self.calculate_mood_and_unknown_expression(g, multi_expression, i, staff_index_to_use);
                        }
                    }
                }
            }
        }

        /// Stem up for the main voice and down for others when a staff has several voices.
        fn calculate_stem_direction_from_voices(g: &mut GraphicalMusicSheet, voice_entry: VoiceEntryIx) {
            let ve = g.sheet.voice_entry(voice_entry);
            let sse = ve.parent_source_staff_entry.expect("voice entry without ParentSourceStaffEntry");
            let sse = g.sheet.source_staff_entry(sse);
            let direction = if sse.staff_entry_link.is_some() {
                // a StaffEntryLink: no main/linked voice check
                Some(if sse.voice_entries.first() == Some(&voice_entry) {
                    StemDirectionType::Up
                } else {
                    StemDirectionType::Down
                })
            } else if g.sheet.voice(ve.parent_voice).master.is_some() {
                Some(StemDirectionType::Down)
            } else if sse.voice_entries.len() > 1 {
                Some(StemDirectionType::Up)
            } else {
                None
            };
            if let Some(direction) = direction {
                g.sheet.voice_entry_mut(voice_entry).wanted_stem_direction = direction;
            }
        }

        /// Takes a stem direction already set on another note of the voice entry's beam.
        fn set_beam_notes_wanted_stem_directions(g: &mut GraphicalMusicSheet, voice_entry: VoiceEntryIx) {
            let ve = g.sheet.voice_entry(voice_entry);
            let Some(&first) = ve.notes.first() else {
                return;
            };
            let Some(beam) = g.sheet.note(first).beam else {
                return;
            };
            let own_staff = g
                .sheet
                .source_staff_entry(ve.parent_source_staff_entry.expect("no ParentSourceStaffEntry"))
                .parent_staff
                .expect("no ParentStaff");
            let own_staff_id = g.sheet.staff(own_staff).id();
            for &note in &g.sheet.beam(beam).notes {
                let n = g.sheet.note(note);
                // hidden note heads don't decide the beam direction
                if n.notehead.as_ref().is_some_and(|h| h.shape() == NoteHeadShape::None) {
                    continue;
                }
                let note_ve = g.sheet.voice_entry(n.voice_entry);
                if note_ve.wanted_stem_direction != StemDirectionType::Undefined {
                    let staff = g
                        .sheet
                        .source_staff_entry(note_ve.parent_source_staff_entry.expect("no ParentSourceStaffEntry"))
                        .parent_staff
                        .expect("no ParentStaff");
                    if g.sheet.staff(staff).id() == own_staff_id {
                        let direction = note_ve.wanted_stem_direction;
                        g.sheet.voice_entry_mut(voice_entry).wanted_stem_direction = direction;
                        break;
                    }
                }
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use crate::common::data_objects::{AccidentalEnum, NoteEnum, Pitch};
        use crate::musical_score::graphical::graphical_music_page::GraphicalMusicPage;
        use crate::musical_score::graphical::graphical_music_sheet::test_support::{
            graphical_sheet_from_musicxml, hand_built_sheet,
        };
        use crate::musical_score::interfaces::ITransposeCalculator;
        use std::rc::Rc;

        /// One part; the first measure carries divisions 1, the key, 4/4 and a G clef.
        fn score(fifths: i32, header: &str, measures: &[&str]) -> String {
            let mut body = String::new();
            for (i, m) in measures.iter().enumerate() {
                let attributes = if i == 0 {
                    format!(
                        "<attributes><divisions>1</divisions><key><fifths>{fifths}</fifths></key>\
                         <time><beats>4</beats><beat-type>4</beat-type></time><clef><sign>G</sign><line>2</line></clef></attributes>"
                    )
                } else {
                    String::new()
                };
                body += &format!(r#"<measure number="{}">{attributes}{m}</measure>"#, i + 1);
            }
            format!(
                r#"<?xml version="1.0" encoding="UTF-8"?><score-partwise version="3.1">{header}<part-list><score-part id="P1"><part-name>Piano</part-name></score-part></part-list><part id="P1">{body}</part></score-partwise>"#
            )
        }

        fn note(step: &str, alter: i32, octave: i32, extra: &str) -> String {
            let alter = if alter != 0 { format!("<alter>{alter}</alter>") } else { String::new() };
            format!(
                "<note>{extra}<pitch><step>{step}</step>{alter}<octave>{octave}</octave></pitch><duration>1</duration><type>quarter</type></note>"
            )
        }

        /// What `prepareGraphicalMusicSheet` does for the measures, without P1's hooks: graphical
        /// measures per staff via `createGraphicalMeasure` into `MeasureList`.
        #[allow(clippy::needless_range_loop)]
        fn create_measures(g: &mut GraphicalMusicSheet, calc: &mut MusicSheetCalculator) {
            let mut accidental_calculators = calc.create_accidental_calculators(g);
            let mut active_clefs = g.initialize_active_clefs();
            let mut open_lyric_words = Vec::new();
            let mut open_octave_shifts = Vec::new();
            for i in 0..g.sheet.source_measures.len() {
                let sm = SourceMeasureIx::new(i);
                let mut row = Vec::new();
                for staff_index in 0..g.sheet.source_measure(sm).complete_number_of_staves() {
                    let m = calc.create_graphical_measure(
                        g,
                        sm,
                        &mut Vec::new(),
                        &mut Vec::new(),
                        &mut accidental_calculators[staff_index],
                        &mut active_clefs,
                        &mut open_octave_shifts,
                        &mut open_lyric_words,
                        staff_index,
                        &mut Vec::new(),
                    );
                    row.push(m);
                }
                g.measure_list.push(row);
            }
        }

        fn drawn_accidentals(g: &GraphicalMusicSheet, measure: GraphicalMeasureIx) -> Vec<AccidentalEnum> {
            let mut result = Vec::new();
            for &gse in &g[measure].staff_entries {
                for &gve in &g[gse].graphical_voice_entries {
                    for &n in &g[gve].notes {
                        result.push(g[n].drawn_accidental);
                    }
                }
            }
            result
        }

        #[test]
        fn graphical_measures_notes_and_accidentals_in_g_major() {
            let m1 = [note("F", 1, 4, ""), note("F", 0, 4, ""), note("F", 1, 4, ""), note("G", 0, 4, "")].concat();
            let m2 = [note("F", 1, 4, ""), note("C", 1, 5, ""), note("C", 1, 5, ""), note("B", -1, 4, "")].concat();
            let mut g = graphical_sheet_from_musicxml(&score(1, "", &[&m1, &m2]));
            let mut calc = MusicSheetCalculator::default();
            create_measures(&mut g, &mut calc);
            let measures: Vec<GraphicalMeasureIx> = g.measure_list.iter().map(|r| r[0].unwrap()).collect();
            assert_eq!(g[measures[0]].staff_entries.len(), 4);
            assert!(!g[measures[0]].has_only_rests);
            use AccidentalEnum::*;
            // F# is in the key, F needs a natural, the next F# a sharp again
            assert_eq!(drawn_accidentals(&g, measures[0]), vec![None, Natural, Sharp, None]);
            // a new measure resets the in-measure alterations
            assert_eq!(drawn_accidentals(&g, measures[1]), vec![None, Sharp, None, Flat]);
            // no transposition: TransposedPitch cleared, halfTone from the source pitch
            let n =
                g.sheet.note(g[g[g[g[measures[0]].staff_entries[1]].graphical_voice_entries[0]].notes[0]].source_note);
            assert!(n.transposed_pitch.is_none());
            assert_eq!(n.half_tone, n.pitch.as_ref().unwrap().get_half_tone());
            // each graphical note's box hangs below its voice entry's
            let gn = g[g[g[measures[0]].staff_entries[0]].graphical_voice_entries[0]].notes[0];
            let gve_bb = g[g[gn].parent_voice_entry].position_and_shape;
            assert_eq!(g.boxes[g[gn].position_and_shape].parent(), Some(gve_bb));
        }

        struct ToD5;

        impl ITransposeCalculator for ToD5 {
            fn transpose_pitch(&self, _pitch: &Pitch, _key: Option<&KeyInstruction>, _halftones: f64) -> Pitch {
                Pitch::new(NoteEnum::D, 2, AccidentalEnum::None)
            }

            fn transpose_key(&self, key: &mut KeyInstruction, _transpose: f64) {
                *key = KeyInstruction::new(key.key() + 2, key.mode());
            }
        }

        #[test]
        fn transposition_writes_transposed_pitch_and_half_tone() {
            let m1 = [note("C", 0, 4, ""), note("E", 0, 4, ""), note("G", 0, 4, ""), note("C", 0, 5, "")].concat();
            let mut g = graphical_sheet_from_musicxml(&score(0, "", &[&m1]));
            g.sheet.transpose = 2.0;
            let mut calc = MusicSheetCalculator { transpose_calculator: Some(Rc::new(ToD5)), ..Default::default() };
            let accidental_calculators = calc.create_accidental_calculators(&mut g);
            assert_eq!(accidental_calculators[0].active_key_instruction().unwrap().key(), 2);
            create_measures(&mut g, &mut calc);
            let measure = g.measure_list[0][0].unwrap();
            let d5 = Pitch::new(NoteEnum::D, 2, AccidentalEnum::None);
            for &gse in &g[measure].staff_entries {
                let gn = g[g[gse].graphical_voice_entries[0]].notes[0];
                let n = g.sheet.note(g[gn].source_note);
                assert_eq!(n.transposed_pitch.as_ref().map(Pitch::get_half_tone), Some(d5.get_half_tone()));
                assert_eq!(n.half_tone, d5.get_half_tone());
            }
            // without a transpose calculator the pitch stays (OSMD only logs)
            let mut g = graphical_sheet_from_musicxml(&score(0, "", &[&m1]));
            g.sheet.transpose = 2.0;
            let mut calc = MusicSheetCalculator::default();
            create_measures(&mut g, &mut calc);
            let gse = g[g.measure_list[0][0].unwrap()].staff_entries[1];
            let n = g.sheet.note(g[g[g[gse].graphical_voice_entries[0]].notes[0]].source_note);
            assert_eq!(
                n.transposed_pitch.as_ref().map(Pitch::get_half_tone),
                n.pitch.as_ref().map(Pitch::get_half_tone)
            );
        }

        #[test]
        fn empty_measure_is_filled_with_a_whole_rest() {
            let m1 = [note("C", 0, 4, ""), note("E", 0, 4, ""), note("G", 0, 4, ""), note("C", 0, 5, "")].concat();
            let rest = "<note><rest/><duration>4</duration><type>whole</type></note>";
            let xml = score(0, "", &[&m1, rest])
                .replace(&format!(r#"<measure number="2">{rest}</measure>"#), r#"<measure number="2"></measure>"#);
            let mut g = graphical_sheet_from_musicxml(&xml);
            g.sheet.rules.fill_empty_measures_with_whole_rest = FillEmptyMeasuresWithWholeRests::YesInvisible;
            let mut calc = MusicSheetCalculator::default();
            create_measures(&mut g, &mut calc);
            let measure = g.measure_list[1][0].expect("graphical measure for the empty measure");
            assert_eq!(g[measure].staff_entries.len(), 1);
            let gve = g[g[measure].staff_entries[0]].graphical_voice_entries[0];
            let rest_note = g.sheet.note(g[g[gve].notes[0]].source_note);
            assert!(rest_note.is_rest() && rest_note.is_whole_measure_rest && !rest_note.print_object);
            assert!(g[measure].has_only_rests);
        }

        #[test]
        fn tie_directions() {
            let chord = [
                note("C", 0, 4, "")
                    .replace("<type>", r#"<tie type="start"/><type>"#)
                    .replace("</type>", r#"</type><notations><tied type="start"/></notations>"#),
                note("E", 0, 4, "<chord/>")
                    .replace("<type>", r#"<tie type="start"/><type>"#)
                    .replace("</type>", r#"</type><notations><tied type="start"/></notations>"#),
                note("C", 0, 4, "")
                    .replace("<type>", r#"<tie type="stop"/><type>"#)
                    .replace("</type>", r#"</type><notations><tied type="stop"/></notations>"#),
                note("E", 0, 4, "<chord/>")
                    .replace("<type>", r#"<tie type="stop"/><type>"#)
                    .replace("</type>", r#"</type><notations><tied type="stop"/></notations>"#),
                note("G", 0, 4, ""),
                note("G", 0, 4, ""),
            ]
            .concat();
            let mut g = graphical_sheet_from_musicxml(&score(0, "", &[&chord]));
            let mut calc = MusicSheetCalculator::default();
            create_measures(&mut g, &mut calc);
            let gse = g[g.measure_list[0][0].unwrap()].staff_entries[0];
            let gve = g[gse].graphical_voice_entries[0];
            let ties: Vec<TieIx> = g[gve].notes.iter().filter_map(|&n| g.sheet.note(g[n].source_note).tie).collect();
            assert_eq!(ties.len(), 2);
            g[gse].ties = ties.clone();
            calc.set_tie_directions(&mut g, Some(gse));
            let direction_of = |g: &GraphicalMusicSheet, step: NoteEnum| {
                let tie = *ties
                    .iter()
                    .find(|&&t| {
                        g.sheet.note(g.sheet.tie(t).notes[0]).pitch.as_ref().unwrap().fundamental_note() == step
                    })
                    .unwrap();
                g.sheet.tie(tie).tie_direction
            };
            assert_eq!(direction_of(&g, NoteEnum::E), PlacementEnum::Above);
            assert_eq!(direction_of(&g, NoteEnum::C), PlacementEnum::Below);
            // a single tie in voice 1 keeps an undefined direction
            g.sheet.tie_mut(ties[0]).tie_direction = PlacementEnum::NotYetDefined;
            g[gse].ties = vec![ties[0]];
            calc.set_tie_directions(&mut g, Some(gse));
            assert_eq!(g.sheet.tie(ties[0]).tie_direction, PlacementEnum::NotYetDefined);
        }

        #[test]
        fn vertical_containers_and_relative_positions_from_timestamps() {
            let m = [note("C", 0, 4, ""), note("D", 0, 4, ""), note("E", 0, 4, ""), note("F", 0, 4, "")].concat();
            let mut g = graphical_sheet_from_musicxml(&score(0, "", &[&m, &m]));
            let mut calc = MusicSheetCalculator::default();
            create_measures(&mut g, &mut calc);
            calc.calculate_vertical_containers_list(&mut g);
            calc.set_indices_to_vertical_graphical_containers(&mut g);
            let containers = g.vertical_graphical_staff_entry_containers.clone();
            assert_eq!(containers.len(), 8);
            for (i, &c) in containers.iter().enumerate() {
                assert_eq!(g[c].index, Some(i));
                assert_eq!(g[c].absolute_timestamp.real_value(), i as f64 * 0.25);
                let gse = g[c].staff_entries[0].unwrap();
                assert_eq!(g[gse].parent_vertical_container, Some(c));
            }
            // staff entries at x 0, 10, 20, 30 in measures at x 0 and 40
            for (mi, row) in g.measure_list.clone().iter().enumerate() {
                let m = row[0].unwrap();
                let mbb = g[m].position_and_shape;
                g.boxes[mbb].set_relative_position(PointF2D::new(40.0 * mi as f64, 0.0));
                for (k, gse) in g[m].staff_entries.clone().into_iter().enumerate() {
                    let bb = g[gse].position_and_shape;
                    g.boxes[bb].set_relative_position(PointF2D::new(10.0 * k as f64, 0.0));
                }
            }
            let system = crate::musical_score::graphical::music_system::MusicSystem::create(&mut g, 0);
            let sl = crate::musical_score::graphical::staff_line::StaffLine::create(&mut g, system, StaffIx(0));
            for row in g.measure_list.clone() {
                g[row[0].unwrap()].parent_staff_line = Some(sl);
            }
            // halfway between the 2nd and 3rd entry of measure 1
            let p = calc.get_relative_position_in_staff_line_from_timestamp(
                &g,
                Fraction::of(3.0, 8.0),
                0,
                sl,
                false,
                0.0,
                false,
            );
            assert_eq!(p, PointF2D::new(15.0, 0.0));
            // across the bar line: the right entry is in the next measure
            let p = calc.get_relative_position_in_staff_line_from_timestamp(
                &g,
                Fraction::of(7.0, 8.0),
                0,
                sl,
                false,
                0.0,
                false,
            );
            assert_eq!(p, PointF2D::new(35.0, 0.0));
            assert_eq!(calc.get_relative_x_position_from_timestamp(&g, Fraction::of(5.0, 4.0)), 50.0);
            assert_eq!(calc.get_first_left_not_null_staff_entry_from_container(&g, 3, 1, false), None);
        }

        #[test]
        fn sheet_and_page_labels() {
            let header = r#"<work><work-title>Title</work-title></work><identification><creator type="composer">Comp</creator><creator type="lyricist">Lyr</creator></identification>"#;
            let m = [note("C", 0, 4, ""), note("D", 0, 4, ""), note("E", 0, 4, ""), note("F", 0, 4, "")].concat();
            let mut g = graphical_sheet_from_musicxml(&score(0, header, &[&m]));
            g.sheet.page_width = 100.0;
            let mut calc = MusicSheetCalculator::default();
            calc.calculate_sheet_label_bounding_boxes(&mut g);
            let title = g.title.expect("title label");
            assert!(g[title].label.is_credit_label);
            // half-width measurer: 5 chars * 0.5 * height 4 = 10 wide, centered at the bottom
            let bb = g[title].position_and_shape;
            assert_eq!((g.boxes[bb].border_left(), g.boxes[bb].border_right()), (-5.0, 5.0));
            let page = GraphicalMusicPage::create(&mut g);
            calc.calculate_page_labels(&mut g, page);
            assert_eq!(rel(&g, bb), PointF2D::new(50.0, 9.0));
            let composer = g.composer.expect("composer label");
            let lyricist = g.lyricist.expect("lyricist label");
            // no systems: the first system's top margin defaults to 10
            assert_eq!(rel(&g, label_box(&g, composer)), PointF2D::new(100.0 - g.sheet.rules.page_right_margin, 8.0));
            // the lyricist is not placed lower than the composer
            let lyricist_bb = label_box(&g, lyricist);
            assert_eq!(rel(&g, lyricist_bb), PointF2D::new(5.0, 8.0));
            assert_eq!(g[page].labels, vec![title, composer, lyricist]);
            assert_eq!(g.boxes[lyricist_bb].parent(), Some(g[page].position_and_shape));
            // switching titles off clears the label
            g.sheet.rules.render_title = false;
            calc.calculate_sheet_label_bounding_boxes(&mut g);
            assert_eq!(g.title, None);
        }

        #[test]
        fn lyric_dashes_spread_over_the_gap() {
            let mut hb = hand_built_sheet();
            let mut calc = MusicSheetCalculator::default();
            let sl = hb.staff_line;
            calc.calculate_dashes(&mut hb.g, sl, 0.0, 40.0, 3.0);
            let xs: Vec<f64> = hb.g[sl].lyrics_dashes.iter().map(|&d| rel(&hb.g, label_box(&hb.g, d)).x).collect();
            assert_eq!(xs, vec![10.0, 30.0]);
            assert_eq!(calc.staff_lines_with_lyric_words, vec![sl]);
            // a short gap: one dash in the middle; a very short one: a smaller dash, moved up
            hb.g[sl].lyrics_dashes.clear();
            calc.calculate_dashes(&mut hb.g, sl, 0.0, 20.0, 3.0);
            calc.calculate_dashes(&mut hb.g, sl, 0.0, 0.5, 3.0);
            let dashes = hb.g[sl].lyrics_dashes.clone();
            assert_eq!(rel(&hb.g, label_box(&hb.g, dashes[0])), PointF2D::new(10.0, 3.0));
            assert_eq!(hb.g[dashes[1]].label.font_height, Some(1.6));
            assert_eq!(rel(&hb.g, label_box(&hb.g, dashes[1])), PointF2D::new(0.25, 3.0 - 0.16));
            assert_eq!(hb.g.boxes[label_box(&hb.g, dashes[1])].parent(), Some(hb.g[sl].position_and_shape));
            // underscores
            calc.calculate_single_lyric_word_with_underscore(&mut hb.g, sl, 1.0, 4.0, 2.0);
            let line = &hb.g[sl].lyric_lines[0];
            assert_eq!((line.start, line.end), (PointF2D::new(1.0, 2.0), PointF2D::new(4.0, 2.0)));
        }

        fn set_borders(g: &mut GraphicalMusicSheet, bb: BoundingBoxIx, top: f64, bottom: f64) {
            let b = &mut g.boxes[bb];
            b.set_border_left(-0.5);
            b.set_border_right(0.5);
            b.set_border_top(top);
            b.set_border_bottom(bottom);
            b.set_border_margin_left(-0.5);
            b.set_border_margin_right(0.5);
            b.set_border_margin_top(top);
            b.set_border_margin_bottom(bottom);
        }

        #[test]
        fn rest_placement_against_notes_of_the_other_voice() {
            // voice 1: a quarter rest; voice 2: a note at the rest's position
            let m = format!(
                "<note><rest/><duration>1</duration><voice>1</voice><type>quarter</type></note>{}<backup><duration>2</duration></backup>{}",
                note("G", 0, 4, "").replace("<type>", "<voice>1</voice><type>"),
                [note("E", 0, 4, ""), note("E", 0, 4, "")].concat().replace("<type>", "<voice>2</voice><type>"),
            );
            let mut g = graphical_sheet_from_musicxml(&score(0, "", &[&m]));
            let mut calc = MusicSheetCalculator::default();
            create_measures(&mut g, &mut calc);
            let measure = g.measure_list[0][0].unwrap();
            let gse = g[measure].staff_entries[0];
            let gves = g[gse].graphical_voice_entries.clone();
            assert_eq!(gves.len(), 2);
            let rest = g[gves[0]].notes[0];
            let other = g[gves[1]].notes[0];
            let (rest_bb, other_bb) = (g[rest].position_and_shape, g[other].position_and_shape);
            set_borders(&mut g, rest_bb, -1.0, 1.0);
            set_borders(&mut g, other_bb, -0.5, 0.5);
            g.boxes[other_bb].set_relative_position(PointF2D::new(0.0, 3.0));
            g.boxes[rest_bb].set_relative_position(PointF2D::new(0.0, 2.5));
            calc.optimize_rest_note_placement(&mut g, gse, measure);
            let other_is_linked = {
                let ve = g.sheet.note(g[other].source_note).voice_entry;
                g.sheet.voice(g.sheet.voice_entry(ve).parent_voice).master.is_some()
            };
            // collision: the rest goes above the other voice's top margin (2.5), with 0.5 more
            // space if that is a linked voice
            let expected = if other_is_linked { 2.5 - 1.0 - 0.5 } else { 2.5 - 1.0 };
            assert_eq!(rel(&g, rest_bb), PointF2D::new(0.0, expected));
        }

        #[test]
        fn stem_directions_from_voices_and_beams() {
            let beamed = |step: &str, b: &str| {
                note(step, 0, 4, "").replace("</type>", &format!(r#"</type><beam number="1">{b}</beam>"#))
            };
            let m = [
                beamed("C", "begin").replace("<duration>1</duration>", "<duration>1</duration><voice>1</voice>"),
                beamed("D", "end").replace("<duration>1</duration>", "<duration>1</duration><voice>1</voice>"),
                "<backup><duration>2</duration></backup>".to_string(),
                note("A", 0, 3, "").replace("<duration>1</duration>", "<duration>2</duration><voice>2</voice>"),
            ]
            .concat();
            let mut g = graphical_sheet_from_musicxml(&score(0, "", &[&m]));
            let sm = &g.sheet.source_measures[0];
            let first_container = sm.vertical_source_staff_entry_containers[0];
            let sse = g.sheet.vertical_container(first_container).staff_entries[0].unwrap();
            let ves = g.sheet.source_staff_entry(sse).voice_entries.clone();
            assert_eq!(ves.len(), 2);
            MusicSheetCalculator::calculate_stem_direction_from_voices(&mut g, ves[0]);
            MusicSheetCalculator::calculate_stem_direction_from_voices(&mut g, ves[1]);
            assert_eq!(g.sheet.voice_entry(ves[0]).wanted_stem_direction, StemDirectionType::Up);
            let linked = g.sheet.voice(g.sheet.voice_entry(ves[1]).parent_voice).master.is_some();
            let expected = if linked { StemDirectionType::Down } else { StemDirectionType::Up };
            assert_eq!(g.sheet.voice_entry(ves[1]).wanted_stem_direction, expected);
            // the second beam note takes the first one's direction
            let beam = g.sheet.note(g.sheet.voice_entry(ves[0]).notes[0]).beam.expect("beam");
            let second = g.sheet.note(g.sheet.beam(beam).notes[1]).voice_entry;
            assert_eq!(g.sheet.voice_entry(second).wanted_stem_direction, StemDirectionType::Undefined);
            MusicSheetCalculator::set_beam_notes_wanted_stem_directions(&mut g, second);
            assert_eq!(g.sheet.voice_entry(second).wanted_stem_direction, StemDirectionType::Up);
        }
    }
}
