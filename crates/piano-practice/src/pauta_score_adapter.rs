//! `ScoreAdapter` on `pauta::score::Score`, in place of `src/renderer/osmd-score-adapter.ts`
//! (whose OSMD and SVG work `Score` does).
//!
//! DIVERGENCE (lag, 22-Nov-2026): green notes and wrong-note ellipses are [`Mark`]s the window
//! draws over the page images, not colours drawn into them as TS (and `Score`) do: drawing a
//! long one-page score again for each note blocked the UI thread for 35-55 ms. A green note is
//! its head only (TS also coloured the stem, flag and accidentals at completion).

use indexmap::IndexMap;
use pauta::score::{Rect, Score, WrongNoteOverlay};

use crate::score_adapter::{Direction, NoteInfo, ScoreAdapter};

/// Feedback drawn over a page, in page px.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    pub page: usize,
    pub rect: Rect,
    pub kind: MarkKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkKind {
    /// A notehead played right: filled green over the head.
    Green,
    /// A wrong note: TS's red ellipse where the played pitch would sit.
    Wrong,
}

/// A filled notehead's width over its height, as pauta draws it.
const FILLED_HEAD_ASPECT: f64 = 1.21;

pub struct PautaScoreAdapter {
    score: Score,
    scroll_requested: bool,
    /// Green heads by stave note id and head index, with the cursor's enrolled timestamp when
    /// they were greened.
    greens: IndexMap<(String, usize), (Mark, f64)>,
    wrongs: IndexMap<i32, WrongNoteOverlay>,
    marks_changed: bool,
}

impl PautaScoreAdapter {
    pub fn new(score: Score) -> PautaScoreAdapter {
        PautaScoreAdapter {
            score,
            scroll_requested: false,
            greens: IndexMap::new(),
            wrongs: IndexMap::new(),
            marks_changed: false,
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

    /// Whether the marks changed since the last call.
    pub fn take_marks_changed(&mut self) -> bool {
        std::mem::take(&mut self.marks_changed)
    }

    /// The green heads, then the wrong-note ellipses (drawn on top).
    pub fn marks(&self) -> Vec<Mark> {
        let zoom = self.score.osmd().zoom;
        let wrongs = self.wrongs.values().map(|o| Mark {
            page: o.page,
            rect: Rect { x: (o.cx - o.rx) * zoom, y: (o.cy - o.ry) * zoom, width: 2.0 * o.rx * zoom, height: 2.0 * o.ry * zoom },
            kind: MarkKind::Wrong,
        });
        self.greens.values().map(|&(m, _)| m).chain(wrongs).collect()
    }

    /// The wrong-note ellipses shown, in the order they were added.
    pub fn wrong_note_overlays(&self) -> impl Iterator<Item = &WrongNoteOverlay> {
        self.wrongs.values()
    }

    /// Forgets every mark, after a new layout moved the notes.
    pub fn forget_colours(&mut self) {
        self.greens.clear();
        self.wrongs.clear();
        self.marks_changed = true;
    }

    /// Greens (or with an empty colour, un-greens) the heads under the cursor that `keep` picks.
    fn colour_heads(&mut self, color: &str, keep: impl Fn(i32) -> bool) {
        let zoom = self.score.osmd().zoom;
        let at = self.cursor_timestamp_beats();
        for b in self.score.note_boxes_at_cursor() {
            if !keep(b.midi_pitch) {
                continue;
            }
            let key = (b.stave_note_id, b.head_index);
            if color.is_empty() {
                self.greens.shift_remove(&key);
            } else {
                let h = b.head;
                // every green the size of a filled head (whole notes' heads are 1.44 times as
                // wide), centred; a pixel more all round covers the slanted head's tips
                let width = h.width.min(h.height * FILLED_HEAD_ASPECT);
                let x = h.x + (h.width - width) / 2.0;
                let rect = Rect { x: x * zoom - 1.0, y: h.y * zoom - 1.0, width: width * zoom + 2.0, height: h.height * zoom + 2.0 };
                self.greens.insert(key, (Mark { page: b.page, rect, kind: MarkKind::Green }, at));
            }
            self.marks_changed = true;
        }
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
    at_measure_starts(score, measure_number_at_cursor)
}

/// The sheet's index of each measure that [`Score::measure_starts`] lists (the `measure_index` of
/// [`Score::measure_boxes`]). Leaves the cursor at the start.
pub fn measure_indices(score: &mut Score) -> Vec<usize> {
    at_measure_starts(score, |s| s.osmd().cursors[0].iterator().current_measure_index())
}

fn at_measure_starts<T>(score: &mut Score, f: impl Fn(&Score) -> T) -> Vec<T> {
    let starts = score.measure_starts().to_vec();
    score.cursor_reset();
    let mut values = Vec::with_capacity(starts.len());
    let mut position = 0;
    for start in starts {
        while position < start && !score.cursor_at_end() {
            score.cursor_next();
            position += 1;
        }
        values.push(f(score));
    }
    score.cursor_reset();
    values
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
        self.colour_heads(color, |_| true);
    }

    fn color_note_by_pitch(&mut self, pitch: i32, color: &str) {
        self.colour_heads(color, |p| p == pitch);
    }

    /// `Score` places the ellipse; it is taken out of the score again so that the page images
    /// never contain it.
    fn show_wrong_note_overlay(&mut self, pitch: i32) {
        self.score.show_wrong_note_overlay(pitch);
        let overlay = self.score.wrong_note_overlays().find(|o| o.midi_pitch == pitch).cloned();
        self.score.remove_wrong_note_overlay(pitch);
        if let Some(o) = overlay {
            self.wrongs.insert(pitch, o);
            self.marks_changed = true;
        }
    }

    fn remove_wrong_note_overlay(&mut self, pitch: i32) {
        if self.wrongs.shift_remove(&pitch).is_some() {
            self.marks_changed = true;
        }
    }

    fn remove_all_wrong_note_overlays(&mut self) {
        if !self.wrongs.is_empty() {
            self.wrongs.clear();
            self.marks_changed = true;
        }
    }

    fn scroll_cursor_into_view(&mut self) {
        self.scroll_requested = true;
    }

    fn measure_start_position(&mut self, cursor_position: usize, direction: Direction) -> usize {
        self.score.measure_start_position(cursor_position, direction)
    }

    /// The TS adapter re-renders OSMD here, which the session only does to drop the colours of
    /// the last run.
    fn render(&mut self) {
        if !self.greens.is_empty() || !self.wrongs.is_empty() {
            self.greens.clear();
            self.wrongs.clear();
            self.marks_changed = true;
        }
    }

    fn clear_colours_from_cursor(&mut self) {
        let from = self.cursor_timestamp_beats() - 1e-9;
        let before = self.greens.len();
        self.greens.retain(|_, &mut (_, at)| at < from);
        if self.greens.len() != before || !self.wrongs.is_empty() {
            self.wrongs.clear();
            self.marks_changed = true;
        }
    }
}
