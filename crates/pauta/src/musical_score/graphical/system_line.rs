//! Port of `src/MusicalScore/Graphical/SystemLine.ts` (OSMD 1.9.7).

use crate::musical_score::graphical::engraving_rules::EngravingRules;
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

    /// The width of the line group for the given line type.
    pub fn get_object_width_for_line_type(rules: &EngravingRules, system_line_type: SystemLinesEnum) -> f64 {
        match system_line_type {
            SystemLinesEnum::SingleThin => rules.system_thin_line_width,
            SystemLinesEnum::DoubleThin => {
                rules.system_thin_line_width * 2.0 + rules.distance_between_vertical_system_lines
            }
            SystemLinesEnum::ThinBold => {
                rules.system_thin_line_width
                    + rules.system_bold_line_width
                    + rules.distance_between_vertical_system_lines
            }
            SystemLinesEnum::BoldThinDots | SystemLinesEnum::DotsThinBold => {
                rules.system_thin_line_width
                    + rules.system_bold_line_width
                    + rules.distance_between_vertical_system_lines
                    + rules.system_dot_width
                    + rules.distance_between_dot_and_line
            }
            SystemLinesEnum::DotsBoldBoldDots => {
                2.0 * rules.system_bold_line_width
                    + 2.0 * rules.system_dot_width
                    + 2.0 * rules.distance_between_dot_and_line
                    + rules.distance_between_vertical_system_lines
            }
            _ => 0.0,
        }
    }
}
