//! Port of `src/MusicalScore/VoiceData/Instructions/TechnicalInstruction.ts` (OSMD 1.9.7).
//! Stored in `MusicSheet::technical_instructions`, shared by the voice entry and the note
//! (`Note.Fingering`, `Note.StringInstruction`).

use crate::musical_score::ix::*;
use crate::musical_score::voice_data::expressions::abstract_expression::PlacementEnum;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TechnicalInstructionType {
    Fingering,
    String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TechnicalInstruction {
    pub type_: TechnicalInstructionType,
    pub value: String,
    pub placement: Option<PlacementEnum>,
    pub source_note: Option<NoteIx>,
    pub font_family: Option<String>,
}
