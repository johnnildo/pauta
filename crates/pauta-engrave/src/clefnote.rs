//! Port of `src/clefnote.js` (VexFlow 1.2.93 + OSMD VexFlowPatch). Payload of `NoteKind::Clef`:
//! a clef drawn as a note (a mid-measure clef change, usually inside a `NoteSubGroup`).
//!
//! JS overwrites the Note's `glyph` (the glyph props of duration `b`) with a `Glyph`; here the
//! Glyph is [`ClefNote::glyph`] and `Note::glyph` keeps the props, which nothing reads for a
//! ClefNote. `setContext` (which hands the context to the glyph) is gone with the stored context.

use crate::clef::{Clef, ClefType};
use crate::ghostnote::GhostNote;
use crate::glyph::Glyph;
use crate::note::{Note, NoteKind, NoteStruct};
use crate::render_context::RenderContext;
use crate::stavemodifier::{StaveModifier, StaveModifierKind};
use crate::vex::{self, RuntimeError};
use crate::vf::{NoteId, Vf};

/// The ClefNote part of a [`Note`].
#[derive(Clone, Debug, PartialEq)]
pub struct ClefNote {
    /// `type`.
    pub type_: String,
    /// `clef_obj`: the Clef stave modifier built by `setType`.
    pub clef_obj: StaveModifier,
    /// `clef`: `clef_obj.clef`.
    pub clef: ClefType,
    pub glyph: Glyph,
}

fn payload(note: &Note) -> &ClefNote {
    match &note.kind {
        NoteKind::Clef(c) => c,
        _ => unreachable!("not a ClefNote"),
    }
}

impl ClefNote {
    pub const CATEGORY: &'static str = "clefnote";

    /// `new ClefNote(type, size, annotation)`.
    #[allow(clippy::new_ret_no_self)]
    pub fn new(type_: &str, size: Option<&str>, annotation: Option<&str>) -> vex::Result<Note> {
        let note_struct = NoteStruct { duration: "b".to_string(), ..NoteStruct::default() };
        // The payload needs the Clef, which JS builds after the Note's Element: start with a
        // placeholder kind (a GhostNote payload draws no Element id).
        let mut note = Note::new_base(&note_struct, "ClefNote", NoteKind::Ghost(Box::new(GhostNote {})))?;
        let (payload, width) = ClefNote::build(type_, size, annotation);
        note.kind = NoteKind::Clef(Box::new(payload));
        note.set_width(width);
        note.ignore_ticks = true;
        Ok(note)
    }

    /// The Clef and Glyph `setType` builds, and the width it sets.
    fn build(type_: &str, size: Option<&str>, annotation: Option<&str>) -> (ClefNote, f64) {
        let clef_obj = Clef::new(type_, size, annotation);
        let StaveModifierKind::Clef(c) = &clef_obj.kind else { unreachable!("Clef::new builds a Clef") };
        let clef = c.clef.clone();
        let glyph = Glyph::new(clef.code, clef.point);
        let width = glyph.get_metrics().width;
        (ClefNote { type_: type_.to_string(), clef_obj, clef, glyph }, width)
    }

    /// `setType(type, size, annotation)`.
    pub fn set_type(note: &mut Note, type_: &str, size: Option<&str>, annotation: Option<&str>) {
        let (payload, width) = ClefNote::build(type_, size, annotation);
        note.kind = NoteKind::Clef(Box::new(payload));
        note.set_width(width);
    }

    /// `getClef()`.
    pub fn get_clef(note: &Note) -> &ClefType {
        &payload(note).clef
    }

    /// `preFormat()`.
    pub fn pre_format(vf: &mut Vf, id: NoteId) {
        Note::set_pre_formatted(vf, id, true);
    }

    /// `draw()`.
    pub fn draw(vf: &mut Vf, id: NoteId, ctx: &mut dyn RenderContext) -> vex::Result<()> {
        if vf[id].stave.is_none() {
            return Err(RuntimeError::new("NoStave", "Can't draw without a stave."));
        }
        vf[id].element.set_rendered(true);
        Note::format_stave(vf, id);
        let abs_x = vf[id].get_absolute_x(vf);

        let (note, stave) = Note::split_mut(vf, id);
        let stave = stave.expect("checked above");
        let NoteKind::Clef(c) = &mut note.kind else { unreachable!("not a ClefNote") };
        let line = c.clef.line.unwrap_or(f64::NAN);
        c.glyph.set_y_shift(stave.get_y_for_line(line) - stave.get_y_for_glyphs());
        c.glyph.render_to_stave(ctx, stave, abs_x);

        let StaveModifierKind::Clef(clef_obj) = &c.clef_obj.kind else { unreachable!("clef_obj is a Clef") };
        if let Some(annotation) = &clef_obj.annotation {
            let mut attachment = Glyph::new(annotation.code, annotation.point);
            attachment.set_y_shift(stave.get_y_for_line(annotation.line) - stave.get_y_for_glyphs());
            attachment.set_x_shift(annotation.x_shift);
            attachment.render_to_stave(ctx, stave, abs_x);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clef_note_takes_the_glyph_width_and_no_ticks() {
        let n = ClefNote::new("bass", Some("small"), None).unwrap();
        assert_eq!(n.get_category(), "clefnote");
        assert!(n.should_ignore_ticks());
        assert_eq!(ClefNote::get_clef(&n).code, "v79");
        assert_eq!(n.width, Glyph::new("v79", 32.0).get_metrics().width);
    }
}
