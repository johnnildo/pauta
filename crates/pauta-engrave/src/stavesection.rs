//! Port of `src/stavesection.js` (VexFlow 1.2.93 + OSMD VexFlowPatch, which sizes the box from
//! the measured text height).

use crate::element::Element;
use crate::render_context::RenderContext;
use crate::stave::{Stave, StaveFont};
use crate::stavemodifier::{StaveModifier, StaveModifierKind};
use crate::vex::truthy;

/// The StaveSection part of a [`StaveModifier`]; `x` is the base field.
#[derive(Clone, Debug, PartialEq)]
pub struct StaveSection {
    pub section: String,
    /// Set by `setShiftX`, never read (`draw` takes its shift as an argument).
    pub shift_x: f64,
    pub shift_y: f64,
    pub font: StaveFont,
}

fn section(m: &StaveModifier) -> &StaveSection {
    match &m.kind {
        StaveModifierKind::StaveSection(s) => s,
        _ => unreachable!("not a StaveSection"),
    }
}

impl StaveSection {
    pub const CATEGORY: &'static str = "stavesection";

    /// `new StaveSection(section, x, shift_y)`.
    #[allow(clippy::new_ret_no_self)]
    pub fn new(section: &str, x: f64, shift_y: f64) -> StaveModifier {
        let element = Element::with_type("StaveSection");
        let payload = StaveSection {
            section: section.to_string(),
            shift_x: 0.0,
            shift_y,
            font: StaveFont { family: "sans-serif".to_string(), size: 12.0, weight: "bold".to_string() },
        };
        let mut m = StaveModifier::from_parts(element, StaveModifierKind::StaveSection(Box::new(payload)));
        m.set_width(16.0);
        m.x = x;
        m
    }

    pub fn get_category(&self) -> &'static str {
        StaveSection::CATEGORY
    }

    pub fn set_stave_section(&mut self, section: &str) -> &mut Self {
        self.section = section.to_string();
        self
    }

    pub fn set_shift_x(&mut self, x: f64) -> &mut Self {
        self.shift_x = x;
        self
    }

    pub fn set_shift_y(&mut self, y: f64) -> &mut Self {
        self.shift_y = y;
        self
    }

    pub fn draw(m: &mut StaveModifier, stave: &Stave, shift_x: f64, ctx: &mut dyn RenderContext) {
        m.element.set_rendered(true);
        let s = section(m);

        ctx.save();
        ctx.assign_line_width(2.0);
        ctx.set_font(&s.font.family, s.font.size, Some(&s.font.weight));
        let text_measurements = ctx.measure_text(&s.section);
        let text_width = text_measurements.width;
        let mut text_height = text_measurements.height;
        // SVG's bbox has neither `emHeightAscent` nor `fontBoundingBoxAscent`: a zero height
        // (empty text) becomes `undefined + 3`.
        if !truthy(text_height) {
            text_height = f64::NAN;
        }
        let mut width = text_width + 6.0;
        if width < 18.0 {
            width = 18.0;
        }
        let height = text_height + s.font.size / 10.0;
        let y = stave.get_y_for_top_text(3.0) + 19.0 - (height * 1.15) + s.shift_y;
        let mut x = m.x + shift_x;
        ctx.begin_path();
        ctx.assign_line_width(2.0);
        ctx.rect(x, y + text_height / 4.0, width, height);
        ctx.stroke();
        x += (width - text_width) / 2.0;
        ctx.fill_text(&s.section, x, y + height);
        ctx.restore();
    }
}
