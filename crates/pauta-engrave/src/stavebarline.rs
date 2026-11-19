//! Port of `src/stavebarline.js` (VexFlow 1.2.93 + OSMD VexFlowPatch, which adds
//! `DOUBLE_HEAVY`).
//!
//! The per-instance `widths`, `paddings` and `layoutMetricsMap` tables are constant, so they
//! are fns of the type here.

use crate::element::Element;
use crate::render_context::RenderContext;
use crate::stave::Stave;
use crate::stavemodifier::{LayoutMetrics, Position, StaveModifier, StaveModifierKind};
use crate::tables;

/// `Barline.type`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum BarlineType {
    Single = 1,
    Double = 2,
    End = 3,
    RepeatBegin = 4,
    RepeatEnd = 5,
    RepeatBoth = 6,
    None = 7,
    DoubleHeavy = 8,
}

impl BarlineType {
    pub fn from_value(v: f64) -> Option<BarlineType> {
        use BarlineType::*;
        [Single, Double, End, RepeatBegin, RepeatEnd, RepeatBoth, None, DoubleHeavy]
            .into_iter()
            .find(|&t| f64::from(t as i32) == v)
    }

    /// `Barline.typeString[s]`.
    pub fn from_type_string(s: &str) -> Option<BarlineType> {
        Some(match s {
            "single" => BarlineType::Single,
            "double" => BarlineType::Double,
            "doubleheavy" => BarlineType::DoubleHeavy,
            "end" => BarlineType::End,
            "repeatBegin" => BarlineType::RepeatBegin,
            "repeatEnd" => BarlineType::RepeatEnd,
            "repeatBoth" => BarlineType::RepeatBoth,
            "none" => BarlineType::None,
            _ => return Option::None,
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Barline {
    pub thickness: f64,
    pub type_: BarlineType,
    /// OSMD replaces this barline's `draw` (`VexFlowMeasure.addMeasureLine` without initial
    /// line): a repeat begin then gets no plain bar at the stave start, and a double heavy bar
    /// is not drawn.
    pub osmd_draw_without_initial_line: bool,
}

fn barline(m: &StaveModifier) -> &Barline {
    match &m.kind {
        StaveModifierKind::Barline(b) => b,
        _ => unreachable!("not a Barline"),
    }
}

impl Barline {
    pub const CATEGORY: &'static str = "barlines";

    /// `this.widths[type]`.
    pub fn widths(_type_: BarlineType) -> f64 {
        5.0
    }

    /// `this.paddings[type]`.
    pub fn paddings(type_: BarlineType) -> f64 {
        match type_ {
            BarlineType::End => 5.0,
            BarlineType::RepeatBegin | BarlineType::RepeatEnd => 10.0,
            BarlineType::RepeatBoth => 15.0,
            _ => 0.0,
        }
    }

    /// `this.layoutMetricsMap[type]`.
    pub fn layout_metrics_map(type_: BarlineType) -> LayoutMetrics {
        let (x_min, x_max) = match type_ {
            BarlineType::Single => (0.0, 1.0),
            BarlineType::Double => (-3.0, 1.0),
            BarlineType::DoubleHeavy => (-5.0, 4.0),
            BarlineType::End => (-5.0, 1.0),
            BarlineType::RepeatEnd => (-10.0, 1.0),
            BarlineType::RepeatBegin => (-2.0, 10.0),
            BarlineType::RepeatBoth => (-10.0, 10.0),
            BarlineType::None => (0.0, 0.0),
        };
        LayoutMetrics { x_min, x_max, padding_left: 5.0, padding_right: 5.0 }
    }

    /// `new Barline(type)`.
    #[allow(clippy::new_ret_no_self)]
    pub fn new(type_: BarlineType) -> StaveModifier {
        let element = Element::with_type("Barline");
        let mut m = StaveModifier::from_parts(
            element,
            StaveModifierKind::Barline(Box::new(Barline { thickness: tables::STAVE_LINE_THICKNESS, type_, osmd_draw_without_initial_line: false })),
        );
        m.set_position(Position::Begin);
        Barline::set_type(&mut m, type_);
        m
    }

    pub fn get_type(&self) -> BarlineType {
        self.type_
    }

    pub fn set_type(m: &mut StaveModifier, type_: BarlineType) {
        if let StaveModifierKind::Barline(b) = &mut m.kind {
            b.type_ = type_;
        }
        m.set_width(Barline::widths(type_));
        m.set_padding(Barline::paddings(type_));
        m.set_layout_metrics(Some(Barline::layout_metrics_map(type_)));
    }

    pub fn draw(m: &mut StaveModifier, stave: &Stave, ctx: &mut dyn RenderContext) {
        m.element.set_rendered(true);
        let x = m.x;
        let osmd = barline(m).osmd_draw_without_initial_line;
        match barline(m).type_ {
            BarlineType::RepeatBegin if osmd => Barline::draw_repeat_bar(stave, ctx, x, true),
            BarlineType::DoubleHeavy if osmd => {}
            BarlineType::Single => Barline::draw_vertical_bar(stave, ctx, x, false, false),
            BarlineType::Double => Barline::draw_vertical_bar(stave, ctx, x, true, false),
            BarlineType::DoubleHeavy => Barline::draw_vertical_bar(stave, ctx, x, true, true),
            BarlineType::End => Barline::draw_vertical_end_bar(stave, ctx, x),
            BarlineType::RepeatBegin => {
                // A barline shifted in front of clef/key/time gets a plain bar at the stave start.
                Barline::draw_repeat_bar(stave, ctx, x, true);
                if stave.get_x() != x {
                    Barline::draw_vertical_bar(stave, ctx, stave.get_x(), false, false);
                }
            }
            BarlineType::RepeatEnd => Barline::draw_repeat_bar(stave, ctx, x, false),
            BarlineType::RepeatBoth => {
                Barline::draw_repeat_bar(stave, ctx, x, false);
                Barline::draw_repeat_bar(stave, ctx, x, true);
            }
            BarlineType::None => {}
        }
    }

    pub fn draw_vertical_bar(stave: &Stave, ctx: &mut dyn RenderContext, x: f64, double_bar: bool, double_heavy: bool) {
        let top_y = stave.get_top_line_top_y();
        let bot_y = stave.get_bottom_line_bottom_y();
        let mut width_bar1 = 1.0;
        let mut width_bar2 = 1.0;
        let mut start_x_bar1 = x - 3.0;
        let mut start_x_bar2 = x;
        if double_heavy {
            width_bar1 = 3.0;
            width_bar2 = 3.0;
            start_x_bar1 = x - 5.0;
            start_x_bar2 = x;
        }
        if double_bar {
            ctx.fill_rect(start_x_bar1, top_y, width_bar1, bot_y - top_y);
        }
        ctx.fill_rect(start_x_bar2, top_y, width_bar2, bot_y - top_y);
    }

    pub fn draw_vertical_end_bar(stave: &Stave, ctx: &mut dyn RenderContext, x: f64) {
        let top_y = stave.get_top_line_top_y();
        let bot_y = stave.get_bottom_line_bottom_y();
        ctx.fill_rect(x - 5.0, top_y, 1.0, bot_y - top_y);
        ctx.fill_rect(x - 2.0, top_y, 3.0, bot_y - top_y);
    }

    pub fn draw_repeat_bar(stave: &Stave, ctx: &mut dyn RenderContext, x: f64, begin: bool) {
        let top_y = stave.get_top_line_top_y();
        let bot_y = stave.get_bottom_line_bottom_y();
        let mut x_shift = 3.0;

        if !begin {
            x_shift = -5.0;
        }

        ctx.fill_rect(x + x_shift, top_y, 1.0, bot_y - top_y);
        ctx.fill_rect(x - 2.0, top_y, 3.0, bot_y - top_y);

        let dot_radius = 2.0;

        if begin {
            x_shift += 4.0;
        } else {
            x_shift -= 4.0;
        }

        let dot_x = (x + x_shift) + (dot_radius / 2.0);

        let mut y_offset = (stave.get_num_lines() - 1.0) * stave.get_spacing_between_lines();
        y_offset = (y_offset / 2.0) - (stave.get_spacing_between_lines() / 2.0);
        let mut dot_y = top_y + y_offset + (dot_radius / 2.0);

        ctx.begin_path();
        ctx.arc(dot_x, dot_y, dot_radius, 0.0, std::f64::consts::PI * 2.0, false);
        ctx.fill();

        dot_y += stave.get_spacing_between_lines();
        ctx.begin_path();
        ctx.arc(dot_x, dot_y, dot_radius, 0.0, std::f64::consts::PI * 2.0, false);
        ctx.fill();
    }
}
