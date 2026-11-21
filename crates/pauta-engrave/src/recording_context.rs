//! A `RenderContext` that records every call, in the shape the golden harness
//! (`tools/golden/vexflow.mjs`) logs the original `SVGContext` calls: `[jsMethodName, ...args]`,
//! property assignments as `["=lineWidth", w]`. `measureText` is logged as
//! `["measureText", text]` and answered by [`TextMeasurer`] with the font `SVGContext` would have
//! set, so format-time text widths match Chrome. With `record_attributes`, OSMD's direct attribute
//! writes are logged too (`["=attr", name, value]`; the golden recorder cannot see them), so a
//! replay draws text at the size OSMD set.

use crate::render_context::{GroupAttributes, RenderContext, SvgFontState, SvgViewport, TextMetrics};
use crate::text_measurer::TextMeasurer;

/// A JSON-like value: one argument of a recorded call.
#[derive(Clone, Debug, PartialEq)]
pub enum Arg {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<Arg>),
    /// Keys in insertion order.
    Obj(Vec<(String, Arg)>),
}

impl From<f64> for Arg {
    /// NaN becomes `Null`, as `JSON.stringify` writes it.
    fn from(v: f64) -> Arg {
        if v.is_finite() { Arg::Num(v) } else { Arg::Null }
    }
}

impl From<&str> for Arg {
    fn from(v: &str) -> Arg {
        Arg::Str(v.to_string())
    }
}

impl From<bool> for Arg {
    fn from(v: bool) -> Arg {
        Arg::Bool(v)
    }
}

impl<T: Into<Arg>> From<Option<T>> for Arg {
    fn from(v: Option<T>) -> Arg {
        v.map_or(Arg::Null, Into::into)
    }
}

/// One recorded call: the JS method name (or `=prop`) and its arguments.
#[derive(Clone, Debug, PartialEq)]
pub struct Call {
    pub name: String,
    pub args: Vec<Arg>,
}

/// A `measureText` result with the font it was measured in (the harness's `measures`).
#[derive(Clone, Debug, PartialEq)]
pub struct Measure {
    pub text: String,
    pub font: [String; 4],
    pub width: f64,
    pub height: f64,
}

pub struct RecordingContext {
    pub calls: Vec<Call>,
    pub measures: Vec<Measure>,
    pub font: SvgFontState,
    pub viewport: SvgViewport,
    /// Log [`RenderContext::set_attribute`] writes as `=attr` calls (off for golden comparisons).
    pub record_attributes: bool,
    measurer: &'static TextMeasurer,
}

impl Default for RecordingContext {
    fn default() -> Self {
        RecordingContext::new()
    }
}

impl RecordingContext {
    pub fn new() -> Self {
        RecordingContext {
            calls: Vec::new(),
            measures: Vec::new(),
            font: SvgFontState::default(),
            viewport: SvgViewport::default(),
            record_attributes: false,
            measurer: TextMeasurer::shared(),
        }
    }

    fn log(&mut self, name: &str, args: Vec<Arg>) {
        self.calls.push(Call { name: name.to_string(), args });
    }
}

impl RenderContext for RecordingContext {
    fn set_font(&mut self, family: &str, size: f64, weight: Option<&str>) {
        self.log("setFont", vec![family.into(), size.into(), weight.into()]);
        self.font.set_font(family, size, weight);
    }
    fn set_font_opt(&mut self, family: Option<&str>, size: f64, weight: Option<&str>) {
        self.log("setFont", vec![family.into(), size.into(), weight.into()]);
        self.font.set_font(family.unwrap_or("undefined"), size, weight);
    }
    fn set_raw_font(&mut self, font: &str) {
        self.log("setRawFont", vec![font.into()]);
        self.font.set_raw_font(font);
    }
    fn set_fill_style(&mut self, style: &str) {
        self.log("setFillStyle", vec![style.into()]);
    }
    fn set_background_fill_style(&mut self, style: &str) {
        self.log("setBackgroundFillStyle", vec![style.into()]);
    }
    fn set_stroke_style(&mut self, style: &str) {
        self.log("setStrokeStyle", vec![style.into()]);
    }
    fn set_shadow_color(&mut self, color: &str) {
        self.log("setShadowColor", vec![color.into()]);
    }
    fn set_shadow_blur(&mut self, blur: f64) {
        self.log("setShadowBlur", vec![blur.into()]);
    }
    fn set_line_width(&mut self, width: f64) {
        self.log("setLineWidth", vec![width.into()]);
    }
    fn set_line_cap(&mut self, cap: &str) {
        self.log("setLineCap", vec![cap.into()]);
    }
    fn set_line_dash(&mut self, dash: &[f64]) {
        self.log("setLineDash", vec![Arg::Arr(dash.iter().map(|&d| d.into()).collect())]);
    }

    fn rect(&mut self, x: f64, y: f64, width: f64, height: f64) {
        self.log("rect", vec![x.into(), y.into(), width.into(), height.into()]);
    }
    fn fill_rect(&mut self, x: f64, y: f64, width: f64, height: f64) {
        self.log("fillRect", vec![x.into(), y.into(), width.into(), height.into()]);
    }
    fn clear_rect(&mut self, x: f64, y: f64, width: f64, height: f64) {
        self.log("clearRect", vec![x.into(), y.into(), width.into(), height.into()]);
    }

    fn begin_path(&mut self) {
        self.log("beginPath", vec![]);
    }
    fn move_to(&mut self, x: f64, y: f64) {
        self.log("moveTo", vec![x.into(), y.into()]);
    }
    fn line_to(&mut self, x: f64, y: f64) {
        self.log("lineTo", vec![x.into(), y.into()]);
    }
    fn bezier_curve_to(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, x: f64, y: f64) {
        self.log("bezierCurveTo", vec![x1.into(), y1.into(), x2.into(), y2.into(), x.into(), y.into()]);
    }
    fn quadratic_curve_to(&mut self, x1: f64, y1: f64, x: f64, y: f64) {
        self.log("quadraticCurveTo", vec![x1.into(), y1.into(), x.into(), y.into()]);
    }
    fn arc(&mut self, x: f64, y: f64, radius: f64, start_angle: f64, end_angle: f64, anticlockwise: bool) {
        self.log(
            "arc",
            vec![x.into(), y.into(), radius.into(), start_angle.into(), end_angle.into(), anticlockwise.into()],
        );
    }
    fn close_path(&mut self) {
        self.log("closePath", vec![]);
    }
    fn fill(&mut self) {
        self.log("fill", vec![]);
    }
    fn stroke(&mut self) {
        self.log("stroke", vec![]);
    }
    fn stroke_with_attributes(&mut self, class: &str, id: Option<&str>) {
        self.log("stroke", vec![Arg::Obj(vec![("class".into(), class.into()), ("id".into(), id.into())])]);
    }

    fn fill_text(&mut self, text: &str, x: f64, y: f64) {
        self.log("fillText", vec![text.into(), x.into(), y.into()]);
    }
    fn measure_text(&mut self, text: &str) -> TextMetrics {
        self.log("measureText", vec![text.into()]);
        let m = self.measurer.measure_scaled(text, &self.font.font, self.viewport.screen_scale());
        let f = &self.font.font;
        self.measures.push(Measure {
            text: text.to_string(),
            font: [f.family.clone(), f.size.clone(), f.weight.clone(), f.style.clone()],
            width: m.width,
            height: m.height,
        });
        m
    }

    fn save(&mut self) {
        self.log("save", vec![]);
        self.font.save();
    }
    fn restore(&mut self) {
        self.log("restore", vec![]);
        self.font.restore();
    }

    fn open_group(&mut self, class: Option<&str>, id: Option<&str>, attrs: Option<GroupAttributes>) {
        let attrs = attrs.map_or(Arg::Null, |a| Arg::Obj(vec![("pointerBBox".into(), a.pointer_bbox.into())]));
        self.log("openGroup", vec![class.into(), id.into(), attrs]);
    }
    fn close_group(&mut self) {
        self.log("closeGroup", vec![]);
    }

    fn assign_line_width(&mut self, width: f64) {
        self.log("=lineWidth", vec![width.into()]);
    }
    fn assign_stroke_style(&mut self, style: &str) {
        self.log("=strokeStyle", vec![style.into()]);
    }
    fn assign_line_cap(&mut self, cap: &str) {
        self.log("=lineCap", vec![cap.into()]);
    }

    fn scale(&mut self, x: f64, y: f64) {
        self.log("scale", vec![x.into(), y.into()]);
        (self.viewport.scale_x, self.viewport.scale_y) = (x, y);
    }
    /// Not logged: `Renderer.resize` calls it on the renderer's own context, which a recording
    /// proxy around the backend's context does not see.
    fn resize(&mut self, width: f64, height: f64) {
        (self.viewport.width, self.viewport.height) = (width, height);
    }
    fn set_attribute(&mut self, name: &str, value: &str) {
        if self.record_attributes {
            self.log("=attr", vec![name.into(), value.into()]);
        }
        self.font.set_attribute(name, value);
    }
}

/// Plays recorded calls into another context (the debug raster backend draws a run this way).
/// Fails on a call name it does not know or arguments of the wrong shape.
pub fn replay(calls: &[Call], ctx: &mut dyn RenderContext) -> Result<(), String> {
    for call in calls {
        let bad = || format!("cannot replay {}{:?}", call.name, call.args);
        let num = |i: usize| match call.args.get(i) {
            Some(Arg::Num(n)) => Ok(*n),
            Some(Arg::Null) | None => Ok(f64::NAN),
            _ => Err(bad()),
        };
        let text = |i: usize| match call.args.get(i) {
            Some(Arg::Str(s)) => Ok(Some(s.as_str())),
            Some(Arg::Null) | None => Ok(None),
            _ => Err(bad()),
        };
        let str = |i: usize| text(i)?.ok_or_else(bad);
        match call.name.as_str() {
            "setFont" => ctx.set_font(str(0)?, num(1)?, text(2)?),
            "setRawFont" => ctx.set_raw_font(str(0)?),
            "setFillStyle" => ctx.set_fill_style(str(0)?),
            "setBackgroundFillStyle" => ctx.set_background_fill_style(str(0)?),
            "setStrokeStyle" => ctx.set_stroke_style(str(0)?),
            "setShadowColor" => ctx.set_shadow_color(str(0)?),
            "setShadowBlur" => ctx.set_shadow_blur(num(0)?),
            "setLineWidth" => ctx.set_line_width(num(0)?),
            "setLineCap" => ctx.set_line_cap(str(0)?),
            "setLineDash" => match call.args.first() {
                Some(Arg::Arr(a)) => {
                    let dash = a.iter().map(|d| if let Arg::Num(n) = d { *n } else { f64::NAN }).collect::<Vec<_>>();
                    ctx.set_line_dash(&dash);
                }
                _ => return Err(bad()),
            },
            "rect" => ctx.rect(num(0)?, num(1)?, num(2)?, num(3)?),
            "fillRect" => ctx.fill_rect(num(0)?, num(1)?, num(2)?, num(3)?),
            "clearRect" => ctx.clear_rect(num(0)?, num(1)?, num(2)?, num(3)?),
            "beginPath" => ctx.begin_path(),
            "moveTo" => ctx.move_to(num(0)?, num(1)?),
            "lineTo" => ctx.line_to(num(0)?, num(1)?),
            "bezierCurveTo" => ctx.bezier_curve_to(num(0)?, num(1)?, num(2)?, num(3)?, num(4)?, num(5)?),
            "quadraticCurveTo" => ctx.quadratic_curve_to(num(0)?, num(1)?, num(2)?, num(3)?),
            "arc" => {
                let anticlockwise = matches!(call.args.get(5), Some(Arg::Bool(true)));
                ctx.arc(num(0)?, num(1)?, num(2)?, num(3)?, num(4)?, anticlockwise);
            }
            "closePath" => ctx.close_path(),
            "fill" => ctx.fill(),
            "stroke" => match call.args.first() {
                Some(Arg::Obj(o)) => {
                    let get = |k: &str| o.iter().find(|(kk, _)| kk == k).and_then(|(_, v)| match v {
                        Arg::Str(s) => Some(s.as_str()),
                        _ => None,
                    });
                    ctx.stroke_with_attributes(get("class").unwrap_or(""), get("id"));
                }
                _ => ctx.stroke(),
            },
            "fillText" => ctx.fill_text(str(0)?, num(1)?, num(2)?),
            "measureText" => {
                ctx.measure_text(str(0)?);
            }
            "save" => ctx.save(),
            "restore" => ctx.restore(),
            "openGroup" => {
                let attrs = match call.args.get(2) {
                    Some(Arg::Obj(o)) => Some(GroupAttributes {
                        pointer_bbox: o.iter().any(|(k, v)| k == "pointerBBox" && *v == Arg::Bool(true)),
                    }),
                    _ => None,
                };
                ctx.open_group(text(0)?, text(1)?, attrs);
            }
            "closeGroup" => ctx.close_group(),
            "=lineWidth" => ctx.assign_line_width(num(0)?),
            "=strokeStyle" => ctx.assign_stroke_style(str(0)?),
            "=lineCap" => ctx.assign_line_cap(str(0)?),
            "=attr" => ctx.set_attribute(str(0)?, str(1)?),
            "scale" => ctx.scale(num(0)?, num(1)?),
            "resize" => ctx.resize(num(0)?, num(1)?),
            _ => return Err(bad()),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_js_names_and_tracks_the_font() {
        let mut ctx = RecordingContext::new();
        ctx.save();
        ctx.set_font("Arial", 12.0, None);
        ctx.open_group(Some("clef"), None, None);
        ctx.restore();
        ctx.assign_line_width(2.0);
        assert_eq!(ctx.calls[1], Call { name: "setFont".into(), args: vec!["Arial".into(), Arg::Num(12.0), Arg::Null] });
        assert_eq!(ctx.calls[2].args, vec![Arg::Str("clef".into()), Arg::Null, Arg::Null]);
        assert_eq!(ctx.calls[4].name, "=lineWidth");
        assert_eq!(ctx.font.font.size, "10pt");
    }

    #[test]
    fn replay_reproduces_the_calls() {
        let mut a = RecordingContext::new();
        a.save();
        a.set_font("Arial", 12.0, Some("bold"));
        a.open_group(Some("g"), Some("id"), Some(GroupAttributes { pointer_bbox: true }));
        a.begin_path();
        a.move_to(1.0, f64::NAN);
        a.arc(1.0, 2.0, 3.0, 0.0, 1.0, true);
        a.stroke_with_attributes("stem", None);
        a.set_line_dash(&[1.0, 2.0]);
        a.fill_text("x", 1.0, 2.0);
        a.measure_text("x");
        a.assign_line_width(2.0);
        a.close_group();
        a.restore();
        let mut b = RecordingContext::new();
        replay(&a.calls, &mut b).unwrap();
        assert_eq!(a.calls, b.calls);
        assert!(replay(&[Call { name: "nope".into(), args: vec![] }], &mut b).is_err());
    }
}
