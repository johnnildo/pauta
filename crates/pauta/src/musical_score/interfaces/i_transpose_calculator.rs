//! Port of `src/MusicalScore/Interfaces/ITransposeCalculator.ts` (OSMD 1.9.7).

use crate::common::data_objects::Pitch;
use crate::musical_score::voice_data::instructions::key_instruction::KeyInstruction;

/// Transposition plug-in (OSMD's `MusicSheetCalculator.transposeCalculator`).
pub trait ITransposeCalculator {
    fn transpose_pitch(&self, pitch: &Pitch, current_key_instruction: Option<&KeyInstruction>, halftones: f64) -> Pitch;
    fn transpose_key(&self, key_instruction: &mut KeyInstruction, transpose: f64);
}
