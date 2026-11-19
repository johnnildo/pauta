//! Port of `src/modifiercontext.js` (VexFlow 1.2.93 + OSMD VexFlowPatch). Lives in
//! `Vf::modifier_contexts`; not an Element in JS (no id).
//!
//! JS keeps one `modifiers[category]` list holding both notes (a StaveNote adds itself, category
//! `stavenotes`) and modifiers. Here notes and modifiers are kept apart (`notes`, `modifiers`,
//! each per category in insertion order); no category is used by both.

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
use crate::vibrato::Vibrato;
use crate::stavenote::StaveNote;
use crate::vex::{self, RuntimeError};
use crate::vf::{ModifierContextId, ModifierId, NoteId, Vf};

/// `state` of a ModifierContext, shared with every `format` call.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ModifierContextState {
    pub left_shift: f64,
    pub right_shift: f64,
    pub text_line: f64,
    pub top_text_line: f64,
}

/// What `getMetrics` returns.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ModifierContextMetrics {
    pub width: f64,
    pub spacing: f64,
    pub extra_left_px: f64,
    pub extra_right_px: f64,
}

/// A note modifier category's `static format(modifiers, state, context)`.
pub type FormatFn = fn(&mut Vf, &[ModifierId], ModifierContextId) -> bool;

/// `PREFORMAT` after StaveNote, in JS order: Dot, FretHandFinger, Accidental, Stroke,
/// GraceNoteGroup, NoteSubGroup, StringNumber, Articulation, Ornament, Annotation, Bend,
/// Vibrato.
pub const PREFORMAT: [(&str, FormatFn); 12] = [
    (Dot::CATEGORY, Dot::format),
    (FretHandFinger::CATEGORY, FretHandFinger::format),
    (Accidental::CATEGORY, Accidental::format),
    (Stroke::CATEGORY, Stroke::format),
    (GraceNoteGroup::CATEGORY, GraceNoteGroup::format),
    (NoteSubGroup::CATEGORY, NoteSubGroup::format),
    (StringNumber::CATEGORY, StringNumber::format),
    (Articulation::CATEGORY, Articulation::format),
    (Ornament::CATEGORY, Ornament::format),
    (Annotation::CATEGORY, Annotation::format),
    (Bend::CATEGORY, Bend::format),
    (Vibrato::CATEGORY, Vibrato::format),
];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ModifierContext {
    /// Notes added as modifiers (StaveNotes, category `stavenotes`), per category.
    pub notes: Vec<(&'static str, Vec<NoteId>)>,
    /// Note modifiers per category.
    pub modifiers: Vec<(&'static str, Vec<ModifierId>)>,
    pub pre_formatted: bool,
    pub post_formatted: bool,
    pub width: f64,
    pub spacing: f64,
    pub state: ModifierContextState,
    /// JS reads `this.formatted`, which nothing sets: `getMetrics` always throws.
    pub formatted: bool,
}

impl ModifierContext {
    pub fn new() -> ModifierContext {
        ModifierContext::default()
    }

    /// `addModifier(modifier)` for a note modifier.
    pub fn add_modifier(vf: &mut Vf, mc: ModifierContextId, modifier: ModifierId) {
        let category = vf[modifier].get_category();
        let c = &mut vf[mc];
        match c.modifiers.iter_mut().find(|(k, _)| *k == category) {
            Some((_, list)) => list.push(modifier),
            None => c.modifiers.push((category, vec![modifier])),
        }
        vf[modifier].set_modifier_context(mc);
        vf[mc].pre_formatted = false;
    }

    /// `addModifier(note)` for a note (StaveNote adds itself).
    pub fn add_note(vf: &mut Vf, mc: ModifierContextId, note: NoteId) {
        let category = vf[note].get_category();
        let c = &mut vf[mc];
        match c.notes.iter_mut().find(|(k, _)| *k == category) {
            Some((_, list)) => list.push(note),
            None => c.notes.push((category, vec![note])),
        }
        vf[note].set_modifier_context(mc);
        vf[mc].pre_formatted = false;
    }

    /// `getModifiers(type)` for modifier categories (empty for `undefined`).
    pub fn get_modifiers(&self, category: &str) -> &[ModifierId] {
        self.modifiers.iter().find(|(k, _)| *k == category).map_or(&[], |(_, v)| v.as_slice())
    }

    /// `getModifiers(type)` for note categories (`stavenotes`, `gracenotes`, ...).
    pub fn get_notes(&self, category: &str) -> &[NoteId] {
        self.notes.iter().find(|(k, _)| *k == category).map_or(&[], |(_, v)| v.as_slice())
    }

    pub fn get_width(&self) -> f64 {
        self.width
    }

    pub fn get_extra_left_px(&self) -> f64 {
        self.state.left_shift
    }

    pub fn get_extra_right_px(&self) -> f64 {
        self.state.right_shift
    }

    pub fn get_state(&self) -> &ModifierContextState {
        &self.state
    }

    /// `getMetrics()`: throws `UnformattedModifier` (see `formatted`).
    pub fn get_metrics(&self) -> vex::Result<ModifierContextMetrics> {
        if !self.formatted {
            return Err(RuntimeError::new("UnformattedModifier", "Unformatted modifier has no metrics."));
        }
        Ok(ModifierContextMetrics {
            width: self.state.left_shift + self.state.right_shift + self.spacing,
            spacing: self.spacing,
            extra_left_px: self.state.left_shift,
            extra_right_px: self.state.right_shift,
        })
    }

    /// `preFormat()`: StaveNote.format, then every modifier category's format, in JS order.
    pub fn pre_format(vf: &mut Vf, mc: ModifierContextId) {
        if vf[mc].pre_formatted {
            return;
        }
        let notes = vf[mc].get_notes(StaveNote::CATEGORY).to_vec();
        StaveNote::format(vf, &notes, mc);
        for (category, format) in PREFORMAT {
            let list = vf[mc].get_modifiers(category).to_vec();
            format(vf, &list, mc);
        }

        let c = &mut vf[mc];
        c.width = c.state.left_shift + c.state.right_shift;
        c.pre_formatted = true;
    }

    /// `postFormat()`: StaveNote.postFormat (`POSTFORMAT`). JS never sets `postFormatted`.
    pub fn post_format(vf: &mut Vf, mc: ModifierContextId) {
        if vf[mc].post_formatted {
            return;
        }
        let notes = vf[mc].get_notes(StaveNote::CATEGORY).to_vec();
        StaveNote::post_format(vf, &notes);
    }
}
