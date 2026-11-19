//! Port of `src/clef.js` (VexFlow 1.2.93 + OSMD VexFlowPatch).
//!
//! An unknown clef type, size or annotation is a TypeError in JS (`Clef.types[type]` is
//! undefined); here it panics.

use crate::element::Element;
use crate::glyph::Glyph;
use crate::render_context::RenderContext;
use crate::stave::Stave;
use crate::stavemodifier::{Position, StaveModifier, StaveModifierKind};
use crate::vex::truthy;

/// An entry of `Clef.types`, plus the `point` that `setType` writes into its copy.
#[derive(Clone, Debug, PartialEq)]
pub struct ClefType {
    pub code: &'static str,
    pub line: Option<f64>,
    pub point: f64,
}

/// `this.annotation`.
#[derive(Clone, Debug, PartialEq)]
pub struct ClefAnnotation {
    pub code: &'static str,
    pub point: f64,
    pub line: f64,
    pub x_shift: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Clef {
    pub type_: String,
    pub clef: ClefType,
    pub size: String,
    pub glyph: Glyph,
    pub annotation: Option<ClefAnnotation>,
    /// Kept from an earlier `setType` with annotation, as in JS; only drawn with `annotation`.
    pub attachment: Option<Glyph>,
}

fn clef(m: &StaveModifier) -> &Clef {
    match &m.kind {
        StaveModifierKind::Clef(c) => c,
        _ => unreachable!("not a Clef"),
    }
}

fn clef_mut(m: &mut StaveModifier) -> &mut Clef {
    match &mut m.kind {
        StaveModifierKind::Clef(c) => c,
        _ => unreachable!("not a Clef"),
    }
}

impl Clef {
    pub const CATEGORY: &'static str = "clefs";

    /// `Clef.types[type]` (code, default line).
    pub fn types(type_: &str) -> Option<(&'static str, Option<f64>)> {
        Some(match type_ {
            "treble" => ("v83", Some(3.0)),
            "bass" => ("v79", Some(1.0)),
            "alto" => ("vad", Some(2.0)),
            "tenor" => ("vad", Some(1.0)),
            "percussion" => ("v59", Some(2.0)),
            "soprano" => ("vad", Some(4.0)),
            "mezzo-soprano" => ("vad", Some(3.0)),
            "baritone-c" => ("vad", Some(0.0)),
            "baritone-f" => ("v79", Some(2.0)),
            "subbass" => ("v79", Some(0.0)),
            "french" => ("v83", Some(4.0)),
            "tab" => ("v2f", None),
            _ => return None,
        })
    }

    /// `Clef.sizes[size]` (point, width).
    pub fn sizes(size: &str) -> Option<(f64, f64)> {
        match size {
            "default" => Some((40.0, 26.0)),
            "small" => Some((32.0, 20.0)),
            _ => None,
        }
    }

    /// `Clef.annotations[annotation]`: code, then point, line and x shift for a size and clef.
    pub fn annotations(annotation: &str, size: &str, clef: &str) -> Option<(&'static str, f64, f64, f64)> {
        let (point, line, x_shift) = match (annotation, size, clef) {
            ("8va", "default", "treble") => (20.0, -1.2, 11.0),
            ("8va", "small", "treble") => (18.0, -0.4, 8.0),
            ("8vb", "default", "treble") => (20.0, 6.3, 10.0),
            ("8vb", "default", "bass") => (20.0, 4.0, 1.0),
            ("8vb", "small", "treble") => (18.0, 5.8, 6.0),
            ("8vb", "small", "bass") => (18.0, 3.5, 0.5),
            _ => return None,
        };
        Some(("v8", point, line, x_shift))
    }

    /// `new Clef(type, size, annotation)`.
    #[allow(clippy::new_ret_no_self)]
    pub fn new(type_: &str, size: Option<&str>, annotation: Option<&str>) -> StaveModifier {
        let element = Element::with_type("Clef");
        let payload = Clef::build(type_, size, annotation, None);
        let mut m = StaveModifier::from_parts(element, StaveModifierKind::Clef(Box::new(payload)));
        m.set_position(Position::Begin);
        let width = Clef::sizes(&clef(&m).size).expect("clef size checked in setType").1;
        m.set_width(width);
        m
    }

    fn build(type_: &str, size: Option<&str>, annotation: Option<&str>, attachment: Option<Glyph>) -> Clef {
        let (code, line) = Clef::types(type_).unwrap_or_else(|| panic!("clef.js setType: unknown clef type {type_}"));
        let size = size.unwrap_or("default").to_string();
        let (point, _) = Clef::sizes(&size).unwrap_or_else(|| panic!("clef.js setType: unknown clef size {size}"));
        let clef = ClefType { code, line, point };
        let glyph = Glyph::new(clef.code, clef.point);

        let mut c = Clef { type_: type_.to_string(), clef, size, glyph, annotation: None, attachment };
        if let Some(annotation) = annotation {
            let (code, point, line, x_shift) = Clef::annotations(annotation, &c.size, &c.type_)
                .unwrap_or_else(|| panic!("clef.js setType: no {annotation} attachment for {} {}", c.size, c.type_));
            c.annotation = Some(ClefAnnotation { code, point, line, x_shift });
            let mut attachment = Glyph::new(code, point);
            attachment.metrics.x_max = 0.0;
            attachment.set_x_shift(x_shift);
            c.attachment = Some(attachment);
        }
        c
    }

    pub fn get_category(&self) -> &'static str {
        Clef::CATEGORY
    }

    /// `setType(type, size, annotation)`. The width stays the one the constructor set.
    pub fn set_type(&mut self, type_: &str, size: Option<&str>, annotation: Option<&str>) -> &mut Self {
        *self = Clef::build(type_, size, annotation, self.attachment.take());
        self
    }

    /// JS throws for a tab clef without stave; a modifier here always has one.
    pub fn get_width(m: &StaveModifier) -> f64 {
        m.width
    }

    /// Tab clefs scale to the stave's line count. Only the point changes; the glyph keeps its
    /// scale, as in JS.
    pub fn set_stave(&mut self, stave: &Stave) {
        if self.type_ != "tab" {
            return;
        }
        let num_lines = stave.get_options().num_lines;
        let (glyph_scale, glyph_offset) = match num_lines as i64 {
            8 => (55.0, 14.0),
            7 => (47.0, 8.0),
            6 => (40.0, 1.0),
            5 => (30.0, -6.0),
            4 => (23.0, -12.0),
            3 => (16.0, -18.0),
            _ => panic!("clef.js setStave: Invalid number of lines: {num_lines}"),
        };
        self.glyph.set_point(glyph_scale);
        self.glyph.set_y_shift(glyph_offset);
    }

    pub fn draw(m: &mut StaveModifier, stave: &Stave, ctx: &mut dyn RenderContext) {
        if !truthy(m.x) {
            panic!("clef.js draw: Can't draw clef without x.");
        }
        m.element.set_rendered(true);
        let x = m.x;
        let c = clef_mut(m);

        if let Some(line) = c.clef.line {
            StaveModifier::place_glyph_on_line(&mut c.glyph, stave, line);
        }

        ctx.open_group(Some("clef"), None, None);
        c.glyph.render_to_stave(ctx, stave, x);

        if let Some(annotation) = &c.annotation {
            let attachment = c.attachment.as_mut().expect("set with the annotation");
            StaveModifier::place_glyph_on_line(attachment, stave, annotation.line);
            attachment.render_to_stave(ctx, stave, x);
        }
        ctx.close_group();
    }
}
