//! Port of `src/MusicalScore/Graphical/VexFlow/VexFlowGraphicalSymbolFactory.ts` (OSMD 1.9.7).

// TODO(fork A): port the non-VexFlow parts.

use crate::common::data_objects::Pitch;
use crate::musical_score::graphical::graphical_music_sheet::GraphicalMusicSheet;
use crate::musical_score::graphical::ix::GraphicalNoteIx;
use crate::musical_score::voice_data::expressions::OctaveShift;

/// `addGraphicalAccidental`: `VexFlowGraphicalNote.setAccidental(pitch)`.
pub fn add_graphical_accidental(g: &mut GraphicalMusicSheet, graphical_note: GraphicalNoteIx, pitch: &Pitch) {
    // drawPitch: the octave shift reverted, the note sits where it is written
    let draw_pitch = OctaveShift::get_pitch_from_octave_shift(Some(pitch), g[graphical_note].octave_shift)
        .expect("addGraphicalAccidental: pitch given");
    // PHASE B: VexFlowGraphicalNote.setAccidental: vfpitch = VexFlowConverter.pitch(drawPitch, isRest, clef, notehead)
    g[graphical_note].drawn_accidental = draw_pitch.accidental();
}
