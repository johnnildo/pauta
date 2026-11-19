//! Port of `src/stavetie.js` (VexFlow 1.2.93 + OSMD VexFlowPatch).
//!
//! TODO(port): not ported yet. A plain struct owned by the caller; its methods take `&Vf`. The
//! signatures below are the ones GraceNoteGroup calls.

use crate::render_context::RenderContext;
use crate::vex;
use crate::vf::{NoteId, Vf};

/// The `notes` argument of `new StaveTie(notes, text)`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TieNotes {
    pub first_note: Option<NoteId>,
    pub last_note: Option<NoteId>,
    pub first_indices: Vec<usize>,
    pub last_indices: Vec<usize>,
}

/// `tie.render_options` (the fields GraceNoteGroup sets).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StaveTieRenderOptions {
    pub cp2: f64,
    pub y_shift: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StaveTie {
    // TODO(port)
    pub render_options: StaveTieRenderOptions,
}

impl StaveTie {
    /// `new StaveTie(notes, text)`.
    pub fn new(notes: TieNotes, text: Option<&str>) -> StaveTie {
        let _ = (notes, text);
        todo!("TODO(port): stavetie.js constructor")
    }

    /// `tie.setContext(ctx).draw()`.
    pub fn draw(&mut self, vf: &mut Vf, ctx: &mut dyn RenderContext) -> vex::Result<()> {
        let _ = (vf, ctx);
        todo!("TODO(port): stavetie.js draw")
    }
}
