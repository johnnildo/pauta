//! Port of `src/MusicalScore/Graphical/VexFlow/VexFlowInstrumentBracket.ts` and
//! `VexFlowInstrumentBrace.ts` (OSMD 1.9.7): one type, the brace being [`InstrumentBracket::is_brace`].

use pauta_engrave::render_context::RenderContext;
use pauta_engrave::staveconnector::{ConnectorType, StaveConnector};
use pauta_engrave::vf::StaveId;

use crate::musical_score::graphical::graphical_measure::GraphicalMeasure;
use crate::musical_score::graphical::graphical_music_sheet::GraphicalMusicSheet;
use crate::musical_score::graphical::graphical_object::GraphicalObjectRef;
use crate::musical_score::graphical::ix::{BoundingBoxIx, InstrumentBracketIx, StaffLineIx};
use crate::musical_score::graphical::music_sheet_drawer::UNIT_IN_PIXELS;

#[derive(Clone, Debug)]
pub struct InstrumentBracket {
    pub position_and_shape: BoundingBoxIx,
    /// `VexFlowInstrumentBrace` rather than `VexFlowInstrumentBracket`.
    pub is_brace: bool,
    pub visible: bool,
    pub vf: VexFlowInstrumentBracketPart,
}

#[derive(Clone, Debug)]
pub struct VexFlowInstrumentBracketPart {
    /// `vexflowConnector`.
    pub vexflow_connector: StaveConnector,
}

impl InstrumentBracket {
    /// `new VexFlowInstrumentBracket(first, last, depth)` (or `VexFlowInstrumentBrace`): a
    /// connector between the first measures' staves of the two staff lines.
    pub fn create(
        g: &mut GraphicalMusicSheet,
        first_staff_line: StaffLineIx,
        last_staff_line: StaffLineIx,
        is_brace: bool,
        depth: usize,
    ) -> InstrumentBracketIx {
        let ix = InstrumentBracketIx::new(g.instrument_brackets.len());
        let system_bb = g[g[first_staff_line].parent_music_system].position_and_shape;
        let bb = g.boxes.create(Some(GraphicalObjectRef::InstrumentBracket(ix)), Some(system_bb), false);
        let first_measure = g[first_staff_line].measures[0];
        let last_measure = g[last_staff_line].measures[0];
        let stave1 = GraphicalMeasure::get_vf_stave(g, first_measure);
        let stave2 = GraphicalMeasure::get_vf_stave(g, last_measure);
        let mut connector = Self::add_connector(stave1, stave2, ConnectorType::Bracket, depth as f64);
        if is_brace {
            connector.set_type(ConnectorType::Brace);
        }
        g.instrument_brackets.push(InstrumentBracket {
            position_and_shape: bb,
            is_brace,
            visible: true,
            vf: VexFlowInstrumentBracketPart { vexflow_connector: connector },
        });
        ix
    }

    fn add_connector(stave1: StaveId, stave2: StaveId, type_: ConnectorType, depth: f64) -> StaveConnector {
        let mut connector = StaveConnector::new(stave1, stave2);
        connector.set_type(type_);
        connector.set_x_shift(depth * -5.0);
        connector
    }

    /// Draws the connector (when visible) and sets the box from it, in OSMD units.
    pub fn draw(g: &mut GraphicalMusicSheet, this: InstrumentBracketIx, ctx: &mut dyn RenderContext) {
        let vf = &g.vf;
        let bracket = &mut g.instrument_brackets[this.ix()];
        if bracket.visible {
            bracket.vf.vexflow_connector.draw(vf, ctx);
        }
        let con = &bracket.vf.vexflow_connector;
        let top_stave = &g.vf[con.top_stave];
        let bottom_stave = &g.vf[con.bottom_stave];
        let top_y = top_stave.get_y_for_line(0.0);
        let bot_y = bottom_stave.get_y_for_line(bottom_stave.get_num_lines() - 1.0) + con.thickness;
        let x = (top_stave.get_x() - 2.0 + con.x_shift) / UNIT_IN_PIXELS;
        let bb = bracket.position_and_shape;
        let b = &mut g.boxes[bb];
        b.set_absolute_x(x);
        b.set_absolute_y(top_y / UNIT_IN_PIXELS);
        let mut size = b.size();
        size.height = (bot_y - top_y) / UNIT_IN_PIXELS;
        size.width = 12.0 / UNIT_IN_PIXELS;
        b.set_size(size);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::musical_score::graphical::graphical_music_sheet::test_support::hand_built_sheet;
    use pauta_engrave::recording_context::RecordingContext;

    #[test]
    fn brace_and_bracket_boxes_come_from_the_connector() {
        let mut hb = hand_built_sheet();
        let g = &mut hb.g;
        let m = hb.measures[0];
        GraphicalMeasure::set_absolute_coordinates(g, m, 50.0, 120.0);
        let brace = InstrumentBracket::create(g, hb.staff_line, hb.staff_line, true, 0);
        let bracket = InstrumentBracket::create(g, hb.staff_line, hb.staff_line, false, 1);
        assert_eq!(g[brace].vf.vexflow_connector.type_, ConnectorType::Brace);
        assert_eq!(g[bracket].vf.vexflow_connector.type_, ConnectorType::Bracket);
        let mut ctx = RecordingContext::new();
        InstrumentBracket::draw(g, brace, &mut ctx);
        assert!(!ctx.calls.is_empty());
        let b = &g.boxes[g[brace].position_and_shape];
        // top line at y 120 (no space above the staff), bottom line 40 px lower plus the line
        assert_eq!(b.absolute_position().x, 4.8);
        assert_eq!(b.absolute_position().y, 12.0);
        assert_eq!(b.size().height, 4.1);
        assert_eq!(b.size().width, 1.2);
        g[bracket].visible = false;
        let mut ctx = RecordingContext::new();
        InstrumentBracket::draw(g, bracket, &mut ctx);
        assert!(ctx.calls.is_empty(), "invisible: only the box is set");
        assert_eq!(g.boxes[g[bracket].position_and_shape].absolute_position().x, 4.3);
    }
}
