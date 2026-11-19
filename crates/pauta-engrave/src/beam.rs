//! Port of `src/beam.js` (VexFlow 1.2.93 + OSMD VexFlowPatch).
//!
//! TODO(port): not ported yet. Lives in `Vf::beams`. The fns below are the ones the note and
//! formatter code calls; fill them in.

use crate::fraction::Fraction;
use crate::render_context::RenderContext;
use crate::vf::{BeamId, NoteId, Vf, VoiceId};

/// A beam in [`crate::vf::Vf::beams`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Beam {
    // TODO(port)
}

impl Beam {
    /// `beam.postFormat()` (StemmableNote.postFormat, GraceNote.draw).
    pub fn post_format(vf: &mut Vf, beam: BeamId) {
        let _ = (vf, beam);
        todo!("TODO(port): beam.js postFormat")
    }

    /// `beam.postFormatted`.
    pub fn is_post_formatted(&self) -> bool {
        todo!("TODO(port): beam.js postFormatted")
    }

    /// `beam.slope`.
    pub fn get_slope(&self) -> f64 {
        todo!("TODO(port): beam.js slope")
    }

    /// `beam.notes`.
    pub fn get_notes(&self) -> &[NoteId] {
        todo!("TODO(port): beam.js notes")
    }

    /// `beam.getBeamYToDraw()`.
    pub fn get_beam_y_to_draw(&self) -> f64 {
        todo!("TODO(port): beam.js getBeamYToDraw")
    }

    /// `Beam.applyAndGetBeams(voice, stem_direction, groups)` (FormatAndDraw with `auto_beam`).
    pub fn apply_and_get_beams(vf: &mut Vf, voice: VoiceId, stem_direction: Option<f64>, groups: Option<&[Fraction]>) -> Vec<BeamId> {
        let _ = (vf, voice, stem_direction, groups);
        todo!("TODO(port): beam.js applyAndGetBeams")
    }

    /// `beam.setContext(ctx).draw()`.
    pub fn draw(vf: &mut Vf, beam: BeamId, ctx: &mut dyn RenderContext) {
        let _ = (vf, beam, ctx);
        todo!("TODO(port): beam.js draw")
    }
}
