//! Port of `src/tuplet.js` (VexFlow 1.2.93 + OSMD VexFlowPatch).
//!
//! TODO(port): not ported yet. Lives in `Vf::tuplets`. The methods below are the ones the note
//! code calls (`Note::set_tuplet` / `reset_tuplet`).

/// A tuplet in [`crate::vf::Vf::tuplets`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tuplet {
    // TODO(port)
}

impl Tuplet {
    pub fn get_note_count(&self) -> f64 {
        todo!("TODO(port): tuplet.js getNoteCount")
    }

    pub fn get_notes_occupied(&self) -> f64 {
        todo!("TODO(port): tuplet.js getNotesOccupied")
    }
}
