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
