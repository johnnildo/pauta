//! Port of `src/note.js` (VexFlow 1.2.93 + OSMD VexFlowPatch).
//!
//! TODO(port): not ported yet. `Note` is the one struct for every Tickable in voices: it holds the shared fields of
//! `element.js`, `tickable.js`, `note.js` and `stemmablenote.js` (flat), plus `kind`. The methods of
//! those files are `impl Note` blocks in their own modules.

use crate::clefnote::ClefNote;
use crate::element::Element;
use crate::ghostnote::GhostNote;
use crate::stavenote::StaveNote;
use crate::tabnote::TabNote;

#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub element: Element,
    // TODO(port): the Tickable, Note and StemmableNote fields.
    pub kind: NoteKind,
}

/// The subclass of a [`Note`]. A GraceNote is a StaveNote with grace data (see `gracenote.rs`).
#[derive(Clone, Debug, PartialEq)]
pub enum NoteKind {
    Stave(Box<StaveNote>),
    Tab(Box<TabNote>),
    Ghost(Box<GhostNote>),
    Clef(Box<ClefNote>),
}
