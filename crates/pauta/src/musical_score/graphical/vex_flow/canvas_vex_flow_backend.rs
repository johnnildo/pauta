//! Port of `src/MusicalScore/Graphical/VexFlow/CanvasVexFlowBackend.ts` (OSMD 1.9.7): the
//! canvas kind of [`VexFlowBackend`], and the canvas OSMD's sky/bottom line calculation draws
//! measures into.
//!
//! There is no browser canvas: [`CanvasRasterContext`] has the semantics of VexFlow's
//! `CanvasContext` around a `CanvasRenderingContext2D`: transparent start, `fillRect` fills only,
//! `rect` only adds to the path, `clearRect` clears to transparent, canvas `arc`, `save`/`restore`
//! of the whole state, and JS property writes on the wrapper (`ctx.lineWidth = w`) and
//! `setLineDash` (VexFlow assigns `lineDash`, which a canvas ignores) have no effect. It covers
//! the pixels Chrome 158's software canvas covers (the sky/bottom lines read `alpha > 0`): Blink
//! hands paths, rects and arcs to Skia as described at each method, and fills go through the
//! port of Skia's scan converter in [`crate::skia`]; text is drawn as Skia draws glyph masks
//! ([`skia::text`]) for the glyphs pauta-engrave's `TextMeasurer` lays out.
//!
//! Known differences from Chrome's canvas: `measureText` returns the SVG text box width (the
//! canvas returns the advance width), shadows are not drawn, hairlines and the outlines of wider
//! strokes come from tiny-skia's ports of Skia's hairline and stroker code (an older Skia: curved
//! strokes can differ by a pixel), non-oval arcs are cubics (`SkPathBuilder::arcTo` is not
//! ported), and blended coverage values may differ by a rounding step.

use std::f64::consts::PI;

use pauta_engrave::raster_context::parse_color;
use pauta_engrave::render_context::{CssFont, GroupAttributes, RenderContext, TextMetrics};
use pauta_engrave::text_measurer::TextMeasurer;
use tiny_skia::{FillRule, LineCap, Paint, Path, PathBuilder, PathSegment, Pixmap, Stroke, Transform};

use crate::common::data_objects::{PointF2D, RectangleF2D};
use crate::common::enums::{FontStyles, Fonts};
use crate::musical_score::graphical::engraving_rules::EngravingRules;
use crate::musical_score::graphical::graphical_measure::GraphicalMeasure;
use crate::musical_score::graphical::graphical_music_sheet::GraphicalMusicSheet;
use crate::musical_score::graphical::ix::GraphicalMeasureIx;
use crate::musical_score::graphical::sky_bottom_line_calculator::{CanvasImageData, SkyBottomLineCanvas};
use crate::musical_score::graphical::vex_flow::vex_flow_backend::VexFlowBackend;
use crate::musical_score::graphical::vex_flow::vex_flow_backend::style_for_id;
use crate::musical_score::graphical::vex_flow::vex_flow_converter;
use crate::skia;
use crate::skia::IRect;
use crate::skia::path::FillType;
use crate::skia::scan_aaa_path::{Blitter, anti_fill_path};
use crate::skia::scan_antihair::anti_fill_rect;

/// `clear()`: clear the canvas, then fill it with `PageBackgroundColor` if there is one.
pub fn clear(backend: &mut VexFlowBackend, rules: &EngravingRules) {
    let (width, height) = canvas_size_of(backend);
    let ctx = backend.get_context();
    ctx.clear_rect(0.0, 0.0, width, height);
    if let Some(color) = rules.page_background_color.as_deref() {
        ctx.save();
        ctx.set_fill_style(color);
        ctx.fill_rect(0.0, 0.0, width, height);
        ctx.restore();
    }
}

fn canvas_size_of(backend: &VexFlowBackend) -> (f64, f64) {
    match backend.context().as_any().downcast_ref::<CanvasRasterContext>() {
        Some(c) => (c.width as f64, c.height as f64),
        None => (backend.width, backend.height),
    }
}

/// `translate(x, y)` on the canvas's 2D context.
pub fn translate(backend: &mut VexFlowBackend, x: f64, y: f64) {
    if let Some(c) = backend.context_mut().as_any_mut().downcast_mut::<CanvasRasterContext>() {
        c.translate(x, y);
    }
}

#[allow(clippy::too_many_arguments)]
pub fn render_text(
    backend: &mut VexFlowBackend,
    rules: &EngravingRules,
    font_height: f64,
    font_style: FontStyles,
    font: Option<Fonts>,
    text: &str,
    height_in_pixel: f64,
    screen_position: PointF2D,
    color: Option<&str>,
    font_family: Option<&str>,
) {
    let ctx = backend.get_context();
    ctx.save();
    // `font` defaults to Fonts.TimesNewRoman when undefined
    let font = font.unwrap_or(Fonts::TimesNewRoman);
    ctx.set_raw_font(&vex_flow_converter::font(font_height, font_style, font, rules, font_family));
    // assigning `undefined` to fillStyle/strokeStyle is ignored by the canvas
    if let Some(color) = color {
        ctx.set_fill_style(color);
        ctx.set_stroke_style(color);
    }
    ctx.fill_text(text, screen_position.x, screen_position.y + height_in_pixel);
    ctx.restore();
}

pub fn render_rectangle(
    backend: &mut VexFlowBackend,
    rectangle: RectangleF2D,
    style_id: i32,
    color_hex: Option<&str>,
    alpha: f64,
) {
    let ctx = backend.get_context();
    // OSMD saves and restores fillStyle and globalAlpha by hand
    ctx.save();
    match color_hex.filter(|c| !c.is_empty()) {
        Some(c) => ctx.set_fill_style(c),
        None => {
            if let Some(style) = style_for_id(style_id) {
                ctx.set_fill_style(style);
            }
        }
    }
    ctx.set_attribute("globalAlpha", &alpha.to_string());
    ctx.fill_rect(rectangle.x, rectangle.y, rectangle.width, rectangle.height);
    ctx.restore();
}

pub fn render_line(backend: &mut VexFlowBackend, start: PointF2D, stop: PointF2D, color: &str) {
    let ctx = backend.get_context();
    ctx.save();
    ctx.set_stroke_style(color);
    ctx.begin_path();
    ctx.move_to(start.x, start.y);
    ctx.line_to(stop.x, stop.y);
    ctx.stroke();
    ctx.restore();
}

pub fn render_curve(backend: &mut VexFlowBackend, points: &[PointF2D]) {
    let ctx = backend.get_context();
    ctx.begin_path();
    ctx.move_to(points[0].x, points[0].y);
    ctx.bezier_curve_to(points[1].x, points[1].y, points[2].x, points[2].y, points[3].x, points[3].y);
    ctx.line_to(points[7].x, points[7].y);
    ctx.bezier_curve_to(points[6].x, points[6].y, points[5].x, points[5].y, points[4].x, points[4].y);
    ctx.line_to(points[0].x, points[0].y);
    ctx.close_path();
    ctx.fill();
}

pub fn render_path(backend: &mut VexFlowBackend, points: &[PointF2D], fill: bool) {
    let ctx = backend.get_context();
    ctx.begin_path();
    for (i, point) in points.iter().enumerate() {
        if i == 0 {
            ctx.move_to(point.x, point.y);
        } else {
            ctx.line_to(point.x, point.y);
        }
    }
    ctx.close_path();
    if fill {
        ctx.fill();
    } else {
        ctx.stroke();
    }
}

#[derive(Clone, Copy, Debug)]
enum Seg {
    Move(f64, f64),
    Line(f64, f64),
    Quad(f64, f64, f64, f64),
    Cubic(f64, f64, f64, f64, f64, f64),
    Close,
}

#[derive(Clone, Debug)]
struct CanvasState {
    fill: String,
    stroke: String,
    line_width: f64,
    line_cap: LineCap,
    font: CssFont,
    global_alpha: f64,
    transform: Transform,
}

/// A `<canvas>` with its 2D context, behind VexFlow's `CanvasContext`.
pub struct CanvasRasterContext {
    /// `canvas.width` / `canvas.height` (whole pixels).
    pub width: usize,
    pub height: usize,
    pixmap: Option<Pixmap>,
    state: CanvasState,
    stack: Vec<CanvasState>,
    path: Vec<Seg>,
    /// Blink's arc paint op: an arc on an empty path that nothing has extended.
    arc: Option<ArcOp>,
    measurer: &'static TextMeasurer,
}

/// `CanvasPath::ArcBuilder` (radians as floats); `segs` is the path length it stands for.
#[derive(Clone, Copy, Debug)]
struct ArcOp {
    x: f32,
    y: f32,
    radius: f32,
    sweep: f32,
    closed: bool,
    segs: usize,
}

impl ArcOp {
    /// `DrawArcImpl` + `SkDevice::drawArc` of a fill: a full turn is an oval
    /// (`SkPathPriv::CreateDrawArcPath`, `drawOval`); `None` for other arcs, which go through
    /// `SkPathBuilder::arcTo` (not ported: they fall back to the cubic arc of the path).
    fn fill_path(&self) -> Option<skia::path::PathBuilder> {
        let rad_to_deg = |r: f32| {
            let d = r * 180.0 / std::f32::consts::PI;
            if d.is_finite() { d } else { 0.0 }
        };
        let sweep = rad_to_deg(self.sweep).abs();
        let full = if self.closed { (sweep - 360.0).abs() <= 1.0 / 4096.0 } else { sweep >= 360.0 };
        if !full {
            return None;
        }
        let (x, y, r) = (self.x, self.y, self.radius);
        let mut pb = skia::path::PathBuilder::new();
        pb.add_oval(skia::Rect { left: x - r, top: y - r, right: x + r, bottom: y + r });
        Some(pb)
    }
}

impl CanvasRasterContext {
    /// A transparent canvas; a fractional size is truncated as `canvas.width = w` does.
    pub fn new(width: f64, height: f64) -> CanvasRasterContext {
        let (width, height) = (to_canvas_dimension(width), to_canvas_dimension(height));
        CanvasRasterContext {
            width,
            height,
            pixmap: Pixmap::new(width as u32, height as u32),
            state: CanvasState {
                fill: "#000000".into(),
                stroke: "#000000".into(),
                line_width: 1.0,
                line_cap: LineCap::Butt,
                font: CssFont {
                    family: "sans-serif".into(),
                    size: "10px".into(),
                    weight: "normal".into(),
                    style: "normal".into(),
                },
                global_alpha: 1.0,
                transform: Transform::identity(),
            },
            stack: Vec::new(),
            path: Vec::new(),
            arc: None,
            measurer: TextMeasurer::shared(),
        }
    }

    pub fn pixmap(&self) -> Option<&Pixmap> {
        self.pixmap.as_ref()
    }

    /// `getImageData(0, 0, width, height)` (alpha is the same premultiplied or not).
    pub fn image_data(&self) -> CanvasImageData {
        let mut image = CanvasImageData::new(self.width, self.height);
        if let Some(p) = &self.pixmap {
            image.data.copy_from_slice(p.data());
        }
        image
    }

    pub fn translate(&mut self, x: f64, y: f64) {
        self.state.transform = self.state.transform.pre_translate(x as f32, y as f32);
    }

    fn paint(&self, color: &str) -> Option<Paint<'static>> {
        let mut c = parse_color(color)?;
        c.apply_opacity(self.state.global_alpha as f32);
        let mut paint = Paint::default();
        paint.set_color(c);
        paint.anti_alias = true;
        Some(paint)
    }

    fn build_path(&self) -> Option<Path> {
        let mut pb = PathBuilder::new();
        for &seg in &self.path {
            match seg {
                Seg::Move(x, y) => pb.move_to(x as f32, y as f32),
                Seg::Line(x, y) => pb.line_to(x as f32, y as f32),
                Seg::Quad(x1, y1, x, y) => pb.quad_to(x1 as f32, y1 as f32, x as f32, y as f32),
                Seg::Cubic(x1, y1, x2, y2, x, y) => {
                    pb.cubic_to(x1 as f32, y1 as f32, x2 as f32, y2 as f32, x as f32, y as f32)
                }
                Seg::Close => pb.close(),
            }
        }
        pb.finish()
    }

    /// The current path as Blink hands it to Skia.
    fn sk_path(&self) -> skia::path::PathBuilder {
        let mut pb = skia::path::PathBuilder::new();
        let p = |x: f64, y: f64| skia::Point::new(x as f32, y as f32);
        for &seg in &self.path {
            match seg {
                Seg::Move(x, y) => pb.move_to(p(x, y)),
                Seg::Line(x, y) => pb.line_to(p(x, y)),
                Seg::Quad(x1, y1, x, y) => pb.quad_to(p(x1, y1), p(x, y)),
                Seg::Cubic(x1, y1, x2, y2, x, y) => pb.cubic_to(p(x1, y1), p(x2, y2), p(x, y)),
                Seg::Close => pb.close(),
            }
        }
        pb
    }

    /// `SkDraw::drawPath` of a filled user-space path: Skia's analytic anti-aliasing.
    fn fill_sk_path(&mut self, path: &skia::path::PathBuilder, color: &str) {
        if path.is_empty() {
            return;
        }
        let Some(color) = self.premultiplied(color) else { return };
        let t = self.state.transform;
        let device = path.transformed(t.sx, t.sy, t.tx, t.ty, FillType::Winding);
        // SkCanvas::onDrawPath draws nothing when the bounds are empty both ways
        let b = device.bounds;
        if b.right - b.left <= 0.0 && b.bottom - b.top <= 0.0 {
            return;
        }
        let (width, height) = (self.width as i32, self.height as i32);
        if let Some(p) = self.pixmap.as_mut() {
            let clip = IRect { left: 0, top: 0, right: width, bottom: height };
            let mut blitter = PixmapBlitter { data: p.data_mut(), width, height, color };
            anti_fill_path(&device, &clip, &mut blitter);
        }
    }

    /// The paint color, premultiplied, with `globalAlpha`.
    fn premultiplied(&self, color: &str) -> Option<[u8; 4]> {
        let mut c = parse_color(color)?;
        c.apply_opacity(self.state.global_alpha as f32);
        let c = c.premultiply().to_color_u8();
        Some([c.red(), c.green(), c.blue(), c.alpha()])
    }

    /// Blink's rect arguments (`ValidateRectForCanvas`, `AdjustRectForCanvas`, floats) mapped to
    /// device space (`SkMatrix::mapRect` of a scale+translate matrix), sorted.
    fn device_rect(&self, x: f64, y: f64, width: f64, height: f64) -> Option<(f32, f32, f32, f32)> {
        if ![x, y, width, height].iter().all(|v| v.is_finite()) || (width == 0.0 && height == 0.0) {
            return None;
        }
        let (mut x, mut y, mut width, mut height) = (x, y, width, height);
        if width < 0.0 {
            width = -width;
            x -= width;
        }
        if height < 0.0 {
            height = -height;
            y -= height;
        }
        let (x, y, width, height) = (x as f32, y as f32, width as f32, height as f32);
        let t = self.state.transform;
        let (l, r) = (x * t.sx + t.tx, (x + width) * t.sx + t.tx);
        let (tp, b) = (y * t.sy + t.ty, (y + height) * t.sy + t.ty);
        Some((l.min(r), tp.min(b), l.max(r), tp.max(b)))
    }

    /// The arc as cubics on the path.
    fn arc_path(&mut self, x: f64, y: f64, radius: f64, start_angle: f64, end_angle: f64, anticlockwise: bool) {
        let tau = 2.0 * PI;
        let sweep = if !anticlockwise {
            if end_angle - start_angle >= tau { tau } else { (end_angle - start_angle).rem_euclid(tau) }
        } else if start_angle - end_angle >= tau {
            -tau
        } else {
            -(start_angle - end_angle).rem_euclid(tau)
        };
        let (sx, sy) = (x + radius * start_angle.cos(), y + radius * start_angle.sin());
        if self.current_point().is_some() {
            self.path.push(Seg::Line(sx, sy));
        } else {
            self.path.push(Seg::Move(sx, sy));
        }
        let n = (sweep.abs() / (PI / 2.0)).ceil().max(1.0);
        let step = sweep / n;
        let k = 4.0 / 3.0 * (step / 4.0).tan();
        let mut a = start_angle;
        for _ in 0..n as usize {
            let b = a + step;
            let (ca, sa, cb, sb) = (a.cos(), a.sin(), b.cos(), b.sin());
            let p0 = (x + radius * ca, y + radius * sa);
            let p3 = (x + radius * cb, y + radius * sb);
            let p1 = (p0.0 - k * radius * sa, p0.1 + k * radius * ca);
            let p2 = (p3.0 + k * radius * sb, p3.1 - k * radius * cb);
            self.path.push(Seg::Cubic(p1.0, p1.1, p2.0, p2.1, p3.0, p3.1));
            a = b;
        }
    }

    /// After `closePath` the current point is the start of the closed subpath.
    fn current_point(&self) -> Option<(f64, f64)> {
        match self.path.last()? {
            Seg::Move(x, y) | Seg::Line(x, y) | Seg::Quad(_, _, x, y) | Seg::Cubic(_, _, _, _, x, y) => Some((*x, *y)),
            Seg::Close => self.path.iter().rev().find_map(|s| match s {
                Seg::Move(x, y) => Some((*x, *y)),
                _ => None,
            }),
        }
    }

    /// `fillText`: Blink draws the shaped glyphs as a text blob at the float origin; Skia draws
    /// each glyph's mask ([`skia::text`]). Synthetic bold and italic glyphs, and transforms other
    /// than a uniform scale with translation, are filled as outlines instead (not ported).
    fn draw_text(&mut self, text: &str, x: f64, y: f64) {
        let Some(paint) = self.paint(&self.state.fill.clone()) else { return };
        let Some(color) = self.premultiplied(&self.state.fill.clone()) else { return };
        let transform = self.state.transform;
        let glyphs = self.measurer.canvas_layout(text, &self.state.font);
        let t = transform;
        let masks = t.kx == 0.0 && t.ky == 0.0 && t.sx == t.sy && t.sx > 0.0;
        // positionMatrix = CTM pre-translated to the blob origin
        let (ox, oy) = (x as f32, y as f32);
        let (tx, ty) =
            if t.sx == 1.0 && t.sy == 1.0 { (t.tx + ox, t.ty + oy) } else { (t.tx + t.sx * ox, t.ty + t.sy * oy) };
        let (width, height) = (self.width as i32, self.height as i32);
        let Some(pixmap) = self.pixmap.as_mut() else { return };
        for g in glyphs {
            if masks && !g.synthetic_bold && !g.synthetic_italic {
                let (ix, iy, sub_x) = skia::text::glyph_origin(g.x as f32, g.y as f32, t.sx, t.sy, tx, ty);
                let size = if t.sy == 1.0 { g.size } else { g.size * t.sy };
                let Some(mask) = skia::text::glyph_mask(g.font_data, g.face_index, g.glyph_id.0, size, sub_x) else {
                    continue;
                };
                let mut blitter = PixmapBlitter { data: pixmap.data_mut(), width, height, color };
                for j in 0..mask.height {
                    for i in 0..mask.width {
                        let v = mask.coverage[(j * mask.width + i) as usize];
                        blitter.blit(ix + mask.left + i, iy + mask.top + j, v);
                    }
                }
                continue;
            }
            let mut builder = GlyphPath {
                pb: PathBuilder::new(),
                ox: x + g.x,
                oy: y + g.y,
                scale: g.scale,
                italic: g.synthetic_italic,
            };
            if g.face.outline_glyph(g.glyph_id, &mut builder).is_none() {
                continue;
            }
            let Some(path) = builder.pb.finish() else { continue };
            pixmap.fill_path(&path, &paint, FillRule::Winding, transform, None);
            if g.synthetic_bold {
                let em = g.scale * f64::from(g.face.units_per_em());
                let stroke = Stroke { width: (em / 24.0) as f32, ..Stroke::default() };
                pixmap.stroke_path(&path, &paint, &stroke, transform, None);
            }
        }
    }
}

/// Skia's raster blitter for a solid color: source-over of the color scaled by the coverage.
struct PixmapBlitter<'a> {
    data: &'a mut [u8],
    width: i32,
    height: i32,
    color: [u8; 4],
}

fn div255(v: u32) -> u32 {
    (v + 128 + ((v + 128) >> 8)) >> 8
}

impl skia::scan_aaa_path::Blitter for PixmapBlitter<'_> {
    fn blit(&mut self, x: i32, y: i32, alpha: u8) {
        if alpha == 0 || x < 0 || y < 0 || x >= self.width || y >= self.height {
            return;
        }
        let i = ((y * self.width + x) * 4) as usize;
        let coverage = u32::from(alpha);
        let src_alpha = div255(u32::from(self.color[3]) * coverage);
        for c in 0..4 {
            let s = div255(u32::from(self.color[c]) * coverage);
            let d = u32::from(self.data[i + c]);
            self.data[i + c] = (s + div255(d * (255 - src_alpha))) as u8;
        }
    }
}

/// `DrawTreatAAStrokeAsHairline`: a stroke at most one pixel wide in device space.
fn treat_as_hairline(width: f64, t: &Transform) -> bool {
    let fast_len = |x: f32, y: f32| {
        let (mut x, mut y) = (x.abs(), y.abs());
        if x < y {
            std::mem::swap(&mut x, &mut y);
        }
        x + y / 2.0
    };
    let w = width as f32;
    width == 0.0 || (fast_len(w * t.sx, w * t.ky) <= 1.0 && fast_len(w * t.kx, w * t.sy) <= 1.0)
}

/// `CanonicalizeAngle` + `AdjustEndAngle` (Blink, in floats): the start in [0, 2pi) and the end.
fn canonical_arc_angles(start: f32, end: f32, anticlockwise: bool) -> (f32, f32) {
    use std::f32::consts::TAU;
    let mut new_start = start % TAU;
    if new_start < 0.0 {
        new_start += TAU;
        if new_start >= TAU {
            new_start -= TAU;
        }
    }
    let end = end + (new_start - start);
    let start = new_start;
    let end = if !anticlockwise && end - start >= TAU {
        start + TAU
    } else if anticlockwise && start - end >= TAU {
        start - TAU
    } else if !anticlockwise && start > end {
        start + (TAU - (start - end) % TAU)
    } else if anticlockwise && start < end {
        start - (TAU - (end - start) % TAU)
    } else {
        end
    };
    (start, end)
}

/// `canvas.width = v`: WebIDL `unsigned long` (truncated, modulo 2^32; NaN is 0).
fn to_canvas_dimension(v: f64) -> usize {
    if !v.is_finite() { 0 } else { (v.trunc().rem_euclid(4294967296.0)) as usize }
}

/// A CSS font shorthand as a canvas parses it (`[style] [weight] size family`); `None` if it
/// is not a valid font (the canvas then keeps its font).
fn parse_canvas_font(font: &str) -> Option<CssFont> {
    let mut style = "normal".to_string();
    let mut weight = "normal".to_string();
    let tokens: Vec<&str> = font.split_whitespace().collect();
    for (i, token) in tokens.iter().enumerate() {
        let lower = token.to_ascii_lowercase();
        if lower.ends_with("px") || lower.ends_with("pt") || lower.ends_with("em") {
            let number = &lower[..lower.len() - 2];
            if !number.parse::<f64>().is_ok_and(f64::is_finite) {
                return None;
            }
            let family = tokens[i + 1..].join(" ");
            if family.is_empty() {
                return None;
            }
            let family = family.trim_matches(|c| c == '\'' || c == '"').to_string();
            return Some(CssFont { family, size: token.to_string(), weight, style });
        }
        match lower.as_str() {
            "italic" | "oblique" => style = "italic".into(),
            "bold" | "bolder" | "lighter" => weight = lower.clone(),
            "normal" | "small-caps" => {}
            _ if lower.parse::<f64>().is_ok() => weight = lower.clone(),
            _ => return None,
        }
    }
    None
}

/// Canvas `measureText`: VexFlow reads `width`; a canvas `TextMetrics` has no `height`
/// (undefined, so NaN).
fn canvas_metrics(width: f64) -> TextMetrics {
    TextMetrics { x: 0.0, y: 0.0, width, height: f64::NAN }
}

impl RenderContext for CanvasRasterContext {
    fn set_font(&mut self, family: &str, size: f64, weight: Option<&str>) {
        let font = format!("{} {}pt {}", weight.unwrap_or(""), pauta_number(size), family);
        self.set_raw_font(&font);
    }
    fn set_raw_font(&mut self, font: &str) {
        if let Some(f) = parse_canvas_font(font) {
            self.state.font = f;
        }
    }
    fn set_fill_style(&mut self, style: &str) {
        if parse_color(style).is_some() {
            self.state.fill = style.to_string();
        }
    }
    fn set_background_fill_style(&mut self, _style: &str) {}
    fn set_stroke_style(&mut self, style: &str) {
        if parse_color(style).is_some() {
            self.state.stroke = style.to_string();
        }
    }
    fn set_shadow_color(&mut self, _color: &str) {}
    fn set_shadow_blur(&mut self, _blur: f64) {}
    fn set_line_width(&mut self, width: f64) {
        // the canvas ignores non-positive and non-finite widths
        if width.is_finite() && width > 0.0 {
            self.state.line_width = width;
        }
    }
    fn set_line_cap(&mut self, cap: &str) {
        match cap {
            "butt" => self.state.line_cap = LineCap::Butt,
            "round" => self.state.line_cap = LineCap::Round,
            "square" => self.state.line_cap = LineCap::Square,
            _ => {}
        }
    }
    fn set_line_dash(&mut self, _dash: &[f64]) {}

    fn rect(&mut self, x: f64, y: f64, width: f64, height: f64) {
        self.path.push(Seg::Move(x, y));
        self.path.push(Seg::Line(x + width, y));
        self.path.push(Seg::Line(x + width, y + height));
        self.path.push(Seg::Line(x, y + height));
        self.path.push(Seg::Close);
        self.path.push(Seg::Move(x, y));
    }
    /// `drawRect` with the device rect: `SkScan::AntiFillRect`.
    fn fill_rect(&mut self, x: f64, y: f64, width: f64, height: f64) {
        let Some((left, top, right, bottom)) = self.device_rect(x, y, width, height) else { return };
        let Some(color) = self.premultiplied(&self.state.fill.clone()) else { return };
        let (width, height) = (self.width as i32, self.height as i32);
        if let Some(p) = self.pixmap.as_mut() {
            let clip = IRect { left: 0, top: 0, right: width, bottom: height };
            let mut blitter = PixmapBlitter { data: p.data_mut(), width, height, color };
            anti_fill_rect(&skia::Rect { left, top, right, bottom }, &clip, &mut blitter);
        }
    }

    /// `drawRect` with the `kClear` blend mode and no anti-aliasing: `SkScan::FillRect` clears the
    /// pixels of the rounded device rect.
    fn clear_rect(&mut self, x: f64, y: f64, width: f64, height: f64) {
        let Some((l, t, r, b)) = self.device_rect(x, y, width, height) else { return };
        let round = |v: f32| (f64::from(v) + 0.5).floor() as i32;
        let (l, t) = (round(l).max(0), round(t).max(0));
        let (r, b) = (round(r).min(self.width as i32), round(b).min(self.height as i32));
        let width = self.width;
        if let Some(p) = self.pixmap.as_mut() {
            let data = p.data_mut();
            for y in t..b {
                for x in l..r {
                    let i = (y as usize * width + x as usize) * 4;
                    data[i..i + 4].fill(0);
                }
            }
        }
    }

    fn begin_path(&mut self) {
        self.path.clear();
        self.arc = None;
    }
    fn move_to(&mut self, x: f64, y: f64) {
        self.path.push(Seg::Move(x, y));
    }
    fn line_to(&mut self, x: f64, y: f64) {
        // Blink: a line on an empty path starts a subpath at the point and still adds the line
        if self.current_point().is_none() {
            self.path.push(Seg::Move(x, y));
        }
        self.path.push(Seg::Line(x, y));
    }
    fn bezier_curve_to(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, x: f64, y: f64) {
        if self.current_point().is_none() {
            self.path.push(Seg::Move(x1, y1));
        }
        self.path.push(Seg::Cubic(x1, y1, x2, y2, x, y));
    }
    fn quadratic_curve_to(&mut self, x1: f64, y1: f64, x: f64, y: f64) {
        if self.current_point().is_none() {
            self.path.push(Seg::Move(x1, y1));
        }
        self.path.push(Seg::Quad(x1, y1, x, y));
    }
    fn arc(&mut self, x: f64, y: f64, radius: f64, start_angle: f64, end_angle: f64, anticlockwise: bool) {
        let was_empty = self.path.is_empty();
        self.arc_path(x, y, radius, start_angle, end_angle, anticlockwise);
        let (xf, yf, rf, s, e) = (x as f32, y as f32, radius as f32, start_angle as f32, end_angle as f32);
        if was_empty && rf >= 1.0 && s != e && [xf, yf, rf, s, e].iter().all(|v| v.is_finite()) {
            let (s, e) = canonical_arc_angles(s, e, anticlockwise);
            let segs = self.path.len();
            self.arc = Some(ArcOp { x: xf, y: yf, radius: rf, sweep: e - s, closed: false, segs });
        }
    }
    fn close_path(&mut self) {
        self.path.push(Seg::Close);
        let len = self.path.len();
        if let Some(arc) = self.arc.as_mut().filter(|a| a.segs + 1 == len) {
            arc.closed = true;
            arc.segs += 1;
        }
    }
    fn fill(&mut self) {
        let fill = self.state.fill.clone();
        if let Some(path) = self.arc.filter(|a| a.segs == self.path.len()).and_then(|a| a.fill_path()) {
            self.fill_sk_path(&path, &fill);
            return;
        }
        let path = self.sk_path();
        self.fill_sk_path(&path, &fill);
    }
    /// A hairline (at most one device pixel wide) with tiny-skia's port of Skia's hairlines;
    /// a wider stroke as tiny-skia's port of `SkStroke` filled by Skia's scan converter.
    fn stroke(&mut self) {
        let Some(path) = self.build_path() else { return };
        // Blink prunes a stroke whose points all coincide
        let b = path.bounds();
        if b.width() == 0.0 && b.height() == 0.0 {
            return;
        }
        let stroke_color = self.state.stroke.clone();
        // the canvas's default miter limit is 10
        let stroke = Stroke {
            width: self.state.line_width as f32,
            line_cap: self.state.line_cap,
            miter_limit: 10.0,
            ..Stroke::default()
        };
        let transform = self.state.transform;
        if treat_as_hairline(self.state.line_width, &transform) {
            let Some(paint) = self.paint(&stroke_color) else { return };
            if let Some(p) = self.pixmap.as_mut() {
                p.stroke_path(&path, &paint, &stroke, transform, None);
            }
            return;
        }
        let res_scale = tiny_skia::PathStroker::compute_resolution_scale(&transform);
        let Some(outline) = path.stroke(&stroke, res_scale) else { return };
        let mut pb = skia::path::PathBuilder::new();
        for seg in outline.segments() {
            let p = |pt: tiny_skia::Point| skia::Point::new(pt.x, pt.y);
            match seg {
                PathSegment::MoveTo(a) => pb.move_to(p(a)),
                PathSegment::LineTo(a) => pb.line_to(p(a)),
                PathSegment::QuadTo(a, b) => pb.quad_to(p(a), p(b)),
                PathSegment::CubicTo(a, b, c) => pb.cubic_to(p(a), p(b), p(c)),
                PathSegment::Close => pb.close(),
            }
        }
        self.fill_sk_path(&pb, &stroke_color);
    }
    fn stroke_with_attributes(&mut self, _class: &str, _id: Option<&str>) {
        self.stroke();
    }

    fn fill_text(&mut self, text: &str, x: f64, y: f64) {
        self.draw_text(text, x, y);
    }
    fn measure_text(&mut self, text: &str) -> TextMetrics {
        canvas_metrics(self.measurer.advance_width(text, &self.state.font))
    }

    fn save(&mut self) {
        self.stack.push(self.state.clone());
    }
    fn restore(&mut self) {
        if let Some(s) = self.stack.pop() {
            self.state = s;
        }
    }

    fn open_group(&mut self, _class: Option<&str>, _id: Option<&str>, _attrs: Option<GroupAttributes>) {}
    fn close_group(&mut self) {}

    fn assign_line_width(&mut self, _width: f64) {}
    fn assign_stroke_style(&mut self, _style: &str) {}
    fn assign_line_cap(&mut self, _cap: &str) {}

    fn scale(&mut self, x: f64, y: f64) {
        self.state.transform = self.state.transform.pre_scale(x as f32, y as f32);
    }
    /// `CanvasRenderingContext2D` has no `resize`: VexFlow's call throws for a canvas; OSMD's
    /// `Renderer.resize` sets the canvas size instead, which clears it and resets the state.
    fn resize(&mut self, width: f64, height: f64) {
        *self = CanvasRasterContext::new(width, height);
    }
    fn set_attribute(&mut self, name: &str, value: &str) {
        if name == "globalAlpha"
            && let Ok(a) = value.parse::<f64>()
            && (0.0..=1.0).contains(&a)
        {
            self.state.global_alpha = a;
        }
    }
}

fn pauta_number(v: f64) -> String {
    crate::common::js::js_number_to_string(v)
}

/// Font-unit outlines (y up) to user space at the glyph's origin (as pauta-engrave's raster
/// backend draws text).
struct GlyphPath {
    pb: PathBuilder,
    ox: f64,
    oy: f64,
    scale: f64,
    italic: bool,
}

impl GlyphPath {
    fn map(&self, x: f32, y: f32) -> (f32, f32) {
        let (x, y) = (f64::from(x), f64::from(y));
        let x = if self.italic { x + y / 4.0 } else { x };
        ((self.ox + x * self.scale) as f32, (self.oy - y * self.scale) as f32)
    }
}

impl ttf_parser::OutlineBuilder for GlyphPath {
    fn move_to(&mut self, x: f32, y: f32) {
        let (x, y) = self.map(x, y);
        self.pb.move_to(x, y);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        let (x, y) = self.map(x, y);
        self.pb.line_to(x, y);
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let (x1, y1) = self.map(x1, y1);
        let (x, y) = self.map(x, y);
        self.pb.quad_to(x1, y1, x, y);
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let (x1, y1) = self.map(x1, y1);
        let (x2, y2) = self.map(x2, y2);
        let (x, y) = self.map(x, y);
        self.pb.cubic_to(x1, y1, x2, y2, x, y);
    }
    fn close(&mut self) {
        self.pb.close();
    }
}

/// The `CanvasVexFlowBackend` the sky/bottom line calculation draws measures into
/// (`new CanvasVexFlowBackend(rules)` + `initializeHeadless`).
pub struct SkyBottomLineCanvasBackend {
    ctx: CanvasRasterContext,
    page_background_color: Option<String>,
}

impl SkyBottomLineCanvasBackend {
    pub fn new(rules: &EngravingRules) -> SkyBottomLineCanvasBackend {
        SkyBottomLineCanvasBackend {
            ctx: CanvasRasterContext::new(300.0, 300.0),
            page_background_color: rules.page_background_color.clone(),
        }
    }

    pub fn context(&self) -> &CanvasRasterContext {
        &self.ctx
    }
}

impl SkyBottomLineCanvas for SkyBottomLineCanvasBackend {
    fn stave_width(&self, g: &GraphicalMusicSheet, measure: GraphicalMeasureIx) -> f64 {
        g.vf[GraphicalMeasure::get_vf_stave(g, measure)].get_width()
    }

    fn initialize_headless(&mut self, width: f64, height: f64) {
        self.ctx = CanvasRasterContext::new(width, height);
    }

    fn canvas_size(&self) -> (usize, usize) {
        (self.ctx.width, self.ctx.height)
    }

    /// `CanvasVexFlowBackend.clear()`.
    fn clear(&mut self) {
        let (w, h) = (self.ctx.width as f64, self.ctx.height as f64);
        self.ctx.clear_rect(0.0, 0.0, w, h);
        if let Some(color) = self.page_background_color.clone() {
            self.ctx.save();
            self.ctx.set_fill_style(&color);
            self.ctx.fill_rect(0.0, 0.0, w, h);
            self.ctx.restore();
        }
    }

    fn prepare_measure(
        &mut self,
        g: &mut GraphicalMusicSheet,
        measure: GraphicalMeasureIx,
        set_x_to_zero: bool,
        format_width: f64,
    ) {
        let stave = GraphicalMeasure::get_vf_stave(g, measure);
        if set_x_to_zero {
            g.vf[stave].set_x(0.0);
        }
        let y = g.vf[stave].y;
        g.vf[stave].set_y(y + 100.0);
        let old_measure_width = g.vf[stave].get_width();
        g.vf[stave].set_width(format_width);
        GraphicalMeasure::format(g, measure);
        g.vf[stave].set_width(old_measure_width);
    }

    fn translate(&mut self, dx: f64, dy: f64) {
        self.ctx.translate(dx, dy);
    }

    fn draw_measure(&mut self, g: &mut GraphicalMusicSheet, measure: GraphicalMeasureIx) -> Result<(), String> {
        GraphicalMeasure::draw(g, measure, &mut self.ctx)
    }

    fn image_data(&self) -> CanvasImageData {
        self.ctx.image_data()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn alpha(c: &CanvasRasterContext, x: usize, y: usize) -> u8 {
        c.image_data().data[(y * c.width + x) * 4 + 3]
    }

    #[test]
    fn canvas_semantics() {
        let mut c = CanvasRasterContext::new(20.7, 10.0);
        assert_eq!((c.width, c.height), (20, 10));
        assert_eq!(alpha(&c, 0, 0), 0, "transparent at first");
        // fillRect fills exactly, without the SVG stroke
        c.fill_rect(2.0, 2.0, 4.0, 1.0);
        assert_eq!(alpha(&c, 3, 2), 255);
        assert_eq!(alpha(&c, 3, 1), 0);
        assert_eq!(alpha(&c, 3, 3), 0);
        // rect only adds to the path
        c.rect(10.0, 5.0, 2.0, 2.0);
        assert_eq!(alpha(&c, 11, 6), 0);
        c.fill();
        assert_eq!(alpha(&c, 11, 6), 255);
        c.clear_rect(0.0, 0.0, 20.0, 10.0);
        assert_eq!(alpha(&c, 3, 2), 0);
        // the wrapper's property writes and line dashes do nothing
        c.assign_line_width(5.0);
        c.set_line_dash(&[1.0, 1.0]);
        c.begin_path();
        c.move_to(0.0, 8.5);
        c.line_to(20.0, 8.5);
        c.stroke();
        assert_eq!(alpha(&c, 5, 8), 255);
        assert_eq!(alpha(&c, 5, 7), 0);
        assert_eq!(alpha(&c, 5, 9), 0);
    }

    #[test]
    fn save_restore_and_translate() {
        let mut c = CanvasRasterContext::new(10.0, 10.0);
        c.save();
        c.set_fill_style("#ff0000");
        c.translate(5.0, 0.0);
        c.fill_rect(0.0, 0.0, 1.0, 1.0);
        c.restore();
        c.fill_rect(0.0, 0.0, 1.0, 1.0);
        let d = c.image_data().data;
        assert_eq!(&d[0..4], &[0, 0, 0, 255]);
        assert_eq!(&d[20..24], &[255, 0, 0, 255]);
    }

    #[test]
    fn canvas_fonts() {
        let f = parse_canvas_font("italic bold 12pt 'Times New Roman'").unwrap();
        assert_eq!((f.style.as_str(), f.weight.as_str(), f.size.as_str()), ("italic", "bold", "12pt"));
        assert_eq!(f.family, "Times New Roman");
        assert!(parse_canvas_font("NaNpt Arial").is_none());
        let mut c = CanvasRasterContext::new(60.0, 30.0);
        c.set_font("Arial", 12.0, Some("bold"));
        assert_eq!(c.state.font.size, "12pt");
        c.fill_text("Hi", 5.0, 20.0);
        assert!(c.image_data().data.chunks(4).any(|p| p[3] > 0), "text is drawn");
    }

    /// Alpha of small drawings in headless Chrome 158 (`--disable-gpu`), for the pixels
    /// Chrome's canvas covers.
    #[rustfmt::skip]
    const CHROME: &[(&str, usize, usize, &[u8])] = &[
        ("triangle", 12, 12, &[
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            0, 33, 15, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            0, 128, 255, 230, 188, 147, 106, 64, 23, 0, 0, 0,
            0, 49, 255, 255, 255, 255, 255, 255, 255, 238, 65, 0,
            0, 1, 228, 255, 255, 255, 255, 255, 255, 160, 0, 0,
            0, 0, 160, 255, 255, 255, 255, 255, 205, 10, 0, 0,
            0, 0, 88, 255, 255, 255, 255, 233, 30, 0, 0, 0,
            0, 0, 15, 254, 255, 255, 253, 62, 0, 0, 0, 0,
            0, 0, 0, 200, 255, 255, 120, 0, 0, 0, 0, 0,
            0, 0, 0, 120, 255, 165, 0, 0, 0, 0, 0, 0,
            0, 0, 0, 48, 215, 10, 0, 0, 0, 0, 0, 0,
            0, 0, 0, 1, 39, 0, 0, 0, 0, 0, 0, 0,
        ]),
        ("star", 16, 16, &[
            0, 0, 0, 0, 0, 0, 0, 8, 4, 0, 0, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 0, 0, 0, 67, 39, 0, 0, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 0, 0, 0, 134, 78, 0, 0, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 0, 0, 0, 201, 117, 0, 0, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 0, 0, 11, 254, 157, 0, 0, 0, 0, 0, 0, 0,
            0, 104, 186, 181, 177, 172, 197, 255, 250, 154, 149, 144, 140, 135, 76, 0,
            0, 3, 181, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 176, 8, 0,
            0, 0, 6, 187, 255, 255, 255, 255, 255, 255, 255, 254, 127, 0, 0, 0,
            0, 0, 0, 8, 199, 255, 255, 255, 255, 255, 247, 79, 0, 0, 0, 0,
            0, 0, 0, 0, 12, 200, 255, 255, 255, 230, 50, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 0, 158, 255, 255, 255, 128, 0, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 0, 226, 255, 255, 255, 174, 0, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 37, 254, 127, 25, 222, 214, 0, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 98, 79, 0, 0, 29, 223, 3, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 8, 0, 0, 0, 0, 36, 21, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        ]),
        ("wide", 44, 10, &[
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 8, 14, 20, 26, 32, 38, 44, 50, 56, 62, 68, 74, 80, 87, 93, 99, 105, 111, 117, 123, 128, 135, 141, 147, 153, 159, 165, 171, 177, 182, 85, 0,
            15, 171, 204, 210, 216, 222, 228, 234, 240, 246, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 196, 48, 0, 0,
            0, 18, 192, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 229, 91, 0, 0, 0, 0,
            0, 0, 0, 131, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 156, 34, 101, 223, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 134, 10, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 73, 242, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 252, 160, 33, 0, 0, 0, 3, 99, 221, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 178, 34, 0, 0, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 0, 33, 210, 255, 255, 255, 255, 255, 255, 255, 253, 165, 36, 0, 0, 0, 0, 0, 0, 0, 3, 96, 219, 255, 255, 255, 255, 255, 255, 218, 67, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 0, 0, 7, 165, 255, 255, 255, 255, 254, 169, 39, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 94, 217, 255, 255, 241, 116, 4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 0, 0, 0, 0, 106, 255, 255, 172, 44, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 91, 152, 23, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 0, 0, 0, 0, 0, 55, 48, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        ]),
        ("cubic", 16, 12, &[
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 0, 29, 166, 182, 115, 24, 0, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 49, 243, 255, 255, 255, 232, 53, 0, 0, 0, 0, 0,
            0, 0, 0, 2, 213, 255, 255, 255, 255, 255, 248, 52, 0, 0, 0, 0,
            0, 0, 0, 92, 255, 255, 255, 255, 255, 255, 255, 218, 6, 0, 0, 0,
            0, 0, 0, 212, 255, 255, 255, 255, 255, 255, 255, 255, 138, 0, 0, 0,
            0, 0, 41, 255, 255, 255, 255, 255, 255, 255, 255, 255, 248, 18, 0, 0,
            0, 0, 111, 255, 255, 246, 206, 166, 137, 177, 220, 254, 255, 128, 0, 0,
            0, 0, 158, 219, 97, 4, 0, 0, 0, 0, 0, 17, 100, 174, 17, 0,
            0, 0, 58, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        ]),
        ("clipped", 10, 10, &[
            255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
            255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
            255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
            255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
            255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
            255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
            255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
            224, 255, 255, 255, 255, 255, 255, 255, 255, 255,
            31, 216, 255, 255, 255, 255, 255, 255, 255, 255,
            0, 23, 216, 255, 255, 255, 255, 255, 255, 255,
        ]),
        ("dot", 12, 12, &[
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 80, 170, 123, 17, 0, 0, 0, 0,
            0, 0, 0, 13, 250, 255, 255, 120, 0, 0, 0, 0,
            0, 0, 0, 96, 255, 255, 255, 200, 0, 0, 0, 0,
            0, 0, 0, 1, 206, 255, 243, 60, 0, 0, 0, 0,
            0, 0, 0, 0, 0, 43, 7, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        ]),
        ("stem", 12, 12, &[
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 91, 203, 10, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 114, 255, 12, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 114, 255, 12, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 114, 255, 12, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 114, 255, 12, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 114, 255, 12, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 114, 255, 12, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 114, 255, 12, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 114, 255, 12, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 68, 153, 0, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        ]),
        ("beam", 40, 12, &[
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 14, 40, 66, 92, 118, 144, 170, 59, 0,
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 10, 36, 62, 88, 114, 140, 166, 192, 218, 244, 255, 255, 255, 255, 255, 255, 255, 80, 0,
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 6, 33, 59, 85, 111, 137, 163, 189, 215, 241, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 80, 0,
            0, 4, 28, 54, 80, 106, 132, 158, 184, 210, 236, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 80, 0,
            0, 153, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 76, 0,
            0, 157, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 241, 215, 189, 163, 137, 111, 85, 20, 0,
            0, 160, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 244, 218, 192, 166, 140, 114, 88, 62, 36, 10, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            0, 160, 255, 255, 255, 255, 255, 255, 255, 255, 255, 248, 223, 197, 171, 145, 119, 93, 67, 41, 15, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            0, 155, 226, 200, 174, 148, 122, 96, 70, 44, 18, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        ]),
        ("rect", 12, 12, &[
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            0, 71, 102, 102, 102, 102, 102, 102, 81, 0, 0, 0,
            0, 179, 255, 255, 255, 255, 255, 255, 205, 0, 0, 0,
            0, 179, 255, 0, 0, 0, 255, 255, 205, 0, 0, 0,
            0, 179, 255, 255, 255, 255, 255, 255, 205, 0, 0, 0,
            0, 179, 255, 255, 255, 255, 255, 255, 205, 0, 0, 0,
            0, 143, 205, 205, 205, 205, 205, 205, 164, 0, 0, 0,
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        ]),
    ];

    fn draw(name: &str, c: &mut CanvasRasterContext) {
        match name {
            "triangle" => {
                c.begin_path();
                c.move_to(1.3, 1.7);
                c.line_to(10.6, 3.2);
                c.line_to(4.1, 11.4);
                c.close_path();
                c.fill();
            }
            "star" => {
                c.begin_path();
                c.move_to(8.0, 0.5);
                c.line_to(10.2, 14.7);
                c.line_to(1.1, 5.3);
                c.line_to(14.9, 5.6);
                c.line_to(4.4, 14.2);
                c.close_path();
                c.fill();
            }
            "wide" => {
                c.begin_path();
                c.move_to(0.6, 2.2);
                c.line_to(43.1, 1.3);
                c.line_to(30.3, 8.8);
                c.line_to(20.7, 4.1);
                c.line_to(9.9, 9.4);
                c.close_path();
                c.fill();
            }
            "cubic" => {
                c.begin_path();
                c.move_to(2.2, 10.4);
                c.bezier_curve_to(4.1, -1.3, 10.7, 0.2, 14.3, 10.1);
                c.quadratic_curve_to(8.1, 6.6, 2.2, 10.4);
                c.fill();
            }
            "clipped" => {
                c.begin_path();
                c.move_to(-3.3, 4.2);
                c.bezier_curve_to(2.0, -6.0, 14.0, -2.0, 13.6, 7.7);
                c.line_to(5.5, 12.9);
                c.close_path();
                c.fill();
            }
            "dot" => {
                c.begin_path();
                c.arc(5.7, 6.2, 2.0, 0.0, PI * 2.0, false);
                c.fill();
            }
            "stem" => {
                c.set_line_width(1.5);
                c.begin_path();
                c.move_to(5.3, 1.2);
                c.line_to(5.3, 10.6);
                c.stroke();
            }
            "beam" => {
                c.begin_path();
                c.move_to(1.4, 6.1);
                c.line_to(38.3, 2.3);
                c.line_to(38.3, 7.3);
                c.line_to(1.4, 11.1);
                c.close_path();
                c.fill();
            }
            "rect" => {
                c.fill_rect(1.3, 2.6, 7.5, 5.2);
                c.clear_rect(3.4, 3.6, 2.2, 1.3);
            }
            _ => unreachable!(),
        }
    }

    /// Chrome's canvas and this one cover the same pixels; coverage agrees within a rounding step
    /// of the blend.
    #[test]
    fn covers_the_pixels_chrome_covers() {
        let mut failures = Vec::new();
        for &(name, w, h, want) in CHROME {
            let mut c = CanvasRasterContext::new(w as f64, h as f64);
            draw(name, &mut c);
            let got: Vec<u8> = c.image_data().data.chunks(4).map(|p| p[3]).collect();
            for (i, (&a, &b)) in want.iter().zip(&got).enumerate() {
                if (a > 0) != (b > 0) || a.abs_diff(b) > 1 {
                    failures.push(format!("{name} ({}, {}): chrome {a} got {b}", i % w, i / w));
                }
            }
        }
        assert!(failures.is_empty(), "{failures:#?}");
    }

    /// A tablature fret number as Chrome draws it (test_tabs_simple.musicxml): a light-autohinted
    /// glyph mask at a quarter-pixel x position. Chrome's coverage values pass through its mask
    /// gamma table, so only the covered pixels are compared.
    #[test]
    fn text_covers_the_pixels_chrome_covers() {
        #[rustfmt::skip]
        let chrome: [[u8; 9]; 11] = [
            [0, 0, 0, 0, 0, 0, 0, 0, 0],
            [0, 0, 108, 204, 238, 179, 32, 0, 0],
            [0, 76, 220, 61, 30, 187, 185, 0, 0],
            [0, 183, 123, 0, 0, 45, 255, 13, 0],
            [0, 224, 82, 0, 0, 2, 255, 53, 0],
            [0, 233, 67, 0, 0, 0, 235, 67, 0],
            [0, 209, 81, 0, 0, 1, 253, 56, 0],
            [0, 181, 121, 0, 0, 45, 255, 14, 0],
            [0, 84, 231, 66, 30, 188, 154, 0, 0],
            [0, 0, 100, 216, 255, 185, 12, 0, 0],
            [0, 0, 0, 0, 0, 0, 0, 0, 0],
        ];
        let mut c = CanvasRasterContext::new(90.0, 110.0);
        c.set_raw_font("10pt Arial");
        c.fill_text("0", 71.4784, 105.0);
        for (j, row) in chrome.iter().enumerate() {
            for (i, &want) in row.iter().enumerate() {
                let got = alpha(&c, 71 + i, 95 + j);
                assert_eq!(want > 0, got > 0, "({}, {}): chrome {want} got {got}", 71 + i, 95 + j);
            }
        }
    }

    #[test]
    fn arc_goes_the_canvas_way() {
        let mut c = CanvasRasterContext::new(20.0, 20.0);
        c.begin_path();
        // clockwise from 0 to pi/2 is the lower right quarter
        c.move_to(10.0, 10.0);
        c.arc(10.0, 10.0, 8.0, 0.0, PI / 2.0, false);
        c.close_path();
        c.fill();
        assert_eq!(alpha(&c, 14, 14), 255);
        assert_eq!(alpha(&c, 6, 6), 0);
    }

    #[test]
    fn skyline_from_a_measure_drawn_on_the_canvas() {
        use crate::musical_score::graphical::graphical_music_sheet::test_support::hand_built_sheet;
        use crate::musical_score::graphical::sky_bottom_line_calculator::SkyBottomLineCalculator;
        let mut hb = hand_built_sheet();
        let g = &mut hb.g;
        let sl = hb.staff_line;
        g.sheet.rules.sampling_unit = 1.0;
        for (i, &m) in hb.measures.iter().enumerate() {
            let stave = GraphicalMeasure::get_vf_stave(g, m);
            g.vf[stave].set_width(50.0);
            if i == 1 {
                // a treble clef reaches above and below the staff
                g.vf[stave].add_clef("treble", None, None, None);
            }
        }
        let mut canvas = SkyBottomLineCanvasBackend::new(&g.sheet.rules);
        SkyBottomLineCalculator::calculate_lines(g, sl, &mut canvas);
        let sky = g[sl].sky_bottom_line.sky_line().clone();
        let bottom = g[sl].sky_bottom_line.bottom_line().clone();
        // staff line 10 units wide: one sample per unit, the first measure's staff lines only
        assert_eq!(sky.len(), 10);
        assert_eq!(sky[0], 0.0, "{sky:?}");
        assert_eq!(bottom[0], 4.0, "{bottom:?}");
        assert!(sky[5..].iter().any(|&v| v < -1.0), "the clef rises above the staff: {sky:?}");
        assert!(bottom[5..].iter().any(|&v| v > 5.0), "and reaches below it: {bottom:?}");
    }
}
