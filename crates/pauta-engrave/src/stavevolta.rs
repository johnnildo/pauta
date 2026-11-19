//! Port of `src/stavevolta.js` (VexFlow 1.2.93 + OSMD VexFlowPatch, which stops adding the x
//! shift to the width).

use crate::element::Element;
use crate::render_context::RenderContext;
use crate::stave::{Stave, StaveFont};
use crate::stavemodifier::{StaveModifier, StaveModifierKind};

/// `Volta.type`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum VoltaType {
    None = 1,
    Begin = 2,
    Mid = 3,
    End = 4,
    BeginEnd = 5,
}

impl VoltaType {
    pub fn from_value(v: f64) -> Option<VoltaType> {
        use VoltaType::*;
        [None, Begin, Mid, End, BeginEnd].into_iter().find(|&t| f64::from(t as i32) == v)
    }
}

/// The Volta part of a [`StaveModifier`]; `x` is the base field.
#[derive(Clone, Debug, PartialEq)]
pub struct Volta {
    pub volta: VoltaType,
    /// OSMD moves earlier voltas up by writing this (`VexFlowMeasure.addVolta`).
    pub y_shift: f64,
    /// The ending number. OSMD passes a number, which SVG's `fillText` prints as a string.
    pub number: String,
    pub font: StaveFont,
}

fn volta(m: &StaveModifier) -> &Volta {
    match &m.kind {
        StaveModifierKind::Volta(v) => v,
        _ => unreachable!("not a Volta"),
    }
}

impl Volta {
    pub const CATEGORY: &'static str = "voltas";

    /// `new Volta(type, number, x, y_shift)`.
    #[allow(clippy::new_ret_no_self)]
    pub fn new(type_: VoltaType, number: &str, x: f64, y_shift: f64) -> StaveModifier {
        let element = Element::with_type("Volta");
        let payload = Volta {
            volta: type_,
            y_shift,
            number: number.to_string(),
            font: StaveFont { family: "sans-serif".to_string(), size: 9.0, weight: "bold".to_string() },
        };
        let mut m = StaveModifier::from_parts(element, StaveModifierKind::Volta(Box::new(payload)));
        m.x = x;
        m
    }

    pub fn get_category(&self) -> &'static str {
        Volta::CATEGORY
    }

    pub fn set_shift_y(&mut self, y: f64) -> &mut Self {
        self.y_shift = y;
        self
    }

    pub fn draw(m: &mut StaveModifier, stave: &Stave, x: f64, ctx: &mut dyn RenderContext) {
        m.element.set_rendered(true);
        let this_x = m.x;
        let v = volta(m);

        let mut width = stave.width - x;
        let top_y = stave.get_y_for_top_text(stave.options.num_lines) + v.y_shift;
        let vert_height = 1.5 * stave.options.spacing_between_lines_px;
        match v.volta {
            VoltaType::Begin => ctx.fill_rect(this_x + x, top_y, 1.0, vert_height),
            VoltaType::End => {
                width -= 5.0;
                ctx.fill_rect(this_x + x + width, top_y, 1.0, vert_height);
            }
            VoltaType::BeginEnd => {
                width -= 3.0;
                ctx.fill_rect(this_x + x, top_y, 1.0, vert_height);
                ctx.fill_rect(this_x + x + width, top_y, 1.0, vert_height);
            }
            VoltaType::None | VoltaType::Mid => {}
        }
        if matches!(v.volta, VoltaType::Begin | VoltaType::BeginEnd) {
            ctx.save();
            ctx.set_font(&v.font.family, v.font.size, Some(&v.font.weight));
            ctx.fill_text(&v.number, this_x + x + 5.0, top_y + 15.0);
            ctx.restore();
        }

        ctx.fill_rect(this_x + x, top_y, width, 1.0);
    }
}
