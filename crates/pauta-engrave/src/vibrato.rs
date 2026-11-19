//! Port of `src/vibrato.js` (VexFlow 1.2.93 + OSMD VexFlowPatch). Payload of
//! `ModifierKind::Vibrato`: a wavy line above the note, right of it.

use crate::bend::Bend;
use crate::element::Element;
use crate::modifier::{Modifier, ModifierKind, Position};
use crate::render_context::RenderContext;
use crate::vex::{self, RuntimeError};
use crate::vf::{ModifierContextId, ModifierId, Vf};

/// `render_options` of a Vibrato (also the `opts` of [`Vibrato::render_vibrato`]).
#[derive(Clone, Debug, PartialEq)]
pub struct VibratoRenderOptions {
    pub harsh: bool,
    pub vibrato_width: f64,
    pub wave_height: f64,
    pub wave_width: f64,
    pub wave_girth: f64,
}

impl Default for VibratoRenderOptions {
    fn default() -> Self {
        VibratoRenderOptions { harsh: false, vibrato_width: 20.0, wave_height: 6.0, wave_width: 4.0, wave_girth: 2.0 }
    }
}

/// The Vibrato part of a [`crate::modifier::Modifier`].
#[derive(Clone, Debug, PartialEq)]
pub struct Vibrato {
    pub render_options: VibratoRenderOptions,
}

fn vibrato_mut(m: &mut Modifier) -> &mut Vibrato {
    match &mut m.kind {
        ModifierKind::Vibrato(v) => v,
        _ => unreachable!("not a Vibrato"),
    }
}

impl Vibrato {
    pub const CATEGORY: &'static str = "vibratos";

    /// `new Vibrato()`.
    #[allow(clippy::new_ret_no_self)]
    pub fn new() -> Modifier {
        let element = Element::with_type("Vibrato");
        let mut m =
            Modifier::from_parts(element, ModifierKind::Vibrato(Box::new(Vibrato { render_options: VibratoRenderOptions::default() })));
        m.position = Position::Right;
        let w = vibrato_mut(&mut m).render_options.vibrato_width;
        Vibrato::set_vibrato_width(&mut m, w);
        m
    }

    /// `Vibrato.format(vibratos, state, context)`: on top, right of the bends.
    pub fn format(vf: &mut Vf, modifiers: &[ModifierId], mc: ModifierContextId) -> bool {
        if modifiers.is_empty() {
            return false;
        }

        let mut text_line = vf[mc].state.top_text_line;
        let mut width = 0.0;
        let mut shift = vf[mc].state.right_shift - 7.0;

        if !vf[mc].get_modifiers(Bend::CATEGORY).is_empty() {
            text_line -= 1.0;
        }

        for &v in modifiers {
            let m = &mut vf[v];
            m.set_x_shift(shift);
            m.set_text_line(text_line);
            width += m.get_width();
            shift += width;
        }

        let state = &mut vf[mc].state;
        state.right_shift += width;
        state.top_text_line += 1.0;
        true
    }

    pub fn set_harsh(m: &mut Modifier, harsh: bool) {
        vibrato_mut(m).render_options.harsh = harsh;
    }

    pub fn set_vibrato_width(m: &mut Modifier, width: f64) {
        vibrato_mut(m).render_options.vibrato_width = width;
        m.set_width(width);
    }

    /// `draw()`.
    pub fn draw(vf: &mut Vf, id: ModifierId, ctx: &mut dyn RenderContext) -> vex::Result<()> {
        let Some(note_id) = vf[id].note else {
            return Err(RuntimeError::new("NoNoteForVibrato", "Can't draw vibrato without an attached note."));
        };

        vf[id].element.set_rendered(true);
        let m = &vf[id];
        let note = &vf[note_id];
        // Only x is used: an index-less vibrato (JS reads `ys[undefined]`) can ask for key 0.
        let start = note.get_modifier_start_xy(vf, Position::Right, m.index.unwrap_or(0), false)?;

        let vx = start.x + m.x_shift;
        let vy = note.get_y_for_top_text(vf, m.text_line) + 2.0;

        let ModifierKind::Vibrato(v) = &m.kind else { unreachable!("not a Vibrato") };
        Vibrato::render_vibrato(ctx, vx, vy, &v.render_options);
        Ok(())
    }

    /// `Vibrato.renderVibrato(ctx, x, y, opts)`.
    pub fn render_vibrato(ctx: &mut dyn RenderContext, mut x: f64, y: f64, opts: &VibratoRenderOptions) {
        let VibratoRenderOptions { harsh, vibrato_width, wave_width, wave_girth, wave_height } = *opts;
        let num_waves = vibrato_width / wave_width;

        ctx.begin_path();

        if harsh {
            ctx.move_to(x, y + wave_girth + 1.0);
            let mut i = 0.0;
            while i < num_waves / 2.0 {
                ctx.line_to(x + wave_width, y - (wave_height / 2.0));
                x += wave_width;
                ctx.line_to(x + wave_width, y + (wave_height / 2.0));
                x += wave_width;
                i += 1.0;
            }
            let mut i = 0.0;
            while i < num_waves / 2.0 {
                ctx.line_to(x - wave_width, (y - (wave_height / 2.0)) + wave_girth + 1.0);
                x -= wave_width;
                ctx.line_to(x - wave_width, (y + (wave_height / 2.0)) + wave_girth + 1.0);
                x -= wave_width;
                i += 1.0;
            }
            ctx.fill();
        } else {
            ctx.move_to(x, y + wave_girth);
            let mut i = 0.0;
            while i < num_waves / 2.0 {
                ctx.quadratic_curve_to(x + (wave_width / 2.0), y - (wave_height / 2.0), x + wave_width, y);
                x += wave_width;
                ctx.quadratic_curve_to(x + (wave_width / 2.0), y + (wave_height / 2.0), x + wave_width, y);
                x += wave_width;
                i += 1.0;
            }
            let mut i = 0.0;
            while i < num_waves / 2.0 {
                ctx.quadratic_curve_to(x - (wave_width / 2.0), (y + (wave_height / 2.0)) + wave_girth, x - wave_width, y + wave_girth);
                x -= wave_width;
                ctx.quadratic_curve_to(x - (wave_width / 2.0), (y - (wave_height / 2.0)) + wave_girth, x - wave_width, y + wave_girth);
                x -= wave_width;
                i += 1.0;
            }
            ctx.fill();
        }
    }
}
