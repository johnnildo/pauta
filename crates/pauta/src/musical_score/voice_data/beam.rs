//! Port of `src/MusicalScore/VoiceData/Beam.ts` (OSMD 1.9.7).

use crate::musical_score::ix::*;
use crate::musical_score::music_sheet::MusicSheet;

#[derive(Clone, Debug)]
pub struct Beam {
    pub notes: Vec<NoteIx>,
    /// The notes plus rests under the beam.
    pub extended_note_list: Vec<NoteIx>,
    pub beam_number: f64,
    pub beam_number_offset_to_xml: f64,
    pub auto_generated: bool,
    /// Note indices where secondary beams (16th and shorter) break.
    pub secondary_break_indices: Vec<usize>,
}

impl Beam {
    pub fn new(beam_number: f64, beam_number_offset_to_xml: f64) -> Beam {
        Beam {
            notes: Vec::new(),
            extended_note_list: Vec::new(),
            beam_number,
            beam_number_offset_to_xml,
            auto_generated: false,
            secondary_break_indices: Vec::new(),
        }
    }

    pub fn add_note_to_beam(sheet: &mut MusicSheet, this: BeamIx, note: Option<NoteIx>) {
        if let Some(note) = note {
            sheet.note_mut(note).beam = Some(this);
            let beam = sheet.beam_mut(this);
            beam.notes.push(note);
            beam.extended_note_list.push(note);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BeamEnum {
    BeamNone = -1,
    BeamBegin = 0,
    BeamContinue = 1,
    BeamEnd = 2,
    BeamForward = 3,
    BeamBackward = 4,
}
