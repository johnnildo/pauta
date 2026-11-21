//! Port of `src/modifier.js` (VexFlow 1.2.93 + OSMD VexFlowPatch).
//!
//! `Modifier` is the one struct for every note modifier: the fields of `element.js` and
//! `modifier.js`, plus `kind` for the subclass payload. It lives in `Vf::modifiers`; its note is
//! `note: Option<NoteId>` (`vf[m.note.unwrap()]`, and that note's stave is `vf[note].stave`).
//!
//! Virtual methods (`getCategory`, `getWidth`, `setNote`, `draw`) are `match`es on `kind` here;
//! a new kind adds one arm to each. Each kind's `static format(modifiers, state, context)` is
//! `fn format(vf: &mut Vf, modifiers: &[ModifierId], mc: ModifierContextId) -> bool` in its
//! module (state is `vf[mc].state`), called by `ModifierContext::pre_format` in JS order.

use crate::accidental::Accidental;
use crate::annotation::Annotation;
use crate::articulation::Articulation;
use crate::bend::Bend;
use crate::dot::Dot;
use crate::element::Element;
use crate::frethandfinger::FretHandFinger;
use crate::gracenotegroup::GraceNoteGroup;
use crate::notesubgroup::NoteSubGroup;
use crate::ornament::Ornament;
use crate::render_context::RenderContext;
use crate::stringnumber::StringNumber;
use crate::strokes::Stroke;
use crate::tremolo::Tremolo;
use crate::vex::{self, RuntimeError};
use crate::vf::{ModifierContextId, ModifierId, NoteId, Vf};
use crate::vibrato::Vibrato;

/// `Modifier.Position`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum Position {
    Left = 1,
    Right = 2,
    Above = 3,
    Below = 4,
}

impl Position {
    pub fn from_value(v: f64) -> Option<Position> {
        [Position::Left, Position::Right, Position::Above, Position::Below].into_iter().find(|&p| f64::from(p as i32) == v)
    }

    /// `Modifier.PositionString`.
    pub fn from_string(s: &str) -> Option<Position> {
        match s {
            "above" => Some(Position::Above),
            "below" => Some(Position::Below),
            "left" => Some(Position::Left),
            "right" => Some(Position::Right),
            _ => None,
        }
    }
}

/// The `font` object of the text-drawing modifiers (`{ family, size, weight }`); `weight` is
/// `None` for `undefined`.
#[derive(Clone, Debug, PartialEq)]
pub struct ModifierFont {
    pub family: String,
    pub size: f64,
    pub weight: Option<String>,
}

impl ModifierFont {
    pub fn new(family: &str, size: f64, weight: Option<&str>) -> ModifierFont {
        ModifierFont { family: family.to_string(), size, weight: weight.map(str::to_string) }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Modifier {
    pub element: Element,
    pub width: f64,
    pub note: Option<NoteId>,
    /// The key index (`null` until set).
    pub index: Option<usize>,
    pub text_line: f64,
    pub position: Position,
    pub modifier_context: Option<ModifierContextId>,
    pub x_shift: f64,
    pub y_shift: f64,
    /// `spacingFromNextModifier`.
    pub spacing_from_next_modifier: f64,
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

impl Modifier {
    pub const CATEGORY: &'static str = "none";

    /// The Modifier constructor: creates the Element with `type_` (the subclass's type).
    pub fn new_base(type_: &str, kind: ModifierKind) -> Modifier {
        Modifier::from_parts(Element::with_type(type_), kind)
    }

    /// The Modifier fields around an Element the subclass constructor already created (for
    /// constructors that build glyphs before they can assemble the payload).
    pub fn from_parts(element: Element, kind: ModifierKind) -> Modifier {
        Modifier {
            element,
            width: 0.0,
            note: None,
            index: None,
            text_line: 0.0,
            position: Position::Left,
            modifier_context: None,
            x_shift: 0.0,
            y_shift: 0.0,
            spacing_from_next_modifier: 0.0,
            kind,
        }
    }

    pub fn is_dot(m: &Modifier) -> bool {
        matches!(m.kind, ModifierKind::Dot(_))
    }

    /// `getCategory()`.
    pub fn get_category(&self) -> &'static str {
        match &self.kind {
            ModifierKind::Accidental(_) => Accidental::CATEGORY,
            ModifierKind::Dot(_) => Dot::CATEGORY,
            ModifierKind::Articulation(_) => Articulation::CATEGORY,
            ModifierKind::Ornament(_) => Ornament::CATEGORY,
            ModifierKind::Annotation(_) => Annotation::CATEGORY,
            ModifierKind::Tremolo(_) => Tremolo::CATEGORY,
            ModifierKind::StringNumber(_) => StringNumber::CATEGORY,
            ModifierKind::FretHandFinger(_) => FretHandFinger::CATEGORY,
            ModifierKind::Stroke(_) => Stroke::CATEGORY,
            ModifierKind::GraceNoteGroup(_) => GraceNoteGroup::CATEGORY,
            ModifierKind::NoteSubGroup(_) => NoteSubGroup::CATEGORY,
            ModifierKind::Bend(_) => Bend::CATEGORY,
            ModifierKind::Vibrato(_) => Vibrato::CATEGORY,
        }
    }

    /// `getWidth()`, with Accidental's override.
    pub fn get_width(&self) -> f64 {
        match &self.kind {
            ModifierKind::Accidental(a) => a.get_width(),
            ModifierKind::Articulation(a) if a.width_override.is_some() => a.width_override.unwrap_or(self.width),
            _ => self.width,
        }
    }

    pub fn set_width(&mut self, width: f64) -> &mut Self {
        self.width = width;
        self
    }

    pub fn get_note(&self) -> Option<NoteId> {
        self.note
    }

    /// `setNote(note)`, with the Dot and Accidental overrides (smaller for grace notes).
    pub fn set_note(vf: &mut Vf, id: ModifierId, note: NoteId) {
        let category = vf[note].get_category();
        let m = &mut vf[id];
        match &m.kind {
            ModifierKind::Dot(_) => Dot::set_note(m, note, category),
            ModifierKind::Accidental(_) => Accidental::set_note(m, note, category),
            _ => m.note = Some(note),
        }
    }

    pub fn get_index(&self) -> Option<usize> {
        self.index
    }

    pub fn set_index(&mut self, index: usize) -> &mut Self {
        self.index = Some(index);
        self
    }

    pub fn get_modifier_context(&self) -> Option<ModifierContextId> {
        self.modifier_context
    }

    pub fn set_modifier_context(&mut self, c: ModifierContextId) -> &mut Self {
        self.modifier_context = Some(c);
        self
    }

    pub fn get_position(&self) -> Position {
        self.position
    }

    pub fn set_position(&mut self, position: Position) -> &mut Self {
        self.position = position;
        self
    }

    pub fn set_text_line(&mut self, line: f64) -> &mut Self {
        self.text_line = line;
        self
    }

    pub fn set_y_shift(&mut self, y: f64) -> &mut Self {
        self.y_shift = y;
        self
    }

    pub fn set_spacing_from_next_modifier(&mut self, x: f64) {
        self.spacing_from_next_modifier = x;
    }

    pub fn get_spacing_from_next_modifier(&self) -> f64 {
        self.spacing_from_next_modifier
    }

    /// `setXShift(x)`: away from the note (left modifiers shift left); Bend's override keeps the
    /// sign and updates its width.
    pub fn set_x_shift(&mut self, x: f64) {
        if let ModifierKind::Bend(_) = self.kind {
            Bend::set_x_shift(self, x);
            return;
        }
        self.x_shift = 0.0;
        if self.position == Position::Left {
            self.x_shift -= x;
        } else {
            self.x_shift += x;
        }
    }

    pub fn get_x_shift(&self) -> f64 {
        self.x_shift
    }

    /// `draw()`.
    pub fn draw(vf: &mut Vf, id: ModifierId, ctx: &mut dyn RenderContext) -> vex::Result<()> {
        match &vf[id].kind {
            ModifierKind::Accidental(_) => Accidental::draw(vf, id, ctx),
            ModifierKind::Dot(_) => Dot::draw(vf, id, ctx),
            ModifierKind::Articulation(_) => Articulation::draw(vf, id, ctx),
            ModifierKind::Ornament(_) => Ornament::draw(vf, id, ctx),
            ModifierKind::Annotation(_) => Annotation::draw(vf, id, ctx),
            ModifierKind::Tremolo(_) => Tremolo::draw(vf, id, ctx),
            ModifierKind::StringNumber(_) => StringNumber::draw(vf, id, ctx),
            ModifierKind::FretHandFinger(_) => FretHandFinger::draw(vf, id, ctx),
            ModifierKind::Stroke(_) => Stroke::draw(vf, id, ctx),
            ModifierKind::GraceNoteGroup(_) => GraceNoteGroup::draw(vf, id, ctx),
            ModifierKind::NoteSubGroup(_) => NoteSubGroup::draw(vf, id, ctx),
            ModifierKind::Bend(_) => Bend::draw(vf, id, ctx),
            ModifierKind::Vibrato(_) => Vibrato::draw(vf, id, ctx),
        }
    }

    /// `drawWithStyle()`: the modifier's own style around `draw`.
    pub fn draw_with_style(vf: &mut Vf, id: ModifierId, ctx: &mut dyn RenderContext) -> vex::Result<()> {
        let style = vf[id].element.style.clone();
        Element::apply_style(ctx, style.as_ref());
        Modifier::draw(vf, id, ctx)?;
        Element::restore_style(ctx, style.as_ref());
        Ok(())
    }

    /// Modifier.prototype.draw: subclasses must override it.
    pub fn draw_unimplemented() -> vex::Result<()> {
        Err(RuntimeError::new("MethodNotImplemented", "draw() not implemented for this modifier."))
    }

    /// `alignSubNotesWithNote(subNotes, note)`: puts grace notes / sub-notes left of `note`.
    pub fn align_sub_notes_with_note(vf: &mut Vf, id: ModifierId, sub_notes: &[NoteId], note: NoteId) {
        let tick_context = vf[note].tick_context.expect("modifier.js alignSubNotesWithNote: note without tick context");
        let extra_px = vf[tick_context].get_extra_px(vf);
        let sub_note_x_offset =
            vf[tick_context].get_x() - extra_px.left - extra_px.extra_left + vf[id].get_spacing_from_next_modifier();

        let stave = vf[note].stave;
        for &sub_note in sub_notes {
            let sub_tick_context = vf[sub_note].tick_context.expect("sub-note without tick context");
            match stave {
                Some(s) => crate::note::Note::set_stave(vf, sub_note, s),
                None => panic!("modifier.js alignSubNotesWithNote: note without stave"),
            }
            vf[sub_tick_context].set_x_offset(sub_note_x_offset);
        }
    }
}
