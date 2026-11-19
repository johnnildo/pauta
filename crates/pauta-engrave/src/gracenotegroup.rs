//! Port of `src/gracenotegroup.js` (VexFlow 1.2.93 + OSMD VexFlowPatch).
//!
//! TODO(port): not ported yet. Payload of `ModifierKind::GraceNoteGroup`. The fns below are the ones
//! `ModifierContext` and `Modifier` call; fill them in (see "Note modifiers" in PORTING-GUIDE.md).

use crate::render_context::RenderContext;
use crate::vex;
use crate::vf::{ModifierContextId, ModifierId, Vf};

/// The GraceNoteGroup part of a [`crate::modifier::Modifier`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GraceNoteGroup {
    // TODO(port)
}

impl GraceNoteGroup {
    pub const CATEGORY: &'static str = "gracenotegroups";

    /// `GraceNoteGroup.format(modifiers, state)`; `state` is `vf[mc].state`.
    pub fn format(vf: &mut Vf, modifiers: &[ModifierId], mc: ModifierContextId) -> bool {
        if modifiers.is_empty() {
            return false;
        }
        let _ = (vf, mc);
        todo!("TODO(port): gracenotegroup.js format")
    }

    /// `draw()`.
    pub fn draw(vf: &mut Vf, id: ModifierId, ctx: &mut dyn RenderContext) -> vex::Result<()> {
        let _ = (vf, id, ctx);
        todo!("TODO(port): gracenotegroup.js draw")
    }

    /// `getGraceNotes()`: the grace notes of the group (notes in `Vf::notes`).
    pub fn get_grace_notes(vf: &Vf, id: ModifierId) -> Vec<crate::vf::NoteId> {
        let _ = (vf, id);
        todo!("TODO(port): gracenotegroup.js getGraceNotes")
    }
}
