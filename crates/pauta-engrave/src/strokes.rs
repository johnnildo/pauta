//! Port of `src/strokes.js` (VexFlow 1.2.93 + OSMD VexFlowPatch). Payload of
//! `ModifierKind::Stroke`: chord strokes (brushed, arpeggiated, rasgueado). OSMD draws its
//! arpeggios with it.

use crate::boundingbox::js_max;
use crate::glyph::Glyph;
use crate::modifier::{Modifier, ModifierFont, ModifierKind, Position};
use crate::note::{NoteKind, vex_max, vex_min};
use crate::render_context::RenderContext;
use crate::stavenote::StaveNote;
use crate::vex::{self, RuntimeError};
use crate::vf::{ModifierContextId, ModifierId, NoteId, Vf};

/// `Stroke.Type`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum StrokeType {
    BrushDown = 1,
    BrushUp = 2,
    /// Arpeggiated chord.
    RollDown = 3,
    /// Arpeggiated chord.
    RollUp = 4,
    RasquedoDown = 5,
    RasquedoUp = 6,
    /// Arpeggiated chord without an arrow.
    ArpeggioDirectionless = 7,
}

impl StrokeType {
    pub fn from_value(v: f64) -> Option<StrokeType> {
        use StrokeType::*;
        [BrushDown, BrushUp, RollDown, RollUp, RasquedoDown, RasquedoUp, ArpeggioDirectionless]
            .into_iter()
            .find(|&t| f64::from(t as i32) == v)
    }
}

/// The `options` argument of the constructor.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StrokeOptions {
    /// `all_voices` (JS default `true` when absent).
    pub all_voices: Option<bool>,
}

/// `render_options` of a Stroke.
#[derive(Clone, Debug, PartialEq)]
pub struct StrokeRenderOptions {
    pub font_scale: f64,
    pub stroke_px: f64,
    pub stroke_spacing: f64,
}

/// The Stroke part of a [`Modifier`].
#[derive(Clone, Debug, PartialEq)]
pub struct Stroke {
    pub options: StrokeOptions,
    /// Span the stroke across all voices of the ModifierContext.
    pub all_voices: bool,
    /// `note_end`: set by `addEndNote`, never read.
    pub note_end: Option<NoteId>,
    /// `type`.
    pub type_: StrokeType,
    pub render_options: StrokeRenderOptions,
    pub font: ModifierFont,
}

fn stroke(m: &Modifier) -> &Stroke {
    match &m.kind {
        ModifierKind::Stroke(s) => s,
        _ => panic!("not a Stroke"),
    }
}

fn stroke_mut(m: &mut Modifier) -> &mut Stroke {
    match &mut m.kind {
        ModifierKind::Stroke(s) => s,
        _ => panic!("not a Stroke"),
    }
}

impl Stroke {
    pub const CATEGORY: &'static str = "strokes";

    /// `Stroke.format(strokes, state)`: left of the notes; several strokes overlay each other.
    pub fn format(vf: &mut Vf, strokes: &[ModifierId], mc: ModifierContextId) -> bool {
        let left_shift = vf[mc].state.left_shift;
        let stroke_spacing = 0.0;

        if strokes.is_empty() {
            return true;
        }

        let stroke_list: Vec<(f64, ModifierId)> = strokes
            .iter()
            .map(|&s| {
                let note = &vf[vf[s].get_note().expect("strokes.js format: stroke without note")];
                if let NoteKind::Stave(_) = note.kind {
                    let props = &StaveNote::get_key_props(note)[vf[s].get_index().expect("stroke index")];
                    (if props.displaced { note.get_extra_left_px() } else { 0.0 }, s)
                } else {
                    // A TabNote: its string is the line, which nothing reads.
                    (0.0, s)
                }
            })
            .collect();

        let stroke_shift = left_shift;

        let mut x_shift = 0.0;
        for (shift, s) in stroke_list {
            vf[s].set_x_shift(stroke_shift + shift);
            x_shift = js_max(vf[s].get_width() + stroke_spacing, x_shift);
        }

        vf[mc].state.left_shift += x_shift;
        true
    }

    /// `new Stroke(type, options)`.
    #[allow(clippy::new_ret_no_self)]
    pub fn new(type_: StrokeType, options: StrokeOptions) -> Modifier {
        let mut m = Modifier::new_base(
            "Stroke",
            ModifierKind::Stroke(Box::new(Stroke {
                options,
                all_voices: options.all_voices.unwrap_or(true),
                note_end: None,
                type_,
                render_options: StrokeRenderOptions { font_scale: 38.0, stroke_px: 3.0, stroke_spacing: 10.0 },
                font: ModifierFont::new("serif", 10.0, Some("bold italic")),
            })),
        );
        m.note = None;
        m.index = None;
        m.position = Position::Left;
        m.set_x_shift(0.0);
        m.set_width(10.0);
        m
    }

    /// `addEndNote(note)`.
    pub fn add_end_note(m: &mut Modifier, note: NoteId) {
        stroke_mut(m).note_end = Some(note);
    }

    /// `draw()`.
    pub fn draw(vf: &mut Vf, id: ModifierId, ctx: &mut dyn RenderContext) -> vex::Result<()> {
        vf[id].element.set_rendered(true);
        let m = &vf[id];
        let (Some(note_id), Some(index)) = (m.note, m.index) else {
            return Err(RuntimeError::new("NoAttachedNote", "Can't draw stroke without a note and index."));
        };

        let s = stroke(m);
        let x_shift = m.x_shift;
        let note = &vf[note_id];
        let is_stave_note = matches!(note.kind, NoteKind::Stave(_));
        let start = note.get_modifier_start_xy(vf, m.position, index, false)?;
        let mut top_y = start.y;
        let mut bot_y = start.y;
        let x = start.x - 5.0;
        let line_space = vf[note.stave.expect("strokes.js draw: note without stave")].options.spacing_between_lines_px;

        let mc = m.modifier_context.expect("strokes.js draw: stroke without modifier context");
        for &n in vf[mc].get_notes(note.get_category()) {
            for &y in vf[n].get_ys()? {
                if note_id == n || s.all_voices {
                    top_y = vex_min(top_y, y);
                    bot_y = vex_max(bot_y, y);
                }
            }
        }

        let mut arrow = "";
        let mut arrow_shift_x = f64::NAN;
        let mut arrow_y = f64::NAN;
        let mut text_shift_x = f64::NAN;
        let mut text_y = f64::NAN;
        match s.type_ {
            StrokeType::BrushDown => {
                arrow = "vc3";
                arrow_shift_x = -3.0;
                arrow_y = top_y - (line_space / 2.0) + 10.0;
                bot_y += line_space / 2.0;
            }
            StrokeType::BrushUp => {
                arrow = "v11";
                arrow_shift_x = 0.5;
                arrow_y = bot_y + (line_space / 2.0);
                top_y -= line_space / 2.0;
            }
            StrokeType::RollDown | StrokeType::RasquedoDown => {
                arrow = "vc3";
                arrow_shift_x = -3.0;
                text_shift_x = x_shift + arrow_shift_x - 2.0;
                if is_stave_note {
                    top_y += 1.5 * line_space;
                    if (bot_y - top_y) % 2.0 != 0.0 {
                        bot_y += 0.5 * line_space;
                    } else {
                        bot_y += line_space;
                    }
                    arrow_y = top_y - line_space;
                    text_y = bot_y + line_space + 2.0;
                } else {
                    top_y += 1.5 * line_space;
                    bot_y += line_space;
                    arrow_y = top_y - 0.75 * line_space;
                    text_y = bot_y + 0.25 * line_space;
                }
            }
            StrokeType::RollUp | StrokeType::RasquedoUp => {
                arrow = "v52";
                arrow_shift_x = -4.0;
                text_shift_x = x_shift + arrow_shift_x - 1.0;
                if is_stave_note {
                    top_y += 0.5 * line_space;
                    if (bot_y - top_y) % 2.0 == 0.0 {
                        bot_y += line_space / 2.0;
                    }
                    arrow_y = bot_y + 0.5 * line_space;
                    text_y = top_y - 1.25 * line_space;
                } else {
                    top_y += 0.25 * line_space;
                    bot_y += 0.5 * line_space;
                    arrow_y = bot_y + 0.25 * line_space;
                    text_y = top_y - line_space;
                }
            }
            StrokeType::ArpeggioDirectionless => {
                top_y += 0.5 * line_space;
                // `* 0.5` can underlap instead of overlap.
                bot_y += line_space;
            }
        }

        // The stroke.
        if s.type_ == StrokeType::BrushDown || s.type_ == StrokeType::BrushUp {
            ctx.fill_rect(x + x_shift, top_y, 1.0, bot_y - top_y);
        } else if is_stave_note {
            let mut i = top_y;
            while i <= bot_y {
                Glyph::render_glyph(ctx, x + x_shift - 4.0, i, s.render_options.font_scale, "va3");
                i += line_space;
            }
        } else {
            let mut i = top_y;
            while i <= bot_y {
                Glyph::render_glyph(ctx, x + x_shift - 4.0, i, s.render_options.font_scale, "va3");
                i += 10.0;
            }
            if s.type_ == StrokeType::RasquedoDown {
                text_y = i + 0.25 * line_space;
            }
        }

        if s.type_ == StrokeType::ArpeggioDirectionless {
            return Ok(());
        }

        // The arrow head.
        Glyph::render_glyph(ctx, x + x_shift + arrow_shift_x, arrow_y, s.render_options.font_scale, arrow);

        // The rasgueado "R".
        if s.type_ == StrokeType::RasquedoDown || s.type_ == StrokeType::RasquedoUp {
            ctx.save();
            ctx.set_font(&s.font.family, s.font.size, s.font.weight.as_deref());
            ctx.fill_text("R", x + text_shift_x, text_y);
            ctx.restore();
        }
        Ok(())
    }
}
