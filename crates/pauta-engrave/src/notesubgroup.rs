//! Port of `src/notesubgroup.js` (VexFlow 1.2.93 + OSMD VexFlowPatch). Payload of
//! `ModifierKind::NoteSubGroup`: notes (a ClefNote in OSMD) drawn left of a note as one modifier.
//! The width is the Modifier's `width`.

use crate::formatter::{FormatOptions, Formatter};
use crate::modifier::{Modifier, ModifierKind, Position};
use crate::note::Note;
use crate::render_context::RenderContext;
use crate::tables;
use crate::vex::{self, RuntimeError};
use crate::vf::{ModifierContextId, ModifierId, NoteId, Vf, VoiceId};
use crate::voice::Voice;

/// The NoteSubGroup part of a [`crate::modifier::Modifier`].
#[derive(Clone, Debug, PartialEq)]
pub struct NoteSubGroup {
    /// `subNotes`.
    pub sub_notes: Vec<NoteId>,
    /// `preFormatted`.
    pub pre_formatted: bool,
    pub formatter: Formatter,
    pub voice: VoiceId,
}

fn group(m: &Modifier) -> &NoteSubGroup {
    match &m.kind {
        ModifierKind::NoteSubGroup(g) => g,
        _ => unreachable!("not a NoteSubGroup"),
    }
}

fn group_mut(m: &mut Modifier) -> &mut NoteSubGroup {
    match &mut m.kind {
        ModifierKind::NoteSubGroup(g) => g,
        _ => unreachable!("not a NoteSubGroup"),
    }
}

impl NoteSubGroup {
    pub const CATEGORY: &'static str = "notesubgroup";

    /// `new NoteSubGroup(subNotes)`. Its voice goes into the arena.
    #[allow(clippy::new_ret_no_self)]
    pub fn new(vf: &mut Vf, sub_notes: &[NoteId]) -> vex::Result<Modifier> {
        let element = crate::element::Element::with_type("NoteSubGroup");
        for &n in sub_notes {
            vf[n].ignore_ticks = false;
        }
        let formatter = Formatter::new();
        let mut voice = Voice::new(tables::VoiceTime { num_beats: 4.0, beat_value: 4.0, resolution: tables::RESOLUTION });
        voice.set_strict(false);
        let voice = vf.add_voice(voice);

        let payload = NoteSubGroup { sub_notes: sub_notes.to_vec(), pre_formatted: false, formatter, voice };
        let mut m = Modifier::from_parts(element, ModifierKind::NoteSubGroup(Box::new(payload)));
        m.position = Position::Left;
        m.width = 0.0;

        Voice::add_tickables(vf, voice, sub_notes)?;
        Ok(m)
    }

    /// `NoteSubGroup.format(groups, state)`: the groups side by side left of the note.
    pub fn format(vf: &mut Vf, modifiers: &[ModifierId], mc: ModifierContextId) -> bool {
        if modifiers.is_empty() {
            return false;
        }

        let mut width = 0.0;
        for &g in modifiers {
            NoteSubGroup::pre_format(vf, g);
            width += vf[g].get_width();
        }

        vf[mc].state.left_shift += width;
        true
    }

    /// `preFormat()`: formats the sub-notes' voice at its minimum width.
    pub fn pre_format(vf: &mut Vf, id: ModifierId) {
        if group(&vf[id]).pre_formatted {
            return;
        }
        let voice = group(&vf[id]).voice;
        let mut formatter = std::mem::take(&mut group_mut(&mut vf[id]).formatter);
        formatter
            .join_voices(vf, &[voice])
            .and_then(|f| f.format(vf, &[voice], 0.0, FormatOptions::default()))
            .unwrap_or_else(|e| panic!("notesubgroup.js preFormat: {e}"));
        let width = formatter.get_min_total_width().expect("formatted above");
        let m = &mut vf[id];
        m.set_width(width);
        let g = group_mut(m);
        g.formatter = formatter;
        g.pre_formatted = true;
    }

    pub fn get_sub_notes(vf: &Vf, id: ModifierId) -> &[NoteId] {
        &group(&vf[id]).sub_notes
    }

    /// `draw()`: the sub-notes, aligned left of the note.
    pub fn draw(vf: &mut Vf, id: ModifierId, ctx: &mut dyn RenderContext) -> vex::Result<()> {
        let (Some(note), Some(_)) = (vf[id].note, vf[id].index) else {
            return Err(RuntimeError::new("NoAttachedNote", "Can't draw notes without a parent note and parent note index."));
        };

        vf[id].element.set_rendered(true);
        let sub_notes = group(&vf[id]).sub_notes.clone();
        Modifier::align_sub_notes_with_note(vf, id, &sub_notes, note);

        for n in sub_notes {
            Note::draw_with_style(vf, n, ctx)?;
        }
        Ok(())
    }
}
