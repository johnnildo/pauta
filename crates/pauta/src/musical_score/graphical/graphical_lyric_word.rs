//! Port of `src/MusicalScore/Graphical/GraphicalLyricWord.ts` (OSMD 1.9.7).

use crate::musical_score::graphical::ix::GraphicalLyricEntryIx;
use crate::musical_score::ix::LyricsWordIx;
use crate::musical_score::music_sheet::MusicSheet;

#[derive(Clone, Debug)]
pub struct GraphicalLyricWord {
    pub lyric_word: LyricsWordIx,
    /// One slot per syllable, `undefined` until filled.
    pub graphical_lyrics_entries: Vec<Option<GraphicalLyricEntryIx>>,
}

impl GraphicalLyricWord {
    pub fn new(sheet: &MusicSheet, lyric_word: LyricsWordIx) -> Self {
        let n = sheet.lyrics_word(lyric_word).syllables.len();
        GraphicalLyricWord { lyric_word, graphical_lyrics_entries: vec![None; n] }
    }

    pub fn is_filled(&self) -> bool {
        self.graphical_lyrics_entries.iter().all(Option::is_some)
    }
}
