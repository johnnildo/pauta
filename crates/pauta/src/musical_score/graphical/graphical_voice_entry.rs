//! Port of `src/MusicalScore/Graphical/GraphicalVoiceEntry.ts` (OSMD 1.9.7) together with the
//! fields of `VexFlow/VexFlowVoiceEntry.ts` (one concrete type).
//!
//! `VexFlowVoiceEntry`'s methods (`applyBordersFromVexflow`, `applyCustomNoteheads`, `color`)
//! work on the VexFlow note and are `PHASE B` hooks.

use std::cmp::Ordering;

use crate::musical_score::graphical::graphical_music_sheet::GraphicalMusicSheet;
use crate::musical_score::graphical::graphical_object::GraphicalObjectRef;
use crate::musical_score::graphical::ix::*;
use crate::musical_score::ix::VoiceEntryIx;
use crate::musical_score::voice_data::expressions::OctaveEnum;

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

/// VexFlow part: filled in phase B (`mVexFlowStaveNote: VF.StemmableNote`,
/// `vfGhostNotes: VF.GhostNote[]`).
#[derive(Clone, Debug, Default)]
pub struct VexFlowVoiceEntryPart {}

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
    pub fn apply_borders_from_vexflow(_g: &mut GraphicalMusicSheet, _this: GraphicalVoiceEntryIx) {
        // PHASE B: VexFlowVoiceEntry.applyBordersFromVexflow (box from vfStaveNote.getBoundingBox())
    }

    /// `VexFlowVoiceEntry.applyCustomNoteheads`.
    pub fn apply_custom_noteheads(_g: &mut GraphicalMusicSheet, _this: GraphicalVoiceEntryIx) {
        // PHASE B: VexFlowVoiceEntry.applyCustomNoteheads (notehead glyph codes on vfStaveNote)
    }

    /// `VexFlowVoiceEntry.color`: (re-)colours notes and stems.
    pub fn color(_g: &mut GraphicalMusicSheet, _this: GraphicalVoiceEntryIx) {
        // PHASE B: VexFlowVoiceEntry.color (note head/stem styles on vfStaveNote)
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
