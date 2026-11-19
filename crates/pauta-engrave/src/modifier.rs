//! Port of `src/modifier.js` (VexFlow 1.2.93 + OSMD VexFlowPatch).
//!
//! TODO(port): not ported yet. `Modifier` is the one struct for every note modifier: the shared fields of `element.js` and
//! `modifier.js`, plus `kind`. It lives in `Vf::modifiers`.

use crate::accidental::Accidental;
use crate::annotation::Annotation;
use crate::articulation::Articulation;
use crate::bend::Bend;
use crate::dot::Dot;
use crate::frethandfinger::FretHandFinger;
use crate::gracenotegroup::GraceNoteGroup;
use crate::notesubgroup::NoteSubGroup;
use crate::ornament::Ornament;
use crate::stringnumber::StringNumber;
use crate::strokes::Stroke;
use crate::tremolo::Tremolo;
use crate::vibrato::Vibrato;
use crate::element::Element;

#[derive(Clone, Debug, PartialEq)]
pub struct Modifier {
    pub element: Element,
    // TODO(port): the Modifier fields.
    pub kind: ModifierKind,
}

/// The subclass of a [`Modifier`].
#[derive(Clone, Debug, PartialEq)]
pub enum ModifierKind {
    Accidental(Box<Accidental>),
    Dot(Box<Dot>),
    Articulation(Box<Articulation>),
    Ornament(Box<Ornament>),
    Annotation(Box<Annotation>),
    Tremolo(Box<Tremolo>),
    StringNumber(Box<StringNumber>),
    FretHandFinger(Box<FretHandFinger>),
    Stroke(Box<Stroke>),
    GraceNoteGroup(Box<GraceNoteGroup>),
    NoteSubGroup(Box<NoteSubGroup>),
    Bend(Box<Bend>),
    Vibrato(Box<Vibrato>),
}
