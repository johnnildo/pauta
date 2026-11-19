//! Port of `src/tremolo.js` (VexFlow 1.2.93 + OSMD VexFlowPatch).
//!
//! TODO(port): not ported yet. Payload of `ModifierKind::Tremolo`. The fns below are the ones
//! `ModifierContext` and `Modifier` call; fill them in (see "Note modifiers" in PORTING-GUIDE.md).

use crate::render_context::RenderContext;
use crate::vex;
use crate::vf::{ModifierId, Vf};

/// The Tremolo part of a [`crate::modifier::Modifier`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tremolo {
    // TODO(port)
}

impl Tremolo {
    pub const CATEGORY: &'static str = "tremolo";

    /// `draw()`.
    pub fn draw(vf: &mut Vf, id: ModifierId, ctx: &mut dyn RenderContext) -> vex::Result<()> {
        let _ = (vf, id, ctx);
        todo!("TODO(port): tremolo.js draw")
    }
}
