//! Port of `src/MusicalScore/Graphical/GraphicalNote.ts` (OSMD 1.9.7) together with the
//! `VexFlow/VexFlowGraphicalNote.ts` (one concrete type).
//!
//! Left out: `getLyricsSVGs` and the other SVG accessors, and what `setColor`/`setVisible` do
//! to them (no DOM; both are no-ops). OSMD's static
//! `MusicSheetCalculator.transposeCalculator` (a plugin, unset by default) is an argument.

use crate::common::data_objects::{AccidentalEnum, Fraction, Pitch};
use crate::musical_score::graphical::graphical_music_sheet::GraphicalMusicSheet;
use crate::musical_score::graphical::graphical_object::GraphicalObjectRef;
use crate::musical_score::graphical::ix::*;
use crate::musical_score::graphical::vex_flow::vex_flow_converter::{self, VfPitch};
use crate::musical_score::interfaces::ITransposeCalculator;
use crate::musical_score::ix::NoteIx;
use crate::musical_score::voice_data::expressions::{OctaveEnum, OctaveShift};
use crate::musical_score::voice_data::instructions::clef_instruction::ClefInstruction;
use crate::musical_score::voice_data::instructions::key_instruction::KeyInstruction;
use pauta_engrave::element::ElementStyle;
use pauta_engrave::stavenote::StaveNote;
use pauta_engrave::vf::NoteId;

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
    /// The clef active at this note (`Clef()`).
    pub clef: ClefInstruction,
    pub vf: VexFlowGraphicalNotePart,
}

/// The `VexFlowGraphicalNote` fields that refer to VexFlow.
#[derive(Clone, Debug, Default)]
pub struct VexFlowGraphicalNotePart {
    /// The pitch as `VexFlowConverter.pitch` gives it; undefined for notes without pitch.
    pub vfpitch: Option<VfPitch>,
    /// The VexFlow StaveNote (or TabNote) this note is a key of, and the key index.
    pub vfnote: Option<(NoteId, usize)>,
    pub vfnote_index: Option<usize>,
}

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
        let number_of_dots = Self::calculate_number_of_needed_dots(g, note, &graphical_note_length);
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
        let source = g.sheet.note(note);
        if let Some(p) = source.pitch.clone() {
            let is_rest = source.is_rest();
            let notehead = source.notehead.clone();
            let draw_pitch =
                if is_rest { Some(p) } else { OctaveShift::get_pitch_from_octave_shift(Some(&p), octave_shift) };
            let draw_pitch = draw_pitch.expect("VexFlowGraphicalNote: drawPitch of a pitch");
            let mut vfpitch = vex_flow_converter::pitch(&draw_pitch, is_rest, &g[ix].clef, notehead.as_ref(), None);
            vfpitch.accidental = None;
            g[ix].vf.vfpitch = Some(vfpitch);
        }
        ix
    }

    /// Dots needed for the length; none for tuplet notes.
    fn calculate_number_of_needed_dots(g: &GraphicalMusicSheet, note: NoteIx, fraction: &Fraction) -> u32 {
        if g.sheet.note(note).tuplet.is_none() {
            return fraction.calculate_number_of_needed_dots();
        }
        0
    }

    /// `ParentMusicPage`.
    pub fn parent_music_page(g: &GraphicalMusicSheet, this: GraphicalNoteIx) -> Option<GraphicalMusicPageIx> {
        let staff_entry =
            g[g[this].parent_voice_entry].parent_staff_entry.expect("voice entry without parentStaffEntry");
        let system = g[g[staff_entry].parent_measure].parent_music_system?;
        g[system].parent
    }

    /// `FromNote(note, rules)` / `rules.GNote(note)`: the graphical note registered for `note`.
    pub fn from_note(g: &GraphicalMusicSheet, note: NoteIx) -> Option<GraphicalNoteIx> {
        let id = g.sheet.note(note).note_to_graphical_note_object_id?;
        g.sheet.rules.note_to_graphical_note_map.get(&id).map(|&i| GraphicalNoteIx::new(i))
    }

    pub fn to_string_short(g: &GraphicalMusicSheet, this: GraphicalNoteIx, octave_offset: i32) -> String {
        g.sheet.note(g[this].source_note).to_string_short(octave_offset)
    }

    /// `VexFlowGraphicalNote.Transpose`: the (plugin-)transposed pitch, moved by the octave
    /// shift. `None` for notes without pitch.
    pub fn transpose(
        g: &mut GraphicalMusicSheet,
        this: GraphicalNoteIx,
        key_instruction: Option<&KeyInstruction>,
        _active_clef: &ClefInstruction,
        half_tones: f64,
        _octave_enum: OctaveEnum,
        transpose_calculator: Option<&dyn ITransposeCalculator>,
    ) -> Option<Pitch> {
        let pitch = g.sheet.note(g[this].source_note).pitch.clone();
        // GraphicalNote.Transpose
        let transposed_pitch = match (transpose_calculator, &pitch) {
            (Some(calc), Some(p)) => Some(calc.transpose_pitch(p, key_instruction, half_tones)),
            _ => pitch,
        };
        let draw_pitch = OctaveShift::get_pitch_from_octave_shift(transposed_pitch.as_ref(), g[this].octave_shift);
        // `VexFlowConverter.pitch(undefined, ...)` throws: notes without pitch crash OSMD here
        let dp = draw_pitch.as_ref().expect("VexFlowGraphicalNote.Transpose: note without pitch");
        let source = g.sheet.note(g[this].source_note);
        let (is_rest, notehead) = (source.is_rest(), source.notehead.clone());
        let mut vfpitch = vex_flow_converter::pitch(dp, is_rest, &g[this].clef, notehead.as_ref(), None);
        vfpitch.accidental = None;
        g[this].vf.vfpitch = Some(vfpitch);
        draw_pitch
    }

    /// The pitch as drawn: undoes the octave bracket.
    pub fn draw_pitch(&self, pitch: &Pitch) -> Option<Pitch> {
        OctaveShift::get_pitch_from_octave_shift(Some(pitch), self.octave_shift)
    }

    /// `VexFlowGraphicalNote.setAccidental` (via the factory's `addGraphicalAccidental`).
    pub fn set_accidental(g: &mut GraphicalMusicSheet, this: GraphicalNoteIx, pitch: &Pitch) {
        let draw_pitch = g[this].draw_pitch(pitch).expect("drawPitch of a pitch");
        let source = g.sheet.note(g[this].source_note);
        let (is_rest, notehead) = (source.is_rest(), source.notehead.clone());
        let vfpitch = vex_flow_converter::pitch(&draw_pitch, is_rest, &g[this].clef, notehead.as_ref(), None);
        g[this].vf.vfpitch = Some(vfpitch);
        g[this].drawn_accidental = draw_pitch.accidental();
    }

    /// `VexFlowGraphicalNote.setIndex`.
    pub fn set_index(g: &mut GraphicalMusicSheet, this: GraphicalNoteIx, note: NoteId, index: usize) {
        g[this].vf.vfnote = Some((note, index));
        g[this].vf.vfnote_index = Some(index);
    }

    /// `VexFlowGraphicalNote.notehead().line`: the VexFlow line of the note head.
    pub fn notehead_line(g: &GraphicalMusicSheet, this: GraphicalNoteIx) -> f64 {
        let (vfnote, _) = g[this].vf.vfnote.expect("VexFlowGraphicalNote.notehead: no vfnote");
        if let (Some(sn), Some(i)) = (g.vf[vfnote].stave_note(), g[this].vf.vfnote_index)
            && let Some(head) = sn.note_heads.get(i)
        {
            return pauta_engrave::notehead::NoteHead::head(head).line;
        }
        0.0
    }

    /// `getSVGId`: the id of the VexFlow note (`undefined` without one, e.g. in multi-rest
    /// measures).
    pub fn get_svg_id(g: &GraphicalMusicSheet, this: GraphicalNoteIx) -> Option<String> {
        let (vfnote, _) = g[this].vf.vfnote?;
        g.vf[vfnote].element.get_attribute("id").map(str::to_string)
    }

    /// `Clef()`.
    pub fn clef(&self) -> &ClefInstruction {
        &self.clef
    }

    /// `setColor(color)` with the default `ColoringOptions`: every notehead of the note's
    /// StaveNote, its modifiers (drawn in their head's style), stem and flag; not beams, ledger
    /// lines, slurs, ties or lyrics. DIVERGENCE: OSMD sets `fill`/`stroke` on the rendered SVG
    /// elements; here the colour becomes the StaveNote's VexFlow styles, so the next draw shows it
    /// without a new layout. Notes without a StaveNote (tab, ghost) are left alone, and the
    /// multi-rest measure options do nothing.
    pub fn set_color(g: &mut GraphicalMusicSheet, this: GraphicalNoteIx, color: &str) {
        let Some((id, _)) = g[this].vf.vfnote else { return };
        let note = &mut g.vf[id];
        let style = ElementStyle {
            fill_style: Some(color.to_string()),
            stroke_style: Some(color.to_string()),
            ..ElementStyle::default()
        };
        let Some(stave_note) = note.stave_note_mut() else { return };
        for head in &mut stave_note.note_heads {
            head.element.style = Some(style.clone());
        }
        StaveNote::set_stem_style(note, Some(style.clone()));
        if note.flag.is_some() {
            StaveNote::set_flag_style(note, Some(style));
        }
    }

    /// `setVisible`: toggles the SVG `visibility` attribute of the rendered elements (no DOM).
    pub fn set_visible(_g: &mut GraphicalMusicSheet, _this: GraphicalNoteIx, _visible: bool) {}
}

#[cfg(test)]
pub(crate) mod test_support {
    use crate::common::data_objects::{AccidentalEnum, Fraction, NoteEnum, Pitch};
    use crate::musical_score::instrument::Instrument;
    use crate::musical_score::ix::{InstrumentIx, SourceMeasureIx, VoiceEntryIx};
    use crate::musical_score::music_sheet::MusicSheet;
    use crate::musical_score::voice_data::Note;
    use crate::musical_score::voice_data::source_measure::SourceMeasure;
    use crate::musical_score::voice_data::voice::Voice;
    use crate::musical_score::voice_data::voice_entry::VoiceEntry;

    /// A voice entry (in measure 0, voice of instrument 0) with one note per `(numerator,
    /// denominator, octave)`, all C.
    pub fn voice_entry_with_notes(sheet: &mut MusicSheet, notes: &[(f64, f64, i32)]) -> VoiceEntryIx {
        if sheet.source_measures.is_empty() {
            sheet.source_measures.push(SourceMeasure::new(1));
        }
        if sheet.instruments.is_empty() {
            sheet.instruments.push(Instrument::new(0, "P1", None));
        }
        let voice = sheet.push_voice(Voice::new(InstrumentIx(0), 1.0));
        let ve = VoiceEntry::create(sheet, Fraction::of(0.0, 1.0), voice, None, false, false, false);
        for &(n, d, octave) in notes {
            let pitch = Pitch::new(NoteEnum::C, octave, AccidentalEnum::None);
            let note = sheet.push_note(Note::new(ve, None, Fraction::of(n, d), Some(pitch), SourceMeasureIx(0), false));
            sheet.voice_entry_mut(ve).notes.push(note);
        }
        ve
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::musical_score::graphical::graphical_measure::{GraphicalMeasure, MeasureKind};
    use crate::musical_score::graphical::graphical_music_sheet::test_support::empty_graphical_sheet;
    use crate::musical_score::graphical::graphical_staff_entry::GraphicalStaffEntry;
    use crate::musical_score::graphical::graphical_voice_entry::GraphicalVoiceEntry;

    #[test]
    fn dots_note_map_and_accidental() {
        let mut g = empty_graphical_sheet();
        let ve = test_support::voice_entry_with_notes(&mut g.sheet, &[(3.0, 8.0, 1), (7.0, 16.0, 2)]);
        let m = GraphicalMeasure::create(&mut g, MeasureKind::Normal, None, None, None);
        let se = GraphicalStaffEntry::create(&mut g, m, None, None);
        let gve = GraphicalVoiceEntry::create(&mut g, ve, Some(se));
        let notes = g.sheet.voice_entry(ve).notes.clone();
        let a = GraphicalNote::create(&mut g, notes[0], gve, ClefInstruction::default(), OctaveEnum::None, None);
        let b = GraphicalNote::create(&mut g, notes[1], gve, ClefInstruction::default(), OctaveEnum::VA8, None);
        assert_eq!((g[a].number_of_dots, g[b].number_of_dots), (1, 2));
        assert_eq!(GraphicalNote::from_note(&g, notes[1]), Some(b));
        assert_eq!(g.sheet.rules.note_to_graphical_note_map_object_count, 2);

        let sharp = Pitch::new(crate::common::data_objects::NoteEnum::F, 1, AccidentalEnum::Sharp);
        GraphicalNote::set_accidental(&mut g, b, &sharp);
        assert_eq!(g[b].drawn_accidental, AccidentalEnum::Sharp);
        // 8va: drawn an octave lower
        let drawn = g[b].draw_pitch(&sharp).unwrap();
        assert_eq!(drawn.octave(), 0);
        let t = GraphicalNote::transpose(&mut g, b, None, &ClefInstruction::default(), 0.0, OctaveEnum::None, None)
            .unwrap();
        assert_eq!(t.octave(), 1);
    }
}
