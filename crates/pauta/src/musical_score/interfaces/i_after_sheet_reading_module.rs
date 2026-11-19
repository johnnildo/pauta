//! Port of `src/MusicalScore/Interfaces/IAfterSheetReadingModule.ts` (OSMD 1.9.7).

use crate::musical_score::music_sheet::MusicSheet;

/// Runs over the sheet once reading has finished.
pub trait IAfterSheetReadingModule {
    fn calculate(&mut self, music_sheet: &mut MusicSheet);
}
