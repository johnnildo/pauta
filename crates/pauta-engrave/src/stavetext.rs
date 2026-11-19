//! Port of `src/stavetext.js` (VexFlow 1.2.93 + OSMD VexFlowPatch).

use crate::element::Element;
use crate::render_context::RenderContext;
use crate::stave::{Stave, StaveFont};
use crate::stavemodifier::{Position, StaveModifier, StaveModifierKind};
use crate::textnote::Justification;

/// `options`: what the constructor's `options` argument is merged into.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StaveTextOptions {
    pub shift_x: f64,
    pub shift_y: f64,
    pub justification: Justification,
}

impl Default for StaveTextOptions {
    fn default() -> Self {
        StaveTextOptions { shift_x: 0.0, shift_y: 0.0, justification: Justification::Center }
    }
}

/// The StaveText part of a [`StaveModifier`]; the position is the base field.
#[derive(Clone, Debug, PartialEq)]
pub struct StaveText {
    pub text: String,
    pub options: StaveTextOptions,
    pub font: StaveFont,
    /// Set by `setShiftX`/`setShiftY` but never read: `draw` uses `options`. NaN is
    /// `undefined`.
    pub shift_x: f64,
    pub shift_y: f64,
}

fn text(m: &StaveModifier) -> &StaveText {
    match &m.kind {
        StaveModifierKind::StaveText(t) => t,
        _ => unreachable!("not a StaveText"),
    }
}

impl StaveText {
    pub const CATEGORY: &'static str = "stavetext";

    /// `new StaveText(text, position, options)`.
    #[allow(clippy::new_ret_no_self)]
    pub fn new(text: &str, position: Position, options: StaveTextOptions) -> StaveModifier {
        let element = Element::with_type("StaveText");
        let payload = StaveText {
            text: text.to_string(),
            options,
            font: StaveFont { family: "times".to_string(), size: 16.0, weight: "normal".to_string() },
            shift_x: f64::NAN,
            shift_y: f64::NAN,
        };
        let mut m = StaveModifier::from_parts(element, StaveModifierKind::StaveText(Box::new(payload)));
        m.set_width(16.0);
        m.position = position;
        m
    }

    pub fn get_category(&self) -> &'static str {
        StaveText::CATEGORY
    }

    pub fn set_stave_text(&mut self, text: &str) -> &mut Self {
        self.text = text.to_string();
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

    /// `setFont(font)`: `Vex.Merge` of the given keys.
    pub fn set_font(&mut self, family: Option<&str>, size: Option<f64>, weight: Option<&str>) {
        if let Some(family) = family {
            self.font.family = family.to_string();
        }
        if let Some(size) = size {
            self.font.size = size;
        }
        if let Some(weight) = weight {
            self.font.weight = weight.to_string();
        }
    }

    pub fn set_text(&mut self, text: &str) {
        self.text = text.to_string();
    }

    pub fn draw(m: &mut StaveModifier, stave: &Stave, ctx: &mut dyn RenderContext) {
        m.element.set_rendered(true);
        let position = m.position;
        let t = text(m);

        ctx.save();
        ctx.assign_line_width(2.0);
        ctx.set_font(&t.font.family, t.font.size, Some(&t.font.weight));
        let text_width = ctx.measure_text(&t.text).width;

        let (x, y);
        match position {
            Position::Left | Position::Right => {
                y = (stave.get_y_for_line(0.0) + stave.get_bottom_line_y()) / 2.0 + t.options.shift_y;
                if position == Position::Left {
                    x = stave.get_x() - text_width - 24.0 + t.options.shift_x;
                } else {
                    x = stave.get_x() + stave.get_width() + 24.0 + t.options.shift_x;
                }
            }
            Position::Above | Position::Below => {
                let mut xx = stave.get_x() + t.options.shift_x;
                if t.options.justification == Justification::Center {
                    xx += stave.get_width() / 2.0 - text_width / 2.0;
                } else if t.options.justification == Justification::Right {
                    xx += stave.get_width() - text_width;
                }
                x = xx;

                if position == Position::Above {
                    y = stave.get_y_for_top_text(2.0) + t.options.shift_y;
                } else {
                    y = stave.get_y_for_bottom_text(2.0) + t.options.shift_y;
                }
            }
            Position::Begin | Position::End => {
                panic!("stavetext.js draw: [InvalidPosition] Value Must be in Modifier.Position.")
            }
        }

        ctx.fill_text(&t.text, x, y + 4.0);
        ctx.restore();
    }
}
