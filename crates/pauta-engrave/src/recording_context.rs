//! A `RenderContext` that records every call, in the shape the golden harness
//! (`tools/golden/vexflow.mjs`) logs the original `SVGContext` calls: `[jsMethodName, ...args]`,
//! property assignments as `["=lineWidth", w]`. `measureText` is logged as
//! `["measureText", text]` and answered by [`TextMeasurer`] with the font `SVGContext` would have
//! set, so format-time text widths match Chrome.

use crate::render_context::{GroupAttributes, RenderContext, SvgFontState, TextMetrics};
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
        let m = self.font.measure_text(self.measurer, text);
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
}
