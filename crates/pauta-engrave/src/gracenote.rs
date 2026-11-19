//! Port of `src/gracenote.js` (VexFlow 1.2.93 + OSMD VexFlowPatch). A GraceNote is a
//! `NoteKind::Stave` note whose `StaveNote::grace` holds this data; the overrides
//! (`getCategory`, `getStemExtension`, `draw`) are arms in the base fns.

use crate::beam::Beam;
use crate::note::{Note, NoteKind, NoteStruct};
use crate::render_context::RenderContext;
use crate::stavenote::StaveNote;
use crate::stem::Stem;
use crate::tables;
use crate::vex;
use crate::vf::{NoteId, Vf};

/// The GraceNote part of a StaveNote.
#[derive(Clone, Debug, PartialEq)]
pub struct GraceNote {
    pub slash: bool,
    pub slur: bool,
}

/// `{ x1, y1, x2, y2 }` of the slash.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SlashBBox {
    pub x1: f64,
    pub y1: f64,
    pub x2: f64,
    pub y2: f64,
}

impl GraceNote {
    pub const CATEGORY: &'static str = "gracenotes";
    pub const LEDGER_LINE_OFFSET: f64 = 2.0;
    pub const SCALE: f64 = 0.66;

    /// `new GraceNote(note_struct)`.
    #[allow(clippy::new_ret_no_self)]
    pub fn new(mut note_struct: NoteStruct) -> vex::Result<Note> {
        note_struct.glyph_font_scale = Some(tables::DEFAULT_NOTATION_FONT_SCALE * GraceNote::SCALE);
        note_struct.stroke_px = Some(GraceNote::LEDGER_LINE_OFFSET);
        let grace = GraceNote { slash: note_struct.slash, slur: true };
        let mut note = StaveNote::new_typed(note_struct, "GraceNote", Some(grace))?;
        StaveNote::build_note_heads(&mut note);
        note.width = 3.0;
        Ok(note)
    }

    /// `getStemExtension()`. gracenote.js tests `stem_extension_override`, a property nothing
    /// sets (the real one is `stemExtensionOverride`), so `setStemLength` never applies here.
    pub fn get_stem_extension(note: &Note) -> f64 {
        match &note.glyph {
            Some(glyph) => {
                let mut ret = note.get_stem_extension_stemmable();
                if glyph.stem {
                    let stave_note_scale = GraceNote::get_stave_note_scale(note);
                    ret = ((Stem::HEIGHT + ret) * stave_note_scale) - Stem::HEIGHT;
                }
                ret
            }
            None => 0.0,
        }
    }

    pub fn get_stave_note_scale(note: &Note) -> f64 {
        note.render_options.glyph_font_scale.unwrap_or(f64::NAN) / tables::DEFAULT_NOTATION_FONT_SCALE
    }

    /// The part of `draw()` after `super.draw()`: the slash.
    pub fn draw_slash(vf: &mut Vf, id: NoteId, ctx: &mut dyn RenderContext) {
        vf[id].element.set_rendered(true);
        let note = &vf[id];
        let NoteKind::Stave(s) = &note.kind else { return };
        let slash = s.grace.as_ref().is_some_and(|g| g.slash);
        if !(slash && note.stem.is_some()) {
            return;
        }
        let stave_note_scale = GraceNote::get_stave_note_scale(note);
        let offset_scale = stave_note_scale / 0.66;
        let slash_bbox;
        if let Some(beam) = note.beam {
            if !vf[beam].is_post_formatted() {
                Beam::post_format(vf, beam);
            }
            slash_bbox = GraceNote::calc_beamed_notes_slash_bbox(vf, id, 8.0 * offset_scale, 8.0 * offset_scale, 6.0 * offset_scale, 5.0 * offset_scale);
        } else {
            let stem = note.stem.as_ref().expect("checked");
            let stem_direction = note.get_stem_direction();
            let note_head_bounds = StaveNote::get_note_head_bounds(note, vf);
            let note_stem_height = stem.get_height();
            let mut x = note.get_absolute_x(vf);
            let mut y = if stem_direction == Stem::DOWN {
                note_head_bounds.y_top.unwrap_or(0.0) - note_stem_height
            } else {
                note_head_bounds.y_bottom.unwrap_or(0.0) - note_stem_height
            };

            let glyph = note.glyph.as_ref().expect("glyph");
            let default_stem_extention = if stem_direction == Stem::DOWN { glyph.stem_down_extension } else { glyph.stem_up_extension };

            let mut default_offset_y = tables::STEM_HEIGHT;
            default_offset_y -= default_offset_y / 2.8;
            default_offset_y += default_stem_extention;
            y += (default_offset_y * stave_note_scale) * stem_direction;

            let (x1, y1, x2, y2) = if stem_direction == Stem::UP { (1.0, 0.0, 13.0, -9.0) } else { (-4.0, 1.0, 13.0, 9.0) };

            x += x1 * offset_scale;
            y += y1 * offset_scale;
            slash_bbox = SlashBBox { x1: x, y1: y, x2: x + (x2 * offset_scale), y2: y + (y2 * offset_scale) };
        }

        ctx.save();
        ctx.set_line_width(offset_scale);
        ctx.begin_path();
        ctx.move_to(slash_bbox.x1, slash_bbox.y1);
        ctx.line_to(slash_bbox.x2, slash_bbox.y2);
        ctx.close_path();
        ctx.stroke();
        ctx.restore();
    }

    /// `calcBeamedNotesSlashBBox(slashStemOffset, slashBeamOffset, protrusions)`.
    pub fn calc_beamed_notes_slash_bbox(
        vf: &Vf,
        id: NoteId,
        mut slash_stem_offset: f64,
        slash_beam_offset: f64,
        protrusion_stem: f64,
        protrusion_beam: f64,
    ) -> SlashBBox {
        let note = &vf[id];
        let beam = &vf[note.beam.expect("beamed")];
        let beam_slope = beam.get_slope();
        let beam_notes = beam.get_notes();
        let is_beam_end_note = beam_notes.last() == Some(&id);
        let scale_x = if is_beam_end_note { -1.0 } else { 1.0 };
        let beam_angle = (beam_slope * scale_x).atan();

        let i_point_dx = beam_angle.cos() * slash_beam_offset;
        let i_point_dy = beam_angle.sin() * slash_beam_offset;

        slash_stem_offset *= note.get_stem_direction();
        let slash_angle = ((i_point_dy - slash_stem_offset) / i_point_dx).atan();
        let protrusion_stem_dx = slash_angle.cos() * protrusion_stem * scale_x;
        let protrusion_stem_dy = slash_angle.sin() * protrusion_stem;
        let protrusion_beam_dx = slash_angle.cos() * protrusion_beam * scale_x;
        let protrusion_beam_dy = slash_angle.sin() * protrusion_beam;

        let stem_x = note.get_stem_x(vf);
        let stem0_x = vf[beam_notes[0]].get_stem_x(vf);
        let stem_y = beam.get_beam_y_to_draw(vf) + ((stem_x - stem0_x) * beam_slope);

        SlashBBox {
            x1: stem_x - protrusion_stem_dx,
            y1: stem_y + slash_stem_offset - protrusion_stem_dy,
            x2: stem_x + (i_point_dx * scale_x) + protrusion_beam_dx,
            y2: stem_y + i_point_dy + protrusion_beam_dy,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grace_stem_is_scaled() {
        let n = GraceNote::new(NoteStruct::new(&["c/4"], "8")).unwrap();
        assert_eq!(n.get_category(), "gracenotes");
        assert!((n.get_stem_extension() - ((35.0 * 0.66) - 35.0)).abs() < 1e-9);
        assert_eq!(n.width, 3.0);
    }
}
