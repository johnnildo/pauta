//! Port of `src/MusicalScore/Graphical/VexFlow/VexFlowGraphicalSymbolFactory.ts` (OSMD 1.9.7).
//!
//! OSMD's static `MusicSheetCalculator.symbolFactory`; the methods are free functions on the
//! graphical sheet. The VexFlow work (`setAccidental`'s `vfpitch`, the `VF.ClefNote` of
//! `createInStaffClef`) is a `PHASE B` hook.

use crate::common::data_objects::{Fraction, Pitch};
use crate::musical_score::graphical::graphical_chord_symbol_container::GraphicalChordSymbolContainer;
use crate::musical_score::graphical::graphical_label::GraphicalLabel;
use crate::musical_score::graphical::graphical_measure::{GraphicalMeasure, MeasureKind};
use crate::musical_score::graphical::graphical_music_sheet::GraphicalMusicSheet;
use crate::musical_score::graphical::graphical_note::GraphicalNote;
use crate::musical_score::graphical::graphical_staff_entry::GraphicalStaffEntry;
use crate::musical_score::graphical::graphical_voice_entry::GraphicalVoiceEntry;
use crate::musical_score::graphical::ix::*;
use crate::musical_score::graphical::music_system::MusicSystem;
use crate::musical_score::graphical::staff_line::StaffLine;
use crate::musical_score::ix::{
    NoteIx, SourceMeasureIx, SourceStaffEntryIx, StaffIx, TechnicalInstructionIx, VoiceEntryIx,
};
use crate::musical_score::voice_data::expressions::{OctaveEnum, PlacementEnum};
use crate::musical_score::voice_data::instructions::clef_instruction::ClefInstruction;
use crate::musical_score::voice_data::instructions::key_instruction::KeyInstruction;

pub fn create_music_system(g: &mut GraphicalMusicSheet, system_index: usize) -> MusicSystemIx {
    MusicSystem::create(g, system_index)
}

pub fn create_staff_line(
    g: &mut GraphicalMusicSheet,
    parent_system: MusicSystemIx,
    parent_staff: StaffIx,
) -> StaffLineIx {
    StaffLine::create(g, parent_system, parent_staff)
}

/// `isTabMeasure` is ignored, as in OSMD.
pub fn create_graphical_measure(
    g: &mut GraphicalMusicSheet,
    source_measure: SourceMeasureIx,
    staff: StaffIx,
    _is_tab_measure: bool,
) -> GraphicalMeasureIx {
    GraphicalMeasure::create(g, MeasureKind::Normal, Some(staff), Some(source_measure), None)
}

pub fn create_multi_rest_measure(
    g: &mut GraphicalMusicSheet,
    source_measure: SourceMeasureIx,
    staff: StaffIx,
    staff_line: Option<StaffLineIx>,
) -> GraphicalMeasureIx {
    GraphicalMeasure::create(g, MeasureKind::MultiRest, Some(staff), Some(source_measure), staff_line)
}

pub fn create_tab_staff_measure(
    g: &mut GraphicalMusicSheet,
    source_measure: SourceMeasureIx,
    staff: StaffIx,
) -> GraphicalMeasureIx {
    GraphicalMeasure::create(g, MeasureKind::Tab, Some(staff), Some(source_measure), None)
}

/// A measure without source measure at the end of a staff line (its `MeasureNumber` stays -1).
pub fn create_extra_graphical_measure(g: &mut GraphicalMusicSheet, staff_line: StaffLineIx) -> GraphicalMeasureIx {
    let staff = g[staff_line].parent_staff;
    let extra_graphical_measure = GraphicalMeasure::create(g, MeasureKind::Normal, Some(staff), None, Some(staff_line));
    g[extra_graphical_measure].is_extra_graphical_measure = true;
    g[extra_graphical_measure].extra_graphical_measure_previous_measure = g[staff_line].measures.last().copied();
    extra_graphical_measure
}

pub fn create_staff_entry(
    g: &mut GraphicalMusicSheet,
    source_staff_entry: SourceStaffEntryIx,
    measure: GraphicalMeasureIx,
) -> GraphicalStaffEntryIx {
    GraphicalStaffEntry::create(g, measure, Some(source_staff_entry), None)
}

pub fn create_voice_entry(
    g: &mut GraphicalMusicSheet,
    parent_voice_entry: VoiceEntryIx,
    parent_staff_entry: GraphicalStaffEntryIx,
) -> GraphicalVoiceEntryIx {
    GraphicalVoiceEntry::create(g, parent_voice_entry, Some(parent_staff_entry))
}

pub fn create_note(
    g: &mut GraphicalMusicSheet,
    note: NoteIx,
    graphical_voice_entry: GraphicalVoiceEntryIx,
    active_clef: ClefInstruction,
    octave_shift: OctaveEnum,
    graphical_note_length: Option<Fraction>,
) -> GraphicalNoteIx {
    GraphicalNote::create(g, note, graphical_voice_entry, active_clef, octave_shift, graphical_note_length)
}

pub fn create_grace_note(
    g: &mut GraphicalMusicSheet,
    note: NoteIx,
    graphical_voice_entry: GraphicalVoiceEntryIx,
    active_clef: ClefInstruction,
    octave_shift: OctaveEnum,
) -> GraphicalNoteIx {
    GraphicalNote::create(g, note, graphical_voice_entry, active_clef, octave_shift, None)
}

/// The accidental is added in `setAccidental`.
pub fn add_graphical_accidental(g: &mut GraphicalMusicSheet, graphical_note: GraphicalNoteIx, pitch: &Pitch) {
    GraphicalNote::set_accidental(g, graphical_note, pitch);
}

/// Empty in OSMD.
pub fn add_fermata_at_tied_end_note(
    _g: &mut GraphicalMusicSheet,
    _tied_note: NoteIx,
    _graphical_staff_entry: GraphicalStaffEntryIx,
) {
}

/// Empty in OSMD.
pub fn create_graphical_technical_instruction(
    _g: &mut GraphicalMusicSheet,
    _technical_instruction: TechnicalInstructionIx,
    _graphical_staff_entry: GraphicalStaffEntryIx,
) {
}

pub fn create_in_staff_clef(
    g: &mut GraphicalMusicSheet,
    graphical_staff_entry: GraphicalStaffEntryIx,
    clef_instruction: &ClefInstruction,
) {
    let vf_clef_params = super::vex_flow_converter::clef(clef_instruction, "small");
    let clef_note = pauta_engrave::clefnote::ClefNote::new(
        &vf_clef_params.type_,
        Some(&vf_clef_params.size),
        vf_clef_params.annotation.as_deref(),
    )
    .expect("new VF.ClefNote");
    let id = g.vf.add_note(clef_note);
    g[graphical_staff_entry].vf.vf_clef_before = Some(id);
}

/// The chord symbols of the source staff entry, side by side above (or below) the entry; over
/// a whole-measure rest they start at the measure begin.
pub fn create_chord_symbols(
    g: &mut GraphicalMusicSheet,
    source_staff_entry: SourceStaffEntryIx,
    graphical_staff_entry: GraphicalStaffEntryIx,
    key_instruction: Option<&KeyInstruction>,
    transpose_halftones: f64,
) {
    let mut x_shift = 0.0;
    let chord_symbol_spacing = g.sheet.rules.chord_symbol_x_spacing;
    let containers = g.sheet.source_staff_entry(source_staff_entry).chord_symbol_containers.clone();
    for chord_symbol_container in containers {
        let Some(chord_symbol_container) = chord_symbol_container else {
            continue;
        };
        let mut parent_bbox = g[graphical_staff_entry].position_and_shape;
        let gves = &g[graphical_staff_entry].graphical_voice_entries;
        if gves.len() == 1 && g[gves[0]].notes.len() == 1 {
            let note = g[g[gves[0]].notes[0]].source_note;
            if g.sheet.note(note).is_whole_rest(&g.sheet) {
                let measure = g[graphical_staff_entry].parent_measure;
                parent_bbox = g[measure].position_and_shape;
                x_shift += g[measure].begin_instructions_width;
                x_shift += g.sheet.rules.chord_symbol_whole_measure_rest_x_offset;
            }
        }
        let text_height = g.sheet.rules.chord_symbol_text_height;
        let graphical_chord_symbol_container = GraphicalChordSymbolContainer::create(
            g,
            chord_symbol_container,
            parent_bbox,
            text_height,
            key_instruction,
            transpose_halftones,
        );
        let placement = g.sheet.chord_symbol_container(chord_symbol_container).placement;
        let graphical_label = g[graphical_chord_symbol_container].graphical_label;
        let label_bb = g[graphical_label].position_and_shape;
        let rules = &g.sheet.rules;
        let (staff_height, y_offset) = (rules.staff_height, rules.chord_symbol_y_offset);
        if placement == PlacementEnum::Below {
            g.boxes[label_bb].set_relative_y(staff_height + y_offset);
        } else {
            let y = g.boxes[label_bb].relative_position().y - y_offset;
            g.boxes[label_bb].set_relative_y(y);
        }
        GraphicalLabel::set_label_position_and_shape_borders(g, graphical_label);
        let mut extra_x_shift_for_short_chord_symbols = 0.0;
        if g.boxes[label_bb].size().width < g.sheet.rules.chord_symbol_extra_x_shift_width_threshold {
            extra_x_shift_for_short_chord_symbols = g.sheet.rules.chord_symbol_extra_x_shift_for_short_chord_symbols;
        }
        let x = g.boxes[label_bb].relative_position().x + (x_shift + extra_x_shift_for_short_chord_symbols);
        g.boxes[label_bb].set_relative_x(x);
        GraphicalLabel::set_label_position_and_shape_borders(g, graphical_label);
        let container_bb = g[graphical_chord_symbol_container].position_and_shape;
        g.boxes.calculate_bounding_box(container_bb, None);
        g[graphical_staff_entry].graphical_chord_containers.push(graphical_chord_symbol_container);
        x_shift += g.boxes[label_bb].size().width + chord_symbol_spacing;
    }
}
