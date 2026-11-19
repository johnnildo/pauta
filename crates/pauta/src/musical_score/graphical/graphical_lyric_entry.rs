//! Port of `src/MusicalScore/Graphical/GraphicalLyricEntry.ts` (OSMD 1.9.7).

use crate::common::data_objects::PointF2D;
use crate::common::enums::TextAlignmentEnum;
use crate::musical_score::graphical::graphical_label::GraphicalLabel;
use crate::musical_score::graphical::graphical_music_sheet::GraphicalMusicSheet;
use crate::musical_score::graphical::ix::{
    GraphicalLabelIx, GraphicalLyricEntryIx, GraphicalLyricWordIx, GraphicalStaffEntryIx,
};
use crate::musical_score::ix::LyricsEntryIx;
use crate::musical_score::label::Label;

#[derive(Clone, Debug)]
pub struct GraphicalLyricEntry {
    pub lyrics_entry: LyricsEntryIx,
    /// `ParentLyricWord`.
    pub graphical_lyric_word: Option<GraphicalLyricWordIx>,
    pub graphical_label: GraphicalLabelIx,
    /// `StaffEntryParent`.
    pub graphical_staff_entry: GraphicalStaffEntryIx,
}

impl GraphicalLyricEntry {
    /// `new GraphicalLyricEntry(lyricsEntry, graphicalStaffEntry, lyricsHeight, staffHeight)`.
    /// OSMD's check for long text on short notes has an empty body and is left out.
    pub fn create(
        g: &mut GraphicalMusicSheet,
        lyrics_entry: LyricsEntryIx,
        graphical_staff_entry: GraphicalStaffEntryIx,
        lyrics_height: f64,
        staff_height: f64,
    ) -> GraphicalLyricEntryIx {
        let rules = &g.sheet.rules;
        let lyrics_text_alignment = rules.lyrics_alignment_standard;
        let color_default = rules.default_color_lyrics.clone();
        let label = Label::from_text(g.sheet.lyrics_entry(lyrics_entry).text.clone());
        let parent = g[graphical_staff_entry].position_and_shape;
        let graphical_label = GraphicalLabel::create(g, label, lyrics_height, lyrics_text_alignment, Some(parent));
        g[graphical_label].label.color_default = color_default;
        let lb = g[graphical_label].position_and_shape;
        g.boxes[lb].set_relative_position(PointF2D::new(0.0, staff_height));
        GraphicalLabel::set_label_position_and_shape_borders(g, graphical_label);
        let rules = &g.sheet.rules;
        let (threshold, extra) =
            (rules.lyrics_extra_x_shift_for_short_lyrics_width_threshold, rules.lyrics_extra_x_shift_for_short_lyrics);
        if g.boxes[lb].size().width < threshold {
            let x = g.boxes[lb].relative_position().x + extra;
            g.boxes[lb].set_relative_x(x);
            g[graphical_label].centering_x_shift = extra;
        }
        if lyrics_text_alignment == TextAlignmentEnum::LeftBottom {
            let x = g.boxes[lb].relative_position().x - 1.0;
            g.boxes[lb].set_relative_x(x);
        }
        let ix = GraphicalLyricEntryIx::new(g.lyric_entries.len());
        g.lyric_entries.push(GraphicalLyricEntry {
            lyrics_entry,
            graphical_lyric_word: None,
            graphical_label,
            graphical_staff_entry,
        });
        ix
    }

    /// Whether a dash follows this syllable (it is not the last one of its word).
    pub fn has_dash_from_lyric_word(g: &GraphicalMusicSheet, this: GraphicalLyricEntryIx) -> bool {
        let Some(word) = g[this].graphical_lyric_word else {
            return false;
        };
        let entries = &g[word].graphical_lyrics_entries;
        // indexOf: -1 when this entry is not (yet) in the word
        let lyric_word_index = entries.iter().position(|&e| e == Some(this)).map_or(-1, |i| i as i64);
        entries.len() > 1 && lyric_word_index < entries.len() as i64 - 1
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::musical_score::graphical::graphical_lyric_word::GraphicalLyricWord;
    use crate::musical_score::graphical::graphical_measure::{GraphicalMeasure, MeasureKind};
    use crate::musical_score::graphical::graphical_music_sheet::test_support::empty_graphical_sheet;
    use crate::musical_score::graphical::graphical_staff_entry::GraphicalStaffEntry;
    use crate::musical_score::ix::VoiceEntryIx;
    use crate::musical_score::voice_data::lyrics::{LyricWord, LyricsEntry};

    fn entry(g: &mut GraphicalMusicSheet, text: &str) -> GraphicalLyricEntryIx {
        let measure = GraphicalMeasure::create(g, MeasureKind::Normal, None, None, None);
        let se = GraphicalStaffEntry::create(g, measure, None, None);
        let le = g.sheet.push_lyrics_entry(LyricsEntry::new(text.to_string(), "1".into(), None, VoiceEntryIx(0), None));
        GraphicalLyricEntry::create(g, le, se, 2.0, 4.0)
    }

    #[test]
    fn left_aligned_lyrics_shift_left_and_short_ones_right() {
        let mut g = empty_graphical_sheet();
        assert_eq!(g.sheet.rules.lyrics_alignment_standard, TextAlignmentEnum::LeftBottom);
        // two characters at height 2: width 2, not below the 1.4 threshold
        let long = entry(&mut g, "la");
        let lb = &g.boxes[g[g[long].graphical_label].position_and_shape];
        assert_eq!(lb.relative_position(), PointF2D::new(-1.0, 4.0));
        assert_eq!((lb.border_left(), lb.border_right(), lb.border_top(), lb.border_bottom()), (0.0, 2.0, -2.0, 0.0));
        let short = entry(&mut g, "a");
        let label = g[short].graphical_label;
        assert_eq!(g.boxes[g[label].position_and_shape].relative_position().x, 0.5 - 1.0);
        assert_eq!(g[label].centering_x_shift, 0.5);
    }

    #[test]
    fn dash_after_every_syllable_but_the_last() {
        let mut g = empty_graphical_sheet();
        let first = entry(&mut g, "Hal");
        let last = entry(&mut g, "lo");
        assert!(!GraphicalLyricEntry::has_dash_from_lyric_word(&g, first));
        let syllables = vec![g[first].lyrics_entry, g[last].lyrics_entry];
        let w = g.sheet.push_lyrics_word(LyricWord { syllables });
        let word = GraphicalLyricWordIx::new(g.lyric_words.len());
        g.lyric_words.push(GraphicalLyricWord::new(&g.sheet, w));
        g[first].graphical_lyric_word = Some(word);
        g[last].graphical_lyric_word = Some(word);
        // not yet in the word's list: indexOf is -1
        assert!(GraphicalLyricEntry::has_dash_from_lyric_word(&g, last));
        g[word].graphical_lyrics_entries = vec![Some(first), Some(last)];
        assert!(GraphicalLyricEntry::has_dash_from_lyric_word(&g, first));
        assert!(!GraphicalLyricEntry::has_dash_from_lyric_word(&g, last));
    }
}
