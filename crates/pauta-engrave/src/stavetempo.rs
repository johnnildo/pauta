//! Port of `src/stavetempo.js` (VexFlow 1.2.93 + OSMD VexFlowPatch).
//!
//! TODO(port): not ported yet. Payload of `StaveModifierKind::StaveTempo`; `Stave` has the method that creates it.

use crate::render_context::RenderContext;
use crate::stave::Stave;
use crate::stavemodifier::StaveModifier;

/// The StaveTempo part of a [`StaveModifier`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StaveTempo {
    // TODO(port)
}

impl StaveTempo {
    pub const CATEGORY: &'static str = "stavetempo";

    pub fn draw(_m: &mut StaveModifier, _stave: &Stave, _shift_x: f64, _ctx: &mut dyn RenderContext) {
        todo!("stavetempo.js draw")
    }
}
