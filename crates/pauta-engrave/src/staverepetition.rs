//! Port of `src/staverepetition.js` (VexFlow 1.2.93 + OSMD VexFlowPatch).
//!
//! TODO(port): not ported yet. Payload of `StaveModifierKind::Repetition`; `Stave` has the method that creates it.

use crate::render_context::RenderContext;
use crate::stave::Stave;
use crate::stavemodifier::StaveModifier;

/// The Repetition part of a [`StaveModifier`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Repetition {
    // TODO(port)
}

impl Repetition {
    pub const CATEGORY: &'static str = "repetitions";

    pub fn draw(_m: &mut StaveModifier, _stave: &Stave, _x: f64, _ctx: &mut dyn RenderContext) {
        todo!("staverepetition.js draw")
    }
}
