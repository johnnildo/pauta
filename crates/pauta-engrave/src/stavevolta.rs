//! Port of `src/stavevolta.js` (VexFlow 1.2.93 + OSMD VexFlowPatch).
//!
//! TODO(port): not ported yet. Payload of `StaveModifierKind::Volta`; `Stave` has the method that creates it.

use crate::render_context::RenderContext;
use crate::stave::Stave;
use crate::stavemodifier::StaveModifier;

/// The Volta part of a [`StaveModifier`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Volta {
    // TODO(port)
}

impl Volta {
    pub const CATEGORY: &'static str = "voltas";

    pub fn draw(_m: &mut StaveModifier, _stave: &Stave, _x: f64, _ctx: &mut dyn RenderContext) {
        todo!("stavevolta.js draw")
    }
}
