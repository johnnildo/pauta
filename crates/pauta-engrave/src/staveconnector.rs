//! Port of `src/staveconnector.js` (VexFlow 1.2.93 + OSMD VexFlowPatch).
//!
//! A plain struct owned by the caller; it refers to its staves by `StaveId`.

use crate::element::Element;
use crate::glyph::Glyph;
use crate::render_context::RenderContext;
use crate::stave::StaveFont;
use crate::tables;
use crate::vf::{StaveId, Vf};

/// `StaveConnector.type`. `SINGLE` is `SINGLE_LEFT`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum ConnectorType {
    SingleRight = 0,
    SingleLeft = 1,
    Double = 2,
    Brace = 3,
    Bracket = 4,
    BoldDoubleLeft = 5,
    BoldDoubleRight = 6,
    ThinDouble = 7,
    None = 8,
}

impl ConnectorType {
    pub const SINGLE: ConnectorType = ConnectorType::SingleLeft;

    pub fn from_value(v: f64) -> Option<ConnectorType> {
        use ConnectorType::*;
        [SingleRight, SingleLeft, Double, Brace, Bracket, BoldDoubleLeft, BoldDoubleRight, ThinDouble, None]
            .into_iter()
            .find(|&t| f64::from(t as i32) == v)
    }

    /// `StaveConnector.typeString[s]`.
    pub fn from_type_string(s: &str) -> Option<ConnectorType> {
        use ConnectorType::*;
        Some(match s {
            "singleRight" => SingleRight,
            "singleLeft" | "single" => SingleLeft,
            "double" => Double,
            "brace" => Brace,
            "bracket" => Bracket,
            "boldDoubleLeft" => BoldDoubleLeft,
            "boldDoubleRight" => BoldDoubleRight,
            "thinDouble" => ThinDouble,
            "none" => None,
            _ => return Option::None,
        })
    }
}

/// `{ shift_x, shift_y }` of a text's options.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ConnectorTextOptions {
    pub shift_x: f64,
    pub shift_y: f64,
}

/// An entry of `texts`.
#[derive(Clone, Debug, PartialEq)]
pub struct ConnectorText {
    pub content: String,
    pub options: ConnectorTextOptions,
}

fn draw_bold_double_line(ctx: &mut dyn RenderContext, type_: ConnectorType, top_x: f64, top_y: f64, bot_y: f64) {
    if type_ != ConnectorType::BoldDoubleLeft && type_ != ConnectorType::BoldDoubleRight {
        panic!("staveconnector.js drawBoldDoubleLine: [InvalidConnector] A REPEAT_BEGIN or REPEAT_END type must be provided.");
    }

    let mut x_shift = 3.0;
    let mut variable_width = 3.5; // Width for avoiding anti-aliasing width issues
    let thick_line_offset = 2.0; // For aesthetics

    if type_ == ConnectorType::BoldDoubleRight {
        x_shift = -5.0; // Flips the side of the thin line
        variable_width = 3.0;
    }

    // Thin line
    ctx.fill_rect(top_x + x_shift, top_y, 1.0, bot_y - top_y);
    // Thick line
    ctx.fill_rect(top_x - thick_line_offset, top_y, variable_width, bot_y - top_y);
}

#[derive(Clone, Debug, PartialEq)]
pub struct StaveConnector {
    pub element: Element,
    pub thickness: f64,
    pub width: f64,
    pub top_stave: StaveId,
    pub bottom_stave: StaveId,
    pub type_: ConnectorType,
    pub font: StaveFont,
    /// Offsets a bold double left to align with an offset repeat begin bar, and a brace so it
    /// does not overlap another connector.
    pub x_shift: f64,
    pub texts: Vec<ConnectorText>,
}

impl StaveConnector {
    pub fn new(top_stave: StaveId, bottom_stave: StaveId) -> StaveConnector {
        let element = Element::with_type("StaveConnector");
        StaveConnector {
            element,
            thickness: tables::STAVE_LINE_THICKNESS,
            width: 3.0,
            top_stave,
            bottom_stave,
            type_: ConnectorType::Double,
            font: StaveFont { family: "times".to_string(), size: 16.0, weight: "normal".to_string() },
            x_shift: 0.0,
            texts: Vec::new(),
        }
    }

    pub fn set_type(&mut self, type_: ConnectorType) -> &mut Self {
        self.type_ = type_;
        self
    }

    /// `setType(type)` with a number: values outside `SINGLE_RIGHT..=NONE` are ignored.
    ///
    /// DIVERGENCE: JS also stores a non-integer in that range and throws `InvalidType` when
    /// drawing; here it is ignored like an out-of-range value.
    pub fn set_type_value(&mut self, type_: f64) -> &mut Self {
        if let Some(t) = ConnectorType::from_value(type_) {
            self.type_ = t;
        }
        self
    }

    /// `setType(type)` with a `typeString` name; an unknown name is ignored (JS compares
    /// `undefined`).
    pub fn set_type_string(&mut self, type_: &str) -> &mut Self {
        if let Some(t) = ConnectorType::from_type_string(type_) {
            self.type_ = t;
        }
        self
    }

    /// `setText(text, options)`.
    pub fn set_text(&mut self, text: &str, options: ConnectorTextOptions) -> &mut Self {
        self.texts.push(ConnectorText { content: text.to_string(), options });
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

    /// `setXShift(x_shift)`; JS throws for a non-number, which the type rules out here.
    pub fn set_x_shift(&mut self, x_shift: f64) -> &mut Self {
        self.x_shift = x_shift;
        self
    }

    pub fn draw(&mut self, vf: &Vf, ctx: &mut dyn RenderContext) {
        self.element.set_rendered(true);
        let top_stave = &vf[self.top_stave];
        let bottom_stave = &vf[self.bottom_stave];

        let mut top_y = top_stave.get_y_for_line(0.0);
        let mut bot_y = bottom_stave.get_y_for_line(bottom_stave.get_num_lines() - 1.0) + self.thickness;
        let mut width = self.width;
        let mut top_x = top_stave.get_x();

        let is_right_sided_connector = matches!(
            self.type_,
            ConnectorType::SingleRight | ConnectorType::BoldDoubleRight | ConnectorType::ThinDouble
        );

        if is_right_sided_connector {
            top_x = top_stave.get_x() + top_stave.width;
        }

        let mut attachment_height = bot_y - top_y;
        match self.type_ {
            ConnectorType::SingleLeft | ConnectorType::SingleRight => width = 1.0,
            ConnectorType::Double => top_x -= self.width + 2.0,
            ConnectorType::Brace => {
                width = 12.0;
                // May need additional code to draw brace
                let x1 = top_stave.get_x() - 2.0 + self.x_shift;
                let y1 = top_y;
                let x3 = x1;
                let y3 = bot_y;
                let x2 = x1 - width;
                let y2 = y1 + attachment_height / 2.0;
                let cpx1 = x2 - (0.90 * width);
                let cpy1 = y1 + (0.2 * attachment_height);
                let cpx2 = x1 + (1.10 * width);
                let cpy2 = y2 - (0.135 * attachment_height);
                let cpx3 = cpx2;
                let cpy3 = y2 + (0.135 * attachment_height);
                let cpx4 = cpx1;
                let cpy4 = y3 - (0.2 * attachment_height);
                let cpx5 = x2 - width;
                let cpy5 = cpy4;
                let cpx6 = x1 + (0.40 * width);
                let cpy6 = y2 + (0.135 * attachment_height);
                let cpx7 = cpx6;
                let cpy7 = y2 - (0.135 * attachment_height);
                let cpx8 = cpx5;
                let cpy8 = cpy1;
                ctx.begin_path();
                ctx.move_to(x1, y1);
                ctx.bezier_curve_to(cpx1, cpy1, cpx2, cpy2, x2, y2);
                ctx.bezier_curve_to(cpx3, cpy3, cpx4, cpy4, x3, y3);
                ctx.bezier_curve_to(cpx5, cpy5, cpx6, cpy6, x2, y2);
                ctx.bezier_curve_to(cpx7, cpy7, cpx8, cpy8, x1, y1);
                ctx.fill();
                ctx.stroke();
            }
            ConnectorType::Bracket => {
                top_y -= 4.0;
                bot_y += 4.0;
                attachment_height = bot_y - top_y;
                Glyph::render_glyph(ctx, top_x - 5.0, top_y - 3.0, 40.0, "v1b");
                Glyph::render_glyph(ctx, top_x - 5.0, bot_y + 3.0, 40.0, "v10");
                top_x -= self.width + 2.0;
            }
            ConnectorType::BoldDoubleLeft => draw_bold_double_line(ctx, self.type_, top_x + self.x_shift, top_y, bot_y),
            ConnectorType::BoldDoubleRight => draw_bold_double_line(ctx, self.type_, top_x, top_y, bot_y),
            ConnectorType::ThinDouble => width = 1.0,
            ConnectorType::None => {}
        }

        if !matches!(
            self.type_,
            ConnectorType::Brace | ConnectorType::BoldDoubleLeft | ConnectorType::BoldDoubleRight | ConnectorType::None
        ) {
            ctx.fill_rect(top_x, top_y, width, attachment_height);
        }

        // If the connector is a thin double barline, draw the paralell line
        if self.type_ == ConnectorType::ThinDouble {
            ctx.fill_rect(top_x - 3.0, top_y, width, attachment_height);
        }

        ctx.save();
        ctx.assign_line_width(2.0);
        ctx.set_font(&self.font.family, self.font.size, Some(&self.font.weight));
        for text in &self.texts {
            let text_width = ctx.measure_text(&text.content).width;
            let x = top_stave.get_x() - text_width - 24.0 + text.options.shift_x;
            let y = (top_stave.get_y_for_line(0.0) + bottom_stave.get_bottom_line_y()) / 2.0 + text.options.shift_y;

            ctx.fill_text(&text.content, x, y + 4.0);
        }
        ctx.restore();
    }
}
