//! Port of `src/stavetext.js` (VexFlow 1.2.93 + OSMD VexFlowPatch).
//!
//! TODO(port): not ported yet. Payload of `StaveModifierKind::StaveText`; `Stave` has the method that creates it.

use crate::render_context::RenderContext;
use crate::stave::Stave;
use crate::stavemodifier::StaveModifier;

/// The StaveText part of a [`StaveModifier`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StaveText {
    // TODO(port)
}

impl StaveText {
    pub const CATEGORY: &'static str = "stavetext";

    pub fn draw(_m: &mut StaveModifier, _stave: &Stave, _ctx: &mut dyn RenderContext) {
        todo!("stavetext.js draw")
    }
}
