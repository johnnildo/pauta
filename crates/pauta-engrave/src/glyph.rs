//! Port of `src/glyph.js` (VexFlow 1.2.93 + OSMD VexFlowPatch).
//!
//! Outlines are tokenised once per glyph code and shared, which is what JS does with
//! `cache: true`; caching never changes a result, so `options` (`cache`, `font`) is left out
//! (the VexFlow font is the only one). DIVERGENCE: `setStave`/`setContext` are gone;
//! `render_to_stave` takes the stave and the context.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use crate::boundingbox::BoundingBox;
use crate::boundingboxcomputation::BoundingBoxComputation;
use crate::element::Element;
use crate::fonts::vexflow_font::{GLYPHS, RESOLUTION};
use crate::render_context::RenderContext;
use crate::stave::Stave;
use crate::vex::{self, RuntimeError};

/// One token of `o.split(' ')`: the command it names (if any) and `Number(token)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OutlineToken {
    pub command: Option<u8>,
    pub num: f64,
}

pub type Outline = Arc<[OutlineToken]>;

/// What `Glyph.loadMetrics` returns.
#[derive(Clone, Debug, PartialEq)]
pub struct LoadedMetrics {
    pub x_min: f64,
    pub x_max: f64,
    pub ha: f64,
    pub outline: Outline,
}

/// What `getMetrics` returns.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlyphMetrics {
    pub x_min: f64,
    pub x_max: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct OriginShift {
    pub x: f64,
    pub y: f64,
}

/// The callbacks `processOutline` drives (`m`, `l`, `q`, `b`), with JS's argument order.
pub trait OutlineFns {
    fn m(&mut self, x: f64, y: f64);
    fn l(&mut self, x: f64, y: f64);
    fn q(&mut self, cpx: f64, cpy: f64, x: f64, y: f64);
    #[allow(clippy::too_many_arguments)]
    fn b(&mut self, cp1x: f64, cp1y: f64, cp2x: f64, cp2y: f64, x: f64, y: f64);
}

pub fn process_outline(
    outline: &[OutlineToken],
    origin_x: f64,
    origin_y: f64,
    scale_x: f64,
    scale_y: f64,
    outline_fns: &mut dyn OutlineFns,
) {
    let mut i = 0;
    // Reading past the end yields `undefined`, which scales to NaN.
    let next = |i: &mut usize| {
        let v = outline.get(*i).map_or(f64::NAN, |t| t.num);
        *i += 1;
        v
    };
    while i < outline.len() {
        let command = outline[i].command;
        i += 1;
        match command {
            Some(b'm') | Some(b'l') => {
                let x = origin_x + next(&mut i) * scale_x;
                let y = origin_y + next(&mut i) * scale_y;
                if command == Some(b'm') { outline_fns.m(x, y) } else { outline_fns.l(x, y) }
            }
            Some(b'q') => {
                let x = origin_x + next(&mut i) * scale_x;
                let y = origin_y + next(&mut i) * scale_y;
                let cpx = origin_x + next(&mut i) * scale_x;
                let cpy = origin_y + next(&mut i) * scale_y;
                outline_fns.q(cpx, cpy, x, y);
            }
            Some(b'b') => {
                let x = origin_x + next(&mut i) * scale_x;
                let y = origin_y + next(&mut i) * scale_y;
                let cp1x = origin_x + next(&mut i) * scale_x;
                let cp1y = origin_y + next(&mut i) * scale_y;
                let cp2x = origin_x + next(&mut i) * scale_x;
                let cp2y = origin_y + next(&mut i) * scale_y;
                outline_fns.b(cp1x, cp1y, cp2x, cp2y, x, y);
            }
            _ => {}
        }
    }
}

struct ContextFns<'a>(&'a mut dyn RenderContext);

impl OutlineFns for ContextFns<'_> {
    fn m(&mut self, x: f64, y: f64) {
        self.0.move_to(x, y);
    }
    fn l(&mut self, x: f64, y: f64) {
        self.0.line_to(x, y);
    }
    fn q(&mut self, cpx: f64, cpy: f64, x: f64, y: f64) {
        self.0.quadratic_curve_to(cpx, cpy, x, y);
    }
    fn b(&mut self, cp1x: f64, cp1y: f64, cp2x: f64, cp2y: f64, x: f64, y: f64) {
        self.0.bezier_curve_to(cp1x, cp1y, cp2x, cp2y, x, y);
    }
}

/// JS binds `addQuadraticCurve(p0x, p0y, p1x, p1y, p2x, p2y)` and `addBezierCurve(p0x .. p3y)`
/// to `q(cpx, cpy, x, y)` and `b(cp1x, cp1y, cp2x, cp2y, x, y)`, two coordinates short. The
/// missing ones are `undefined`, so the curve's end point is skipped by `addPoint` and every
/// extremum test sees NaN: a quadratic segment adds only its control point, a bezier only its
/// first control point, and the segment start is never added. Every glyph width depends on it.
struct BboxFns<'a>(&'a mut BoundingBoxComputation);

impl OutlineFns for BboxFns<'_> {
    fn m(&mut self, x: f64, y: f64) {
        self.0.add_point(Some(x), Some(y));
    }
    fn l(&mut self, x: f64, y: f64) {
        self.0.add_point(Some(x), Some(y));
    }
    fn q(&mut self, cpx: f64, cpy: f64, _x: f64, _y: f64) {
        self.0.add_point(Some(cpx), Some(cpy));
    }
    fn b(&mut self, cp1x: f64, cp1y: f64, _cp2x: f64, _cp2y: f64, _x: f64, _y: f64) {
        self.0.add_point(Some(cp1x), Some(cp1y));
    }
}

fn tokenise(o: &str) -> Outline {
    o.split(' ')
        .map(|t| OutlineToken {
            command: match t {
                "m" | "l" | "q" | "b" => Some(t.as_bytes()[0]),
                _ => None,
            },
            num: vex::js_number(t),
        })
        .collect()
}

fn cached_outline(code: &'static str, o: &'static str) -> Outline {
    static CACHE: OnceLock<Mutex<HashMap<&'static str, Outline>>> = OnceLock::new();
    let mut cache = CACHE.get_or_init(Mutex::default).lock().expect("outline cache poisoned");
    cache.entry(code).or_insert_with(|| tokenise(o)).clone()
}

#[derive(Clone, Debug, PartialEq)]
pub struct Glyph {
    pub element: Element,
    pub code: String,
    pub point: f64,
    pub metrics: LoadedMetrics,
    pub x_shift: f64,
    pub y_shift: f64,
    pub origin_shift: OriginShift,
    pub scale: f64,
    pub bbox: BoundingBox,
}

impl Glyph {
    /// `Glyph.loadMetrics(font, code, cache)`.
    pub fn load_metrics(code: &str) -> vex::Result<LoadedMetrics> {
        let glyph = GLYPHS
            .binary_search_by(|g| g.code.cmp(code))
            .map(|i| &GLYPHS[i])
            .map_err(|_| RuntimeError::new("BadGlyph", format!("Glyph {code} does not exist in font.")))?;
        let o = glyph
            .o
            .ok_or_else(|| RuntimeError::new("BadGlyph", format!("Glyph {code} has no outline defined.")))?;
        Ok(LoadedMetrics { x_min: glyph.x_min, x_max: glyph.x_max, ha: glyph.ha, outline: cached_outline(glyph.code, o) })
    }

    /// `Glyph.renderGlyph(ctx, x_pos, y_pos, point, val, nocache)`.
    pub fn render_glyph(ctx: &mut dyn RenderContext, x_pos: f64, y_pos: f64, point: f64, val: &str) {
        let scale = point * 72.0 / (RESOLUTION * 100.0);
        let metrics = Glyph::load_metrics(val).unwrap_or_else(|e| panic!("glyph.js renderGlyph: {e}"));
        Glyph::render_outline(ctx, &metrics.outline, scale, x_pos, y_pos);
    }

    pub fn render_outline(ctx: &mut dyn RenderContext, outline: &[OutlineToken], scale: f64, x_pos: f64, y_pos: f64) {
        ctx.begin_path();
        ctx.move_to(x_pos, y_pos);
        process_outline(outline, x_pos, y_pos, scale, -scale, &mut ContextFns(ctx));
        ctx.fill();
    }

    pub fn get_outline_bounding_box(outline: &[OutlineToken], scale: f64, x_pos: f64, y_pos: f64) -> BoundingBox {
        let mut bbox_comp = BoundingBoxComputation::default();
        process_outline(outline, x_pos, y_pos, scale, -scale, &mut BboxFns(&mut bbox_comp));
        BoundingBox::new(bbox_comp.x1, bbox_comp.y1, bbox_comp.width(), bbox_comp.height())
    }

    /// `new Glyph(code, point)`; panics on a code the font lacks (VexFlow throws `BadGlyph`).
    pub fn new(code: &str, point: f64) -> Glyph {
        Glyph::try_new(code, point).unwrap_or_else(|e| panic!("new Glyph: {e}"))
    }

    pub fn try_new(code: &str, point: f64) -> vex::Result<Glyph> {
        let element = Element::with_type("Glyph");
        let scale = point * 72.0 / (RESOLUTION * 100.0);
        let metrics = Glyph::load_metrics(code)?;
        let bbox = Glyph::get_outline_bounding_box(&metrics.outline, scale, 0.0, 0.0);
        Ok(Glyph {
            element,
            code: code.to_string(),
            point,
            metrics,
            x_shift: 0.0,
            y_shift: 0.0,
            origin_shift: OriginShift::default(),
            scale,
            bbox,
        })
    }

    /// Only the point changes; `scale` and `bbox` keep the values of the last `reset`.
    pub fn set_point(&mut self, point: f64) -> &mut Self {
        self.point = point;
        self
    }

    pub fn set_x_shift(&mut self, x_shift: f64) -> &mut Self {
        self.x_shift = x_shift;
        self
    }

    pub fn set_y_shift(&mut self, y_shift: f64) -> &mut Self {
        self.y_shift = y_shift;
        self
    }

    pub fn reset(&mut self) {
        self.scale = self.point * 72.0 / (RESOLUTION * 100.0);
        self.metrics = Glyph::load_metrics(&self.code).unwrap_or_else(|e| panic!("glyph.js reset: {e}"));
        self.bbox = Glyph::get_outline_bounding_box(&self.metrics.outline, self.scale, 0.0, 0.0);
    }

    pub fn get_metrics(&self) -> GlyphMetrics {
        GlyphMetrics {
            x_min: self.metrics.x_min * self.scale,
            x_max: self.metrics.x_max * self.scale,
            width: self.bbox.get_w(),
            height: self.bbox.get_h(),
        }
    }

    pub fn set_origin_x(&mut self, x: f64) {
        let bbox = self.bbox;
        let origin_x = (bbox.get_x() / bbox.get_w()).abs();
        let x_shift = (x - origin_x) * bbox.get_w();
        self.origin_shift.x = -x_shift;
    }

    pub fn set_origin_y(&mut self, y: f64) {
        let bbox = self.bbox;
        let origin_y = (bbox.get_y() / bbox.get_h()).abs();
        let y_shift = (y - origin_y) * bbox.get_h();
        self.origin_shift.y = -y_shift;
    }

    pub fn set_origin(&mut self, x: f64, y: f64) {
        self.set_origin_x(x);
        self.set_origin_y(y);
    }

    pub fn render(&mut self, ctx: &mut dyn RenderContext, x: f64, y: f64) {
        self.element.set_rendered(true);
        Element::apply_style(ctx, self.element.get_style());
        Glyph::render_outline(ctx, &self.metrics.outline, self.scale, x + self.origin_shift.x, y + self.origin_shift.y);
        Element::restore_style(ctx, self.element.get_style());
    }

    pub fn render_to_stave(&mut self, ctx: &mut dyn RenderContext, stave: &Stave, x: f64) {
        self.element.set_rendered(true);
        Element::apply_style(ctx, self.element.get_style());
        Glyph::render_outline(ctx, &self.metrics.outline, self.scale, x + self.x_shift, stave.get_y_for_glyphs() + self.y_shift);
        Element::restore_style(ctx, self.element.get_style());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_follow_split_and_number() {
        let t = tokenise("m 1 -2.5 z ");
        assert_eq!(t.len(), 5);
        assert_eq!(t[0].command, Some(b'm'));
        assert_eq!(t[2].num, -2.5);
        assert!(t[3].num.is_nan());
        assert_eq!(t[4].num, 0.0);
    }

    #[test]
    fn missing_glyph_is_bad_glyph() {
        assert_eq!(Glyph::load_metrics("nope").unwrap_err().code, "BadGlyph");
    }

    #[test]
    fn treble_clef_width_uses_the_quirky_bbox() {
        // Chrome: new Vex.Flow.Glyph('v83', 40).getMetrics().width
        let w = Glyph::new("v83", 40.0).get_metrics().width;
        assert!(w > 20.0 && w < 30.0, "{w}");
    }
}
