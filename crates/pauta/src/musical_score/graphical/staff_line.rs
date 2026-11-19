//! Port of `src/MusicalScore/Graphical/StaffLine.ts` (OSMD 1.9.7) together with the fields of
//! `VexFlow/VexFlowStaffLine.ts` (one concrete type).

use crate::musical_score::graphical::graphical_line::GraphicalLine;
use crate::musical_score::graphical::graphical_music_sheet::GraphicalMusicSheet;
use crate::musical_score::graphical::graphical_object::GraphicalObjectRef;
use crate::musical_score::graphical::ix::*;
use crate::musical_score::graphical::sky_bottom_line_calculator::SkyBottomLineCalculator;
use crate::musical_score::ix::StaffIx;

#[derive(Clone, Debug)]
pub struct StaffLine {
    pub position_and_shape: BoundingBoxIx,
    pub measures: Vec<GraphicalMeasureIx>,
    /// `new Array(5)`: five empty slots until the lines are created.
    pub staff_lines: Vec<Option<GraphicalLine>>,
    pub parent_music_system: MusicSystemIx,
    pub parent_staff: StaffIx,
    pub octave_shifts: Vec<GraphicalOctaveShiftIx>,
    pub sky_bottom_line: SkyBottomLineCalculator,
    pub lyric_lines: Vec<GraphicalLine>,
    pub lyrics_dashes: Vec<GraphicalLabelIx>,
    pub abstract_expressions: Vec<GraphicalExpressionIx>,
    pub staff_height: f64,
    pub top_line_offset: f64,
    pub bottom_line_offset: f64,
    pub graphical_slurs: Vec<GraphicalSlurIx>,
    pub graphical_glissandi: Vec<GraphicalGlissandoIx>,
    pub pedals: Vec<GraphicalPedalIx>,
    pub vf: VexFlowStaffLinePart,
}

/// VexFlow part: filled in phase B (`slursInVFStaffLine: VexFlowSlur[]`,
/// `alignmentManager: AlignmentManager`).
#[derive(Clone, Debug, Default)]
pub struct VexFlowStaffLinePart {}

impl StaffLine {
    /// `new VexFlowStaffLine(parentSystem, parentStaff)`.
    pub fn create(g: &mut GraphicalMusicSheet, parent_system: MusicSystemIx, parent_staff: StaffIx) -> StaffLineIx {
        let ix = StaffLineIx::new(g.staff_lines.len());
        let parent_box = g[parent_system].position_and_shape;
        let bb = g.boxes.create(Some(GraphicalObjectRef::StaffLine(ix)), Some(parent_box), false);
        let staff_height = g.sheet.rules.staff_height;
        g.staff_lines.push(StaffLine {
            position_and_shape: bb,
            measures: Vec::new(),
            staff_lines: vec![None; 5],
            parent_music_system: parent_system,
            parent_staff,
            octave_shifts: Vec::new(),
            sky_bottom_line: SkyBottomLineCalculator::new(ix),
            lyric_lines: Vec::new(),
            lyrics_dashes: Vec::new(),
            abstract_expressions: Vec::new(),
            staff_height,
            top_line_offset: 0.0,
            bottom_line_offset: 4.0,
            graphical_slurs: Vec::new(),
            graphical_glissandi: Vec::new(),
            pedals: Vec::new(),
            vf: VexFlowStaffLinePart::default(),
        });
        // TODO(fork A): calculateStaffLineOffsets()
        // PHASE B: VexFlowStaffLine constructor: new AlignmentManager(this)
        ix
    }
}
