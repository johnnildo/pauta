//! Port of `src/MusicalScore/Graphical/SystemLine.ts` (OSMD 1.9.7).

use crate::musical_score::graphical::graphical_music_sheet::GraphicalMusicSheet;
use crate::musical_score::graphical::graphical_object::GraphicalObjectRef;
use crate::musical_score::graphical::ix::*;
use crate::musical_score::graphical::system_line_position::SystemLinePosition;
use crate::musical_score::graphical::system_lines_enum::SystemLinesEnum;

#[derive(Clone, Debug)]
pub struct SystemLine {
    pub position_and_shape: BoundingBoxIx,
    pub line_type: SystemLinesEnum,
    pub line_position: SystemLinePosition,
    pub parent_music_system: MusicSystemIx,
    pub parent_top_staff_line: Option<StaffLineIx>,
    pub top_measure: Option<GraphicalMeasureIx>,
    pub bottom_measure: Option<GraphicalMeasureIx>,
}

impl SystemLine {
    pub fn create(
        g: &mut GraphicalMusicSheet,
        line_type: SystemLinesEnum,
        line_position: SystemLinePosition,
        music_system: MusicSystemIx,
        top_measure: Option<GraphicalMeasureIx>,
        bottom_measure: Option<GraphicalMeasureIx>,
    ) -> SystemLineIx {
        let ix = SystemLineIx::new(g.system_lines.len());
        let parent_box = g[music_system].position_and_shape;
        let bb = g.boxes.create(Some(GraphicalObjectRef::SystemLine(ix)), Some(parent_box), false);
        let parent_top_staff_line = top_measure.and_then(|m| g[m].parent_staff_line);
        g.system_lines.push(SystemLine {
            position_and_shape: bb,
            line_type,
            line_position,
            parent_music_system: music_system,
            parent_top_staff_line,
            top_measure,
            bottom_measure,
        });
        ix
    }

    // TODO(fork A): getLineWidth, getSystemLineWidth (static).
}
