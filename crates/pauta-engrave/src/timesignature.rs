//! Port of `src/timesignature.js` (VexFlow 1.2.93 + OSMD VexFlowPatch).
//!
//! JS builds a numeric signature as a `v0` Glyph with `topGlyphs`/`botGlyphs` and overridden
//! `getMetrics`/`renderToStave`; here that is [`TimeSig`] with [`TimeSigDigits`].

use crate::element::Element;
use crate::glyph::{Glyph, GlyphMetrics};
use crate::render_context::RenderContext;
use crate::stave::Stave;
use crate::stavemodifier::{Position, StaveModifier, StaveModifierKind};
use crate::vex::{self, RuntimeError, truthy};

/// The digits of a numeric signature, with what the JS closure captured.
#[derive(Clone, Debug, PartialEq)]
pub struct TimeSigDigits {
    pub top_glyphs: Vec<Glyph>,
    pub bot_glyphs: Vec<Glyph>,
    pub x_min: f64,
    pub width: f64,
    pub top_start_x: f64,
    pub bot_start_x: f64,
}

/// What `parseTimeSpec` returns.
#[derive(Clone, Debug, PartialEq)]
pub struct TimeSig {
    /// `undefined` for numeric signatures.
    pub line: Option<f64>,
    pub num: bool,
    pub glyph: Glyph,
    pub digits: Option<TimeSigDigits>,
}

impl TimeSig {
    /// `timeSig.glyph.getMetrics()`; the numeric override has no height (NaN).
    pub fn get_metrics(&self) -> GlyphMetrics {
        match &self.digits {
            Some(d) => GlyphMetrics { x_min: d.x_min, x_max: d.x_min + d.width, width: d.width, height: f64::NAN },
            None => self.glyph.get_metrics(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TimeSignature {
    pub validate_args: bool,
    /// NaN when constructed without a spec.
    pub point: f64,
    pub top_line: f64,
    pub bottom_line: f64,
    pub time_sig: Option<TimeSig>,
}

fn ts(m: &StaveModifier) -> &TimeSignature {
    match &m.kind {
        StaveModifierKind::TimeSignature(t) => t,
        _ => unreachable!("not a TimeSignature"),
    }
}

fn ts_mut(m: &mut StaveModifier) -> &mut TimeSignature {
    match &mut m.kind {
        StaveModifierKind::TimeSignature(t) => t,
        _ => unreachable!("not a TimeSignature"),
    }
}

fn assert_is_valid_fraction(time_spec: &str) -> vex::Result<()> {
    let numbers: Vec<&str> = time_spec.split('/').filter(|n| !n.is_empty()).collect();

    if numbers.len() != 2 {
        return Err(RuntimeError::new(
            "BadTimeSignature",
            format!("Invalid time spec: {time_spec}. Must be in the form \"<numerator>/<denominator>\""),
        ));
    }

    for number in numbers {
        if vex::js_number(number).is_nan() {
            return Err(RuntimeError::new(
                "BadTimeSignature",
                format!("Invalid time spec: {time_spec}. Must contain two valid numbers."),
            ));
        }
    }
    Ok(())
}

impl TimeSignature {
    pub const CATEGORY: &'static str = "timesignatures";

    /// `TimeSignature.glyphs[spec]` (code, point, line).
    pub fn glyphs(spec: &str) -> Option<(&'static str, f64, f64)> {
        match spec {
            "C" => Some(("v41", 40.0, 2.0)),
            "C|" => Some(("vb6", 40.0, 2.0)),
            _ => None,
        }
    }

    /// `new TimeSignature(timeSpec = null, customPadding = 15, validate_args = true)`.
    #[allow(clippy::new_ret_no_self)]
    pub fn new(time_spec: Option<&str>, custom_padding: Option<f64>, validate_args: Option<bool>) -> vex::Result<StaveModifier> {
        let element = Element::with_type("TimeSignature");
        let payload = TimeSignature {
            validate_args: validate_args.unwrap_or(true),
            point: f64::NAN,
            top_line: f64::NAN,
            bottom_line: f64::NAN,
            time_sig: None,
        };
        let mut m = StaveModifier::from_parts(element, StaveModifierKind::TimeSignature(Box::new(payload)));

        let Some(time_spec) = time_spec else { return Ok(m) };

        let padding = custom_padding.unwrap_or(15.0);

        let t = ts_mut(&mut m);
        t.point = 40.0;
        t.top_line = 2.0;
        t.bottom_line = 4.0;
        m.set_position(Position::Begin);
        ts_mut(&mut m).set_time_sig(time_spec)?;
        let width = ts(&m).time_sig.as_ref().expect("just set").get_metrics().width;
        m.set_width(width);
        m.set_padding(padding);
        Ok(m)
    }

    pub fn get_category(&self) -> &'static str {
        TimeSignature::CATEGORY
    }

    pub fn parse_time_spec(&self, time_spec: &str) -> vex::Result<TimeSig> {
        if let Some((code, point, line)) = TimeSignature::glyphs(time_spec) {
            return Ok(TimeSig { line: Some(line), num: false, glyph: Glyph::new(code, point), digits: None });
        }

        if self.validate_args {
            assert_is_valid_fraction(time_spec)?;
        }

        let mut parts = time_spec.split('/').map(|number| number.chars().map(String::from).collect::<Vec<_>>());
        let top_digits = parts.next().unwrap_or_default();
        let bot_digits = parts.next().unwrap_or_default();

        self.make_time_signature_glyph(&top_digits, &bot_digits)
    }

    pub fn make_time_signature_glyph(&self, top_digits: &[String], bot_digits: &[String]) -> vex::Result<TimeSig> {
        let glyph = Glyph::try_new("v0", self.point)?;

        let mut top_glyphs = Vec::new();
        let mut top_width = 0.0;
        for num in top_digits {
            let top_glyph = Glyph::try_new(&format!("v{num}"), self.point)?;
            top_width += top_glyph.get_metrics().width;
            top_glyphs.push(top_glyph);
        }

        let mut bot_glyphs = Vec::new();
        let mut bot_width = 0.0;
        for num in bot_digits {
            let bot_glyph = Glyph::try_new(&format!("v{num}"), self.point)?;
            bot_width += bot_glyph.get_metrics().width;
            bot_glyphs.push(bot_glyph);
        }

        let width = if top_width > bot_width { top_width } else { bot_width };
        let x_min = glyph.get_metrics().x_min;

        let top_start_x = (width - top_width) / 2.0;
        let bot_start_x = (width - bot_width) / 2.0;

        Ok(TimeSig {
            line: None,
            num: true,
            glyph,
            digits: Some(TimeSigDigits { top_glyphs, bot_glyphs, x_min, width, top_start_x, bot_start_x }),
        })
    }

    pub fn get_time_sig(&self) -> Option<&TimeSig> {
        self.time_sig.as_ref()
    }

    pub fn set_time_sig(&mut self, time_spec: &str) -> vex::Result<&mut Self> {
        self.time_sig = Some(self.parse_time_spec(time_spec)?);
        Ok(self)
    }

    /// The numeric glyph's `renderToStave` override.
    fn render_digits(&mut self, ctx: &mut dyn RenderContext, stave: &Stave, x: f64) {
        let top_line = self.top_line;
        let bottom_line = self.bottom_line;
        let digits = self.time_sig.as_mut().and_then(|t| t.digits.as_mut()).expect("numeric signature");

        let mut start_x = x + digits.top_start_x;
        for glyph in &digits.top_glyphs {
            Glyph::render_outline(ctx, &glyph.metrics.outline, glyph.scale, start_x + glyph.x_shift, stave.get_y_for_line(top_line));
            start_x += glyph.get_metrics().width;
        }

        start_x = x + digits.bot_start_x;
        for glyph in &mut digits.bot_glyphs {
            // `glyph.line` is undefined: the y shift becomes NaN and is never used.
            StaveModifier::place_glyph_on_line(glyph, stave, f64::NAN);
            Glyph::render_outline(ctx, &glyph.metrics.outline, glyph.scale, start_x + glyph.x_shift, stave.get_y_for_line(bottom_line));
            start_x += glyph.get_metrics().width;
        }
    }

    pub fn draw(m: &mut StaveModifier, stave: &Stave, ctx: &mut dyn RenderContext) {
        if !truthy(m.x) {
            panic!("timesignature.js draw: Can't draw time signature without x.");
        }
        m.element.set_rendered(true);
        let x = m.x;
        let t = ts_mut(m);
        let time_sig = t.time_sig.as_mut().expect("timesignature.js draw: no time signature set");
        StaveModifier::place_glyph_on_line(&mut time_sig.glyph, stave, time_sig.line.unwrap_or(f64::NAN));
        ctx.open_group(Some("timesignature"), None, None);
        if time_sig.digits.is_some() {
            t.render_digits(ctx, stave, x);
        } else {
            time_sig.glyph.render_to_stave(ctx, stave, x);
        }
        ctx.close_group();
    }
}

/// From `tests/timesignature_tests.js` "Time Signature Parser".
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parser() {
        let m = TimeSignature::new(None, None, None).unwrap();
        let t = ts(&m);
        for bad in ["asdf", "123/", "/10", "/", "4567", "C+"] {
            assert_eq!(t.parse_time_spec(bad).unwrap_err().code, "BadTimeSignature", "{bad}");
        }
        for good in ["4/4", "10/12", "1/8", "1234567890/1234567890", "C", "C|"] {
            t.parse_time_spec(good).unwrap();
        }
    }

    #[test]
    fn numeric_width_is_the_wider_row() {
        let m = TimeSignature::new(Some("12/8"), None, None).unwrap();
        let d = ts(&m).time_sig.as_ref().unwrap().digits.as_ref().unwrap();
        assert_eq!(m.width, d.width);
        assert!(d.bot_start_x > 0.0 && d.top_start_x == 0.0);
        assert_eq!(m.padding, 15.0);
    }
}
