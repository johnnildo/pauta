//! Port of `src/MusicalScore/Graphical/GraphicalVoiceEntry.ts` (OSMD 1.9.7) together with the
//! fields of `VexFlow/VexFlowVoiceEntry.ts` (one concrete type).
//!
//! `VexFlowVoiceEntry`'s methods (`applyBordersFromVexflow`, `applyCustomNoteheads`, `color`)
//! work on the VexFlow note and are `PHASE B` hooks.

use std::cmp::Ordering;

use crate::common::enums::ColoringModes;
use crate::musical_score::graphical::graphical_music_sheet::GraphicalMusicSheet;
use crate::musical_score::graphical::graphical_object::GraphicalObjectRef;
use crate::musical_score::graphical::ix::*;
use crate::musical_score::graphical::vex_flow::vex_flow_converter::UNIT_IN_PIXELS;
use crate::musical_score::ix::VoiceEntryIx;
use crate::musical_score::voice_data::expressions::OctaveEnum;
use crate::musical_score::voice_data::notehead::NoteHeadShape;
use pauta_engrave::element::ElementStyle;
use pauta_engrave::note::NoteKind;
use pauta_engrave::notehead::NoteHead;
use pauta_engrave::stavenote::StaveNote;
use pauta_engrave::vf::NoteId;

#[derive(Clone, Debug)]
pub struct GraphicalVoiceEntry {
    pub position_and_shape: BoundingBoxIx,
    pub parent_voice_entry: VoiceEntryIx,
    pub parent_staff_entry: Option<GraphicalStaffEntryIx>,
    pub notes: Vec<GraphicalNoteIx>,
    /// Octave shift (octave bracket) affecting this entry; undefined until set.
    pub octave_shift_value: Option<OctaveEnum>,
    pub grace_slash: Option<bool>,
    pub vf: VexFlowVoiceEntryPart,
}

/// The `VexFlowVoiceEntry` fields.
#[derive(Clone, Debug, Default)]
pub struct VexFlowVoiceEntryPart {
    /// `vfStaveNote` (a StaveNote, GraceNote, TabNote or GhostNote).
    pub vf_stave_note: Option<NoteId>,
    /// `vfGhostNotes`: several ghost notes instead of one note; undefined until set.
    pub vf_ghost_notes: Option<Vec<NoteId>>,
}

/// A JS sort comparator's number result as an ordering (0 and NaN are equal).
fn sign(d: f64) -> Ordering {
    if d < 0.0 {
        Ordering::Less
    } else if d > 0.0 {
        Ordering::Greater
    } else {
        Ordering::Equal
    }
}

impl GraphicalVoiceEntry {
    /// `new VexFlowVoiceEntry(parentVoiceEntry, parentStaffEntry)` (a symbol box).
    pub fn create(
        g: &mut GraphicalMusicSheet,
        parent_voice_entry: VoiceEntryIx,
        parent_staff_entry: Option<GraphicalStaffEntryIx>,
    ) -> GraphicalVoiceEntryIx {
        let ix = GraphicalVoiceEntryIx::new(g.voice_entries.len());
        let parent_box = parent_staff_entry.map(|se| g[se].position_and_shape);
        let bb = g.boxes.create(Some(GraphicalObjectRef::VoiceEntry(ix)), parent_box, true);
        g.voice_entries.push(GraphicalVoiceEntry {
            position_and_shape: bb,
            parent_voice_entry,
            parent_staff_entry,
            notes: Vec::new(),
            octave_shift_value: None,
            grace_slash: None,
            vf: VexFlowVoiceEntryPart::default(),
        });
        ix
    }

    fn half_tone(g: &GraphicalMusicSheet, note: GraphicalNoteIx) -> Option<f64> {
        g.sheet.note(g[note].source_note).pitch.as_ref().map(|p| p.get_half_tone())
    }

    /// Sorts the notes by descending pitch (rests without pitch count as 0); returns them.
    pub fn sort(g: &mut GraphicalMusicSheet, this: GraphicalVoiceEntryIx) -> Vec<GraphicalNoteIx> {
        let mut notes = std::mem::take(&mut g[this].notes);
        notes.sort_by(|&a, &b| sign(Self::half_tone(g, b).unwrap_or(0.0) - Self::half_tone(g, a).unwrap_or(0.0)));
        g[this].notes = notes.clone();
        notes
    }

    /// Sorts the notes by ascending pitch, the order VexFlow needs.
    pub fn sort_for_vexflow(g: &mut GraphicalMusicSheet, this: GraphicalVoiceEntryIx) -> Vec<GraphicalNoteIx> {
        let mut notes = std::mem::take(&mut g[this].notes);
        notes.sort_by(|&a, &b| {
            // `b.sourceNote.Pitch.getHalfTone()` without `?.`: a pitchless b crashes OSMD
            let b_tone = Self::half_tone(g, b).expect("GraphicalVoiceEntry.sortForVexflow: note without pitch");
            sign(Self::half_tone(g, a).unwrap_or(0.0) - b_tone)
        });
        g[this].notes = notes.clone();
        notes
    }

    /// `VexFlowVoiceEntry.applyBordersFromVexflow`.
    pub fn apply_borders_from_vexflow(g: &mut GraphicalMusicSheet, this: GraphicalVoiceEntryIx) {
        // `staveNote.getNoteHeadBeginX` on undefined throws in OSMD
        let id = g[this].vf.vf_stave_note.expect("VexFlowVoiceEntry.applyBordersFromVexflow: no vfStaveNote");
        let note = &g.vf[id];
        // only StaveNotes (and GraceNotes) have getNoteHeadBeginX
        let Some(sn) = note.stave_note() else { return };
        let bounding_box = StaveNote::get_bounding_box(note, &g.vf);
        let modifier_width = StaveNote::get_note_head_begin_x(note, &g.vf) - bounding_box.x;
        let half_stavenote_width = (note.width - sn.padding_right) / 2.0;
        let this_box = g[this].position_and_shape;
        let b = &mut g.boxes[this_box];
        b.set_relative_y(bounding_box.y / UNIT_IN_PIXELS);
        b.set_border_top(0.0);
        b.set_border_bottom(bounding_box.h / UNIT_IN_PIXELS);
        b.set_border_left(-(modifier_width + half_stavenote_width) / UNIT_IN_PIXELS);
        b.set_border_right((bounding_box.w - modifier_width) / UNIT_IN_PIXELS);
    }

    /// `VexFlowVoiceEntry.applyCustomNoteheads`.
    pub fn apply_custom_noteheads(g: &mut GraphicalMusicSheet, this: GraphicalVoiceEntryIx) {
        let Some(id) = g[this].vf.vf_stave_note else { return };
        for i in 0..g[this].notes.len() {
            let code = g.sheet.note(g[g[this].notes[i]].source_note).custom_notehead_vf_code.clone();
            if let Some(sn) = g.vf[id].stave_note_mut()
                && let Some(code) = code
            {
                let head = sn.note_heads.get_mut(i).expect("VexFlowVoiceEntry.applyCustomNoteheads: no note head");
                NoteHead::head_mut(head).glyph_code = code;
            }
        }
    }

    /// `VexFlowVoiceEntry.color`: (re-)colours notes and stems.
    pub fn color(g: &mut GraphicalMusicSheet, this: GraphicalVoiceEntryIx) {
        let rules = g.sheet.rules.clone();
        let default_color_notehead = rules.default_color_notehead.clone();
        let default_color_rest = rules.default_color_rest.clone();
        let default_color_stem = rules.default_color_stem.clone();
        let transparent_color = "#00000000".to_string();
        let style_of = |c: &str| ElementStyle {
            fill_style: Some(c.to_string()),
            stroke_style: Some(c.to_string()),
            ..ElementStyle::default()
        };
        let mut notehead_color: Option<String> = None;
        let vf_stave_note = g[this].vf.vf_stave_note;
        for i in 0..g[this].notes.len() {
            let note_ix = g[this].notes[i];
            let source_ix = g[note_ix].source_note;
            let source = g.sheet.note(source_ix).clone();
            let shape_none = source.notehead.as_ref().is_some_and(|h| h.shape() == NoteHeadShape::None);
            let source_note_notehead_color = source.notehead_color.clone();
            notehead_color = source_note_notehead_color.clone();
            if matches!(rules.coloring_mode, ColoringModes::AutoColoring | ColoringModes::CustomColorSet) {
                let key = if source.is_rest() {
                    -1
                } else {
                    source.pitch.as_ref().expect("colored note without pitch").fundamental_note().value()
                };
                notehead_color = rules.coloring_set_current.as_ref().and_then(|set| set.get(&key).cloned());
            }
            if !source.print_object || shape_none {
                notehead_color = Some(transparent_color.clone());
            } else if notehead_color.as_deref().is_none_or(|c| c.is_empty() || c == "#000000") {
                notehead_color = default_color_notehead.clone();
            }
            if source_note_notehead_color.as_deref().is_none_or(str::is_empty)
                && rules.coloring_mode == ColoringModes::Xml
                && source.print_object
                && !shape_none
            {
                if !source.is_rest() && default_color_notehead.is_some() {
                    notehead_color = default_color_notehead.clone();
                } else if source.is_rest() && default_color_rest.is_some() {
                    notehead_color = default_color_rest.clone();
                }
            }
            match &notehead_color {
                Some(c) if !c.is_empty() && source.print_object && !shape_none => {
                    g.sheet.note_mut(source_ix).notehead_color_currently_rendered = Some(c.clone());
                }
                Some(c) if !c.is_empty() => {}
                _ => continue,
            }
            let color = notehead_color.clone().expect("checked above");

            if rules.coloring_enabled
                && let Some(beam) = source.beam
                && rules.color_beams
            {
                let color_beam = g
                    .sheet
                    .beam(beam)
                    .notes
                    .iter()
                    .all(|&n| g.sheet.note(n).notehead_color_currently_rendered.as_deref() == Some(color.as_str()));
                if color_beam
                    && let Some(id) = vf_stave_note
                    && let Some(vf_beam) = g.vf[id].beam
                {
                    g.vf[vf_beam].set_style(Some(style_of(&color)));
                }
            }

            if let Some(id) = vf_stave_note
                && let NoteKind::Stave(_) = g.vf[id].kind
            {
                let note = &mut g.vf[id];
                if let Some(head) = note.stave_note_mut().expect("StaveNote").note_heads.get_mut(i) {
                    head.element.style = Some(style_of(&color));
                }
                let ledger_style = if color == transparent_color {
                    ElementStyle {
                        fill_style: Some(color.clone()),
                        stroke_style: Some(color.clone()),
                        line_width: Some(rules.ledger_line_width),
                        ..ElementStyle::default()
                    }
                } else {
                    ElementStyle {
                        fill_style: rules.ledger_line_color_default.clone(),
                        stroke_style: rules.ledger_line_color_default.clone(),
                        line_width: Some(rules.ledger_line_width),
                        ..ElementStyle::default()
                    }
                };
                StaveNote::set_ledger_line_style(note, Some(ledger_style));
            }
        }

        let mut stem_color = default_color_stem.clone();
        let mut set_voice_entry_stem_color = false;
        let parent_voice_entry = g[this].parent_voice_entry;
        if rules.coloring_enabled {
            stem_color = g.sheet.voice_entry(parent_voice_entry).stem_color.clone();
            if stem_color.as_deref().is_none_or(|c| c.is_empty() || c == "#000000") {
                stem_color = default_color_stem.clone();
            }
            if rules.color_stems_like_noteheads && notehead_color.as_deref().is_some_and(|c| !c.is_empty()) {
                stem_color = notehead_color.clone();
                set_voice_entry_stem_color = true;
            }
        }
        let stem_transparent = !g.sheet.voice_entry(parent_voice_entry).notes.iter().any(|&n| {
            let note = g.sheet.note(n);
            note.print_object && note.notehead.as_ref().is_none_or(|h| h.shape() != NoteHeadShape::None)
        });
        if stem_transparent {
            stem_color = Some(transparent_color.clone());
        }
        let stem_style = ElementStyle {
            fill_style: stem_color.clone(),
            stroke_style: stem_color.clone(),
            ..ElementStyle::default()
        };
        // every StemmableNote has setStemStyle
        if let Some(id) = vf_stave_note {
            if !stem_transparent && set_voice_entry_stem_color {
                g.sheet.voice_entry_mut(parent_voice_entry).stem_color = stem_color.clone();
            }
            let note = &mut g.vf[id];
            StaveNote::set_stem_style(note, Some(stem_style.clone()));
            if note.flag.is_some() && rules.color_flags && note.stave_note().is_some() {
                StaveNote::set_flag_style(note, Some(stem_style));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::musical_score::graphical::graphical_measure::{GraphicalMeasure, MeasureKind};
    use crate::musical_score::graphical::graphical_music_sheet::test_support::empty_graphical_sheet;
    use crate::musical_score::graphical::graphical_note::{GraphicalNote, test_support::voice_entry_with_notes};
    use crate::musical_score::graphical::graphical_staff_entry::GraphicalStaffEntry;
    use crate::musical_score::voice_data::instructions::clef_instruction::ClefInstruction;

    #[test]
    fn sort_orders_by_pitch_both_ways() {
        let mut g = empty_graphical_sheet();
        let ve = voice_entry_with_notes(&mut g.sheet, &[(1.0, 4.0, 1), (1.0, 4.0, 3), (1.0, 4.0, 2)]);
        let m = GraphicalMeasure::create(&mut g, MeasureKind::Normal, None, None, None);
        let se = GraphicalStaffEntry::create(&mut g, m, None, None);
        let gve = GraphicalVoiceEntry::create(&mut g, ve, Some(se));
        assert!(g.boxes[g[gve].position_and_shape].is_symbol());
        let notes: Vec<_> = g.sheet.voice_entry(ve).notes.clone();
        let gns: Vec<_> = notes
            .iter()
            .map(|&n| GraphicalNote::create(&mut g, n, gve, ClefInstruction::default(), OctaveEnum::None, None))
            .collect();
        g[gve].notes = gns.clone();
        assert_eq!(GraphicalVoiceEntry::sort(&mut g, gve), vec![gns[1], gns[2], gns[0]]);
        assert_eq!(GraphicalVoiceEntry::sort_for_vexflow(&mut g, gve), vec![gns[0], gns[2], gns[1]]);
    }
}
