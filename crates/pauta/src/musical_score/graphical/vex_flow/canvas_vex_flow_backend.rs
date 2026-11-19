//! Port of `src/MusicalScore/Graphical/VexFlow/CanvasVexFlowBackend.ts` (OSMD 1.9.7): the
//! canvas kind of [`VexFlowBackend`], and the canvas OSMD's sky/bottom line calculation draws
//! measures into.
//!
//! There is no browser canvas: [`CanvasRasterContext`] rasterises with tiny-skia (Skia's
//! analytic anti-aliasing, as Chrome's canvas) and has the semantics of VexFlow's
//! `CanvasContext` around a `CanvasRenderingContext2D`: transparent start, `fillRect` fills only,
//! `rect` only adds to the path, `clearRect` clears to transparent, canvas `arc`, `save`/`restore`
//! of the whole state, and JS property writes on the wrapper (`ctx.lineWidth = w`) and
//! `setLineDash` (VexFlow assigns `lineDash`, which a canvas ignores) have no effect. Text is
//! drawn with the glyphs pauta-engrave's `TextMeasurer` lays out (Chrome's fonts).
//!
//! Known differences from Chrome's canvas: `measureText` returns the SVG text box width (the
//! canvas returns the advance width), shadows are not drawn, and anti-aliased coverage can
//! differ at edges by a pixel, which moves a sampled sky/bottom line by 0.1 units there.

use std::f64::consts::PI;

use pauta_engrave::raster_context::parse_color;
use pauta_engrave::render_context::{CssFont, GroupAttributes, RenderContext, TextMetrics};
use pauta_engrave::text_measurer::TextMeasurer;
use tiny_skia::{BlendMode, Color, FillRule, LineCap, Paint, Path, PathBuilder, Pixmap, Rect, Stroke, Transform};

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
    measurer: &'static TextMeasurer,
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

    fn fill_path(&mut self, path: &Path, color: &str) {
        let Some(paint) = self.paint(color) else { return };
        let transform = self.state.transform;
        if let Some(p) = self.pixmap.as_mut() {
            p.fill_path(path, &paint, FillRule::Winding, transform, None);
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

    fn draw_text(&mut self, text: &str, x: f64, y: f64) {
        let Some(paint) = self.paint(&self.state.fill.clone()) else { return };
        let transform = self.state.transform;
        let glyphs = self.measurer.layout(text, &self.state.font);
        let Some(pixmap) = self.pixmap.as_mut() else { return };
        for g in glyphs {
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
    fn fill_rect(&mut self, x: f64, y: f64, width: f64, height: f64) {
        let Some(rect) = Rect::from_ltrb(
            x.min(x + width) as f32,
            y.min(y + height) as f32,
            x.max(x + width) as f32,
            y.max(y + height) as f32,
        ) else {
            return;
        };
        let path = PathBuilder::from_rect(rect);
        let fill = self.state.fill.clone();
        self.fill_path(&path, &fill);
    }
    fn clear_rect(&mut self, x: f64, y: f64, width: f64, height: f64) {
        let Some(rect) = Rect::from_ltrb(
            x.min(x + width) as f32,
            y.min(y + height) as f32,
            x.max(x + width) as f32,
            y.max(y + height) as f32,
        ) else {
            return;
        };
        let mut paint = Paint::default();
        paint.set_color(Color::TRANSPARENT);
        paint.blend_mode = BlendMode::Clear;
        let transform = self.state.transform;
        if let Some(p) = self.pixmap.as_mut() {
            p.fill_rect(rect, &paint, transform, None);
        }
    }

    fn begin_path(&mut self) {
        self.path.clear();
    }
    fn move_to(&mut self, x: f64, y: f64) {
        self.path.push(Seg::Move(x, y));
    }
    fn line_to(&mut self, x: f64, y: f64) {
        if self.current_point().is_none() {
            self.path.push(Seg::Move(x, y));
        } else {
            self.path.push(Seg::Line(x, y));
        }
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
    fn close_path(&mut self) {
        self.path.push(Seg::Close);
    }
    fn fill(&mut self) {
        let Some(path) = self.build_path() else { return };
        let fill = self.state.fill.clone();
        self.fill_path(&path, &fill);
    }
    fn stroke(&mut self) {
        let Some(path) = self.build_path() else { return };
        let Some(paint) = self.paint(&self.state.stroke.clone()) else { return };
        let stroke = Stroke { width: self.state.line_width as f32, line_cap: self.state.line_cap, ..Stroke::default() };
        let transform = self.state.transform;
        if let Some(p) = self.pixmap.as_mut() {
            p.stroke_path(&path, &paint, &stroke, transform, None);
        }
    }
    fn stroke_with_attributes(&mut self, _class: &str, _id: Option<&str>) {
        self.stroke();
    }

    fn fill_text(&mut self, text: &str, x: f64, y: f64) {
        self.draw_text(text, x, y);
    }
    fn measure_text(&mut self, text: &str) -> TextMetrics {
        self.measurer.measure(text, &self.state.font)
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
