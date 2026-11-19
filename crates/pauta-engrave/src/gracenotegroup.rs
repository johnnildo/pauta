//! Port of `src/gracenotegroup.js` (VexFlow 1.2.93 + OSMD VexFlowPatch). Payload of
//! `ModifierKind::GraceNoteGroup`: grace notes formatted in their own voice and drawn left of a
//! note, with optional beams and slur. The width is the Modifier's `width`.
//!
//! The slur JS keeps in `this.slur` after drawing is not kept (nothing reads it).

use crate::beam::Beam;
use crate::element::Element;
use crate::formatter::{FormatOptions, Formatter};
use crate::modifier::{Modifier, ModifierKind, Position};
use crate::note::Note;
use crate::render_context::RenderContext;
use crate::stavenote::StaveNote;
use crate::stavetie::{StaveTie, TieNotes};
use crate::tables;
use crate::tabtie::TabTie;
use crate::vex::{self, RuntimeError};
use crate::vf::{BeamId, ModifierContextId, ModifierId, NoteId, Vf, VoiceId};
use crate::voice::Voice;

/// `render_options` of a GraceNoteGroup.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GraceNoteGroupRenderOptions {
    pub slur_y_shift: f64,
}

/// The GraceNoteGroup part of a [`crate::modifier::Modifier`].
#[derive(Clone, Debug, PartialEq)]
pub struct GraceNoteGroup {
    pub grace_notes: Vec<NoteId>,
    /// `preFormatted`.
    pub pre_formatted: bool,
    pub show_slur: bool,
    pub formatter: Formatter,
    pub voice: VoiceId,
    pub render_options: GraceNoteGroupRenderOptions,
    pub beams: Vec<BeamId>,
    /// VexFlowPatch: the margin to the note, set by OSMD (`GraceNoteGroupXMargin`); 0 when
    /// `None`. Only used on StaveNotes.
    pub spacing: Option<f64>,
}

fn group(m: &Modifier) -> &GraceNoteGroup {
    match &m.kind {
        ModifierKind::GraceNoteGroup(g) => g,
        _ => unreachable!("not a GraceNoteGroup"),
    }
}

fn group_mut(m: &mut Modifier) -> &mut GraceNoteGroup {
    match &mut m.kind {
        ModifierKind::GraceNoteGroup(g) => g,
        _ => unreachable!("not a GraceNoteGroup"),
    }
}

impl GraceNoteGroup {
    pub const CATEGORY: &'static str = "gracenotegroups";

    /// `new GraceNoteGroup(grace_notes, show_slur)`. Its voice goes into the arena.
    #[allow(clippy::new_ret_no_self)]
    pub fn new(vf: &mut Vf, grace_notes: &[NoteId], show_slur: bool) -> vex::Result<Modifier> {
        let element = Element::with_type("GraceNoteGroup");
        let formatter = Formatter::new();
        let mut voice = Voice::new(tables::VoiceTime { num_beats: 4.0, beat_value: 4.0, resolution: tables::RESOLUTION });
        voice.set_strict(false);
        let voice = vf.add_voice(voice);

        let payload = GraceNoteGroup {
            grace_notes: grace_notes.to_vec(),
            pre_formatted: false,
            show_slur,
            formatter,
            voice,
            render_options: GraceNoteGroupRenderOptions::default(),
            beams: Vec::new(),
            spacing: None,
        };
        let mut m = Modifier::from_parts(element, ModifierKind::GraceNoteGroup(Box::new(payload)));
        m.position = Position::Left;
        m.width = 0.0;

        Voice::add_tickables(vf, voice, grace_notes)?;
        Ok(m)
    }

    /// `GraceNoteGroup.format(gracenote_groups, state)`: left of the notes; a group shorter than
    /// the widest keeps the difference as `spacingFromNextModifier`.
    pub fn format(vf: &mut Vf, modifiers: &[ModifierId], mc: ModifierContextId) -> bool {
        // VexFlowPatch: vexflow calls these spacing, though they are margins (OSMD overwrites the
        // stave one per group through `spacing`).
        let group_spacing_stave = 0.0;
        let group_spacing_tab = 0.0;

        if modifiers.is_empty() {
            return false;
        }

        struct Entry {
            shift: f64,
            group: ModifierId,
            spacing: f64,
        }
        let mut group_list: Vec<Entry> = Vec::new();
        let mut prev_note: Option<NoteId> = None;
        let mut shift_l = 0.0;

        for &g in modifiers {
            let note_id = vf[g].get_note().expect("gracenotegroup.js format: group without note");
            let note = &vf[note_id];
            let is_stavenote = note.get_category() == StaveNote::CATEGORY;
            let mut spacing = if is_stavenote { group_spacing_stave } else { group_spacing_tab };
            if is_stavenote && let Some(s) = group(&vf[g]).spacing {
                spacing = s;
            }

            if is_stavenote && prev_note != Some(note_id) {
                for props in StaveNote::get_key_props(note) {
                    shift_l = if props.displaced { note.get_extra_left_px() } else { shift_l };
                }
                prev_note = Some(note_id);
            }

            group_list.push(Entry { shift: shift_l, group: g, spacing });
        }

        let mut group_shift = group_list[0].shift;
        for e in &group_list {
            GraceNoteGroup::pre_format(vf, e.group);
            let format_width = vf[e.group].get_width() + e.spacing;
            group_shift = crate::boundingbox::js_max(format_width, group_shift);
        }

        for e in &group_list {
            let format_width = vf[e.group].get_width() + e.spacing;
            vf[e.group].set_spacing_from_next_modifier(group_shift - crate::boundingbox::js_min(format_width, group_shift));
        }

        vf[mc].state.left_shift += group_shift;
        true
    }

    /// `preFormat()`: formats the grace notes' voice at its minimum width.
    pub fn pre_format(vf: &mut Vf, id: ModifierId) {
        if group(&vf[id]).pre_formatted {
            return;
        }
        let voice = group(&vf[id]).voice;
        let mut formatter = std::mem::take(&mut group_mut(&mut vf[id]).formatter);
        formatter
            .join_voices(vf, &[voice])
            .and_then(|f| f.format(vf, &[voice], 0.0, FormatOptions::default()))
            .unwrap_or_else(|e| panic!("gracenotegroup.js preFormat: {e}"));
        let width = formatter.get_min_total_width().expect("formatted above");
        let m = &mut vf[id];
        m.set_width(width);
        let g = group_mut(m);
        g.formatter = formatter;
        g.pre_formatted = true;
    }

    /// `beamNotes(grace_notes)`: beams the given grace notes (all of the group's with `None`),
    /// with the thinner grace-note beam.
    pub fn beam_notes(vf: &mut Vf, id: ModifierId, grace_notes: Option<&[NoteId]>) -> vex::Result<()> {
        let notes = match grace_notes {
            Some(n) => n.to_vec(),
            None => group(&vf[id]).grace_notes.clone(),
        };
        if notes.len() > 1 {
            let beam = Beam::new(vf, &notes, false)?;
            vf[beam].render_options.beam_width = 3.0;
            vf[beam].render_options.partial_beam_length = 4.0;
            group_mut(&mut vf[id]).beams.push(beam);
        }
        Ok(())
    }

    /// `getGraceNotes()`: the grace notes of the group (notes in `Vf::notes`).
    pub fn get_grace_notes(vf: &Vf, id: ModifierId) -> Vec<NoteId> {
        group(&vf[id]).grace_notes.clone()
    }

    /// `draw()`: the grace notes aligned left of the note, their beams, and the slur.
    pub fn draw(vf: &mut Vf, id: ModifierId, ctx: &mut dyn RenderContext) -> vex::Result<()> {
        let (Some(note), Some(_)) = (vf[id].note, vf[id].index) else {
            return Err(RuntimeError::new("NoAttachedNote", "Can't draw grace note without a parent note and parent note index."));
        };

        vf[id].element.set_rendered(true);
        let grace_notes = group(&vf[id]).grace_notes.clone();
        Modifier::align_sub_notes_with_note(vf, id, &grace_notes, note);

        for &g in &grace_notes {
            Note::draw(vf, g, ctx)?;
        }

        for beam in group(&vf[id]).beams.clone() {
            Beam::draw(vf, beam, ctx)?;
        }

        let g = group(&vf[id]);
        if g.show_slur {
            let is_stavenote = vf[note].get_category() == StaveNote::CATEGORY;
            let notes = TieNotes {
                last_note: Some(grace_notes[0]),
                first_note: Some(note),
                first_indices: vec![0],
                last_indices: vec![0],
            };
            let mut slur = if is_stavenote { StaveTie::new(notes, None) } else { TabTie::new(notes, None) };
            slur.render_options.cp2 = 12.0;
            slur.render_options.y_shift = (if is_stavenote { 7.0 } else { 5.0 }) + g.render_options.slur_y_shift;
            slur.draw(vf, ctx)?;
        }
        Ok(())
    }
}
