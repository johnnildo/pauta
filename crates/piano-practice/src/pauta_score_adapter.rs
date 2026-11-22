//! `ScoreAdapter` on `pauta::score::Score`, in place of `src/renderer/osmd-score-adapter.ts`
//! (whose OSMD and SVG work `Score` does).

use pauta::score::Score;

use crate::score_adapter::{Direction, NoteInfo, ScoreAdapter};

pub struct PautaScoreAdapter {
    score: Score,
    scroll_requested: bool,
}

impl PautaScoreAdapter {
    pub fn new(score: Score) -> PautaScoreAdapter {
        PautaScoreAdapter { score, scroll_requested: false }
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
    }

    fn color_note_by_pitch(&mut self, pitch: i32, color: &str) {
        self.score.color_note_by_pitch(pitch, color);
    }

    fn show_wrong_note_overlay(&mut self, pitch: i32) {
        self.score.show_wrong_note_overlay(pitch);
    }

    fn remove_wrong_note_overlay(&mut self, pitch: i32) {
        self.score.remove_wrong_note_overlay(pitch);
    }

    fn remove_all_wrong_note_overlays(&mut self) {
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
        self.score.remove_all_wrong_note_overlays();
    }
}
