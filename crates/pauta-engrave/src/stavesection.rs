//! Port of `src/stavesection.js` (VexFlow 1.2.93 + OSMD VexFlowPatch).
//!
//! TODO(port): not ported yet. Payload of `StaveModifierKind::StaveSection`; `Stave` has the method that creates it.

use crate::render_context::RenderContext;
use crate::stave::Stave;
use crate::stavemodifier::StaveModifier;

/// The StaveSection part of a [`StaveModifier`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StaveSection {
    // TODO(port)
}

impl StaveSection {
    pub const CATEGORY: &'static str = "stavesection";

    pub fn draw(_m: &mut StaveModifier, _stave: &Stave, _shift_x: f64, _ctx: &mut dyn RenderContext) {
        todo!("stavesection.js draw")
    }
}
