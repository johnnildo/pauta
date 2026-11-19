//! Port of `src/bend.js` (VexFlow 1.2.93 + OSMD VexFlowPatch). Payload of `ModifierKind::Bend`:
//! a tablature bend (or a phrase of bends and releases) right of a note.
//!
//! `updateWidth` measures with the modifier's context when it has one; a Bend gets its context
//! only when its note draws, after every phrase entry already has a `width`, so it always uses
//! `Flow.textWidth` and no context is needed.

use crate::element::Element;
use crate::modifier::{Modifier, ModifierKind, Position};
use crate::render_context::RenderContext;
use crate::tables;
use crate::vex::{self, RuntimeError};
use crate::vf::{ModifierContextId, ModifierId, Vf};

/// `render_options` of a Bend.
#[derive(Clone, Debug, PartialEq)]
pub struct BendRenderOptions {
    pub line_width: f64,
    pub line_style: String,
    pub bend_width: f64,
    pub release_width: f64,
}

impl Default for BendRenderOptions {
    fn default() -> Self {
        BendRenderOptions { line_width: 1.5, line_style: "#777777".to_string(), bend_width: 8.0, release_width: 8.0 }
    }
}

/// One entry of the `phrase`. `width` is `None` until `updateWidth` sets it (a caller may give
/// it); `draw_width` is NaN (undefined) for entries given with a width.
#[derive(Clone, Debug, PartialEq)]
pub struct BendPhrase {
    /// `type`: [`Bend::UP`] or [`Bend::DOWN`].
    pub type_: f64,
    pub text: String,
    pub width: Option<f64>,
    pub draw_width: f64,
    /// VexflowPatch: `draw_width` before `draw` adds the x shift (undefined until drawn).
    pub draw_width_unmodified: Option<f64>,
    /// The x `draw` records.
    pub x: f64,
}

impl BendPhrase {
    pub fn new(type_: f64, text: &str) -> BendPhrase {
        BendPhrase { type_, text: text.to_string(), width: None, draw_width: f64::NAN, draw_width_unmodified: None, x: f64::NAN }
    }
}

/// The Bend part of a [`crate::modifier::Modifier`].
#[derive(Clone, Debug, PartialEq)]
pub struct Bend {
    /// `text` (deprecated; `null` for a phrase bend).
    pub text: Option<String>,
    pub release: bool,
    pub font: String,
    pub render_options: BendRenderOptions,
    pub phrase: Vec<BendPhrase>,
}

fn bend(m: &Modifier) -> &Bend {
    match &m.kind {
        ModifierKind::Bend(b) => b,
        _ => unreachable!("not a Bend"),
    }
}

fn bend_mut(m: &mut Modifier) -> &mut Bend {
    match &mut m.kind {
        ModifierKind::Bend(b) => b,
        _ => unreachable!("not a Bend"),
    }
}

impl Bend {
    pub const CATEGORY: &'static str = "bends";
    pub const UP: f64 = 0.0;
    pub const DOWN: f64 = 1.0;

    /// `new Bend(text, release, phrase)`: with a phrase, `text` and `release` are ignored.
    #[allow(clippy::new_ret_no_self)]
    pub fn new(text: Option<&str>, release: bool, phrase: Option<Vec<BendPhrase>>) -> Modifier {
        let element = Element::with_type("Bend");
        let phrase = match phrase {
            Some(p) => p,
            None => {
                // Backward compatibility. JS would throw measuring an undefined text.
                let t = text.expect("bend.js: a bend without phrase needs a text");
                let mut p = vec![BendPhrase::new(Bend::UP, t)];
                if release {
                    p.push(BendPhrase::new(Bend::DOWN, ""));
                }
                p
            }
        };
        let payload = Bend {
            text: text.map(str::to_string),
            release,
            font: "10pt Arial".to_string(),
            render_options: BendRenderOptions::default(),
            phrase,
        };
        let mut m = Modifier::from_parts(element, ModifierKind::Bend(Box::new(payload)));
        m.x_shift = 0.0;
        Bend::update_width(&mut m);
        m
    }

    /// `Bend.format(bends, state)`: always on top, side by side.
    pub fn format(vf: &mut Vf, modifiers: &[ModifierId], mc: ModifierContextId) -> bool {
        if modifiers.is_empty() {
            return false;
        }

        let mut last_width = 0.0;
        let text_line = vf[mc].state.top_text_line;

        for &b in modifiers {
            let m = &mut vf[b];
            Bend::set_x_shift(m, last_width);
            last_width = m.get_width();
            m.set_text_line(text_line);
        }

        let state = &mut vf[mc].state;
        state.right_shift += last_width;
        state.top_text_line += 1.0;
        true
    }

    /// `setXShift(value)`: Bend's override (no direction, and the width follows).
    pub fn set_x_shift(m: &mut Modifier, value: f64) {
        m.x_shift = value;
        Bend::update_width(m);
    }

    pub fn set_font(m: &mut Modifier, font: &str) {
        bend_mut(m).font = font.to_string();
    }

    pub fn get_text(m: &Modifier) -> Option<&str> {
        bend(m).text.as_deref()
    }

    /// `updateWidth()`: the phrase widths plus the x shift.
    pub fn update_width(m: &mut Modifier) {
        let b = bend_mut(m);
        let mut total_width = 0.0;
        for p in &mut b.phrase {
            match p.width {
                Some(w) => total_width += w,
                None => {
                    let additional_width = if p.type_ == Bend::UP { b.render_options.bend_width } else { b.render_options.release_width };
                    let w = crate::boundingbox::js_max(additional_width, tables::text_width(&p.text)) + 3.0;
                    p.width = Some(w);
                    p.draw_width = w / 2.0;
                    total_width += w;
                }
            }
        }
        let w = total_width + m.x_shift;
        m.set_width(w);
    }

    /// `draw()`.
    pub fn draw(vf: &mut Vf, id: ModifierId, ctx: &mut dyn RenderContext) -> vex::Result<()> {
        let (Some(note_id), Some(index)) = (vf[id].note, vf[id].index) else {
            return Err(RuntimeError::new("NoNoteForBend", "Can't draw bend without a note or index."));
        };

        vf[id].element.set_rendered(true);

        let note = &vf[note_id];
        let mut start = note.get_modifier_start_xy(vf, Position::Right, index, false)?;
        start.x += 3.0;
        start.y += 0.5;
        let x_shift = vf[id].x_shift;

        let stave = &vf[note.stave.expect("bend.js draw: note without stave")];
        let text_line = vf[id].text_line;
        let bend_height = stave.get_y_for_top_text(text_line) + 3.0;
        let annotation_y = stave.get_y_for_top_text(text_line) - 1.0;

        let b = bend_mut(&mut vf[id]);
        let line_width = b.render_options.line_width;
        let line_style = b.render_options.line_style.clone();
        let font = b.font.clone();

        let render_bend = |ctx: &mut dyn RenderContext, x: f64, y: f64, width: f64, height: f64| {
            let cp_x = x + width;
            let cp_y = y;
            ctx.save();
            ctx.begin_path();
            ctx.set_line_width(line_width);
            ctx.set_stroke_style(&line_style);
            ctx.set_fill_style(&line_style);
            ctx.move_to(x, y);
            ctx.quadratic_curve_to(cp_x, cp_y, x + width, height);
            ctx.stroke();
            ctx.restore();
        };
        let render_release = |ctx: &mut dyn RenderContext, x: f64, y: f64, width: f64, height: f64| {
            ctx.save();
            ctx.begin_path();
            ctx.set_line_width(line_width);
            ctx.set_stroke_style(&line_style);
            ctx.set_fill_style(&line_style);
            ctx.move_to(x, height);
            ctx.quadratic_curve_to(x + width, height, x + width, y);
            ctx.stroke();
            ctx.restore();
        };
        let render_arrow_head = |ctx: &mut dyn RenderContext, x: f64, y: f64, dir: f64| {
            let width = 4.0;
            ctx.begin_path();
            ctx.move_to(x, y);
            ctx.line_to(x - width, y + width * dir);
            ctx.line_to(x + width, y + width * dir);
            ctx.close_path();
            ctx.fill();
        };
        let render_text = |ctx: &mut dyn RenderContext, x: f64, text: &str| {
            ctx.save();
            ctx.set_raw_font(&font);
            let render_x = x - (ctx.measure_text(text).width / 2.0);
            ctx.fill_text(text, render_x, annotation_y);
            ctx.restore();
        };

        let mut last_bend: Option<usize> = None;
        let mut last_drawn_width = 0.0;
        for i in 0..b.phrase.len() {
            if i == 0 {
                let p = &mut b.phrase[i];
                p.draw_width_unmodified = Some(p.draw_width);
                p.draw_width += x_shift;
            }

            let bend_type = b.phrase[i].type_;
            let last = last_bend.map(|l| &b.phrase[l]);
            last_drawn_width =
                b.phrase[i].draw_width + last.map_or(0.0, |l| l.draw_width) - (if i == 1 { x_shift } else { 0.0 });
            let last_type = last.map(|l| l.type_);
            if bend_type == Bend::UP {
                if last_type == Some(Bend::UP) {
                    render_arrow_head(ctx, start.x, bend_height, 1.0);
                }
                render_bend(ctx, start.x, start.y, last_drawn_width, bend_height);
            }

            if bend_type == Bend::DOWN {
                if last_type == Some(Bend::UP) {
                    render_release(ctx, start.x, start.y, last_drawn_width, bend_height);
                }

                if last_type == Some(Bend::DOWN) {
                    render_arrow_head(ctx, start.x, start.y, -1.0);
                    render_release(ctx, start.x, start.y, last_drawn_width, bend_height);
                }

                if last_bend.is_none() {
                    last_drawn_width = b.phrase[i].draw_width;
                    render_release(ctx, start.x, start.y, last_drawn_width, bend_height);
                }
            }

            render_text(ctx, start.x + last_drawn_width, &b.phrase[i].text);
            last_bend = Some(i);
            b.phrase[i].x = start.x;

            start.x += last_drawn_width;
        }

        let last = &b.phrase[last_bend.expect("bend.js draw: empty phrase")];
        if last.type_ == Bend::UP {
            render_arrow_head(ctx, last.x + last_drawn_width, bend_height, 1.0);
        } else if last.type_ == Bend::DOWN {
            render_arrow_head(ctx, last.x + last_drawn_width, start.y, -1.0);
        }

        // VexflowPatch: reset draw_width, so that the bend doesn't get longer every render.
        for p in &mut b.phrase {
            if let Some(w) = p.draw_width_unmodified
                && vex::truthy(w)
            {
                p.draw_width = w;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn width_is_the_phrase_widths_plus_the_shift() {
        let mut m = Bend::new(Some("Full"), true, None);
        // max(8, 7 * 4) + 3, then max(8, 0) + 3
        assert_eq!(m.get_width(), 31.0 + 11.0);
        Bend::set_x_shift(&mut m, 5.0);
        assert_eq!(m.get_width(), 47.0);
        assert_eq!(m.get_category(), "bends");
    }
}
