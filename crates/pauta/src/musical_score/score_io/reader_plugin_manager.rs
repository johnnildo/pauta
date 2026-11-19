//! Port of `src/MusicalScore/ScoreIO/ReaderPluginManager.ts` (OSMD 1.9.7). OSMD's reader
//! never calls the plugins; kept for API parity.

use crate::musical_score::interfaces::IVoiceMeasureReadPlugin;
use crate::musical_score::ix::*;
use crate::musical_score::music_sheet::MusicSheet;

#[derive(Default)]
pub struct ReaderPluginManager {
    voice_measure_read_plugins: Vec<Box<dyn IVoiceMeasureReadPlugin>>,
}

impl ReaderPluginManager {
    pub fn add_voice_measure_read_plugin(&mut self, plugin: Box<dyn IVoiceMeasureReadPlugin>) {
        self.voice_measure_read_plugins.push(plugin);
    }

    /// Plugin errors are logged and ignored in OSMD.
    pub fn process_voice_measure_read_plugins(
        &mut self,
        sheet: &mut MusicSheet,
        measure_voice_entries: &[VoiceEntryIx],
        active_key: Option<InstructionIx>,
        current_rhythm: Option<InstructionIx>,
    ) {
        for plugin in &mut self.voice_measure_read_plugins {
            let _ = plugin.measure_read_calculations(sheet, measure_voice_entries, active_key, current_rhythm);
        }
    }
}
