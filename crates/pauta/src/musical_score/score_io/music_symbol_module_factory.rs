//! Port of `src/MusicalScore/ScoreIO/MusicSymbolModuleFactory.ts` (OSMD 1.9.7). The
//! commented-out factories in the source are left out.

use crate::musical_score::score_io::music_symbol_modules::repetition_calculator::RepetitionCalculator;
use crate::musical_score::score_io::music_symbol_modules::repetition_instruction_reader::RepetitionInstructionReader;

pub struct MusicSymbolModuleFactory;

impl MusicSymbolModuleFactory {
    pub fn create_repetition_instruction_reader() -> RepetitionInstructionReader {
        RepetitionInstructionReader::new()
    }

    pub fn create_repetition_calculator() -> RepetitionCalculator {
        RepetitionCalculator::new()
    }
}
