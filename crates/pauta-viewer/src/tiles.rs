//! A [`RenderContext`] that draws one page into several horizontal tiles in a single pass. Each
//! tile is a [`RasterContext`] whose coordinates are shifted up by the tile's top; state calls go
//! to every tile, painting calls only to the tiles they can reach.

use pauta_engrave::raster_context::RasterContext;
use pauta_engrave::render_context::{GroupAttributes, RenderContext, TextMetrics};
use slint::{Rgba8Pixel, SharedPixelBuffer};

/// How far a stroke, its line cap or a shadow reaches beyond the path's points, in page px.
const STROKE_MARGIN: f64 = 50.0;
/// How far text reaches above or below its baseline, in page px (titles are the largest).
const TEXT_MARGIN: f64 = 200.0;

struct Target {
    /// Page px, after the zoom.
    top: f64,
    bottom: f64,
    ctx: RasterContext,
}

pub struct TileFan {
    scale: f64,
    targets: Vec<Target>,
    /// The y scale of OSMD's `scale()` calls (its zoom): user coordinates times this are page px.
    zoom: f64,
    /// Lowest and highest y of the current path, user coordinates.
    path: Option<(f64, f64)>,
}

/// Device pixels of `width` x `height` page px at `scale`, as [`RasterContext::new`] sizes its
/// canvas.
pub fn pixel_size(width: f64, height: f64, scale: f64) -> (u32, u32) {
    (((width * scale).ceil() as u32).max(1), ((height * scale).ceil() as u32).max(1))
}

impl TileFan {
    pub fn new(scale: f64) -> TileFan {
        TileFan { scale, targets: Vec::new(), zoom: 1.0, path: None }
    }

    /// Adds a tile of `width_px` x `height_px` device pixels whose top edge is at page y `top`.
    pub fn add_tile(&mut self, top: f64, width_px: u32, height_px: u32) {
        // RasterContext::new rounds size * scale up; half a pixel less gives exactly these sizes
        // whatever the float error of px / scale * scale.
        let ctx =
            RasterContext::new((width_px as f64 - 0.5) / self.scale, (height_px as f64 - 0.5) / self.scale, self.scale);
        debug_assert_eq!((ctx.pixmap().width(), ctx.pixmap().height()), (width_px, height_px));
        self.targets.push(Target { top, bottom: top + height_px as f64 / self.scale, ctx });
    }

    /// The tiles' pixels, in the order they were added.
    pub fn finish(self) -> Vec<SharedPixelBuffer<Rgba8Pixel>> {
        // The canvases start opaque white and are only painted over, so the premultiplied pixels
        // equal the straight ones Slint expects.
        self.targets
            .iter()
            .map(|t| {
                let p = t.ctx.pixmap();
                SharedPixelBuffer::clone_from_slice(p.data(), p.width(), p.height())
            })
            .collect()
    }

    fn all(&mut self, mut f: impl FnMut(&mut RasterContext, f64)) {
        let zoom = self.zoom;
        for t in &mut self.targets {
            f(&mut t.ctx, -t.top / zoom);
        }
    }

    /// Calls `f` on the tiles that something spanning user y `y0..y1` (either order) can touch.
    fn within(&mut self, y0: f64, y1: f64, mut f: impl FnMut(&mut RasterContext, f64)) {
        let zoom = self.zoom;
        let (a, b) = (y0.min(y1) * zoom, y0.max(y1) * zoom);
        for t in &mut self.targets {
            // NaN coordinates fail both tests and are passed on, as the backend would get them.
            if !(b < t.top || a > t.bottom) {
                f(&mut t.ctx, -t.top / zoom);
            }
        }
    }

    fn grow(&mut self, y0: f64, y1: f64) {
        let (a, b) = (y0.min(y1), y0.max(y1));
        self.path = Some(match self.path {
            Some((lo, hi)) => (lo.min(a), hi.max(b)),
            None => (a, b),
        });
    }

    fn paint_path(&mut self, f: impl FnMut(&mut RasterContext, f64)) {
        if let Some((lo, hi)) = self.path {
            self.within(lo - STROKE_MARGIN, hi + STROKE_MARGIN, f);
        }
    }
}

impl RenderContext for TileFan {
    fn set_font(&mut self, family: &str, size: f64, weight: Option<&str>) {
        self.all(|c, _| c.set_font(family, size, weight));
    }
    fn set_font_opt(&mut self, family: Option<&str>, size: f64, weight: Option<&str>) {
        self.all(|c, _| c.set_font_opt(family, size, weight));
    }
    fn set_raw_font(&mut self, font: &str) {
        self.all(|c, _| c.set_raw_font(font));
    }
    fn set_fill_style(&mut self, style: &str) {
        self.all(|c, _| c.set_fill_style(style));
    }
    fn set_background_fill_style(&mut self, style: &str) {
        self.all(|c, _| c.set_background_fill_style(style));
    }
    fn set_stroke_style(&mut self, style: &str) {
        self.all(|c, _| c.set_stroke_style(style));
    }
    fn set_shadow_color(&mut self, color: &str) {
        self.all(|c, _| c.set_shadow_color(color));
    }
    fn set_shadow_blur(&mut self, blur: f64) {
        self.all(|c, _| c.set_shadow_blur(blur));
    }
    fn set_line_width(&mut self, width: f64) {
        self.all(|c, _| c.set_line_width(width));
    }
    fn set_line_cap(&mut self, cap: &str) {
        self.all(|c, _| c.set_line_cap(cap));
    }
    fn set_line_dash(&mut self, dash: &[f64]) {
        self.all(|c, _| c.set_line_dash(dash));
    }

    fn rect(&mut self, x: f64, y: f64, width: f64, height: f64) {
        self.within(y - STROKE_MARGIN, y + height + STROKE_MARGIN, |c, dy| c.rect(x, y + dy, width, height));
    }
    fn fill_rect(&mut self, x: f64, y: f64, width: f64, height: f64) {
        self.within(y - STROKE_MARGIN, y + height + STROKE_MARGIN, |c, dy| c.fill_rect(x, y + dy, width, height));
    }
    fn clear_rect(&mut self, x: f64, y: f64, width: f64, height: f64) {
        self.within(y - STROKE_MARGIN, y + height + STROKE_MARGIN, |c, dy| c.clear_rect(x, y + dy, width, height));
    }

    fn begin_path(&mut self) {
        self.path = None;
        self.all(|c, _| c.begin_path());
    }
    fn move_to(&mut self, x: f64, y: f64) {
        self.grow(y, y);
        self.all(|c, dy| c.move_to(x, y + dy));
    }
    fn line_to(&mut self, x: f64, y: f64) {
        self.grow(y, y);
        self.all(|c, dy| c.line_to(x, y + dy));
    }
    fn bezier_curve_to(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, x: f64, y: f64) {
        // A Bézier curve stays inside the hull of its control points.
        self.grow(y1.min(y2).min(y), y1.max(y2).max(y));
        self.all(|c, dy| c.bezier_curve_to(x1, y1 + dy, x2, y2 + dy, x, y + dy));
    }
    fn quadratic_curve_to(&mut self, x1: f64, y1: f64, x: f64, y: f64) {
        self.grow(y1, y);
        self.all(|c, dy| c.quadratic_curve_to(x1, y1 + dy, x, y + dy));
    }
    fn arc(&mut self, x: f64, y: f64, radius: f64, start_angle: f64, end_angle: f64, anticlockwise: bool) {
        self.grow(y - radius.abs(), y + radius.abs());
        self.all(|c, dy| c.arc(x, y + dy, radius, start_angle, end_angle, anticlockwise));
    }
    fn close_path(&mut self) {
        self.all(|c, _| c.close_path());
    }
    fn fill(&mut self) {
        self.paint_path(|c, _| c.fill());
    }
    fn stroke(&mut self) {
        self.paint_path(|c, _| c.stroke());
    }
    fn stroke_with_attributes(&mut self, class: &str, id: Option<&str>) {
        self.paint_path(|c, _| c.stroke_with_attributes(class, id));
    }

    fn fill_text(&mut self, text: &str, x: f64, y: f64) {
        self.within(y - TEXT_MARGIN, y + TEXT_MARGIN, |c, dy| c.fill_text(text, x, y + dy));
    }
    fn measure_text(&mut self, text: &str) -> TextMetrics {
        self.targets.first_mut().map(|t| t.ctx.measure_text(text)).unwrap_or_default()
    }

    fn save(&mut self) {
        self.all(|c, _| c.save());
    }
    fn restore(&mut self) {
        self.all(|c, _| c.restore());
    }

    fn open_group(&mut self, class: Option<&str>, id: Option<&str>, attrs: Option<GroupAttributes>) {
        self.all(|c, _| c.open_group(class, id, attrs));
    }
    fn close_group(&mut self) {
        self.all(|c, _| c.close_group());
    }

    fn assign_line_width(&mut self, width: f64) {
        self.all(|c, _| c.assign_line_width(width));
    }
    fn assign_stroke_style(&mut self, style: &str) {
        self.all(|c, _| c.assign_stroke_style(style));
    }
    fn assign_line_cap(&mut self, cap: &str) {
        self.all(|c, _| c.assign_line_cap(cap));
    }

    fn scale(&mut self, x: f64, y: f64) {
        self.zoom *= y;
        self.all(|c, _| c.scale(x, y));
    }
    fn resize(&mut self, width: f64, height: f64) {
        self.all(|c, _| c.resize(width, height));
    }
    fn set_attribute(&mut self, name: &str, value: &str) {
        self.all(|c, _| c.set_attribute(name, value));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pixel_size_rounds_up_like_the_raster_context() {
        assert_eq!(pixel_size(1200.0, 424.0, 1.0), (1200, 424));
        assert_eq!(pixel_size(1200.0, 424.0, 2.0), (2400, 848));
        assert_eq!(pixel_size(1200.0, 424.3, 1.25), (1500, 531));
        assert_eq!(pixel_size(0.0, 0.0, 2.0), (1, 1));
        let ctx = RasterContext::new(1200.0, 424.3, 1.25);
        assert_eq!((ctx.pixmap().width(), ctx.pixmap().height()), pixel_size(1200.0, 424.3, 1.25));
    }

    #[test]
    fn tiles_have_the_requested_pixel_sizes() {
        for scale in [1.0, 1.25, 1.5, 2.0, 3.0] {
            let mut fan = TileFan::new(scale);
            fan.add_tile(0.0, 1500, 1024);
            fan.add_tile(1024.0 / scale, 1500, 7);
            let sizes: Vec<_> = fan.finish().iter().map(|b| (b.width(), b.height())).collect();
            assert_eq!(sizes, [(1500, 1024), (1500, 7)], "scale {scale}");
        }
    }

    /// Two tiles drawn in one pass give the page drawn whole, up to anti-aliasing noise.
    #[test]
    fn tiles_join_into_the_whole_page() {
        let draw = |ctx: &mut dyn RenderContext| {
            ctx.set_fill_style("#000");
            ctx.begin_path();
            ctx.move_to(10.0, 20.0);
            ctx.bezier_curve_to(40.0, 0.0, 70.0, 90.0, 90.0, 70.0);
            ctx.line_to(20.0, 75.0);
            ctx.close_path();
            ctx.fill();
            ctx.set_line_width(3.0);
            ctx.begin_path();
            ctx.move_to(5.0, 48.3);
            ctx.line_to(95.0, 52.7);
            ctx.stroke();
            ctx.fill_rect(30.0, 45.0, 10.0, 12.0);
            ctx.set_font("Arial", 12.0, None);
            ctx.fill_text("pauta", 50.0, 54.0);
        };
        let scale = 1.5;
        let (w, h) = pixel_size(100.0, 100.0, scale);
        let mut whole = TileFan::new(scale);
        whole.add_tile(0.0, w, h);
        draw(&mut whole);
        let whole = whole.finish().remove(0);
        let split = 75;
        let mut fan = TileFan::new(scale);
        fan.add_tile(0.0, w, split);
        fan.add_tile(split as f64 / scale, w, h - split);
        draw(&mut fan);
        let tiles = fan.finish();
        let joined: Vec<u8> = tiles.iter().flat_map(|t| t.as_bytes().to_vec()).collect();
        // The tiles round shifted coordinates to f32, the whole page unshifted ones, so a few edge
        // pixels get a sub-sample more or less coverage; nothing else may differ.
        assert_eq!(joined.len(), whole.as_bytes().len());
        let pixels = |b: &[u8]| b.chunks(4).map(|p| p.to_vec()).collect::<Vec<_>>();
        let (joined, whole) = (pixels(&joined), pixels(whole.as_bytes()));
        let inked = whole.iter().filter(|p| p[..3] != [255, 255, 255]).count();
        let differing: Vec<u8> = joined
            .iter()
            .zip(&whole)
            .filter(|(a, b)| a != b)
            .map(|(a, b)| a.iter().zip(b.iter()).map(|(x, y)| x.abs_diff(*y)).max().unwrap())
            .collect();
        assert!(inked > 1000, "{inked}");
        assert!(differing.len() * 20 < inked, "{} of {inked} inked pixels differ", differing.len());
        assert!(differing.iter().all(|&d| d <= 64), "{differing:?}");
    }

    #[test]
    fn painting_skips_tiles_out_of_reach() {
        let mut fan = TileFan::new(1.0);
        fan.add_tile(0.0, 100, 100);
        fan.add_tile(500.0, 100, 100);
        fan.set_fill_style("#000");
        fan.fill_rect(10.0, 10.0, 20.0, 20.0);
        fan.fill_rect(10.0, 550.0, 20.0, 20.0);
        let tiles = fan.finish();
        let black = |b: &SharedPixelBuffer<Rgba8Pixel>, x: usize, y: usize| b.as_slice()[y * 100 + x].r == 0;
        assert!(black(&tiles[0], 20, 20) && !black(&tiles[0], 20, 60));
        assert!(black(&tiles[1], 20, 60) && !black(&tiles[1], 20, 20));
    }
}
