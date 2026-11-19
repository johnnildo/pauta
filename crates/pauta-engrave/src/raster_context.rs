//! A debug backend: a [`RenderContext`] that rasterises the call stream with tiny-skia, for
//! comparing the port's drawing with Chrome's rendering of VexFlow's SVG by eye
//! (`tools/golden/compare-png.sh`). Feature `raster`; no JS counterpart.
//!
//! It paints what `SVGContext` (src/svgcontext.js) would put into the SVG: `fill()` and
//! `stroke()` paint the current path without clearing it, `rect` is an outlined rectangle drawn
//! at once, `fillRect` is filled *and* outlined with the `stroke-width` attribute, `clearRect`
//! paints the background style, `arc` is `SVGContext`'s arc (an SVG `A` command, including its
//! inverted sweep flag), JS `ctx.lineWidth = w` changes only the width of later strokes and
//! rects, `save`/`restore` keep the same state as `SVGContext` (not the line cap), and
//! `fillText` draws the outlines of the fonts [`TextMeasurer`] resolves at its pen positions.
//! Shadows are drawn as `SVGContext`'s `glow`. Groups are ignored.

use tiny_skia::{
    Color, FillRule, LineCap, LineJoin, Paint, Path, PathBuilder, Pixmap, Rect, Stroke, StrokeDash, Transform,
};

use crate::render_context::{GroupAttributes, RenderContext, SvgFontState, TextMetrics};
use crate::text_measurer::TextMeasurer;

/// The paint attributes `SVGContext` keeps in `attributes` (and `background_attributes`).
#[derive(Clone, Debug)]
struct Attributes {
    fill: String,
    stroke: String,
    stroke_width: f64,
    dash: Vec<f64>,
}

/// What `SVGContext.save` stores.
#[derive(Clone, Debug)]
struct Saved {
    attributes: Attributes,
    shadow_width: f64,
    shadow_color: String,
    line_width: f64,
}

#[derive(Clone, Copy, Debug)]
enum Seg {
    Move(f64, f64),
    Line(f64, f64),
    Quad(f64, f64, f64, f64),
    Cubic(f64, f64, f64, f64, f64, f64),
    Close,
}

pub struct RasterContext {
    pixmap: Pixmap,
    transform: Transform,
    measurer: &'static TextMeasurer,
    font: SvgFontState,
    attributes: Attributes,
    background: Attributes,
    line_cap: LineCap,
    line_width: f64,
    shadow_width: f64,
    shadow_color: String,
    stack: Vec<Saved>,
    path: Vec<Seg>,
}

impl RasterContext {
    /// A white canvas of `width` x `height` user units (px), rendered at `scale` device pixels
    /// per unit.
    pub fn new(width: f64, height: f64, scale: f64) -> RasterContext {
        let w = ((width * scale).ceil() as u32).max(1);
        let h = ((height * scale).ceil() as u32).max(1);
        let mut pixmap = Pixmap::new(w, h).expect("canvas size");
        pixmap.fill(Color::WHITE);
        RasterContext {
            pixmap,
            transform: Transform::from_scale(scale as f32, scale as f32),
            measurer: TextMeasurer::shared(),
            font: SvgFontState::default(),
            attributes: Attributes {
                fill: "black".into(),
                stroke: "black".into(),
                stroke_width: 0.3,
                dash: Vec::new(),
            },
            background: Attributes {
                fill: "white".into(),
                stroke: "white".into(),
                stroke_width: 0.0,
                dash: Vec::new(),
            },
            line_cap: LineCap::Butt,
            line_width: 1.0,
            shadow_width: 0.0,
            shadow_color: "black".into(),
            stack: Vec::new(),
            path: Vec::new(),
        }
    }

    pub fn pixmap(&self) -> &Pixmap {
        &self.pixmap
    }

    pub fn encode_png(&self) -> Vec<u8> {
        self.pixmap.encode_png().expect("PNG encoding")
    }

    pub fn save_png(&self, path: impl AsRef<std::path::Path>) -> std::io::Result<()> {
        std::fs::write(path, self.encode_png())
    }

    fn build_path(&self) -> Option<Path> {
        let mut pb = PathBuilder::new();
        let mut open = false;
        for &seg in &self.path {
            match seg {
                Seg::Move(x, y) => {
                    pb.move_to(x as f32, y as f32);
                    open = true;
                }
                // An SVG path must start with M; tiny-skia would drop these, so start one.
                Seg::Line(x, y) if !open => {
                    pb.move_to(x as f32, y as f32);
                    open = true;
                }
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
        if let Some(paint) = paint(color) {
            self.pixmap.fill_path(path, &paint, FillRule::Winding, self.transform, None);
        }
    }

    fn stroke_path(&mut self, path: &Path, color: &str, width: f64, dash: &[f64], cap: LineCap, join: LineJoin) {
        if width.is_nan() || width <= 0.0 {
            return;
        }
        let Some(paint) = paint(color) else { return };
        let stroke = Stroke {
            width: width as f32,
            line_cap: cap,
            line_join: join,
            dash: stroke_dash(dash),
            ..Stroke::default()
        };
        self.pixmap.stroke_path(path, &paint, &stroke, self.transform, None);
    }

    /// `SVGContext.glow`: translucent strokes of growing width under the shape.
    fn glow(&mut self, path: &Path) {
        if self.shadow_width > 0.0 {
            let num_paths = self.shadow_width / 2.0;
            let mut i = 1.0;
            while i <= num_paths {
                let width = round3(self.shadow_width * 0.4 / num_paths * i);
                let opacity = round3(0.3 / num_paths);
                if let Some(mut c) = parse_color(&self.shadow_color) {
                    c.apply_opacity(opacity as f32);
                    let mut paint = Paint::default();
                    paint.set_color(c);
                    paint.anti_alias = true;
                    let stroke = Stroke {
                        width: width as f32,
                        line_cap: LineCap::Round,
                        line_join: LineJoin::Round,
                        ..Stroke::default()
                    };
                    self.pixmap.stroke_path(path, &paint, &stroke, self.transform, None);
                }
                i += 1.0;
            }
        }
    }

    /// An SVG `<rect>` with the given paint attributes.
    #[allow(clippy::too_many_arguments)]
    fn draw_rect(&mut self, x: f64, mut y: f64, width: f64, mut height: f64, fill: Option<&str>, stroke: &str, stroke_width: f64, dash: &[f64]) {
        if height < 0.0 {
            y += height;
            height *= -1.0;
        }
        if width < 0.0 {
            // A negative width is an SVG error: the rect is not rendered.
            return;
        }
        let Some(rect) = Rect::from_xywh(x as f32, y as f32, width as f32, height as f32) else { return };
        let path = PathBuilder::from_rect(rect);
        if let Some(fill) = fill {
            self.fill_path(&path, fill);
        }
        let stroke = stroke.to_string();
        self.stroke_path(&path, &stroke, stroke_width, dash, self.line_cap, LineJoin::Miter);
    }

    /// `arcHelper`: `M x1 y1 A r r 0 large sweep x2 y2`.
    fn arc_helper(&mut self, x: f64, y: f64, radius: f64, start_angle: f64, end_angle: f64, anti_clockwise: bool) {
        let x1 = x + radius * start_angle.cos();
        let y1 = y + radius * start_angle.sin();
        let x2 = x + radius * end_angle.cos();
        let y2 = y + radius * end_angle.sin();

        let mut large_arc = false;
        let mut sweep = false;
        if anti_clockwise {
            sweep = true;
            if end_angle - start_angle < std::f64::consts::PI {
                large_arc = true;
            }
        } else if end_angle - start_angle > std::f64::consts::PI {
            large_arc = true;
        }
        self.path.push(Seg::Move(x1, y1));
        self.svg_arc_to(x1, y1, radius, large_arc, sweep, x2, y2);
    }

    /// The SVG elliptical arc command for a circle (SVG 1.1 F.6.5), as cubic segments.
    #[allow(clippy::too_many_arguments)]
    fn svg_arc_to(&mut self, x1: f64, y1: f64, r: f64, large_arc: bool, sweep: bool, x2: f64, y2: f64) {
        use std::f64::consts::PI;
        if (x1 == x2 && y1 == y2) || !r.is_finite() {
            return;
        }
        let mut r = r.abs();
        if r == 0.0 {
            self.path.push(Seg::Line(x2, y2));
            return;
        }
        let xp = (x1 - x2) / 2.0;
        let yp = (y1 - y2) / 2.0;
        let lambda = (xp * xp + yp * yp) / (r * r);
        if lambda > 1.0 {
            r *= lambda.sqrt();
        }
        let num = (r * r * r * r - r * r * yp * yp - r * r * xp * xp).max(0.0);
        let den = r * r * yp * yp + r * r * xp * xp;
        let mut coef = (num / den).sqrt();
        if large_arc == sweep {
            coef = -coef;
        }
        let cxp = coef * yp;
        let cyp = -coef * xp;
        let cx = cxp + (x1 + x2) / 2.0;
        let cy = cyp + (y1 + y2) / 2.0;
        let angle = |ux: f64, uy: f64, vx: f64, vy: f64| {
            let a = (ux * vy - uy * vx).atan2(ux * vx + uy * vy);
            if a.is_nan() { 0.0 } else { a }
        };
        let (ux, uy) = ((xp - cxp) / r, (yp - cyp) / r);
        let (vx, vy) = ((-xp - cxp) / r, (-yp - cyp) / r);
        let theta1 = angle(1.0, 0.0, ux, uy);
        let mut dtheta = angle(ux, uy, vx, vy);
        if !sweep && dtheta > 0.0 {
            dtheta -= 2.0 * PI;
        } else if sweep && dtheta < 0.0 {
            dtheta += 2.0 * PI;
        }
        let n = (dtheta.abs() / (PI / 2.0)).ceil().max(1.0);
        let step = dtheta / n;
        let k = 4.0 / 3.0 * (step / 4.0).tan();
        let mut a = theta1;
        for _ in 0..n as usize {
            let b = a + step;
            let (ca, sa, cb, sb) = (a.cos(), a.sin(), b.cos(), b.sin());
            let p0 = (cx + r * ca, cy + r * sa);
            let p3 = (cx + r * cb, cy + r * sb);
            let p1 = (p0.0 - k * r * sa, p0.1 + k * r * ca);
            let p2 = (p3.0 + k * r * sb, p3.1 - k * r * cb);
            self.path.push(Seg::Cubic(p1.0, p1.1, p2.0, p2.1, p3.0, p3.1));
            a = b;
        }
    }

    fn draw_text(&mut self, text: &str, x: f64, y: f64) {
        let Some(paint) = paint(&self.attributes.fill) else { return };
        let font = self.font.font.clone();
        for g in self.measurer.layout(text, &font) {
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
            self.pixmap.fill_path(&path, &paint, FillRule::Winding, self.transform, None);
            if g.synthetic_bold {
                let em = g.scale * f64::from(g.face.units_per_em());
                let stroke = Stroke { width: (em / 24.0) as f32, line_join: LineJoin::Round, ..Stroke::default() };
                self.pixmap.stroke_path(&path, &paint, &stroke, self.transform, None);
            }
        }
    }
}

/// Font-unit outlines (y up) to user space at the glyph's origin.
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

fn round3(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

fn paint(color: &str) -> Option<Paint<'static>> {
    let c = parse_color(color)?;
    if c.alpha() == 0.0 {
        return None;
    }
    let mut p = Paint::default();
    p.set_color(c);
    p.anti_alias = true;
    Some(p)
}

/// SVG `stroke-dasharray`: an odd list repeats; a negative or all-zero list is no dash.
fn stroke_dash(dash: &[f64]) -> Option<StrokeDash> {
    if dash.is_empty() || dash.iter().any(|&d| d < 0.0 || !d.is_finite()) || dash.iter().all(|&d| d == 0.0) {
        return None;
    }
    let mut v: Vec<f32> = dash.iter().map(|&d| d as f32).collect();
    if v.len() % 2 == 1 {
        v.extend_from_within(..);
    }
    StrokeDash::new(v, 0.0)
}

/// A CSS colour: `#rgb`, `#rgba`, `#rrggbb`, `#rrggbbaa`, `rgb()`/`rgba()` and named colours.
/// `None` for `none`, `transparent` and anything unparseable.
pub fn parse_color(s: &str) -> Option<Color> {
    let s = s.trim().to_ascii_lowercase();
    if let Some(hex) = s.strip_prefix('#') {
        let digit = |i: usize| u8::from_str_radix(&hex[i..i + 1], 16).ok().map(|d| d * 17);
        let byte = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
        if !hex.is_ascii() {
            return None;
        }
        return match hex.len() {
            3 => Some(Color::from_rgba8(digit(0)?, digit(1)?, digit(2)?, 255)),
            4 => Some(Color::from_rgba8(digit(0)?, digit(1)?, digit(2)?, digit(3)?)),
            6 => Some(Color::from_rgba8(byte(0)?, byte(2)?, byte(4)?, 255)),
            8 => Some(Color::from_rgba8(byte(0)?, byte(2)?, byte(4)?, byte(6)?)),
            _ => None,
        };
    }
    if let Some(args) = s.strip_prefix("rgba(").or_else(|| s.strip_prefix("rgb(")) {
        let args = args.strip_suffix(')')?;
        let parts: Vec<&str> = args.split([',', ' ', '/']).map(str::trim).filter(|p| !p.is_empty()).collect();
        if parts.len() != 3 && parts.len() != 4 {
            return None;
        }
        let channel = |p: &str| -> Option<f32> {
            let v = match p.strip_suffix('%') {
                Some(pct) => pct.parse::<f32>().ok()? * 2.55,
                None => p.parse::<f32>().ok()?,
            };
            Some(v.clamp(0.0, 255.0) / 255.0)
        };
        let alpha = match parts.get(3) {
            None => 1.0,
            Some(p) => match p.strip_suffix('%') {
                Some(pct) => pct.parse::<f32>().ok()? / 100.0,
                None => p.parse::<f32>().ok()?,
            }
            .clamp(0.0, 1.0),
        };
        return Color::from_rgba(channel(parts[0])?, channel(parts[1])?, channel(parts[2])?, alpha);
    }
    let rgb = match s.as_str() {
        "black" => (0, 0, 0),
        "white" => (255, 255, 255),
        "red" => (255, 0, 0),
        "green" => (0, 128, 0),
        "lime" => (0, 255, 0),
        "blue" => (0, 0, 255),
        "gray" | "grey" => (128, 128, 128),
        "darkgray" | "darkgrey" => (169, 169, 169),
        "lightgray" | "lightgrey" => (211, 211, 211),
        "silver" => (192, 192, 192),
        "yellow" => (255, 255, 0),
        "orange" => (255, 165, 0),
        "purple" => (128, 0, 128),
        "magenta" | "fuchsia" => (255, 0, 255),
        "cyan" | "aqua" => (0, 255, 255),
        "maroon" => (128, 0, 0),
        "navy" => (0, 0, 128),
        "olive" => (128, 128, 0),
        "teal" => (0, 128, 128),
        "brown" => (165, 42, 42),
        "pink" => (255, 192, 203),
        _ => return None,
    };
    Some(Color::from_rgba8(rgb.0, rgb.1, rgb.2, 255))
}

fn line_cap(cap: &str) -> LineCap {
    match cap {
        "round" => LineCap::Round,
        "square" => LineCap::Square,
        _ => LineCap::Butt,
    }
}

fn normalize_angle(mut angle: f64) -> f64 {
    use std::f64::consts::PI;
    while angle < 0.0 {
        angle += PI * 2.0;
    }
    while angle > PI * 2.0 {
        angle -= PI * 2.0;
    }
    angle
}

impl RenderContext for RasterContext {
    fn set_font(&mut self, family: &str, size: f64, weight: Option<&str>) {
        self.font.set_font(family, size, weight);
    }
    fn set_raw_font(&mut self, font: &str) {
        self.font.set_raw_font(font);
    }
    fn set_fill_style(&mut self, style: &str) {
        self.attributes.fill = style.to_string();
    }
    fn set_background_fill_style(&mut self, style: &str) {
        self.background.fill = style.to_string();
        self.background.stroke = style.to_string();
    }
    fn set_stroke_style(&mut self, style: &str) {
        self.attributes.stroke = style.to_string();
    }
    fn set_shadow_color(&mut self, color: &str) {
        self.shadow_color = color.to_string();
    }
    fn set_shadow_blur(&mut self, blur: f64) {
        self.shadow_width = blur;
    }
    fn set_line_width(&mut self, width: f64) {
        self.attributes.stroke_width = width;
        self.line_width = width;
    }
    fn set_line_cap(&mut self, cap: &str) {
        self.line_cap = line_cap(cap);
    }
    fn set_line_dash(&mut self, dash: &[f64]) {
        self.attributes.dash = dash.to_vec();
    }

    fn rect(&mut self, x: f64, y: f64, width: f64, height: f64) {
        let stroke = self.attributes.stroke.clone();
        self.draw_rect(x, y, width, height, None, &stroke, self.line_width, &[]);
    }
    fn fill_rect(&mut self, x: f64, y: f64, width: f64, height: f64) {
        let a = self.attributes.clone();
        self.draw_rect(x, y, width, height, Some(&a.fill), &a.stroke, a.stroke_width, &a.dash);
    }
    fn clear_rect(&mut self, x: f64, y: f64, width: f64, height: f64) {
        let b = self.background.clone();
        self.draw_rect(x, y, width, height, Some(&b.fill), &b.stroke, b.stroke_width, &b.dash);
    }

    fn begin_path(&mut self) {
        self.path.clear();
    }
    fn move_to(&mut self, x: f64, y: f64) {
        self.path.push(Seg::Move(x, y));
    }
    fn line_to(&mut self, x: f64, y: f64) {
        self.path.push(Seg::Line(x, y));
    }
    fn bezier_curve_to(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, x: f64, y: f64) {
        self.path.push(Seg::Cubic(x1, y1, x2, y2, x, y));
    }
    fn quadratic_curve_to(&mut self, x1: f64, y1: f64, x: f64, y: f64) {
        self.path.push(Seg::Quad(x1, y1, x, y));
    }
    fn arc(&mut self, x: f64, y: f64, radius: f64, start_angle: f64, end_angle: f64, anticlockwise: bool) {
        let mut start_angle = normalize_angle(start_angle);
        let mut end_angle = normalize_angle(end_angle);
        let mut anticlockwise = anticlockwise;
        if start_angle > end_angle {
            std::mem::swap(&mut start_angle, &mut end_angle);
            anticlockwise = !anticlockwise;
        }
        let delta = end_angle - start_angle;
        if delta > std::f64::consts::PI {
            self.arc_helper(x, y, radius, start_angle, start_angle + delta / 2.0, anticlockwise);
            self.arc_helper(x, y, radius, start_angle + delta / 2.0, end_angle, anticlockwise);
        } else {
            self.arc_helper(x, y, radius, start_angle, end_angle, anticlockwise);
        }
    }
    fn close_path(&mut self) {
        self.path.push(Seg::Close);
    }
    fn fill(&mut self) {
        let Some(path) = self.build_path() else { return };
        self.glow(&path);
        let fill = self.attributes.fill.clone();
        self.fill_path(&path, &fill);
    }
    fn stroke(&mut self) {
        let Some(path) = self.build_path() else { return };
        self.glow(&path);
        let a = self.attributes.clone();
        self.stroke_path(&path, &a.stroke, self.line_width, &a.dash, self.line_cap, LineJoin::Miter);
    }
    fn stroke_with_attributes(&mut self, _class: &str, _id: Option<&str>) {
        self.stroke();
    }

    fn fill_text(&mut self, text: &str, x: f64, y: f64) {
        if text.is_empty() {
            return;
        }
        self.draw_text(text, x, y);
    }
    fn measure_text(&mut self, text: &str) -> TextMetrics {
        self.font.measure_text(self.measurer, text)
    }

    fn save(&mut self) {
        self.font.save();
        self.stack.push(Saved {
            attributes: self.attributes.clone(),
            shadow_width: self.shadow_width,
            shadow_color: self.shadow_color.clone(),
            line_width: self.line_width,
        });
    }
    fn restore(&mut self) {
        self.font.restore();
        if let Some(s) = self.stack.pop() {
            self.attributes = s.attributes;
            self.shadow_width = s.shadow_width;
            self.shadow_color = s.shadow_color;
            self.line_width = s.line_width;
        }
    }

    fn open_group(&mut self, _class: Option<&str>, _id: Option<&str>, _attrs: Option<GroupAttributes>) {}
    fn close_group(&mut self) {}

    fn assign_line_width(&mut self, width: f64) {
        self.line_width = width;
    }
    fn assign_stroke_style(&mut self, _style: &str) {}
    fn assign_line_cap(&mut self, _cap: &str) {}

    fn scale(&mut self, x: f64, y: f64) {
        self.transform = self.transform.pre_scale(x as f32, y as f32);
    }
    fn set_attribute(&mut self, name: &str, value: &str) {
        match name {
            "fill" => self.attributes.fill = value.to_string(),
            "stroke" => self.attributes.stroke = value.to_string(),
            _ => self.font.set_attribute(name, value),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_css_colours() {
        let rgba = |c: Color| {
            let c = c.to_color_u8();
            (c.red(), c.green(), c.blue(), c.alpha())
        };
        assert_eq!(rgba(parse_color("#999999").unwrap()), (153, 153, 153, 255));
        assert_eq!(rgba(parse_color("#f00").unwrap()), (255, 0, 0, 255));
        assert_eq!(rgba(parse_color("#00000000").unwrap()), (0, 0, 0, 0));
        assert_eq!(rgba(parse_color("rgba(0, 0, 255, 0.5)").unwrap()), (0, 0, 255, 128));
        assert_eq!(rgba(parse_color("rgb(10 20 30)").unwrap()), (10, 20, 30, 255));
        assert_eq!(rgba(parse_color("Grey").unwrap()), (128, 128, 128, 255));
        assert!(parse_color("none").is_none());
        assert!(parse_color("transparent").is_none());
        assert!(parse_color("#12").is_none());
    }

    #[test]
    fn draws_on_a_white_canvas() {
        let mut ctx = RasterContext::new(20.0, 10.0, 2.0);
        assert_eq!((ctx.pixmap().width(), ctx.pixmap().height()), (40, 20));
        ctx.set_fill_style("#ff0000");
        ctx.set_stroke_style("none");
        ctx.fill_rect(0.0, 0.0, 5.0, 5.0);
        ctx.begin_path();
        ctx.arc(15.0, 5.0, 3.0, 0.0, std::f64::consts::PI * 2.0, false);
        ctx.fill();
        let px = |x: u32, y: u32| ctx.pixmap().pixel(x, y).unwrap();
        assert_eq!((px(4, 4).red(), px(4, 4).green()), (255, 0));
        assert_eq!((px(30, 10).red(), px(30, 10).green()), (255, 0));
        assert_eq!(px(39, 0).green(), 255);
        assert!(!ctx.encode_png().is_empty());
    }
}
