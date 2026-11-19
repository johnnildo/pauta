//! Port of `src/MusicalScore/Graphical/GraphicalNote.ts` (OSMD 1.9.7) together with the
//! non-VexFlow fields of `VexFlow/VexFlowGraphicalNote.ts` (one concrete type).

use crate::common::data_objects::{AccidentalEnum, Fraction};
use crate::musical_score::graphical::graphical_music_sheet::GraphicalMusicSheet;
use crate::musical_score::graphical::graphical_object::GraphicalObjectRef;
use crate::musical_score::graphical::ix::*;
use crate::musical_score::ix::NoteIx;
use crate::musical_score::voice_data::expressions::OctaveEnum;
use crate::musical_score::voice_data::instructions::clef_instruction::ClefInstruction;

#[derive(Clone, Debug)]
pub struct GraphicalNote {
    pub position_and_shape: BoundingBoxIx,
    pub source_note: NoteIx,
    pub drawn_accidental: AccidentalEnum,
    pub graphical_note_length: Fraction,
    pub parent_voice_entry: GraphicalVoiceEntryIx,
    pub number_of_dots: u32,
    /// Undefined until set.
    pub staff_line: Option<f64>,
    pub base_fingering_x_offset: Option<f64>,
    pub base_string_number_x_offset: Option<f64>,
    pub line_shift: f64,
    // VexFlowGraphicalNote
    pub octave_shift: OctaveEnum,
    /// The clef active at this note.
    pub clef: ClefInstruction,
    pub vf: VexFlowGraphicalNotePart,
}

/// VexFlow part: filled in phase B (`vfpitch: [string, string, ClefInstruction]`,
/// `vfnote: [VF.StemmableNote, number]`, `vfnoteIndex`).
#[derive(Clone, Debug, Default)]
pub struct VexFlowGraphicalNotePart {}

impl GraphicalNote {
    /// `new VexFlowGraphicalNote(note, parent, activeClef, octaveShift, rules, graphicalNoteLength)`
    /// (the factory's `createNote`/`createGraceNote`). Registers the note in
    /// `rules.NoteToGraphicalNoteMap`.
    pub fn create(
        g: &mut GraphicalMusicSheet,
        note: NoteIx,
        parent: GraphicalVoiceEntryIx,
        active_clef: ClefInstruction,
        octave_shift: OctaveEnum,
        graphical_note_length: Option<Fraction>,
    ) -> GraphicalNoteIx {
        let ix = GraphicalNoteIx::new(g.notes.len());
        let parent_box = g[parent].position_and_shape;
        let bb = g.boxes.create(Some(GraphicalObjectRef::Note(ix)), Some(parent_box), false);
        let graphical_note_length = graphical_note_length.unwrap_or(g.sheet.note(note).length);
        let number_of_dots = Self::calculate_number_of_needed_dots(g, note, graphical_note_length);
        g.notes.push(GraphicalNote {
            position_and_shape: bb,
            source_note: note,
            drawn_accidental: AccidentalEnum::None,
            graphical_note_length,
            parent_voice_entry: parent,
            number_of_dots,
            staff_line: None,
            base_fingering_x_offset: None,
            base_string_number_x_offset: None,
            line_shift: 0.0,
            octave_shift,
            clef: active_clef,
            vf: VexFlowGraphicalNotePart::default(),
        });
        // rules.addGraphicalNoteToNoteMap(note, this)
        let rules = &mut g.sheet.rules;
        let id = rules.note_to_graphical_note_map_object_count;
        rules.note_to_graphical_note_map.insert(id, ix.ix());
        rules.note_to_graphical_note_map_object_count += 1;
        g.sheet.note_mut(note).note_to_graphical_note_object_id = Some(id);
        // PHASE B: VexFlowGraphicalNote constructor: vfpitch = VexFlowConverter.pitch(drawPitch, ...)
        ix
    }

    fn calculate_number_of_needed_dots(g: &GraphicalMusicSheet, note: NoteIx, fraction: Fraction) -> u32 {
        // TODO(fork A): port GraphicalNote.calculateNumberOfNeededDots (tuplet case).
        let _ = (g, note);
        fraction.calculate_number_of_needed_dots()
    }
}
