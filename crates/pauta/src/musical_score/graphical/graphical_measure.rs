//! Port of `src/MusicalScore/Graphical/GraphicalMeasure.ts` (OSMD 1.9.7) together with the
//! non-VexFlow fields of `VexFlow/VexFlowMeasure.ts`, `VexFlowMultiRestMeasure.ts` and
//! `VexFlowTabMeasure.ts` (one concrete type; the subclass is [`MeasureKind`]).

use crate::musical_score::graphical::graphical_music_sheet::GraphicalMusicSheet;
use crate::musical_score::graphical::graphical_object::GraphicalObjectRef;
use crate::musical_score::graphical::ix::*;
use crate::musical_score::ix::{SourceMeasureIx, StaffIx};
use crate::musical_score::voice_data::instructions::clef_instruction::ClefInstruction;

/// Which `VexFlowMeasure` subclass.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MeasureKind {
    Normal,
    MultiRest,
    Tab,
}

#[derive(Clone, Debug)]
pub struct GraphicalMeasure {
    pub position_and_shape: BoundingBoxIx,
    pub kind: MeasureKind,
    pub first_instruction_staff_entry: Option<GraphicalStaffEntryIx>,
    pub last_instruction_staff_entry: Option<GraphicalStaffEntryIx>,
    pub parent_source_measure: Option<SourceMeasureIx>,
    pub staff_entries: Vec<GraphicalStaffEntryIx>,
    /// The clef the measure starts with.
    pub initially_active_clef: Option<ClefInstruction>,
    /// Width of the begin instructions (clef, key, rhythm); set by `resetLayout`.
    pub begin_instructions_width: f64,
    pub minimum_staff_entries_width: f64,
    /// Factor by which the staff entries are scaled to fill the system width.
    pub staff_entries_scale_factor: f64,
    pub end_instructions_width: f64,
    pub has_error: bool,
    pub has_only_rests: bool,
    pub parent_staff: Option<StaffIx>,
    pub parent_music_system: Option<MusicSystemIx>,
    /// -1 when there is no source measure (extra measures).
    pub measure_number: i64,
    pub parent_staff_line: Option<StaffLineIx>,
    pub is_extra_graphical_measure: bool,
    pub extra_graphical_measure_previous_measure: Option<GraphicalMeasureIx>,
    pub show_time_signature: bool,
    pub show_key_signature: bool,
    pub is_tab_measure: bool,
    // VexFlowMeasure
    /// Octave offset of the active clef.
    pub octave_offset: f64,
    pub has_metronome_mark: bool,
    pub vf: VexFlowMeasurePart,
}

/// VexFlow part: filled in phase B. `VexFlowMeasure`: `stave: VF.Stave`,
/// `vfVoices: {[voiceID]: VF.Voice}`, `vfTies: VF.StaveTie[]`, `vfRepetitionWords`,
/// `connectors: VF.StaveConnector[]`, `beams: {[voiceID]: [Beam, VexFlowVoiceEntry[]][]}`,
/// `autoVfBeams`, `autoTupletVfBeams`, `vfbeams`, `tuplets: {[voiceID]: [Tuplet,
/// VexFlowVoiceEntry[]][]}`, `vftuplets`; `VexFlowMultiRestMeasure`/`VexFlowTabMeasure`:
/// `multiRestElement`.
#[derive(Clone, Debug, Default)]
pub struct VexFlowMeasurePart {}

impl GraphicalMeasure {
    /// `new VexFlowMeasure(staff, sourceMeasure, staffLine)` (and the multi-rest and tab
    /// subclasses, by `kind`).
    pub fn create(
        g: &mut GraphicalMusicSheet,
        kind: MeasureKind,
        staff: Option<StaffIx>,
        parent_source_measure: Option<SourceMeasureIx>,
        staff_line: Option<StaffLineIx>,
    ) -> GraphicalMeasureIx {
        let ix = GraphicalMeasureIx::new(g.measures.len());
        let mut parent_staff = staff;
        let parent_box = match staff_line {
            Some(sl) => {
                parent_staff = Some(g[sl].parent_staff);
                Some(g[sl].position_and_shape)
            }
            None => None,
        };
        let bb = g.boxes.create(Some(GraphicalObjectRef::Measure(ix)), parent_box, false);
        g.boxes[bb].set_border_bottom(4.0);
        let measure_number =
            parent_source_measure.map_or(-1, |m| g.sheet.source_measures[m.ix()].measure_number as i64);
        g.measures.push(GraphicalMeasure {
            position_and_shape: bb,
            kind,
            first_instruction_staff_entry: None,
            last_instruction_staff_entry: None,
            parent_source_measure,
            staff_entries: Vec::new(),
            initially_active_clef: None,
            begin_instructions_width: 0.0,
            // VexFlowMeasure constructor
            minimum_staff_entries_width: -1.0,
            staff_entries_scale_factor: 0.0,
            end_instructions_width: 0.0,
            has_error: false,
            has_only_rests: false,
            parent_staff,
            parent_music_system: None,
            measure_number,
            parent_staff_line: staff_line,
            is_extra_graphical_measure: false,
            extra_graphical_measure_previous_measure: None,
            show_time_signature: true,
            show_key_signature: true,
            is_tab_measure: false,
            octave_offset: 3.0,
            has_metronome_mark: false,
            vf: VexFlowMeasurePart::default(),
        });
        // PHASE B: VexFlowMeasure constructor calls resetLayout() (creates the VF.Stave and sets
        // beginInstructionsWidth/endInstructionsWidth); VexFlowTabMeasure/MultiRest specifics.
        ix
    }
}

// Ported by fork C for GraphicalSlur (the owner, fork A, may replace this).
impl GraphicalMeasure {
    /// Whether the measure's staff entries hold voice entries of more than one voice.
    pub fn has_multiple_voices(g: &GraphicalMusicSheet, this: GraphicalMeasureIx) -> bool {
        if g[this].staff_entries.is_empty() {
            return false;
        }
        let mut voices = Vec::new();
        for &se in &g[this].staff_entries {
            let sse = g[se].source_staff_entry.expect("staff entry without source staff entry");
            for &ve in &g.sheet.source_staff_entry(sse).voice_entries {
                let voice = g.sheet.voice_entry(ve).parent_voice;
                if !voices.contains(&voice) {
                    voices.push(voice);
                }
            }
        }
        voices.len() > 1
    }
}
