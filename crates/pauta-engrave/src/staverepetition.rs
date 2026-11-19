//! Port of `src/staverepetition.js` (VexFlow 1.2.93 + OSMD VexFlowPatch, which adds `TO_CODA`,
//! moves the text of the right-side symbols and reads OSMD's `xShiftAsPercentOfStaveWidth`).

use crate::glyph::Glyph;
use crate::render_context::RenderContext;
use crate::stave::{Stave, StaveFont};
use crate::stavemodifier::{StaveModifier, StaveModifierKind};
use crate::vex::truthy;

/// `Repetition.type`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum RepetitionType {
    None = 1,
    CodaLeft = 2,
    CodaRight = 3,
    SegnoLeft = 4,
    SegnoRight = 5,
    Dc = 6,
    DcAlCoda = 7,
    DcAlFine = 8,
    Ds = 9,
    DsAlCoda = 10,
    DsAlFine = 11,
    Fine = 12,
    ToCoda = 13,
}

impl RepetitionType {
    pub fn from_value(v: f64) -> Option<RepetitionType> {
        use RepetitionType::*;
        [None, CodaLeft, CodaRight, SegnoLeft, SegnoRight, Dc, DcAlCoda, DcAlFine, Ds, DsAlCoda, DsAlFine, Fine, ToCoda]
            .into_iter()
            .find(|&t| f64::from(t as i32) == v)
    }
}

/// The Repetition part of a [`StaveModifier`]; `x` is the base field.
#[derive(Clone, Debug, PartialEq)]
pub struct Repetition {
    pub symbol_type: RepetitionType,
    pub x_shift: f64,
    pub y_shift: f64,
    pub font: StaveFont,
    /// Set by OSMD (`VexFlowMeasure.addWordRepetition`); `None` is `undefined`.
    pub x_shift_as_percent_of_stave_width: Option<f64>,
}

fn rep(m: &StaveModifier) -> &Repetition {
    match &m.kind {
        StaveModifierKind::Repetition(r) => r,
        _ => unreachable!("not a Repetition"),
    }
}

fn rep_mut(m: &mut StaveModifier) -> &mut Repetition {
    match &mut m.kind {
        StaveModifierKind::Repetition(r) => r,
        _ => unreachable!("not a Repetition"),
    }
}

impl Repetition {
    pub const CATEGORY: &'static str = "repetitions";

    /// `new Repetition(type, x, y_shift)`.
    #[allow(clippy::new_ret_no_self)]
    pub fn new(type_: RepetitionType, x: f64, y_shift: f64) -> StaveModifier {
        let element = crate::element::Element::with_type("Repetition");
        let payload = Repetition {
            symbol_type: type_,
            x_shift: 0.0,
            y_shift,
            font: StaveFont { family: "times".to_string(), size: 12.0, weight: "bold italic".to_string() },
            x_shift_as_percent_of_stave_width: None,
        };
        let mut m = StaveModifier::from_parts(element, StaveModifierKind::Repetition(Box::new(payload)));
        m.x = x;
        m
    }

    pub fn get_category(&self) -> &'static str {
        Repetition::CATEGORY
    }

    pub fn set_shift_x(&mut self, x: f64) -> &mut Self {
        self.x_shift = x;
        self
    }

    pub fn set_shift_y(&mut self, y: f64) -> &mut Self {
        self.y_shift = y;
        self
    }

    pub fn draw(m: &mut StaveModifier, stave: &Stave, x: f64, ctx: &mut dyn RenderContext) {
        m.element.set_rendered(true);

        match rep(m).symbol_type {
            RepetitionType::CodaRight => Repetition::draw_coda_fixed(m, stave, x + stave.width, ctx),
            RepetitionType::CodaLeft => Repetition::draw_symbol_text(m, stave, x, "Coda", true, ctx),
            RepetitionType::SegnoLeft => Repetition::draw_signo_fixed(m, stave, x, ctx),
            RepetitionType::SegnoRight => Repetition::draw_signo_fixed(m, stave, x + stave.width, ctx),
            RepetitionType::Dc => Repetition::draw_symbol_text(m, stave, x, "D.C.", false, ctx),
            RepetitionType::DcAlCoda => Repetition::draw_symbol_text(m, stave, x, "D.C. al", true, ctx),
            RepetitionType::DcAlFine => Repetition::draw_symbol_text(m, stave, x, "D.C. al Fine", false, ctx),
            RepetitionType::Ds => Repetition::draw_symbol_text(m, stave, x, "D.S.", false, ctx),
            RepetitionType::DsAlCoda => Repetition::draw_symbol_text(m, stave, x, "D.S. al", true, ctx),
            RepetitionType::DsAlFine => Repetition::draw_symbol_text(m, stave, x, "D.S. al Fine", false, ctx),
            RepetitionType::Fine => Repetition::draw_symbol_text(m, stave, x, "Fine", false, ctx),
            RepetitionType::ToCoda => Repetition::draw_symbol_text(m, stave, x, "To", true, ctx),
            RepetitionType::None => {}
        }
    }

    pub fn draw_coda_fixed(m: &StaveModifier, stave: &Stave, x: f64, ctx: &mut dyn RenderContext) {
        let r = rep(m);
        let y = stave.get_y_for_top_text(stave.options.num_lines) + r.y_shift;
        Glyph::render_glyph(ctx, m.x + x + r.x_shift, y + 25.0, 40.0, "v4d");
    }

    pub fn draw_signo_fixed(m: &StaveModifier, stave: &Stave, x: f64, ctx: &mut dyn RenderContext) {
        let r = rep(m);
        let y = stave.get_y_for_top_text(stave.options.num_lines) + r.y_shift;
        Glyph::render_glyph(ctx, m.x + x + r.x_shift, y + 25.0, 30.0, "v8c");
    }

    /// Writes `x_shift` for every symbol but the left coda (VexFlowPatch), so drawing twice
    /// places the text differently, as in JS.
    pub fn draw_symbol_text(
        m: &mut StaveModifier,
        stave: &Stave,
        _x: f64,
        text: &str,
        draw_coda: bool,
        ctx: &mut dyn RenderContext,
    ) {
        let this_x = m.x;
        let r = rep_mut(m);
        ctx.save();
        ctx.set_font(&r.font.family, r.font.size, Some(&r.font.weight));
        // JS starts from `symbol_x = x + this.x_shift`, which both branches overwrite.
        let (mut text_x, symbol_x) = if r.symbol_type == RepetitionType::CodaLeft {
            let text_x = this_x + r.x_shift;
            (text_x, text_x + ctx.measure_text(text).width + 12.0)
        } else {
            let text_x = 0.0 + r.x_shift;
            r.x_shift = -(text_x + ctx.measure_text(text).width + 12.0 + stave.options.vertical_bar_width + 12.0);
            let text_x = this_x + r.x_shift + stave.options.vertical_bar_width;
            (text_x, text_x + ctx.measure_text(text).width + 12.0)
        };
        if let Some(percent) = r.x_shift_as_percent_of_stave_width.filter(|&p| truthy(p)) {
            let extra_shift_x = stave.width * percent;
            if matches!(
                r.symbol_type,
                RepetitionType::DcAlFine
                    | RepetitionType::Fine
                    | RepetitionType::Dc
                    | RepetitionType::DsAlFine
                    | RepetitionType::Ds
            ) {
                text_x += extra_shift_x;
            }
        }

        let y = stave.get_y_for_top_text(stave.options.num_lines) + r.y_shift + 25.0;
        if draw_coda {
            Glyph::render_glyph(ctx, symbol_x, y, 40.0, "v4d");
        }

        ctx.fill_text(text, text_x, y + 5.0);
        ctx.restore();
    }
}
