//! The pages of a [`Score`] as window images, without the window and without owning the score:
//! [`crate::viewer::Viewer`] and piano-practice's window both draw through [`PageTiles`].
//!
//! Pages are stacked vertically in one document (logical px) with [`GAP`] around them. Each page
//! image is cut into tiles of [`TILE_PX`] device pixels: piano-practice's pages are endless (one
//! page as tall as the score, 40k px for the long samples), which at scale 2 would be one 800 MB
//! image, beyond GPU texture limits. Tiles are drawn only near the viewport, dropped far from it,
//! and drawn again only when their page changed (colours, overlays). The cursor is not part of
//! the images; the window draws it over them, as OSMD puts its cursor `<img>` over the SVG.

use std::collections::BTreeSet;

use pauta::score::{Rect, Score};
use slint::{Rgba8Pixel, SharedPixelBuffer};

use crate::tiles::{TileFan, pixel_size};

/// Space around and between pages, logical px.
pub const GAP: f64 = 16.0;
/// Tile height in device pixels.
pub const TILE_PX: u32 = 1024;
/// The narrowest layout width the window asks for, px.
pub const MIN_CONTAINER_WIDTH: f64 = 300.0;

/// A slice of a page image.
pub struct Tile {
    pub page: usize,
    /// Top edge in page px.
    pub top: f64,
    pub width_px: u32,
    pub height_px: u32,
    pub image: Option<SharedPixelBuffer<Rgba8Pixel>>,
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

/// Where a score's pages sit in the document, and their tile images at one scale factor.
pub struct PageTiles {
    scale: f64,
    page_tops: Vec<f64>,
    content_width: f64,
    content_height: f64,
    tiles: Vec<Tile>,
    /// Tiles whose image changed since the window last asked.
    changed: BTreeSet<usize>,
    page_draws: Vec<usize>,
}

impl PageTiles {
    /// The layout of `score`'s pages at `scale` device pixels per logical px, no tile drawn yet.
    pub fn new(score: &Score, scale: f64) -> PageTiles {
        let mut pages = PageTiles {
            scale,
            page_tops: Vec::new(),
            content_width: 0.0,
            content_height: 0.0,
            tiles: Vec::new(),
            changed: BTreeSet::new(),
            page_draws: Vec::new(),
        };
        pages.layout(score);
        pages
    }

    pub fn scale(&self) -> f64 {
        self.scale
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
    pub fn page_rects(&self, score: &Score) -> Vec<Rect> {
        (0..self.page_tops.len())
            .map(|p| {
                let (width, height) = score.page_size(p).expect("laid-out page");
                Rect { x: GAP, y: self.page_tops[p], width, height }
            })
            .collect()
    }

    /// How many times each page has been drawn into tiles.
    pub fn page_draws(&self) -> &[usize] {
        &self.page_draws
    }

    /// Takes the score's current layout: every tile is dropped.
    pub fn layout(&mut self, score: &Score) {
        self.page_tops.clear();
        self.tiles.clear();
        self.changed.clear();
        let mut y = GAP;
        let mut width: f64 = 0.0;
        for page in 0..score.page_count() {
            let (w, h) = score.page_size(page).expect("laid-out page");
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

    /// Changes the device pixels per logical px. Every tile is dropped.
    pub fn set_scale(&mut self, score: &Score, scale: f64) -> bool {
        if (scale - self.scale).abs() < 1e-6 || scale <= 0.0 {
            return false;
        }
        self.scale = scale;
        self.layout(score);
        true
    }

    /// Draws the missing tiles near the viewport (document y `view_top`, `view_height` tall) and
    /// drops the images of tiles far from it. Returns the tiles whose image changed since the last
    /// call, including those dropped by an invalidation.
    pub fn ensure_tiles(&mut self, score: &mut Score, view_top: f64, view_height: f64) -> Result<Vec<usize>, String> {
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
                self.draw_tiles(score, page, &tiles)?;
            }
        }
        Ok(std::mem::take(&mut self.changed).into_iter().collect())
    }

    fn draw_tiles(&mut self, score: &mut Score, page: usize, tiles: &[usize]) -> Result<(), String> {
        let mut fan = TileFan::new(self.scale);
        for &i in tiles {
            let t = &self.tiles[i];
            fan.add_tile(t.top, t.width_px, t.height_px);
        }
        score.draw_page(page, &mut fan)?;
        self.page_draws[page] += 1;
        for (&i, image) in tiles.iter().zip(fan.finish()) {
            self.tiles[i].image = Some(image);
            self.changed.insert(i);
        }
        Ok(())
    }

    /// Drops the tiles of a page whose colours or overlays changed; the next
    /// [`PageTiles::ensure_tiles`] draws those near the viewport again.
    pub fn invalidate_page(&mut self, page: usize) {
        for (i, t) in self.tiles.iter_mut().enumerate() {
            if t.page == page && t.image.take().is_some() {
                self.changed.insert(i);
            }
        }
    }

    /// The score's cursor rectangle in the document.
    pub fn cursor_rect(&self, score: &Score) -> Option<Rect> {
        let (page, r) = score.cursor_rect()?;
        self.document_rect(page, r)
    }

    /// A rectangle in page `page`'s px, in the document.
    pub fn document_rect(&self, page: usize, r: Rect) -> Option<Rect> {
        Some(Rect { x: GAP + r.x, y: self.page_tops.get(page)? + r.y, ..r })
    }
}
