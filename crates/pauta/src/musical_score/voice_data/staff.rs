//! Port of `src/MusicalScore/VoiceData/Staff.ts` (OSMD 1.9.7).

use std::collections::BTreeMap;

use crate::musical_score::ix::*;
use crate::musical_score::music_sheet::MusicSheet;

#[derive(Clone, Debug)]
pub struct Staff {
    /// Global staff index, set by `MusicSheet::fill_staff_list` (undefined before).
    pub id_in_music_sheet: Option<usize>,
    pub audible: bool,
    pub visible: bool,
    pub following: bool,
    pub is_tab: bool,
    pub parent_instrument: InstrumentIx,
    pub voices: Vec<VoiceIx>,
    pub volume: f64,
    /// 1-based staff number within the instrument.
    id: usize,
    pub staffline_count: f64,
    pub has_lyrics: bool,
    /// Ties still waiting for their end note, by tie number. A JS object with integer
    /// keys, so it iterates in ascending key order.
    pub open_tie_dict: BTreeMap<i64, TieIx>,
}

impl Staff {
    pub fn new(parent_instrument: InstrumentIx, instrument_staff_id: usize) -> Staff {
        Staff {
            id_in_music_sheet: None,
            audible: true,
            visible: true,
            following: true,
            is_tab: false,
            parent_instrument,
            voices: Vec::new(),
            volume: 1.0,
            id: instrument_staff_id,
            staffline_count: 5.0,
            has_lyrics: false,
            open_tie_dict: BTreeMap::new(),
        }
    }

    pub fn id(&self) -> usize {
        self.id
    }

    /// `Staff.Visible` and the parent instrument is visible.
    pub fn is_visible(&self, sheet: &MusicSheet) -> bool {
        self.visible && sheet.instrument(self.parent_instrument).visible(sheet)
    }
}
