//! The viewer's state, without the window: the score, the cursor position, and the page images.
//!
//! Pages are stacked vertically in one document (logical px) with [`GAP`] around them. Each page
//! image is cut into tiles of [`TILE_PX`] device pixels: piano-practice's pages are endless (one
//! page as tall as the score, 40k px for the long samples), which at scale 2 would be one 800 MB
//! image, beyond GPU texture limits. Tiles are drawn only near the viewport, dropped far from it,
//! and drawn again only when their page changed (colours, overlays). The cursor is not part of
//! the images; the window draws it over them, as OSMD puts its cursor `<img>` over the SVG.

use std::collections::BTreeSet;

use pauta::score::{NoteInfo, Rect, Score, ScoreOptions};
use slint::{Rgba8Pixel, SharedPixelBuffer};

use crate::tiles::{TileFan, pixel_size};

/// Space around and between pages, logical px.
pub const GAP: f64 = 16.0;
/// Tile height in device pixels.
pub const TILE_PX: u32 = 1024;
pub const GREEN: &str = "#22c55e";
/// The narrowest layout width the window asks for, px.
pub const MIN_CONTAINER_WIDTH: f64 = 300.0;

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

/// A slice of a page image.
pub struct Tile {
    pub page: usize,
    /// Top edge in page px.
    pub top: f64,
    pub width_px: u32,
    pub height_px: u32,
    pub image: Option<SharedPixelBuffer<Rgba8Pixel>>,
}

pub struct Viewer {
    score: Score,
    container_width: f64,
    scale: f64,
    /// Cursor steps from the start, to put the cursor back after a new layout.
    steps: usize,
    page_tops: Vec<f64>,
    content_width: f64,
    content_height: f64,
    tiles: Vec<Tile>,
    /// Tiles whose image changed since the window last asked.
    changed: BTreeSet<usize>,
    /// Pages with colours or overlays.
    decorated: BTreeSet<usize>,
    page_draws: Vec<usize>,
}

/// TS `scrollCursorIntoView` (piano-practice's `osmd-score-adapter.ts`): when the cursor's top is
/// in the bottom quarter of the viewport or above it, the scroll position that puts it 100 px
/// below the top edge, clamped to the content.
pub fn scroll_target(view_top: f64, view_height: f64, content_height: f64, cursor_top: f64) -> Option<f64> {
    let rel = cursor_top - view_top;
    if rel > view_height * 0.75 || rel < 0.0 {
        Some((cursor_top - 100.0).min(content_height - view_height).max(0.0))
    } else {
        None
    }
}

/// The layout width for a viewport `visible_width` logical px wide.
pub fn container_width_for(visible_width: f64) -> f64 {
    (visible_width - 2.0 * GAP).floor().max(MIN_CONTAINER_WIDTH)
}

/// Black keys are spelt with flats in flat keys, as [`pauta::score::midi_to_visual_diatonic`] does.
fn note_name(midi: i32, flats: bool) -> String {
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
        let mut viewer = Viewer {
            score,
            container_width: options.container_width,
            scale,
            steps: 0,
            page_tops: Vec::new(),
            content_width: 0.0,
            content_height: 0.0,
            tiles: Vec::new(),
            changed: BTreeSet::new(),
            decorated: BTreeSet::new(),
            page_draws: Vec::new(),
        };
        viewer.layout();
        Ok(viewer)
    }

    pub fn score(&self) -> &Score {
        &self.score
    }

    pub fn scale(&self) -> f64 {
        self.scale
    }

    pub fn container_width(&self) -> f64 {
        self.container_width
    }

    pub fn steps(&self) -> usize {
        self.steps
    }

    pub fn content_size(&self) -> (f64, f64) {
        (self.content_width, self.content_height)
    }

    pub fn tiles(&self) -> &[Tile] {
        &self.tiles
    }

    /// Where a tile sits in the document: x, y, width, height in logical px.
    pub fn tile_rect(&self, i: usize) -> Rect {
        let t = &self.tiles[i];
        Rect {
            x: GAP,
            y: self.page_tops[t.page] + t.top,
            width: t.width_px as f64 / self.scale,
            height: t.height_px as f64 / self.scale,
        }
    }

    /// Where each page sits in the document.
    pub fn page_rects(&self) -> Vec<Rect> {
        (0..self.page_tops.len())
            .map(|p| {
                let (width, height) = self.score.page_size(p).expect("laid-out page");
                Rect { x: GAP, y: self.page_tops[p], width, height }
            })
            .collect()
    }

    /// How many times each page has been drawn into tiles.
    pub fn page_draws(&self) -> &[usize] {
        &self.page_draws
    }

    fn layout(&mut self) {
        self.page_tops.clear();
        self.tiles.clear();
        self.changed.clear();
        let mut y = GAP;
        let mut width: f64 = 0.0;
        for page in 0..self.score.page_count() {
            let (w, h) = self.score.page_size(page).expect("laid-out page");
            self.page_tops.push(y);
            let (width_px, height_px) = pixel_size(w, h, self.scale);
            let mut top_px = 0;
            while top_px < height_px {
                let tile_px = TILE_PX.min(height_px - top_px);
                self.tiles.push(Tile {
                    page,
                    top: top_px as f64 / self.scale,
                    width_px,
                    height_px: tile_px,
                    image: None,
                });
                top_px += tile_px;
            }
            y += h + GAP;
            width = width.max(w);
        }
        self.content_width = width + 2.0 * GAP;
        self.content_height = y;
        self.page_draws = vec![0; self.page_tops.len()];
    }

    /// Draws the missing tiles near the viewport (document y `view_top`, `view_height` tall) and
    /// drops the images of tiles far from it. Returns the tiles whose image changed since the last
    /// call, including those dropped by an invalidation.
    pub fn ensure_tiles(&mut self, view_top: f64, view_height: f64) -> Result<Vec<usize>, String> {
        let near = (view_top - view_height * 0.5, view_top + view_height * 1.5);
        let keep = (view_top - view_height * 2.0, view_top + view_height * 3.0);
        let mut wanted: Vec<Vec<usize>> = vec![Vec::new(); self.page_tops.len()];
        for i in 0..self.tiles.len() {
            let r = self.tile_rect(i);
            let overlaps = |(a, b): (f64, f64)| r.y < b && r.y + r.height > a;
            if self.tiles[i].image.is_none() {
                if overlaps(near) {
                    wanted[self.tiles[i].page].push(i);
                }
            } else if !overlaps(keep) {
                self.tiles[i].image = None;
                self.changed.insert(i);
            }
        }
        for (page, tiles) in wanted.into_iter().enumerate() {
            if !tiles.is_empty() {
                self.draw_tiles(page, &tiles)?;
            }
        }
        Ok(std::mem::take(&mut self.changed).into_iter().collect())
    }

    fn draw_tiles(&mut self, page: usize, tiles: &[usize]) -> Result<(), String> {
        let mut fan = TileFan::new(self.scale);
        for &i in tiles {
            let t = &self.tiles[i];
            fan.add_tile(t.top, t.width_px, t.height_px);
        }
        self.score.draw_page(page, &mut fan)?;
        self.page_draws[page] += 1;
        for (&i, image) in tiles.iter().zip(fan.finish()) {
            self.tiles[i].image = Some(image);
            self.changed.insert(i);
        }
        Ok(())
    }

    fn invalidate_page(&mut self, page: usize) {
        for (i, t) in self.tiles.iter_mut().enumerate() {
            if t.page == page && t.image.take().is_some() {
                self.changed.insert(i);
            }
        }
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
                    self.invalidate_page(page);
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
                    self.invalidate_page(page);
                }
                false
            }
            Key::Clear => {
                self.score.clear_colors();
                self.score.remove_all_wrong_note_overlays();
                for page in std::mem::take(&mut self.decorated) {
                    self.invalidate_page(page);
                }
                false
            }
        }
    }

    /// Changes the device pixels per logical px. Every tile is dropped.
    pub fn set_scale(&mut self, scale: f64) -> bool {
        if (scale - self.scale).abs() < 1e-6 || scale <= 0.0 {
            return false;
        }
        self.scale = scale;
        self.layout();
        true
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
        self.layout();
        Ok(true)
    }

    /// The cursor rectangle in the document.
    pub fn cursor_rect(&self) -> Option<Rect> {
        let (page, r) = self.score.cursor_rect()?;
        Some(Rect { x: GAP + r.x, y: self.page_tops.get(page)? + r.y, ..r })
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
