//! The drawing interface VexFlow renders through, replacing `src/svgcontext.js`,
//! `src/canvascontext.js` and `src/raphaelcontext.js` (VexFlow 1.2.93 + OSMD VexFlowPatch).
//!
//! The methods are the ones the ported code calls, named after the JS ones. Where VexFlow
//! branches on the backend (`if (ctx.svg)` in `stem.js`) the port takes the SVG branch: OSMD
//! (and piano-practice) render with the SVG backend, and the goldens come from `SVGContext`.
//!
//! `SvgFontState` reproduces how `SVGContext` keeps its font, so every backend measures and
//! draws text with the same CSS font VexFlow would have set on an SVG `<text>`.

use crate::text_measurer::TextMeasurer;

/// The result of `measureText`: SVG `getBBox()` of the text.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TextMetrics {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// The `attrs` argument of `openGroup` (only `pointerBBox` is used).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GroupAttributes {
    pub pointer_bbox: bool,
}

pub trait RenderContext {
    /// `setFont(family, size, weight)`; `weight` is `undefined` when `None`.
    fn set_font(&mut self, family: &str, size: f64, weight: Option<&str>);
    /// `setFont(family, size, weight)` where `family` may be `undefined` (`None`; TabSlide's
    /// font has none). SVGContext writes it as "undefined", which is what the default does.
    fn set_font_opt(&mut self, family: Option<&str>, size: f64, weight: Option<&str>) {
        self.set_font(family.unwrap_or("undefined"), size, weight);
    }
    /// `setRawFont("10pt Arial")`.
    fn set_raw_font(&mut self, font: &str);
    fn set_fill_style(&mut self, style: &str);
    fn set_background_fill_style(&mut self, style: &str);
    fn set_stroke_style(&mut self, style: &str);
    fn set_shadow_color(&mut self, color: &str);
    fn set_shadow_blur(&mut self, blur: f64);
    fn set_line_width(&mut self, width: f64);
    fn set_line_cap(&mut self, cap: &str);
    fn set_line_dash(&mut self, dash: &[f64]);

    fn rect(&mut self, x: f64, y: f64, width: f64, height: f64);
    fn fill_rect(&mut self, x: f64, y: f64, width: f64, height: f64);
    fn clear_rect(&mut self, x: f64, y: f64, width: f64, height: f64);

    fn begin_path(&mut self);
    fn move_to(&mut self, x: f64, y: f64);
    fn line_to(&mut self, x: f64, y: f64);
    fn bezier_curve_to(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, x: f64, y: f64);
    fn quadratic_curve_to(&mut self, x1: f64, y1: f64, x: f64, y: f64);
    fn arc(&mut self, x: f64, y: f64, radius: f64, start_angle: f64, end_angle: f64, anticlockwise: bool);
    fn close_path(&mut self);
    fn fill(&mut self);
    fn stroke(&mut self);
    /// `stroke({ class, id })`: the SVG backend puts them on the `<path>` (stems use it).
    fn stroke_with_attributes(&mut self, class: &str, id: Option<&str>);

    fn fill_text(&mut self, text: &str, x: f64, y: f64);
    fn measure_text(&mut self, text: &str) -> TextMetrics;

    fn save(&mut self);
    fn restore(&mut self);

    /// `openGroup(cls, id, attrs)`. `class` and `id` are passed without the `vf-` prefix the SVG
    /// backend adds. This is how drawn shapes are tied to the element (note, stem, beam, ...)
    /// that drew them.
    fn open_group(&mut self, class: Option<&str>, id: Option<&str>, attrs: Option<GroupAttributes>);
    fn close_group(&mut self);

    /// JS property assignment `ctx.lineWidth = w`. On `SVGContext` it changes the width of
    /// later strokes without touching the `stroke-width` attribute state.
    fn assign_line_width(&mut self, width: f64);
    /// `ctx.strokeStyle = s`: no effect on `SVGContext`.
    fn assign_stroke_style(&mut self, style: &str);
    /// `ctx.lineCap = c`: no effect on `SVGContext`.
    fn assign_line_cap(&mut self, cap: &str);

    /// `scale(x, y)` (OSMD's backends call it for the zoom; VexFlow never does).
    fn scale(&mut self, _x: f64, _y: f64) {}
    /// `resize(width, height)`, as `Renderer.resize` calls it on the context.
    fn resize(&mut self, _width: f64, _height: f64) {}
    /// `ctx.attributes[name] = value` (and `ctx.state[name]`): OSMD's SVG backend writes the
    /// attribute objects of `SVGContext` directly (text colour, `font-size` in px, font weight
    /// and style, `fill-opacity`). A call-recording proxy does not see these writes, so
    /// recording contexts do not log them.
    fn set_attribute(&mut self, _name: &str, _value: &str) {}
}

/// The CSS font of an SVG `<text>`, as `SVGContext` would set its attributes.
#[derive(Clone, Debug, PartialEq)]
pub struct CssFont {
    pub family: String,
    /// The `font-size` attribute: `"10pt"`, `"12px"` or a bare number (user units = px).
    pub size: String,
    pub weight: String,
    pub style: String,
}

impl Default for CssFont {
    /// `SVGContext`'s initial `attributes`.
    fn default() -> Self {
        CssFont {
            family: "Arial".to_string(),
            size: "10pt".to_string(),
            weight: "normal".to_string(),
            style: "normal".to_string(),
        }
    }
}

impl CssFont {
    /// The font size in px. `pt` is 4/3 px; numbers without a unit are px. Like the browser,
    /// only the leading number counts.
    pub fn size_px(&self) -> f64 {
        let s = self.size.trim();
        let end = s
            .char_indices()
            .find(|&(i, c)| !(c.is_ascii_digit() || c == '.' || (i == 0 && (c == '-' || c == '+'))))
            .map_or(s.len(), |(i, _)| i);
        let value: f64 = s[..end].parse().unwrap_or(f64::NAN);
        match s[end..].trim() {
            "pt" => value * 4.0 / 3.0,
            "" | "px" => value,
            "em" | "rem" => value * 16.0,
            _ => f64::NAN,
        }
    }
}

/// `SVGContext`'s font bookkeeping: `setFont`, `setRawFont`, `save`, `restore`.
#[derive(Clone, Debug, Default)]
pub struct SvgFontState {
    pub font: CssFont,
    stack: Vec<CssFont>,
}

impl SvgFontState {
    pub fn set_font(&mut self, family: &str, size: f64, weight: Option<&str>) {
        let mut bold = false;
        let mut italic = false;
        let mut weight = weight.map(str::to_string);
        if let Some(w) = weight.as_mut() {
            if w.contains("italic") {
                *w = w.replace("italic", "");
                italic = true;
            }
            if w.contains("bold") {
                *w = w.replace("bold", "");
                bold = true;
            }
            *w = w.replace(' ', "");
        }
        let weight = if bold {
            "bold".to_string()
        } else {
            match weight {
                None => "normal".to_string(),
                Some(w) if w.is_empty() => "normal".to_string(),
                Some(w) => w,
            }
        };
        self.font = CssFont {
            family: family.to_string(),
            size: format!("{}pt", crate::vex::js_number_to_string(size)),
            weight,
            style: if italic { "italic" } else { "normal" }.to_string(),
        };
    }

    /// `setRawFont`: only size and family (the first two words) change.
    pub fn set_raw_font(&mut self, font: &str) {
        let font = font.trim();
        let parts: Vec<&str> = font.split(' ').collect();
        self.font.family = parts.get(1).map_or("undefined", |s| s).to_string();
        self.font.size = parts[0].to_string();
    }

    pub fn save(&mut self) {
        self.stack.push(self.font.clone());
    }

    pub fn restore(&mut self) {
        if let Some(f) = self.stack.pop() {
            self.font = f;
        }
    }

    /// A direct write to one of `SVGContext`'s font attributes (see
    /// [`RenderContext::set_attribute`]); other names are ignored.
    pub fn set_attribute(&mut self, name: &str, value: &str) {
        match name {
            "font-family" => self.font.family = value.to_string(),
            "font-size" => self.font.size = value.to_string(),
            "font-weight" => self.font.weight = value.to_string(),
            "font-style" => self.font.style = value.to_string(),
            _ => {}
        }
    }

    pub fn measure_text(&self, measurer: &TextMeasurer, text: &str) -> TextMetrics {
        measurer.measure(text, &self.font)
    }
}

/// The outer `<svg>` of an `SVGContext`: `resize` sets its `width` and `height`, `scale` its
/// `viewBox` (`width / x`, `height / y`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SvgViewport {
    pub width: f64,
    pub height: f64,
    pub scale_x: f64,
    pub scale_y: f64,
}

impl Default for SvgViewport {
    /// Before the first `resize` there is no `viewBox`.
    fn default() -> Self {
        SvgViewport { width: f64::NAN, height: f64::NAN, scale_x: 1.0, scale_y: 1.0 }
    }
}

impl SvgViewport {
    /// The scale from user units to screen pixels (`xMidYMid meet`). Chrome lays the `<svg>` out
    /// in LayoutUnits (1/64 px, truncated) while the `viewBox` keeps the exact size, so a
    /// fractional page height scales by slightly less than 1, which changes text sizes (see
    /// [`TextMeasurer::measure_scaled`]).
    pub fn screen_scale(&self) -> f32 {
        let layout_unit = |v: f64| ((v as f32) * 64.0) as i32 as f32 / 64.0;
        let (vb_w, vb_h) = ((self.width / self.scale_x) as f32, (self.height / self.scale_y) as f32);
        if !(vb_w > 0.0 && vb_h > 0.0) {
            return 1.0;
        }
        (layout_unit(self.width) / vb_w).min(layout_unit(self.height) / vb_h)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_font_normalises_weight_like_svgcontext() {
        let mut s = SvgFontState::default();
        s.set_font("Times", 10.0, Some("bold italic"));
        assert_eq!(s.font.weight, "bold");
        assert_eq!(s.font.style, "italic");
        assert_eq!(s.font.size, "10pt");
        s.set_font("Arial", 10.0 / 1.4, Some(""));
        assert_eq!(s.font.weight, "normal");
        assert_eq!(s.font.size, "7.142857142857143pt");
        s.set_raw_font("12px Arial");
        assert_eq!(s.font.size_px(), 12.0);
        assert_eq!(s.font.family, "Arial");
    }
}
