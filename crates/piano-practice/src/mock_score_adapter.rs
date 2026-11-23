//! Port of `test/mock-score-adapter.ts`: a score made of a list of positions that records every
//! visual call for assertions.

use indexmap::IndexSet;

use crate::score_adapter::{Direction, NoteInfo, ScoreAdapter};

#[derive(Clone, Debug, Default)]
pub struct MockPosition {
    pub notes: Vec<NoteInfo>,
    /// Score time in beats. The TS mock has none: left at 0 everywhere, every position is at
    /// the same time.
    pub beat: f64,
}

#[derive(Clone, Debug, Default)]
pub struct MockScoreAdapter {
    pub positions: Vec<MockPosition>,
    pub cursor_pos: usize,
    pub key_sig_fifths: i32,

    pub colored_notes: Vec<(i32, String)>,
    pub colored_all: Vec<String>,
    pub wrong_overlays: IndexSet<i32>,
    pub removed_overlays: Vec<i32>,
    pub scroll_count: usize,
    pub render_count: usize,
}

impl MockScoreAdapter {
    pub fn new(positions: Vec<MockPosition>, key_sig_fifths: i32) -> MockScoreAdapter {
        MockScoreAdapter { positions, key_sig_fifths, ..MockScoreAdapter::default() }
    }

    /// Clears the recorded calls (not the cursor position).
    pub fn reset_recordings(&mut self) {
        self.colored_notes.clear();
        self.colored_all.clear();
        self.wrong_overlays.clear();
        self.removed_overlays.clear();
        self.scroll_count = 0;
    }

    pub fn was_note_colored(&self, pitch: i32, color: &str) -> bool {
        self.colored_notes.iter().any(|(p, c)| *p == pitch && c == color)
    }

    pub fn last_color_for_pitch(&self, pitch: i32) -> Option<&str> {
        self.colored_notes.iter().rev().find(|(p, _)| *p == pitch).map(|(_, c)| c.as_str())
    }
}

impl ScoreAdapter for MockScoreAdapter {
    fn notes_at_cursor(&self) -> Vec<NoteInfo> {
        self.positions.get(self.cursor_pos).map(|p| p.notes.clone()).unwrap_or_default()
    }

    fn key_signature_fifths(&self) -> i32 {
        self.key_sig_fifths
    }

    fn is_cursor_at_end(&self) -> bool {
        self.cursor_pos >= self.positions.len()
    }

    /// Past the end: the last position's time.
    fn cursor_timestamp_beats(&self) -> f64 {
        self.positions.get(self.cursor_pos).or(self.positions.last()).map_or(0.0, |p| p.beat)
    }

    fn cursor_show(&mut self) {}

    fn cursor_hide(&mut self) {}

    fn cursor_reset(&mut self) {
        self.cursor_pos = 0;
    }

    fn cursor_next(&mut self) {
        self.cursor_pos += 1;
    }

    fn color_all_notes_at_cursor(&mut self, color: &str) {
        self.colored_all.push(color.to_string());
    }

    fn color_note_by_pitch(&mut self, pitch: i32, color: &str) {
        self.colored_notes.push((pitch, color.to_string()));
    }

    fn show_wrong_note_overlay(&mut self, pitch: i32) {
        self.wrong_overlays.insert(pitch);
    }

    fn remove_wrong_note_overlay(&mut self, pitch: i32) {
        self.wrong_overlays.shift_remove(&pitch);
        self.removed_overlays.push(pitch);
    }

    fn remove_all_wrong_note_overlays(&mut self) {
        self.wrong_overlays.clear();
    }

    fn scroll_cursor_into_view(&mut self) {
        self.scroll_count += 1;
    }

    /// Each position is a measure; like the TS mock this ignores `cursor_position`.
    fn measure_start_position(&mut self, _cursor_position: usize, direction: Direction) -> usize {
        match direction {
            Direction::Next => self.cursor_pos + 1,
            Direction::Prev => self.cursor_pos.saturating_sub(1),
        }
    }

    fn render(&mut self) {
        self.render_count += 1;
    }
}
