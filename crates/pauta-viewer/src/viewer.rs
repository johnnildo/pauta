//! The viewer's state, without the window: the score, the cursor position, and the page images
//! ([`PageTiles`]).

use std::collections::BTreeSet;

use pauta::score::{NoteInfo, Rect, Score, ScoreOptions};

pub use crate::pages::{GAP, MIN_CONTAINER_WIDTH, PageTiles, TILE_PX, Tile, container_width_for, scroll_target};
#[cfg(test)]
use crate::tiles::pixel_size;

pub const GREEN: &str = "#22c55e";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Next,
    Previous,
    Reset,
    ColorGreen,
    WrongNote,
    Clear,
}

impl Key {
    /// The key for Slint's `KeyEvent.text`.
    pub fn from_text(text: &str) -> Option<Key> {
        use slint::platform::Key as K;
        let mut chars = text.chars();
        let (Some(c), None) = (chars.next(), chars.next()) else { return None };
        match c {
            c if c == char::from(K::RightArrow) => Some(Key::Next),
            c if c == char::from(K::LeftArrow) => Some(Key::Previous),
            c if c == char::from(K::Home) => Some(Key::Reset),
            'g' | 'G' => Some(Key::ColorGreen),
            'r' | 'R' => Some(Key::WrongNote),
            'c' | 'C' => Some(Key::Clear),
            _ => None,
        }
    }
}

pub struct Viewer {
    score: Score,
    container_width: f64,
    /// Cursor steps from the start, to put the cursor back after a new layout.
    steps: usize,
    pages: PageTiles,
    /// Pages with colours or overlays.
    decorated: BTreeSet<usize>,
}

/// Black keys are spelt with flats in flat keys, as [`pauta::score::midi_to_visual_diatonic`] does.
pub fn note_name(midi: i32, flats: bool) -> String {
    const SHARPS: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
    const FLATS: [&str; 12] = ["C", "Db", "D", "Eb", "E", "F", "Gb", "G", "Ab", "A", "Bb", "B"];
    let names = if flats { &FLATS } else { &SHARPS };
    format!("{}{}", names[midi.rem_euclid(12) as usize], midi.div_euclid(12) - 1)
}

/// One note for the status line: `E4/64`, with `tied`, `grace`, the ornament and the staff.
pub fn describe(n: &NoteInfo, flats: bool) -> String {
    let mut s =
        if n.is_rest { "rest".to_string() } else { format!("{}/{}", note_name(n.midi_pitch, flats), n.midi_pitch) };
    if n.is_tied_continuation {
        s.push_str(" tied");
    }
    if n.is_grace {
        s.push_str(" grace");
    }
    if let Some(o) = n.ornament {
        s.push_str(&format!(" {o:?}"));
    }
    if n.staff_index > 0 {
        s.push_str(&format!(" (staff {})", n.staff_index + 1));
    }
    s
}

impl Viewer {
    pub fn new(bytes: &[u8], options: &ScoreOptions, scale: f64) -> Result<Viewer, String> {
        let mut score = Score::load(bytes, options)?;
        score.cursor_show();
        score.cursor_reset();
        let pages = PageTiles::new(&score, scale);
        Ok(Viewer { score, container_width: options.container_width, steps: 0, pages, decorated: BTreeSet::new() })
    }

    pub fn score(&self) -> &Score {
        &self.score
    }

    pub fn scale(&self) -> f64 {
        self.pages.scale()
    }

    pub fn container_width(&self) -> f64 {
        self.container_width
    }

    pub fn steps(&self) -> usize {
        self.steps
    }

    pub fn content_size(&self) -> (f64, f64) {
        self.pages.content_size()
    }

    pub fn tiles(&self) -> &[Tile] {
        self.pages.tiles()
    }

    /// Where a tile sits in the document: x, y, width, height in logical px.
    pub fn tile_rect(&self, i: usize) -> Rect {
        self.pages.tile_rect(i)
    }

    /// Where each page sits in the document.
    pub fn page_rects(&self) -> Vec<Rect> {
        self.pages.page_rects(&self.score)
    }

    /// How many times each page has been drawn into tiles.
    pub fn page_draws(&self) -> &[usize] {
        self.pages.page_draws()
    }

    /// See [`PageTiles::ensure_tiles`].
    pub fn ensure_tiles(&mut self, view_top: f64, view_height: f64) -> Result<Vec<usize>, String> {
        self.pages.ensure_tiles(&mut self.score, view_top, view_height)
    }

    /// Applies a key. Returns whether the cursor moved; pages it changed lose their tiles, which
    /// the next [`Viewer::ensure_tiles`] draws again.
    pub fn handle_key(&mut self, key: Key) -> bool {
        match key {
            Key::Next => {
                if self.score.cursor_at_end() {
                    return false;
                }
                self.score.cursor_next();
                self.steps += 1;
                true
            }
            Key::Previous => {
                if self.steps == 0 {
                    return false;
                }
                self.score.cursor_previous();
                self.steps -= 1;
                true
            }
            Key::Reset => {
                self.score.cursor_reset();
                std::mem::replace(&mut self.steps, 0) != 0
            }
            Key::ColorGreen => {
                let pages: BTreeSet<usize> = self.score.note_boxes_at_cursor().iter().map(|b| b.page).collect();
                self.score.color_notes_at_cursor(GREEN);
                for page in pages {
                    self.decorated.insert(page);
                    self.pages.invalidate_page(page);
                }
                false
            }
            Key::WrongNote => {
                let notes = self.score.notes_at_cursor();
                let Some(top) = notes.iter().filter(|n| !n.is_rest).map(|n| n.midi_pitch).max() else { return false };
                self.score.show_wrong_note_overlay(top + 1);
                let page = self.score.wrong_note_overlays().find(|o| o.midi_pitch == top + 1).map(|o| o.page);
                if let Some(page) = page {
                    self.decorated.insert(page);
                    self.pages.invalidate_page(page);
                }
                false
            }
            Key::Clear => {
                self.score.clear_colors();
                self.score.remove_all_wrong_note_overlays();
                for page in std::mem::take(&mut self.decorated) {
                    self.pages.invalidate_page(page);
                }
                false
            }
        }
    }

    /// Changes the device pixels per logical px. Every tile is dropped.
    pub fn set_scale(&mut self, scale: f64) -> bool {
        self.pages.set_scale(&self.score, scale)
    }

    /// Lays the score out again for a new width and puts the cursor back. Colours and overlays
    /// are dropped (see [`Score::render`]).
    pub fn set_container_width(&mut self, width: f64) -> Result<bool, String> {
        if (width - self.container_width).abs() < 0.5 {
            return Ok(false);
        }
        self.container_width = width;
        self.score.set_container_width(width);
        self.score.render()?;
        self.score.cursor_show();
        self.score.cursor_reset();
        for _ in 0..self.steps {
            self.score.cursor_next();
        }
        self.decorated.clear();
        self.pages.layout(&self.score);
        Ok(true)
    }

    /// The cursor rectangle in the document.
    pub fn cursor_rect(&self) -> Option<Rect> {
        self.pages.cursor_rect(&self.score)
    }

    pub fn status(&self) -> String {
        let flats = self.score.key_signature_fifths() < 0;
        let notes: Vec<String> = self.score.notes_at_cursor().iter().map(|n| describe(n, flats)).collect();
        let end = if self.score.cursor_at_end() { " (end)" } else { "" };
        let notes = if notes.is_empty() { "-".to_string() } else { notes.join("   ") };
        format!("step {}{end}   |   {notes}", self.steps)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> Vec<u8> {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fixtures/");
        std::fs::read(format!("{root}{name}")).expect("fixture")
    }

    fn viewer(name: &str, options: &ScoreOptions, scale: f64) -> Viewer {
        Viewer::new(&fixture(name), options, scale).expect("load")
    }

    #[test]
    fn keys_from_slint_text() {
        let text = |k: slint::platform::Key| slint::SharedString::from(k);
        assert_eq!(Key::from_text(&text(slint::platform::Key::RightArrow)), Some(Key::Next));
        assert_eq!(Key::from_text(&text(slint::platform::Key::LeftArrow)), Some(Key::Previous));
        assert_eq!(Key::from_text(&text(slint::platform::Key::Home)), Some(Key::Reset));
        assert_eq!(Key::from_text("g"), Some(Key::ColorGreen));
        assert_eq!(Key::from_text("G"), Some(Key::ColorGreen));
        assert_eq!(Key::from_text("r"), Some(Key::WrongNote));
        assert_eq!(Key::from_text("C"), Some(Key::Clear));
        assert_eq!(Key::from_text("x"), None);
        assert_eq!(Key::from_text("gg"), None);
        assert_eq!(Key::from_text(""), None);
    }

    #[test]
    fn scroll_into_view_follows_the_ts_adapter() {
        // inside the top three quarters: stay
        assert_eq!(scroll_target(0.0, 800.0, 5000.0, 0.0), None);
        assert_eq!(scroll_target(0.0, 800.0, 5000.0, 600.0), None);
        assert_eq!(scroll_target(1000.0, 800.0, 5000.0, 1000.0), None);
        // bottom quarter: cursor 100 px below the top edge
        assert_eq!(scroll_target(0.0, 800.0, 5000.0, 601.0), Some(501.0));
        // above the top
        assert_eq!(scroll_target(1000.0, 800.0, 5000.0, 999.0), Some(899.0));
        assert_eq!(scroll_target(1000.0, 800.0, 5000.0, 50.0), Some(0.0));
        // clamped to the content
        assert_eq!(scroll_target(0.0, 800.0, 1000.0, 900.0), Some(200.0));
        assert_eq!(scroll_target(0.0, 800.0, 500.0, 700.0), Some(0.0));
    }

    #[test]
    fn container_width_leaves_the_gaps() {
        assert_eq!(container_width_for(1232.0), 1200.0);
        assert_eq!(container_width_for(1232.7), 1200.0);
        assert_eq!(container_width_for(100.0), MIN_CONTAINER_WIDTH);
    }

    #[test]
    fn tiles_cover_the_page_in_device_pixels() {
        for scale in [1.0, 1.25, 2.0] {
            let v = viewer("test-score.musicxml", &ScoreOptions::default(), scale);
            let (w, h) = v.score().page_size(0).unwrap();
            let (wpx, hpx) = pixel_size(w, h, scale);
            assert!(v.tiles().iter().all(|t| t.width_px == wpx && t.height_px <= TILE_PX));
            assert_eq!(v.tiles().iter().map(|t| t.height_px).sum::<u32>(), hpx, "scale {scale}");
            let last = v.tiles().len() - 1;
            let r = v.tile_rect(last);
            assert!((r.y + r.height - (GAP + hpx as f64 / scale)).abs() < 1e-9);
            assert_eq!(r.width, wpx as f64 / scale);
        }
    }

    #[test]
    fn keys_move_the_cursor_and_colour() {
        let mut v = viewer("test-score.musicxml", &ScoreOptions::default(), 1.0);
        let start = v.cursor_rect().expect("cursor shown");
        assert!(!v.handle_key(Key::Previous), "nothing before the start");
        assert!(v.handle_key(Key::Next));
        assert!(v.handle_key(Key::Next));
        assert_eq!(v.steps(), 2);
        assert!(v.cursor_rect().unwrap().x > start.x);
        assert!(v.handle_key(Key::Previous));
        assert_eq!(v.steps(), 1);
        assert!(v.handle_key(Key::Reset));
        assert_eq!((v.steps(), v.cursor_rect()), (0, Some(start)));
        assert!(!v.handle_key(Key::Reset));

        let top = v.score().notes_at_cursor().iter().filter(|n| !n.is_rest).map(|n| n.midi_pitch).max().unwrap();
        v.handle_key(Key::ColorGreen);
        v.handle_key(Key::WrongNote);
        let overlays: Vec<i32> = v.score().wrong_note_overlays().map(|o| o.midi_pitch).collect();
        assert_eq!(overlays, [top + 1]);
        v.handle_key(Key::Clear);
        assert_eq!(v.score().wrong_note_overlays().count(), 0);

        while v.handle_key(Key::Next) {}
        assert!(v.score().cursor_at_end());
        let end = v.steps();
        assert!(!v.handle_key(Key::Next));
        assert_eq!(v.steps(), end);
    }

    #[test]
    fn status_lists_the_notes_at_the_cursor() {
        let v = viewer("test-score.musicxml", &ScoreOptions::default(), 1.0);
        let status = v.status();
        assert!(status.starts_with("step 0   |   "), "{status}");
        for n in v.score().notes_at_cursor() {
            assert!(status.contains(&describe(&n, true)), "{status}");
        }
        let n = NoteInfo {
            midi_pitch: 61,
            is_rest: false,
            is_tied_continuation: true,
            ornament: None,
            staff_index: 1,
            is_grace: true,
            duration_beats: 1.0,
        };
        assert_eq!(describe(&n, false), "C#4/61 tied grace (staff 2)");
        assert_eq!(describe(&n, true), "Db4/61 tied grace (staff 2)");
        assert_eq!(describe(&NoteInfo { midi_pitch: 21, staff_index: 0, ..n }, false), "A0/21 tied grace");
        assert_eq!(describe(&NoteInfo { is_rest: true, ..n }, false), "rest tied grace (staff 2)");
    }

    /// Two A4 pages: what changes on one page redraws that page's tiles only, and a cursor move
    /// redraws nothing.
    #[test]
    fn only_changed_pages_are_drawn_again() {
        let mut options = ScoreOptions::default();
        options.osmd.page_format = Some("A4_P".to_string());
        options.container_width = 300.0;
        let mut v = viewer("test-score.musicxml", &options, 1.0);
        assert!(v.page_rects().len() >= 2, "test-score should take two A4 pages at 300 px");
        let all = v.content_size().1;
        let changed = v.ensure_tiles(0.0, all).unwrap();
        assert_eq!(changed.len(), v.tiles().len());
        assert!(v.page_draws().iter().all(|&d| d == 1), "one pass per page: {:?}", v.page_draws());
        assert!(v.ensure_tiles(0.0, all).unwrap().is_empty());

        v.handle_key(Key::Next);
        assert!(v.ensure_tiles(0.0, all).unwrap().is_empty(), "a cursor move draws nothing");

        let page = v.score().cursor_rect().unwrap().0;
        let before = v.page_draws().to_vec();
        v.handle_key(Key::ColorGreen);
        let changed = v.ensure_tiles(0.0, all).unwrap();
        assert!(!changed.is_empty() && changed.iter().all(|&i| v.tiles()[i].page == page));
        let mut expected = before.clone();
        expected[page] += 1;
        assert_eq!(v.page_draws(), expected);

        // move to the other page, mark a wrong note there, then clear both
        while v.score().cursor_rect().unwrap().0 == page {
            assert!(v.handle_key(Key::Next));
        }
        let other = v.score().cursor_rect().unwrap().0;
        v.handle_key(Key::WrongNote);
        v.ensure_tiles(0.0, all).unwrap();
        expected[other] += 1;
        assert_eq!(v.page_draws(), expected);
        v.handle_key(Key::Clear);
        v.ensure_tiles(0.0, all).unwrap();
        expected[page] += 1;
        expected[other] += 1;
        assert_eq!(v.page_draws(), expected);
        v.handle_key(Key::Clear);
        assert!(v.ensure_tiles(0.0, all).unwrap().is_empty(), "nothing left to clear");
    }

    #[test]
    fn tiles_are_drawn_near_the_viewport_and_dropped_far_from_it() {
        let mut v = viewer("test-score.musicxml", &ScoreOptions::default(), 3.0);
        assert_eq!(v.tiles().len(), 2, "424 px at scale 3 is two tiles");
        // a viewport over the first tile only
        let changed = v.ensure_tiles(0.0, 100.0).unwrap();
        assert_eq!(changed, [0]);
        assert!(v.tiles()[1].image.is_none());
        // scrolled far below: tile 0 is dropped, tile 1 drawn
        let r = v.tile_rect(1);
        let changed = v.ensure_tiles(r.y + r.height - 10.0, 10.0).unwrap();
        assert_eq!(changed, [0, 1]);
        assert!(v.tiles()[0].image.is_none() && v.tiles()[1].image.is_some());
    }

    #[test]
    fn a_new_scale_or_width_lays_out_again() {
        let mut v = viewer("test-score.musicxml", &ScoreOptions::default(), 1.0);
        v.ensure_tiles(0.0, 1000.0).unwrap();
        assert!(!v.set_scale(1.0));
        assert!(v.set_scale(2.0));
        assert!(v.tiles().iter().all(|t| t.image.is_none()));
        assert_eq!(v.tiles()[0].width_px, 2400);

        v.handle_key(Key::Next);
        v.handle_key(Key::Next);
        let notes = v.score().notes_at_cursor();
        assert!(!v.set_container_width(1200.2).unwrap());
        assert!(v.set_container_width(800.0).unwrap());
        assert_eq!(v.score().page_size(0).unwrap().0, 800.0);
        assert_eq!(v.content_size().0, 800.0 + 2.0 * GAP);
        assert_eq!((v.steps(), v.score().notes_at_cursor()), (2, notes));
        assert!(v.cursor_rect().is_some());
    }
}
