//! Port of `src/MusicalScore/Graphical/GraphicalLyricEntry.ts` (OSMD 1.9.7).

use crate::musical_score::graphical::ix::{GraphicalLabelIx, GraphicalLyricWordIx, GraphicalStaffEntryIx};
use crate::musical_score::ix::LyricsEntryIx;

#[derive(Clone, Debug)]
pub struct GraphicalLyricEntry {
    pub lyrics_entry: LyricsEntryIx,
    pub graphical_lyric_word: Option<GraphicalLyricWordIx>,
    pub graphical_label: GraphicalLabelIx,
    pub graphical_staff_entry: GraphicalStaffEntryIx,
}

// TODO(fork D): constructor, hasDashFromLyricWord.
