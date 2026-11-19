//! Port of `src/annotation.js` (VexFlow 1.2.93 + OSMD VexFlowPatch).
//!
//! TODO(port): not ported yet. Payload of `ModifierKind::Annotation`. The fns below are the ones
//! `ModifierContext` and `Modifier` call; fill them in (see "Note modifiers" in PORTING-GUIDE.md).

use crate::render_context::RenderContext;
use crate::vex;
use crate::vf::{ModifierContextId, ModifierId, Vf};

/// The Annotation part of a [`crate::modifier::Modifier`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Annotation {
    // TODO(port)
}

impl Annotation {
    pub const CATEGORY: &'static str = "annotations";

    /// `Annotation.format(modifiers, state)`; `state` is `vf[mc].state`.
    pub fn format(vf: &mut Vf, modifiers: &[ModifierId], mc: ModifierContextId) -> bool {
        if modifiers.is_empty() {
            return false;
        }
        let _ = (vf, mc);
        todo!("TODO(port): annotation.js format")
    }

    /// `draw()`.
    pub fn draw(vf: &mut Vf, id: ModifierId, ctx: &mut dyn RenderContext) -> vex::Result<()> {
        let _ = (vf, id, ctx);
        todo!("TODO(port): annotation.js draw")
    }
}
