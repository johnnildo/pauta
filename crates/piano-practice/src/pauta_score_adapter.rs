//! `ScoreAdapter` on `pauta::score::Score`, in place of `src/renderer/osmd-score-adapter.ts`
//! (whose OSMD and SVG work `Score` does).

use std::collections::BTreeSet;

use pauta::score::Score;

use crate::score_adapter::{Direction, NoteInfo, ScoreAdapter};

pub struct PautaScoreAdapter {
    score: Score,
    scroll_requested: bool,
    /// Pages whose colours or overlays changed since the last [`PautaScoreAdapter::take_dirty_pages`].
    dirty_pages: BTreeSet<usize>,
    /// Pages with colours, which `render` clears.
    coloured_pages: BTreeSet<usize>,
}

impl PautaScoreAdapter {
    pub fn new(score: Score) -> PautaScoreAdapter {
        PautaScoreAdapter {
            score,
            scroll_requested: false,
            dirty_pages: BTreeSet::new(),
            coloured_pages: BTreeSet::new(),
        }
    }

    /// Unwraps the score, e.g. to load another one.
    pub fn into_score(self) -> Score {
        self.score
    }

    pub fn score(&self) -> &Score {
        &self.score
    }

    pub fn score_mut(&mut self) -> &mut Score {
        &mut self.score
    }

    /// Whether the practice logic asked for the cursor to be scrolled into view since the last
    /// call; scrolling is the UI's job.
    pub fn take_scroll_request(&mut self) -> bool {
        std::mem::take(&mut self.scroll_requested)
    }

    /// The pages whose colours or overlays the practice logic changed since the last call: a
    /// window drawing the pages draws these again.
    pub fn take_dirty_pages(&mut self) -> BTreeSet<usize> {
        std::mem::take(&mut self.dirty_pages)
    }

    /// Forgets the colours' pages, after something outside this adapter (a new layout) dropped
    /// them.
    pub fn forget_colours(&mut self) {
        self.coloured_pages.clear();
        self.dirty_pages.clear();
    }

    fn cursor_pages_coloured(&mut self) {
        for b in self.score.note_boxes_at_cursor() {
            self.dirty_pages.insert(b.page);
            self.coloured_pages.insert(b.page);
        }
    }

    fn overlay_page(&self, pitch: i32) -> Option<usize> {
        self.score.wrong_note_overlays().find(|o| o.midi_pitch == pitch).map(|o| o.page)
    }
}

/// The measure number the score prints for the measure the cursor is in: the MusicXML `number`
/// (a pickup is usually 0), else OSMD's count (`SourceMeasure.MeasureNumber`, 0 for a pickup), as
/// OSMD's `getPrintedMeasureNumber` with its default `useXMLMeasureNumbers`.
pub fn measure_number_at_cursor(score: &Score) -> i64 {
    let osmd = score.osmd();
    let (Some(sheet), Some(m)) = (osmd.sheet(), osmd.cursors[0].iterator().current_measure()) else { return 0 };
    let m = sheet.source_measure(m);
    m.measure_number_xml.unwrap_or(m.measure_number as i64)
}

/// The printed number of each measure that [`Score::measure_starts`] lists, in the same order.
/// Leaves the cursor at the start.
pub fn measure_numbers(score: &mut Score) -> Vec<i64> {
    let starts = score.measure_starts().to_vec();
    score.cursor_reset();
    let mut numbers = Vec::with_capacity(starts.len());
    let mut position = 0;
    for start in starts {
        while position < start && !score.cursor_at_end() {
            score.cursor_next();
            position += 1;
        }
        numbers.push(measure_number_at_cursor(score));
    }
    score.cursor_reset();
    numbers
}

impl ScoreAdapter for PautaScoreAdapter {
    fn notes_at_cursor(&self) -> Vec<NoteInfo> {
        self.score.notes_at_cursor()
    }

    fn key_signature_fifths(&self) -> i32 {
        self.score.key_signature_fifths()
    }

    fn is_cursor_at_end(&self) -> bool {
        self.score.cursor_at_end()
    }

    /// The enrolled timestamp (repeats unrolled), so it only grows as the cursor moves on.
    fn cursor_timestamp_beats(&self) -> f64 {
        self.score.osmd().cursors[0].iterator().current_enrolled_timestamp().real_value() * 4.0
    }

    fn cursor_show(&mut self) {
        self.score.cursor_show();
    }

    fn cursor_hide(&mut self) {
        self.score.cursor_hide();
    }

    fn cursor_reset(&mut self) {
        self.score.cursor_reset();
    }

    fn cursor_next(&mut self) {
        self.score.cursor_next();
    }

    fn color_all_notes_at_cursor(&mut self, color: &str) {
        self.score.color_notes_at_cursor(color);
        self.cursor_pages_coloured();
    }

    fn color_note_by_pitch(&mut self, pitch: i32, color: &str) {
        self.score.color_note_by_pitch(pitch, color);
        self.cursor_pages_coloured();
    }

    fn show_wrong_note_overlay(&mut self, pitch: i32) {
        self.score.show_wrong_note_overlay(pitch);
        self.dirty_pages.extend(self.overlay_page(pitch));
    }

    fn remove_wrong_note_overlay(&mut self, pitch: i32) {
        self.dirty_pages.extend(self.overlay_page(pitch));
        self.score.remove_wrong_note_overlay(pitch);
    }

    fn remove_all_wrong_note_overlays(&mut self) {
        self.dirty_pages.extend(self.score.wrong_note_overlays().map(|o| o.page));
        self.score.remove_all_wrong_note_overlays();
    }

    fn scroll_cursor_into_view(&mut self) {
        self.scroll_requested = true;
    }

    fn measure_start_position(&mut self, cursor_position: usize, direction: Direction) -> usize {
        self.score.measure_start_position(cursor_position, direction)
    }

    /// The TS adapter re-renders OSMD here, which the session only does to drop the colours of
    /// the last run; `Score` drops them without a new layout.
    fn render(&mut self) {
        self.score.clear_colors();
        self.remove_all_wrong_note_overlays();
        self.dirty_pages.append(&mut self.coloured_pages);
    }
}
