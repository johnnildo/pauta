//! The arena that owns every VexFlow object other objects point to (no JS counterpart; see
//! "pauta-engrave (VexFlow) specifics" in PORTING-GUIDE.md).
//!
//! JS links notes, voices, tick contexts, modifier contexts, beams, tuplets and staves both
//! ways. Here each kind lives in one `Vec` on [`Vf`] and links are typed ids; `vf[id]` indexes.
//! Objects nothing else points to (StaveTie, Curve, StaveConnector, TextBracket, PedalMarking,
//! MultiMeasureRest, Formatter) are plain values owned by the caller.

use std::ops::{Index, IndexMut};

use crate::beam::Beam;
use crate::modifier::Modifier;
use crate::modifiercontext::ModifierContext;
use crate::note::Note;
use crate::stave::Stave;
use crate::tickcontext::TickContext;
use crate::tuplet::Tuplet;
use crate::voice::Voice;

#[derive(Default)]
pub struct Vf {
    /// Every Tickable that sits in voices: StaveNote (and GraceNote), TabNote, GhostNote,
    /// ClefNote.
    pub notes: Vec<Note>,
    /// Note modifiers (accidentals, dots, articulations, ...).
    pub modifiers: Vec<Modifier>,
    pub staves: Vec<Stave>,
    pub voices: Vec<Voice>,
    pub tick_contexts: Vec<TickContext>,
    pub modifier_contexts: Vec<ModifierContext>,
    pub beams: Vec<Beam>,
    pub tuplets: Vec<Tuplet>,
}

macro_rules! arena {
    ($(#[$doc:meta])* $id:ident, $field:ident, $ty:ty, $add:ident) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub struct $id(pub u32);

        impl Index<$id> for Vf {
            type Output = $ty;
            fn index(&self, id: $id) -> &$ty {
                &self.$field[id.0 as usize]
            }
        }

        impl IndexMut<$id> for Vf {
            fn index_mut(&mut self, id: $id) -> &mut $ty {
                &mut self.$field[id.0 as usize]
            }
        }

        impl Vf {
            /// Moves the object into the arena and returns its id.
            pub fn $add(&mut self, value: $ty) -> $id {
                self.$field.push(value);
                $id((self.$field.len() - 1) as u32)
            }
        }
    };
}

arena!(
    /// A note in [`Vf::notes`].
    NoteId, notes, Note, add_note
);
arena!(
    /// A note modifier in [`Vf::modifiers`].
    ModifierId, modifiers, Modifier, add_modifier
);
arena!(StaveId, staves, Stave, add_stave);
arena!(VoiceId, voices, Voice, add_voice);
arena!(TickContextId, tick_contexts, TickContext, add_tick_context);
arena!(ModifierContextId, modifier_contexts, ModifierContext, add_modifier_context);
arena!(BeamId, beams, Beam, add_beam);
arena!(TupletId, tuplets, Tuplet, add_tuplet);

impl Vf {
    pub fn new() -> Vf {
        Vf::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stave::StaveOptions;

    #[test]
    fn ids_index_the_arena() {
        let mut vf = Vf::new();
        let a = vf.add_stave(Stave::new(0.0, 0.0, 100.0, StaveOptions::default()));
        let b = vf.add_stave(Stave::new(0.0, 100.0, 100.0, StaveOptions::default()));
        vf[b].set_y(50.0);
        assert_eq!((a, b), (StaveId(0), StaveId(1)));
        assert_eq!(vf[b].y, 50.0);
    }
}
