//! Port of `src/ghostnote.js` (VexFlow 1.2.93 + OSMD VexFlowPatch). Payload of
//! `NoteKind::Ghost`: an invisible note that only takes up time (and draws its modifiers).

use crate::modifier::Modifier;
use crate::note::{Note, NoteKind, NoteStruct};
use crate::render_context::RenderContext;
use crate::vex::{self, RuntimeError};
use crate::vf::{NoteId, Vf};

/// The GhostNote part of a [`Note`] (no own fields).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GhostNote {}

impl GhostNote {
    /// `new GhostNote(duration)` with a duration string.
    #[allow(clippy::new_ret_no_self)]
    pub fn new(duration: &str) -> vex::Result<Note> {
        GhostNote::from_struct(NoteStruct { duration: duration.to_string(), ..NoteStruct::default() })
    }

    /// `new GhostNote(note_struct)`.
    pub fn from_struct(note_struct: NoteStruct) -> vex::Result<Note> {
        let mut note = Note::new_base(&note_struct, "GhostNote", NoteKind::Ghost(Box::default()))?;
        note.set_width(0.0);
        Ok(note)
    }

    /// `preFormat()`.
    pub fn pre_format(vf: &mut Vf, id: NoteId) {
        Note::set_pre_formatted(vf, id, true);
    }

    /// `draw()`: only the modifiers.
    pub fn draw(vf: &mut Vf, id: NoteId, ctx: &mut dyn RenderContext) -> vex::Result<()> {
        if vf[id].stave.is_none() {
            return Err(RuntimeError::new("NoStave", "Can't draw without a stave."));
        }
        vf[id].element.set_rendered(true);
        let mods = vf[id].modifiers.clone();
        for m in mods {
            Modifier::draw_with_style(vf, m, ctx)?;
        }
        Ok(())
    }
}
