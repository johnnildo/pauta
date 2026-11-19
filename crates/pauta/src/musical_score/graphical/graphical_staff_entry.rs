//! Port of `src/MusicalScore/Graphical/GraphicalStaffEntry.ts` (OSMD 1.9.7) together with the
//! fields of `VexFlow/VexFlowStaffEntry.ts` (one concrete type).

use crate::common::data_objects::Fraction;
use crate::musical_score::graphical::graphical_music_sheet::GraphicalMusicSheet;
use crate::musical_score::graphical::graphical_object::GraphicalObjectRef;
use crate::musical_score::graphical::ix::*;
use crate::musical_score::ix::{SourceStaffEntryIx, TieIx};

#[derive(Clone, Debug)]
pub struct GraphicalStaffEntry {
    pub position_and_shape: BoundingBoxIx,
    pub graphical_chord_containers: Vec<GraphicalChordSymbolContainerIx>,
    pub graphical_link: Option<GraphicalStaffEntryLinkIx>,
    /// Undefined without a source staff entry.
    pub rel_in_measure_timestamp: Option<Fraction>,
    pub source_staff_entry: Option<SourceStaffEntryIx>,
    pub parent_measure: GraphicalMeasureIx,
    pub graphical_voice_entries: Vec<GraphicalVoiceEntryIx>,
    pub staff_entry_parent: Option<GraphicalStaffEntryIx>,
    pub parent_vertical_container: Option<VerticalGraphicalStaffEntryContainerIx>,
    pub tab_staff_entry: Option<GraphicalStaffEntryIx>,
    pub max_accidentals: f64,
    /// `graphicalInstructions`: never filled by OSMD.
    pub graphical_instructions:
        Vec<crate::musical_score::graphical::abstract_graphical_instruction::AbstractGraphicalInstruction>,
    pub ties: Vec<TieIx>,
    pub graphical_ties: Vec<GraphicalTieIx>,
    pub lyrics_entries: Vec<GraphicalLyricEntryIx>,
    pub fingering_entries: Vec<GraphicalLabelIx>,
    pub vf: VexFlowStaffEntryPart,
}

/// VexFlow part: filled in phase B (`vfClefBefore: VF.ClefNote`).
#[derive(Clone, Debug, Default)]
pub struct VexFlowStaffEntryPart {}

impl GraphicalStaffEntry {
    /// `new VexFlowStaffEntry(measure, sourceStaffEntry, staffEntryParent)`.
    pub fn create(
        g: &mut GraphicalMusicSheet,
        parent_measure: GraphicalMeasureIx,
        source_staff_entry: Option<SourceStaffEntryIx>,
        staff_entry_parent: Option<GraphicalStaffEntryIx>,
    ) -> GraphicalStaffEntryIx {
        let ix = GraphicalStaffEntryIx::new(g.staff_entries.len());
        let (parent_box, parent_vertical_container) = match staff_entry_parent {
            Some(p) => (g[p].position_and_shape, g[p].parent_vertical_container),
            None => (g[parent_measure].position_and_shape, None),
        };
        let bb = g.boxes.create(Some(GraphicalObjectRef::StaffEntry(ix)), Some(parent_box), false);
        let rel_in_measure_timestamp =
            source_staff_entry.and_then(|se| g.sheet.source_staff_entry(se).timestamp(&g.sheet));
        g.staff_entries.push(GraphicalStaffEntry {
            position_and_shape: bb,
            graphical_chord_containers: Vec::new(),
            graphical_link: None,
            rel_in_measure_timestamp,
            source_staff_entry,
            parent_measure,
            graphical_voice_entries: Vec::new(),
            staff_entry_parent,
            parent_vertical_container,
            tab_staff_entry: None,
            max_accidentals: 0.0,
            graphical_instructions: Vec::new(),
            ties: Vec::new(),
            graphical_ties: Vec::new(),
            lyrics_entries: Vec::new(),
            fingering_entries: Vec::new(),
            vf: VexFlowStaffEntryPart::default(),
        });
        ix
    }
}

// Ported by fork C for GraphicalSlur/GraphicalGlissando (the owner, fork A, may replace these).
impl GraphicalStaffEntry {
    pub fn get_absolute_timestamp(g: &GraphicalMusicSheet, this: GraphicalStaffEntryIx) -> Fraction {
        let measure = g[g[this].parent_measure].parent_source_measure.expect("measure without source measure");
        let mut result = g.sheet.source_measures[measure.ix()].absolute_timestamp;
        if let Some(rel) = g[this].rel_in_measure_timestamp {
            result.add(&rel);
        }
        result
    }

    /// The graphical note of a (slur-starting) note that also ends a tie.
    pub fn find_end_tie_graphical_note_from_note_with_starting_slur(
        g: &GraphicalMusicSheet,
        this: GraphicalStaffEntryIx,
        tie_note: Option<crate::musical_score::ix::NoteIx>,
        slur: crate::musical_score::ix::SlurIx,
    ) -> Option<GraphicalNoteIx> {
        let tie_note = tie_note?;
        let tie_ve = g.sheet.note(tie_note).voice_entry;
        for &gve in &g[this].graphical_voice_entries {
            if g[gve].parent_voice_entry != tie_ve {
                continue;
            }
            for &gn in &g[gve].notes {
                let note = g.sheet.note(g[gn].source_note);
                if note.tie.is_some() && note.slurs.contains(&slur) {
                    return Some(gn);
                }
            }
        }
        None
    }

    pub fn find_graphical_note_from_grace_note(
        g: &GraphicalMusicSheet,
        this: GraphicalStaffEntryIx,
        grace_note: Option<crate::musical_score::ix::NoteIx>,
    ) -> Option<GraphicalNoteIx> {
        let grace_note = grace_note?;
        let ve = g.sheet.note(grace_note).voice_entry;
        for &gve in &g[this].graphical_voice_entries {
            if g[gve].parent_voice_entry != ve {
                continue;
            }
            for &gn in &g[gve].notes {
                if g[gn].source_note == grace_note {
                    return Some(gn);
                }
            }
        }
        None
    }

    pub fn find_graphical_note_from_note(
        g: &GraphicalMusicSheet,
        this: GraphicalStaffEntryIx,
        note: Option<crate::musical_score::ix::NoteIx>,
    ) -> Option<GraphicalNoteIx> {
        let note = note?;
        let ve = g.sheet.note(note).voice_entry;
        for &gve in &g[this].graphical_voice_entries {
            if g[gve].parent_voice_entry != ve {
                continue;
            }
            for &gn in &g[gve].notes {
                if g[gn].source_note == note
                    && Self::get_absolute_timestamp(g, this).equals(&g.sheet.note(note).get_absolute_timestamp(&g.sheet))
                {
                    return Some(gn);
                }
            }
        }
        None
    }

    /// NaN where OSMD returns `undefined`.
    pub fn get_skyline_min(g: &GraphicalMusicSheet, this: GraphicalStaffEntryIx) -> f64 {
        let Some(staff_line) = g[g[this].parent_measure].parent_staff_line else { return f64::NAN };
        let (start, end) = Self::get_absolute_start_and_end(g, this);
        crate::musical_score::graphical::sky_bottom_line_calculator::SkyBottomLineCalculator::get_sky_line_min_in_range(
            g, staff_line, start, end,
        )
    }

    /// NaN where OSMD returns `undefined`.
    pub fn get_bottomline_max(g: &GraphicalMusicSheet, this: GraphicalStaffEntryIx) -> f64 {
        let Some(staff_line) = g[g[this].parent_measure].parent_staff_line else { return f64::NAN };
        let (start, end) = Self::get_absolute_start_and_end(g, this);
        crate::musical_score::graphical::sky_bottom_line_calculator::SkyBottomLineCalculator::get_bottom_line_max_in_range(
            g, staff_line, start, end,
        )
    }

    pub fn get_absolute_start_and_end(g: &GraphicalMusicSheet, this: GraphicalStaffEntryIx) -> (f64, f64) {
        let bb = &g.boxes[g[this].position_and_shape];
        let staff_line = g[g[this].parent_measure].parent_staff_line.expect("measure without staff line");
        let mut start = bb.absolute_position().x;
        start -= g.boxes[g[staff_line].position_and_shape].absolute_position().x;
        let end = start + bb.size().width;
        (start, end)
    }
}
