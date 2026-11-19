//! Port of `src/MusicalScore/Interfaces/IVoiceMeasureReadPlugin.ts` (OSMD 1.9.7).

use crate::musical_score::ix::*;
use crate::musical_score::music_sheet::MusicSheet;

pub trait IVoiceMeasureReadPlugin {
    /// `Err` where a JS plugin would throw.
    fn measure_read_calculations(
        &mut self,
        sheet: &mut MusicSheet,
        measure_voice_entries: &[VoiceEntryIx],
        active_key: Option<InstructionIx>,
        active_rhythm: Option<InstructionIx>,
    ) -> Result<(), String>;
}
