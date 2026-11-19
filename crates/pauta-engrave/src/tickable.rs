//! Port of `src/tickable.js` (VexFlow 1.2.93 + OSMD VexFlowPatch): the Tickable methods of
//! [`Note`] (the fields are on `Note`). TickContext, also a Tickable in JS, keeps its own copy
//! of the few Tickable members it uses (`tickcontext.rs`).

use crate::fraction::Fraction;
use crate::ghostnote::GhostNote;
use crate::modifiercontext::ModifierContext;
use crate::note::{FormatterMetrics, Note, NoteKind};
use crate::notehead::NoteHead;
use crate::render_context::RenderContext;
use crate::stavenote::StaveNote;
use crate::tables;
use crate::vf::{ModifierContextId, NoteId, TupletId, Vf};

impl Note {
    /// `reset()`: a no-op except on StaveNote (which rebuilds its heads).
    pub fn reset(vf: &mut Vf, id: NoteId) {
        let (note, stave) = Note::split_mut(vf, id);
        note.reset_with(stave);
    }

    /// `reset()` given the note's stave.
    pub fn reset_with(&mut self, stave: Option<&crate::stave::Stave>) {
        self.reset_with_ctx(stave, None);
    }

    /// `reset()` given the note's stave and (JS `stave.context`, which TabNote re-measures
    /// its frets with) the stave's context.
    pub fn reset_with_ctx(&mut self, stave: Option<&crate::stave::Stave>, ctx: Option<&mut dyn RenderContext>) {
        match self.kind {
            NoteKind::Stave(_) => StaveNote::reset(self, stave),
            NoteKind::Tab(_) => crate::tabnote::TabNote::reset(self, stave, ctx),
            _ => {}
        }
    }

    pub fn get_ticks(&self) -> Fraction {
        self.ticks
    }

    pub fn should_ignore_ticks(&self) -> bool {
        self.ignore_ticks
    }

    pub fn get_formatter_metrics(&self) -> &FormatterMetrics {
        &self.formatter_metrics
    }

    pub fn get_formatter_metrics_mut(&mut self) -> &mut FormatterMetrics {
        &mut self.formatter_metrics
    }

    pub fn get_center_x_shift(&self) -> f64 {
        if self.is_center_aligned() {
            return self.center_x_shift;
        }
        0.0
    }

    pub fn is_center_aligned(&self) -> bool {
        self.align_center
    }

    pub fn set_center_alignment(&mut self, align_center: bool) -> &mut Self {
        self.align_center = align_center;
        self
    }

    pub fn get_tuplet(&self) -> Option<TupletId> {
        self.tuplet
    }

    /// `resetTuplet(tuplet)`: removes one tuplet (or all, with `None`) from the tick calculation.
    pub fn reset_tuplet(vf: &mut Vf, id: NoteId, tuplet: Option<TupletId>) {
        if let Some(tuplet) = tuplet {
            if let Some(i) = vf[id].tuplet_stack.iter().position(|&t| t == tuplet) {
                vf[id].tuplet_stack.remove(i);
                let note_count = vf[tuplet].get_note_count();
                let notes_occupied = vf[tuplet].get_notes_occupied();
                vf[id].apply_tick_multiplier(note_count, notes_occupied);
            }
            return;
        }
        while let Some(tuplet) = vf[id].tuplet_stack.pop() {
            let note_count = vf[tuplet].get_note_count();
            let notes_occupied = vf[tuplet].get_notes_occupied();
            vf[id].apply_tick_multiplier(note_count, notes_occupied);
        }
    }

    /// `setTuplet(tuplet)`.
    pub fn set_tuplet(vf: &mut Vf, id: NoteId, tuplet: Option<TupletId>) {
        if let Some(t) = tuplet {
            vf[id].tuplet_stack.push(t);
            let note_count = vf[t].get_note_count();
            let notes_occupied = vf[t].get_notes_occupied();
            vf[id].apply_tick_multiplier(notes_occupied, note_count);
        }
        vf[id].tuplet = tuplet;
    }

    /// `addToModifierContext(mc)`, with the StaveNote, TabNote, GhostNote and ClefNote overrides.
    pub fn add_to_modifier_context(vf: &mut Vf, id: NoteId, mc: ModifierContextId) {
        match vf[id].kind {
            NoteKind::Stave(_) => StaveNote::add_to_modifier_context(vf, id, mc),
            NoteKind::Ghost(_) | NoteKind::Clef(_) => {}
            NoteKind::Tab(_) => crate::tabnote::TabNote::add_to_modifier_context(vf, id, mc),
            NoteKind::NoteHead(_) => {
                let note = &mut vf[id];
                note.modifier_context = Some(mc);
                note.pre_formatted = false;
            }
        }
    }

    /// `preFormat()`, with the StaveNote, NoteHead, GhostNote, TabNote and ClefNote overrides.
    pub fn pre_format(vf: &mut Vf, id: NoteId) {
        match vf[id].kind {
            NoteKind::Stave(_) => StaveNote::pre_format(vf, id),
            NoteKind::NoteHead(_) => NoteHead::pre_format(vf, id),
            NoteKind::Ghost(_) => GhostNote::pre_format(vf, id),
            NoteKind::Tab(_) => crate::tabnote::TabNote::pre_format(vf, id),
            NoteKind::Clef(_) => crate::clefnote::ClefNote::pre_format(vf, id),
        }
    }

    /// Tickable.prototype.preFormat.
    pub fn pre_format_tickable(vf: &mut Vf, id: NoteId) {
        if vf[id].pre_formatted {
            return;
        }
        vf[id].width = 0.0;
        if let Some(mc) = vf[id].modifier_context {
            ModifierContext::pre_format(vf, mc);
            let w = vf[mc].get_width();
            vf[id].width += w;
        }
    }

    /// `postFormat()`: StemmableNote's (post-formats the beam) for stemmable notes, Tickable's
    /// otherwise.
    pub fn post_format(vf: &mut Vf, id: NoteId) {
        match vf[id].kind {
            NoteKind::Stave(_) | NoteKind::Ghost(_) | NoteKind::Tab(_) => Note::post_format_stemmable(vf, id),
            NoteKind::NoteHead(_) | NoteKind::Clef(_) => {
                vf[id].post_formatted = true;
            }
        }
    }

    pub fn get_intrinsic_ticks(&self) -> f64 {
        self.intrinsic_ticks
    }

    pub fn set_intrinsic_ticks(&mut self, intrinsic_ticks: f64) {
        self.intrinsic_ticks = intrinsic_ticks;
        let mut t = self.tick_multiplier;
        t.multiply_n(self.intrinsic_ticks, 1.0);
        self.ticks = t;
    }

    pub fn get_tick_multiplier(&self) -> Fraction {
        self.tick_multiplier
    }

    pub fn apply_tick_multiplier(&mut self, numerator: f64, denominator: f64) {
        self.tick_multiplier.multiply_n(numerator, denominator);
        let mut t = self.tick_multiplier;
        t.multiply_n(self.intrinsic_ticks, 1.0);
        self.ticks = t;
    }

    pub fn set_duration(&mut self, duration: Fraction) {
        let ticks = duration.numerator * (tables::RESOLUTION / duration.denominator);
        let mut t = self.tick_multiplier;
        t.multiply_n(ticks, 1.0);
        self.ticks = t;
        self.intrinsic_ticks = self.ticks.value();
    }
}

#[cfg(test)]
mod tests {
    use crate::note::NoteStruct;
    use crate::stavenote::StaveNote;

    #[test]
    fn tick_multiplier_scales_ticks() {
        let mut n = StaveNote::new(NoteStruct::new(&["c/4"], "8")).unwrap();
        assert_eq!(n.get_ticks().value(), 2048.0);
        n.apply_tick_multiplier(2.0, 3.0);
        assert_eq!(n.get_ticks().value(), 2048.0 * 2.0 / 3.0);
        n.set_intrinsic_ticks(4096.0);
        assert_eq!(n.get_ticks().value(), 4096.0 * 2.0 / 3.0);
    }
}
