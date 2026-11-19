//! Port of `src/OpenSheetMusicDisplay/Cursor.ts` (OSMD 1.9.7): the iteration part.
//!
//! Left to the layout stream: the cursor image (DOM element, style, `show`/`hide`
//! drawing, `update` positioning, page switching, `GNotesUnderCursor`). `update()` only
//! moves the iterator while the cursor is shown (the empty-position fallbacks), which is
//! graphical behaviour; a hidden cursor — OSMD's default — never touches the iterator in
//! `update`, so `next`/`previous` here are exactly OSMD's for a hidden cursor. Which voice
//! entries count as "under the cursor" (voice visibility, `print-object`, notehead
//! `none`, `SkipInvisibleNotes`) is model state and is reproduced.

use crate::musical_score::ix::*;
use crate::musical_score::music_parts::{MusicPartManager, MusicPartManagerIterator};
use crate::musical_score::music_sheet::MusicSheet;

#[derive(Clone, Debug)]
pub struct Cursor {
    iterator: Option<MusicPartManagerIterator>,
    pub hidden: bool,
    pub current_page_number: usize,
    skip_invisible_notes: bool,
}

impl Default for Cursor {
    fn default() -> Self {
        Cursor::new()
    }
}

impl Cursor {
    pub fn new() -> Cursor {
        Cursor { iterator: None, hidden: true, current_page_number: 1, skip_invisible_notes: true }
    }

    /// `init`: resets and hides.
    pub fn init(&mut self, sheet: &mut MusicSheet) {
        self.reset(sheet);
        self.hidden = true;
    }

    /// Creates a new iterator from the start of the drawn measure range
    /// (`EngravingRules.MinMeasureToDrawIndex`..`MaxMeasureToDrawIndex`).
    pub fn reset_iterator(&mut self, sheet: &mut MusicSheet) {
        if sheet.source_measures.is_empty() {
            return; // OSMD logs "sheet or measures were null/undefined"
        }
        let last_sheet_measure_index = (sheet.source_measures.len() - 1) as f64;
        let start = sheet.rules.min_measure_to_draw_index.min(last_sheet_measure_index);
        let end = sheet.rules.max_measure_to_draw_index.min(last_sheet_measure_index);
        if (sheet.source_measures.len() as f64) > start {
            let ts = sheet.source_measures[start as usize].absolute_timestamp;
            sheet.set_selection_start(ts);
        }
        if (sheet.source_measures.len() as f64) > end {
            let last = &sheet.source_measures[end as usize];
            sheet.selection_end =
                Some(crate::common::data_objects::Fraction::plus(last.absolute_timestamp, last.duration));
        }
        let mut iterator = MusicPartManager::get_iterator(sheet, None);
        // the iterator would otherwise start with the default
        iterator.skip_invisible_notes = self.skip_invisible_notes;
        self.iterator = Some(iterator);
    }

    pub fn show(&mut self) {
        self.hidden = false;
    }

    pub fn hide(&mut self) {
        self.hidden = true;
    }

    /// To the previous visible entry.
    pub fn previous(&mut self, sheet: &mut MusicSheet) {
        self.iterator_mut().move_to_previous_visible_voice_entry(sheet, false);
    }

    /// To the next visible entry (`moveToNext` would not skip hidden parts).
    pub fn next(&mut self, sheet: &mut MusicSheet) {
        self.iterator_mut().move_to_next_visible_voice_entry(sheet, false);
    }

    /// Back to the start (of the sheet or the selection).
    pub fn reset(&mut self, sheet: &mut MusicSheet) {
        self.reset_iterator(sheet);
    }

    pub fn iterator(&self) -> &MusicPartManagerIterator {
        self.iterator.as_ref().expect("Cursor.init() before use")
    }

    pub fn iterator_mut(&mut self) -> &mut MusicPartManagerIterator {
        self.iterator.as_mut().expect("Cursor.init() before use")
    }

    pub fn hidden(&self) -> bool {
        self.hidden
    }

    /// The visible voice entries under the cursor, of all instruments or one.
    pub fn voices_under_cursor(&self, sheet: &MusicSheet, instrument: Option<InstrumentIx>) -> Vec<VoiceEntryIx> {
        self.iterator().current_visible_voice_entries(sheet, instrument)
    }

    pub fn notes_under_cursor(&self, sheet: &MusicSheet, instrument: Option<InstrumentIx>) -> Vec<NoteIx> {
        self.voices_under_cursor(sheet, instrument)
            .into_iter()
            .flat_map(|ve| sheet.voice_entry(ve).notes.iter().copied())
            .collect()
    }

    pub fn skip_invisible_notes(&self) -> bool {
        self.skip_invisible_notes
    }

    pub fn set_skip_invisible_notes(&mut self, value: bool) {
        self.skip_invisible_notes = value;
        self.iterator_mut().skip_invisible_notes = value;
    }

    /// Steps until the measure changes (or time stops advancing).
    pub fn next_measure(&mut self, sheet: &mut MusicSheet) {
        let start_measure = self.iterator().current_measure();
        let mut previous_time = self.iterator().current_time_stamp.real_value();
        self.next(sheet);
        let mut iterations = 0;
        // guards against an endless loop (not expected)
        while self.iterator().current_measure() == start_measure
            && self.iterator().current_time_stamp.real_value() != previous_time
            && iterations < 999
        {
            previous_time = self.iterator().current_time_stamp.real_value();
            self.next(sheet);
            iterations += 1;
        }
    }

    /// Steps back into the previous measure, then to its start.
    pub fn previous_measure(&mut self, sheet: &mut MusicSheet) {
        let start_measure = self.iterator().current_measure();
        let mut previous_time = self.iterator().current_time_stamp.real_value();
        self.previous(sheet);
        let mut iterations = 0;
        while self.iterator().current_measure() == start_measure
            && self.iterator().current_time_stamp.real_value() != previous_time
            && iterations < 999
        {
            previous_time = self.iterator().current_time_stamp.real_value();
            self.previous(sheet);
            iterations += 1;
        }
        iterations = 0;
        while self.iterator().current_relative_in_measure_timestamp().real_value() != 0.0 && iterations < 999 {
            self.previous(sheet);
            iterations += 1;
        }
    }
}
