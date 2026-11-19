//! Port of `src/textbracket.js` (VexFlow 1.2.93 + OSMD VexFlowPatch): a text with a (dashed)
//! line and an end bracket between two notes, as for 8va/8vb/15ma. A plain struct owned by the
//! caller.
//!
//! The stop can be a note or, as OSMD's `VexFlowOctaveShift` does for a shift to the end of the
//! measure, a fixed x with a zero glyph width ([`TextBracketStop::Fixed`], JS's mock object with
//! `getAbsoluteX` and `getGlyph().getWidth()`). Left out: the debug logging.

use crate::element::Element;
use crate::note::Note;
use crate::render_context::RenderContext;
use crate::renderer::Renderer;
use crate::tables;
use crate::vex;
use crate::vf::{NoteId, Vf};

/// `TextBracket.Positions`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextBracketPosition {
    Top = 1,
    Bottom = -1,
}

impl TextBracketPosition {
    /// `TextBracket.PositionString`.
    pub fn from_string(s: &str) -> Option<TextBracketPosition> {
        match s {
            "top" => Some(TextBracketPosition::Top),
            "bottom" => Some(TextBracketPosition::Bottom),
            _ => None,
        }
    }

    pub fn from_value(v: f64) -> Option<TextBracketPosition> {
        if v == 1.0 {
            Some(TextBracketPosition::Top)
        } else if v == -1.0 {
            Some(TextBracketPosition::Bottom)
        } else {
            None
        }
    }

    pub fn value(self) -> f64 {
        f64::from(self as i32)
    }
}

/// Where the bracket ends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TextBracketStop {
    /// At this note (plus its glyph's width).
    Note(NoteId),
    /// OSMD's mock note: `getAbsoluteX()` and `getGlyph().getWidth()` return these.
    Fixed { absolute_x: f64, glyph_width: f64 },
}

/// `{ family, size, weight }`.
#[derive(Clone, Debug, PartialEq)]
pub struct TextBracketFont {
    pub family: String,
    pub size: f64,
    pub weight: String,
}

/// `render_options`.
#[derive(Clone, Debug, PartialEq)]
pub struct TextBracketRenderOptions {
    pub dashed: bool,
    pub dash: Vec<f64>,
    pub color: String,
    pub line_width: f64,
    pub show_bracket: bool,
    pub bracket_height: f64,
    /// In the BOTTOM position, the bracket line can extend under the superscript.
    pub underline_superscript: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TextBracket {
    pub element: Element,
    pub start: NoteId,
    pub stop: TextBracketStop,
    pub text: String,
    pub superscript: String,
    pub position: TextBracketPosition,
    pub line: f64,
    pub font: TextBracketFont,
    pub render_options: TextBracketRenderOptions,
}

impl TextBracket {
    /// `new TextBracket({ start, stop, text, superscript, position })` (JS defaults: `''`, `''`,
    /// TOP).
    pub fn new(start: NoteId, stop: TextBracketStop, text: &str, superscript: &str, position: TextBracketPosition) -> TextBracket {
        TextBracket {
            element: Element::with_type("TextBracket"),
            start,
            stop,
            text: text.to_string(),
            superscript: superscript.to_string(),
            position,
            line: 1.0,
            font: TextBracketFont { family: "Serif".into(), size: 15.0, weight: "italic".into() },
            render_options: TextBracketRenderOptions {
                dashed: true,
                dash: vec![5.0],
                color: "black".into(),
                line_width: 1.0,
                show_bracket: true,
                bracket_height: 8.0,
                underline_superscript: true,
            },
        }
    }

    /// `applyStyle(context)`: font, colour and line width of the bracket.
    pub fn apply_style(&self, ctx: &mut dyn RenderContext) {
        ctx.set_font(&self.font.family, self.font.size, Some(&self.font.weight));
        ctx.set_stroke_style(&self.render_options.color);
        ctx.set_fill_style(&self.render_options.color);
        ctx.set_line_width(self.render_options.line_width);
    }

    /// `setDashed(dashed, dash)`.
    pub fn set_dashed(&mut self, dashed: bool, dash: Option<&[f64]>) -> &mut Self {
        self.render_options.dashed = dashed;
        if let Some(dash) = dash {
            self.render_options.dash = dash.to_vec();
        }
        self
    }

    /// `setFont(font)`: a partial update, `None` keeps the current value.
    pub fn set_font(&mut self, family: Option<&str>, size: Option<f64>, weight: Option<&str>) -> &mut Self {
        if let Some(family) = family {
            self.font.family = family.to_string();
        }
        if let Some(size) = size {
            self.font.size = size;
        }
        if let Some(weight) = weight {
            self.font.weight = weight.to_string();
        }
        self
    }

    pub fn set_line(&mut self, line: f64) -> &mut Self {
        self.line = line;
        self
    }

    /// `setContext(ctx).draw()`.
    pub fn draw(&mut self, vf: &mut Vf, ctx: &mut dyn RenderContext) -> vex::Result<()> {
        self.element.set_rendered(true);

        let stave_id = vf[self.start].stave.expect("textbracket.js draw: the start note has no stave");
        let y = match self.position {
            TextBracketPosition::Top => vf[stave_id].get_y_for_top_text(self.line),
            TextBracketPosition::Bottom => vf[stave_id].get_y_for_bottom_text(self.line + tables::TEXT_HEIGHT_OFFSET_HACK),
        };

        Note::format_stave(vf, self.start);
        let start = (vf[self.start].get_absolute_x(vf), y);
        let stop_x = match self.stop {
            TextBracketStop::Note(n) => {
                Note::format_stave(vf, n);
                vf[n].get_absolute_x(vf)
            }
            TextBracketStop::Fixed { absolute_x, .. } => absolute_x,
        };

        let position = self.position.value();
        let bracket_height = self.render_options.bracket_height * position;

        ctx.save();
        self.apply_style(ctx);

        ctx.fill_text(&self.text, start.0, start.1);

        let mut main_width = ctx.measure_text(&self.text).width;
        if main_width.is_nan() || main_width <= 0.0 {
            main_width = 10.0 * self.text.encode_utf16().count() as f64;
        }
        let mut main_height = ctx.measure_text("M").width;
        if main_height.is_nan() || main_height <= 0.0 {
            main_height = 20.0;
        }

        let super_y = start.1 - (main_height / 2.5);

        ctx.set_font(&self.font.family, self.font.size / 1.4, Some(&self.font.weight));
        ctx.fill_text(&self.superscript, start.0 + main_width + 1.0, super_y);

        let mut superscript_width = ctx.measure_text(&self.superscript).width;
        if superscript_width.is_nan() || superscript_width <= 0.0 {
            superscript_width = 12.0;
            if self.superscript.contains('m') {
                superscript_width += 5.0;
            }
        }
        let mut super_height = ctx.measure_text("M").width;
        if super_height.is_nan() || super_height <= 0.0 {
            super_height = 10.0;
        }

        let mut start_x = start.0;
        let mut line_y = super_y;
        let stop_glyph_width = match self.stop {
            TextBracketStop::Note(n) => vf[n].get_glyph().expect("textbracket.js draw: the stop note has no glyph").get_width(None),
            TextBracketStop::Fixed { glyph_width, .. } => glyph_width,
        };
        let mut end_x = stop_x + stop_glyph_width;

        match self.position {
            TextBracketPosition::Top => {
                start_x += main_width + superscript_width + 5.0;
                line_y -= super_height / 2.7;
            }
            TextBracketPosition::Bottom => {
                line_y += super_height / 2.7;
                start_x += main_width + 2.0;

                if !self.render_options.underline_superscript {
                    start_x += superscript_width;
                }
            }
        }

        if self.render_options.dashed {
            // VexFlowPatch: the bracket never runs backwards into the text.
            if end_x < start_x + 5.0 && self.position == TextBracketPosition::Top {
                end_x = start_x + 5.0;
            } else if end_x < start_x + superscript_width && self.position == TextBracketPosition::Bottom {
                end_x = start_x + superscript_width;
            }
            Renderer::draw_dashed_line(ctx, start_x, line_y, end_x, line_y, &self.render_options.dash);
            if self.render_options.show_bracket {
                Renderer::draw_dashed_line(
                    ctx,
                    end_x,
                    line_y + (1.0 * position),
                    end_x,
                    line_y + bracket_height,
                    &self.render_options.dash,
                );
            }
        } else {
            ctx.begin_path();
            ctx.move_to(start_x, line_y);
            ctx.line_to(end_x, line_y);
            if self.render_options.show_bracket {
                ctx.line_to(end_x, line_y + bracket_height);
            }
            ctx.stroke();
            ctx.close_path();
        }

        ctx.restore();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::note::NoteStruct;
    use crate::recording_context::{Arg, RecordingContext};
    use crate::stave::{Stave, StaveOptions};
    use crate::stavenote::StaveNote;
    use crate::tickcontext::TickContext;

    #[test]
    fn fixed_stop_ends_at_its_x() {
        let mut vf = Vf::new();
        let stave = vf.add_stave(Stave::new(10.0, 40.0, 400.0, StaveOptions::default()));
        let note = vf.add_note(StaveNote::new(NoteStruct::new(&["c/6"], "4")).unwrap());
        Note::set_stave(&mut vf, note, stave);
        let tc = vf.add_tick_context(TickContext::new());
        TickContext::add_tickable(&mut vf, tc, note);
        TickContext::pre_format(&mut vf, tc);
        vf[tc].set_x(20.0);

        let stop = TextBracketStop::Fixed { absolute_x: 300.0, glyph_width: 0.0 };
        let mut bracket = TextBracket::new(note, stop, "8", "va", TextBracketPosition::Top);
        bracket.render_options.dashed = false;
        let mut ctx = RecordingContext::new();
        bracket.draw(&mut vf, &mut ctx).unwrap();
        let line_to_x: Vec<f64> = ctx
            .calls
            .iter()
            .filter(|c| c.name == "lineTo")
            .filter_map(|c| match c.args.first() {
                Some(Arg::Num(x)) => Some(*x),
                _ => None,
            })
            .collect();
        assert_eq!(line_to_x, vec![300.0, 300.0]);
    }
}
