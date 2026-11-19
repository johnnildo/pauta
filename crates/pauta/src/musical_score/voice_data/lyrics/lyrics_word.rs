//! Port of `src/MusicalScore/VoiceData/Lyrics/LyricsWord.ts` (OSMD 1.9.7).

use crate::musical_score::ix::*;
use crate::musical_score::music_sheet::MusicSheet;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct LyricWord {
    pub syllables: Vec<LyricsEntryIx>,
}

impl LyricWord {
    pub fn contains_voice_entry(&self, sheet: &MusicSheet, voice_entry: VoiceEntryIx) -> bool {
        self.find_lyric_entry_in_voice_entry(sheet, voice_entry).is_some()
    }

    pub fn find_lyric_entry_in_voice_entry(
        &self,
        sheet: &MusicSheet,
        voice_entry: VoiceEntryIx,
    ) -> Option<LyricsEntryIx> {
        self.syllables.iter().copied().find(|&l| sheet.lyrics_entry(l).parent == voice_entry)
    }
}
