//! Port of `src/frethandfinger.js` (VexFlow 1.2.93 + OSMD VexFlowPatch).
//!
//! TODO(port): not ported yet. Payload of `ModifierKind::FretHandFinger`. The fns below are the ones
//! `ModifierContext` and `Modifier` call; fill them in (see "Note modifiers" in PORTING-GUIDE.md).

use crate::render_context::RenderContext;
use crate::vex;
use crate::vf::{ModifierContextId, ModifierId, Vf};

/// The FretHandFinger part of a [`crate::modifier::Modifier`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FretHandFinger {
    // TODO(port)
}

impl FretHandFinger {
    pub const CATEGORY: &'static str = "frethandfinger";

    /// `FretHandFinger.format(modifiers, state)`; `state` is `vf[mc].state`.
    pub fn format(vf: &mut Vf, modifiers: &[ModifierId], mc: ModifierContextId) -> bool {
        if modifiers.is_empty() {
            return false;
        }
        let _ = (vf, mc);
        todo!("TODO(port): frethandfinger.js format")
    }

    /// `draw()`.
    pub fn draw(vf: &mut Vf, id: ModifierId, ctx: &mut dyn RenderContext) -> vex::Result<()> {
        let _ = (vf, id, ctx);
        todo!("TODO(port): frethandfinger.js draw")
    }
}
