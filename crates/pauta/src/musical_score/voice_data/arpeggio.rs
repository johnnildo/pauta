//! Port of `src/MusicalScore/VoiceData/Arpeggio.ts` (OSMD 1.9.7).

use crate::musical_score::ix::*;
use crate::musical_score::music_sheet::MusicSheet;

#[derive(Clone, Debug)]
pub struct Arpeggio {
    pub parent_voice_entry: VoiceEntryIx,
    pub notes: Vec<NoteIx>,
    pub type_: ArpeggioType,
}

impl Arpeggio {
    pub fn new(parent_voice_entry: VoiceEntryIx, type_: ArpeggioType) -> Arpeggio {
        Arpeggio { parent_voice_entry, notes: Vec::new(), type_ }
    }

    pub fn add_note(sheet: &mut MusicSheet, this: ArpeggioIx, note: NoteIx) {
        sheet.arpeggio_mut(this).notes.push(note);
        sheet.note_mut(note).arpeggio = Some(this);
    }
}

/// Mirrors `VF.Stroke.Type`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ArpeggioType {
    BrushDown = 1,
    BrushUp,
    RollDown,
    RollUp,
    RasquedoDown,
    RasquedoUp,
    ArpeggioDirectionless,
}
