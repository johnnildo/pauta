//! Port of `src/MusicalScore/ScoreIO/MusicSymbolModules/LyricsReader.ts` (OSMD 1.9.7).
//!
//! OSMD tests `currentVoiceEntry.LyricsEntries[verse]`, a property lookup on a typescript-
//! collections `Dictionary` that is always undefined, so every verse entry is (re)set.

use indexmap::IndexMap;

use crate::common::file_io::IXmlElement;
use crate::musical_score::ix::*;
use crate::musical_score::music_sheet::MusicSheet;
use crate::musical_score::voice_data::lyrics::{LyricWord, LyricsEntry};

/// One per voice generator.
#[derive(Clone, Debug, Default)]
pub struct LyricsReader {
    /// By verse number (a string key).
    open_lyric_words: IndexMap<String, LyricsWordIx>,
    current_lyric_word: Option<LyricsWordIx>,
}

impl LyricsReader {
    pub fn new() -> Self {
        LyricsReader::default()
    }

    pub fn add_lyric_entry(
        &mut self,
        sheet: &mut MusicSheet,
        lyric_node_list: &[IXmlElement],
        current_voice_entry: VoiceEntryIx,
    ) {
        for lyric_node in lyric_node_list {
            if lyric_node.element("text").is_none() {
                continue;
            }
            let mut syllabic = "single".to_string();
            if let Some(s) = lyric_node.element("syllabic") {
                syllabic = s.value.clone();
            }
            let mut text = String::new();
            for node in lyric_node.elements_all() {
                if node.name == "text" || node.name == "elision" {
                    text += &node.value;
                }
            }
            // JS `replace` with a string pattern replaces the first occurrence only
            text = text.replacen("  ", " ", 1);
            if lyric_node.element("elision").is_some() && text == "-" {
                let children = lyric_node.elements_all();
                let elision_index = children.iter().position(|c| c.name == "elision").unwrap_or(0);
                let mut next_text = None;
                let mut next_syllabic = None;
                if elision_index > 0 {
                    for child in &children[elision_index..] {
                        if child.name == "text" {
                            next_text = Some(child);
                        }
                        if child.name == "syllabic" {
                            next_syllabic = Some(child);
                        }
                    }
                }
                if next_text.is_some() && next_syllabic.is_some() {
                    syllabic = "middle".to_string();
                }
            }
            let mut verse = "1".to_string();
            if let Some(n) = lyric_node.attribute("number") {
                verse = n.to_string();
            }
            let mut lyrics_entry = None;
            match syllabic.as_str() {
                "single" | "end" => {
                    let entry = if let Some(&word) = self.open_lyric_words.get(&verse) {
                        // a word end, or a word still open
                        self.current_lyric_word = Some(word);
                        let n = sheet.lyrics_word(word).syllables.len();
                        let e = sheet.push_lyrics_entry(LyricsEntry::new(
                            text,
                            verse.clone(),
                            Some(word),
                            current_voice_entry,
                            Some(n),
                        ));
                        sheet.lyrics_word_mut(word).syllables.push(e);
                        self.open_lyric_words.shift_remove(&verse);
                        self.current_lyric_word = None;
                        e
                    } else {
                        sheet.push_lyrics_entry(LyricsEntry::new(text, verse.clone(), None, current_voice_entry, None))
                    };
                    sheet.lyrics_entry_mut(entry).extend = lyric_node.element("extend").is_some();
                    lyrics_entry = Some(entry);
                }
                "begin" => {
                    if self.open_lyric_words.contains_key(&verse) {
                        self.open_lyric_words.shift_remove(&verse);
                        self.current_lyric_word = None;
                    }
                    let word = sheet.push_lyrics_word(LyricWord::default());
                    self.current_lyric_word = Some(word);
                    self.open_lyric_words.insert(verse.clone(), word);
                    let e = sheet.push_lyrics_entry(LyricsEntry::new(
                        text,
                        verse.clone(),
                        Some(word),
                        current_voice_entry,
                        Some(0),
                    ));
                    sheet.lyrics_word_mut(word).syllables.push(e);
                    lyrics_entry = Some(e);
                }
                "middle" => {
                    let e = if let Some(&word) = self.open_lyric_words.get(&verse) {
                        self.current_lyric_word = Some(word);
                        let n = sheet.lyrics_word(word).syllables.len();
                        let e = sheet.push_lyrics_entry(LyricsEntry::new(
                            text,
                            verse.clone(),
                            Some(word),
                            current_voice_entry,
                            Some(n),
                        ));
                        sheet.lyrics_word_mut(word).syllables.push(e);
                        e
                    } else {
                        sheet.push_lyrics_entry(LyricsEntry::new(text, verse.clone(), None, current_voice_entry, None))
                    };
                    lyrics_entry = Some(e);
                }
                _ => {}
            }
            if let Some(entry) = lyrics_entry {
                sheet.voice_entry_mut(current_voice_entry).lyrics_entries.insert(verse.clone(), entry);
                let measure = sheet
                    .voice_entry(current_voice_entry)
                    .parent_source_staff_entry
                    .and_then(|sse| sheet.source_staff_entry(sse).vertical_container_parent)
                    .map(|c| sheet.vertical_container(c).parent_measure);
                if let Some(m) = measure {
                    sheet.source_measure_mut(m).has_lyrics = true;
                }
                let instrument = sheet.voice(sheet.voice_entry(current_voice_entry).parent_voice).parent;
                let verses = &mut sheet.instrument_mut(instrument).lyric_verses_numbers;
                if !verses.contains(&verse) {
                    verses.push(verse);
                }
            }
        }
    }
}
