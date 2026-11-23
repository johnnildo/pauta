//! Port of `src/renderer/score-adapter.ts`: everything the practice logic asks of the score.
//! `NoteInfo` is pauta's, which reproduces the TS one (an `OrnamentEnum` instead of OSMD's number).

pub use pauta::musical_score::voice_data::ornament_container::OrnamentEnum;
pub use pauta::score::{Direction, NoteInfo};

pub const GREEN: &str = "#22c55e";

pub trait ScoreAdapter {
    // --- Score info ---
    fn notes_at_cursor(&self) -> Vec<NoteInfo>;
    fn key_signature_fifths(&self) -> i32;
    fn is_cursor_at_end(&self) -> bool;
    /// The score time of the cursor's position in beats (quarter note = 1), counted from the
    /// start through repeats as the cursor walks them. Not in TS.
    fn cursor_timestamp_beats(&self) -> f64;

    // --- Cursor control ---
    fn cursor_show(&mut self);
    fn cursor_hide(&mut self);
    fn cursor_reset(&mut self);
    fn cursor_next(&mut self);

    // --- Visual feedback (an empty colour takes the colour off) ---
    fn color_all_notes_at_cursor(&mut self, color: &str);
    fn color_note_by_pitch(&mut self, pitch: i32, color: &str);
    fn show_wrong_note_overlay(&mut self, pitch: i32);
    fn remove_wrong_note_overlay(&mut self, pitch: i32);
    fn remove_all_wrong_note_overlays(&mut self);
    fn scroll_cursor_into_view(&mut self);

    // --- Navigation ---
    fn measure_start_position(&mut self, cursor_position: usize, direction: Direction) -> usize;

    // --- Rendering ---
    fn render(&mut self);

    /// Takes the colours off the notes at and after the cursor, keeping those before it. Not in
    /// TS; by default all of them, as [`ScoreAdapter::render`].
    fn clear_colours_from_cursor(&mut self) {
        self.render();
    }
}
