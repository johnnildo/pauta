//! Port of `src/MusicalScore/VoiceData/Lyrics/LyricsEntry.ts` (OSMD 1.9.7).

use crate::common::enums::FontStyles;
use crate::musical_score::ix::*;

#[derive(Clone, Debug, PartialEq)]
pub struct LyricsEntry {
    pub text: String,
    word: Option<LyricsWordIx>,
    pub parent: VoiceEntryIx,
    verse_number: String,
    syllable_index: Option<usize>,
    pub extend: bool,
}

impl LyricsEntry {
    pub fn new(
        text: String,
        verse_number: String,
        word: Option<LyricsWordIx>,
        parent: VoiceEntryIx,
        syllable_number: Option<usize>,
    ) -> Self {
        LyricsEntry { text, word, parent, verse_number, syllable_index: syllable_number, extend: false }
    }

    pub fn word(&self) -> Option<LyricsWordIx> {
        self.word
    }

    pub fn verse_number(&self) -> &str {
        &self.verse_number
    }

    pub fn syllable_index(&self) -> Option<usize> {
        self.syllable_index
    }

    pub fn is_translation(&self) -> bool {
        self.verse_number.ends_with("translation")
    }

    pub fn is_chorus(&self) -> bool {
        self.verse_number.starts_with("chorus")
    }

    pub fn font_style(&self) -> FontStyles {
        if self.is_chorus() || self.is_translation() { FontStyles::Italic } else { FontStyles::Regular }
    }
}
