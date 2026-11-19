//! Port of `src/ornament.js` (VexFlow 1.2.93 + OSMD VexFlowPatch). Payload of
//! `ModifierKind::Ornament`.

use crate::boundingbox::js_max;
use crate::element::Element;
use crate::glyph::Glyph;
use crate::modifier::{Modifier, ModifierKind, Position};
use crate::render_context::RenderContext;
use crate::stavenote::StaveNote;
use crate::tables;
use crate::tickcontext::TickContext;
use crate::vex::{self, RuntimeError};
use crate::vf::{ModifierContextId, ModifierId, Vf};

/// `render_options` of an Ornament.
#[derive(Clone, Debug, PartialEq)]
pub struct OrnamentRenderOptions {
    pub font_scale: f64,
    /// `accidentalLowerPadding`.
    pub accidental_lower_padding: f64,
    /// `accidentalUpperPadding`.
    pub accidental_upper_padding: f64,
}

/// The Ornament part of a [`Modifier`].
#[derive(Clone, Debug, PartialEq)]
pub struct Ornament {
    /// `type`.
    pub type_: String,
    pub delayed: bool,
    /// `accidentalUpper`.
    pub accidental_upper: Option<Glyph>,
    /// `accidentalLower`.
    pub accidental_lower: Option<Glyph>,
    pub render_options: OrnamentRenderOptions,
    /// `ornament.code`.
    pub ornament: &'static str,
    pub glyph: Glyph,
    /// `delayXShift`: computed on the first draw of a delayed ornament and reused after.
    pub delay_x_shift: Option<f64>,
}

fn orn(m: &Modifier) -> &Ornament {
    match &m.kind {
        ModifierKind::Ornament(o) => o,
        _ => panic!("not an Ornament"),
    }
}

fn orn_mut(m: &mut Modifier) -> &mut Ornament {
    match &mut m.kind {
        ModifierKind::Ornament(o) => o,
        _ => panic!("not an Ornament"),
    }
}

impl Ornament {
    pub const CATEGORY: &'static str = "ornaments";

    /// `Ornament.format(ornaments, state)`.
    pub fn format(vf: &mut Vf, ornaments: &[ModifierId], mc: ModifierContextId) -> bool {
        if ornaments.is_empty() {
            return false;
        }

        let mut width = 0.0;
        for &o in ornaments {
            let increment = 2.0;

            width = js_max(vf[o].get_width(), width);

            if vf[o].get_position() == Position::Above {
                let line = vf[mc].state.top_text_line;
                vf[o].set_text_line(line);
                vf[mc].state.top_text_line += increment;
            } else {
                let line = vf[mc].state.text_line;
                vf[o].set_text_line(line);
                vf[mc].state.text_line += increment;
            }
        }

        let state = &mut vf[mc].state;
        state.left_shift += width / 2.0;
        state.right_shift += width / 2.0;
        true
    }

    /// `new Ornament(type)`: `type` is a key of `Flow.ornamentCodes`.
    #[allow(clippy::new_ret_no_self)]
    pub fn new(type_: &str) -> vex::Result<Modifier> {
        let element = Element::with_type("Ornament");
        let render_options =
            OrnamentRenderOptions { font_scale: 38.0, accidental_lower_padding: 3.0, accidental_upper_padding: 3.0 };
        let ornament = tables::ornament_codes(type_)
            .ok_or_else(|| RuntimeError::new("ArgumentError", format!("Ornament not found: '{type_}'")))?;
        let mut glyph = Glyph::new(ornament, render_options.font_scale);
        glyph.set_origin(0.5, 1.0);

        let mut m = Modifier::from_parts(
            element,
            ModifierKind::Ornament(Box::new(Ornament {
                type_: type_.to_string(),
                delayed: false,
                accidental_upper: None,
                accidental_lower: None,
                render_options,
                ornament,
                glyph,
                delay_x_shift: None,
            })),
        );
        m.note = None;
        m.index = None;
        m.position = Position::Above;
        Ok(m)
    }

    /// `setDelayed(delayed)`.
    pub fn set_delayed(m: &mut Modifier, delayed: bool) {
        orn_mut(m).delayed = delayed;
    }

    fn accidental_glyph(o: &Ornament, accid: &str) -> vex::Result<Glyph> {
        let scale = o.render_options.font_scale / 1.3;
        // `Flow.accidentalCodes(accid).code`: a TypeError for an unknown accidental.
        let code = tables::accidental_codes(accid)
            .ok_or_else(|| RuntimeError::new("TypeError", format!("ornament.js: unknown accidental {accid}")))?
            .code;
        let mut glyph = Glyph::new(code, scale);
        glyph.set_origin(0.5, 1.0);
        Ok(glyph)
    }

    /// `setUpperAccidental(accid)`.
    pub fn set_upper_accidental(m: &mut Modifier, accid: &str) -> vex::Result<()> {
        let o = orn_mut(m);
        o.accidental_upper = Some(Ornament::accidental_glyph(o, accid)?);
        Ok(())
    }

    /// `setLowerAccidental(accid)`.
    pub fn set_lower_accidental(m: &mut Modifier, accid: &str) -> vex::Result<()> {
        let o = orn_mut(m);
        o.accidental_lower = Some(Ornament::accidental_glyph(o, accid)?);
        Ok(())
    }

    /// `draw()`: above the stem (or the head on the stem-down side), stacked with its
    /// accidentals.
    pub fn draw(vf: &mut Vf, id: ModifierId, ctx: &mut dyn RenderContext) -> vex::Result<()> {
        let m = &vf[id];
        let (Some(note_id), Some(index)) = (m.note, m.index) else {
            return Err(RuntimeError::new("NoAttachedNote", "Can't draw Ornament without a note and index."));
        };
        vf[id].element.set_rendered(true);

        let m = &vf[id];
        let o = orn(m);
        let text_line = m.text_line;
        let note = &vf[note_id];
        let stem_dir = note.get_stem_direction();
        let stave = &vf[note.stave.expect("ornament.js draw: note without stave")];

        let stem_extents = note.get_stem().expect("ornament.js draw: note without stem").get_extents();
        let mut y = if stem_dir == StaveNote::STEM_DOWN { stem_extents.base_y } else { stem_extents.top_y };

        // Tab stems are rendered outside the stave.
        if note.get_category() == "tabnotes" && (!note.has_stem() || stem_dir == StaveNote::STEM_DOWN) {
            y = stave.get_y_for_top_text(text_line);
        }

        let is_placed_on_notehead_side = stem_dir == StaveNote::STEM_DOWN;
        let spacing = stave.get_spacing_between_lines();
        let mut line_spacing = 1.0;

        // Beamed stems are longer than quarter note stems.
        if !is_placed_on_notehead_side && note.beam.is_some() {
            line_spacing += 0.5;
        }

        let total_spacing = spacing * (text_line + line_spacing);
        let glyph_y_between_lines = y - total_spacing;

        let start = note.get_modifier_start_xy(vf, m.position, index, false)?;
        let mut glyph_x = start.x;
        let mut glyph_y = crate::boundingbox::js_min(stave.get_y_for_top_text(text_line), glyph_y_between_lines);
        glyph_y += m.y_shift;

        let mut new_delay = None;
        if o.delayed {
            let delay_x_shift = match o.delay_x_shift {
                Some(d) => d,
                None => {
                    let mut d = o.glyph.get_metrics().width / 2.0;
                    let tick_context = note.get_tick_context().expect("ornament.js draw: note without tick context");
                    match TickContext::get_next_context(vf, tick_context) {
                        Some(next) => d += (vf[next].get_x() - glyph_x) * 0.5,
                        None => d += (stave.x + stave.width - glyph_x) * 0.5,
                    }
                    new_delay = Some(d);
                    d
                }
            };
            glyph_x += delay_x_shift;
        }

        let o = orn_mut(&mut vf[id]);
        if new_delay.is_some() {
            o.delay_x_shift = new_delay;
        }

        if let Some(lower) = &mut o.accidental_lower {
            lower.render(ctx, glyph_x, glyph_y);
            glyph_y -= lower.get_metrics().height;
            glyph_y -= o.render_options.accidental_lower_padding;
        }

        o.glyph.render(ctx, glyph_x, glyph_y);
        glyph_y -= o.glyph.get_metrics().height;

        if let Some(upper) = &mut o.accidental_upper {
            glyph_y -= o.render_options.accidental_upper_padding;
            upper.render(ctx, glyph_x, glyph_y);
        }
        Ok(())
    }
}
