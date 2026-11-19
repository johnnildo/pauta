//! Port of `src/MusicalScore/Graphical/StaffLine.ts` (OSMD 1.9.7) together with the fields of
//! `VexFlow/VexFlowStaffLine.ts` (one concrete type).

use crate::common::data_objects::PointF2D;
use crate::musical_score::graphical::graphical_line::GraphicalLine;
use crate::musical_score::graphical::graphical_music_sheet::GraphicalMusicSheet;
use crate::musical_score::graphical::graphical_object::GraphicalObjectRef;
use crate::musical_score::graphical::ix::*;
use crate::musical_score::graphical::sky_bottom_line_calculator::SkyBottomLineCalculator;
use crate::musical_score::graphical::staff_line_activity_symbol::StaffLineActivitySymbol;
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

/// `VexFlowStaffLine`'s fields.
#[derive(Clone, Debug)]
pub struct VexFlowStaffLinePart {
    pub slurs_in_vf_staff_line: Vec<crate::musical_score::graphical::vex_flow::vex_flow_slur::VexFlowSlur>,
    pub alignment_manager: crate::musical_score::graphical::vex_flow::alignment_manager::AlignmentManager,
}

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
            vf: VexFlowStaffLinePart {
                slurs_in_vf_staff_line: Vec::new(),
                alignment_manager: crate::musical_score::graphical::vex_flow::alignment_manager::AlignmentManager::new(
                    ix,
                ),
            },
        });
        Self::calculate_staff_line_offsets(g, ix);
        ix
    }

    /// Offsets for staves with other than five lines (sky/bottom lines and cursor).
    fn calculate_staff_line_offsets(g: &mut GraphicalMusicSheet, this: StaffLineIx) {
        let staff = g.sheet.staff(g[this].parent_staff);
        let (is_tab, count) = (staff.is_tab, staff.staffline_count);
        let tab_interline = g.sheet.rules.tab_staff_interline_height;
        let sl = &mut g[this];
        if is_tab {
            let height = if count == 5.0 { tab_interline * 6.0 } else { tab_interline * count };
            sl.staff_height = height;
            sl.bottom_line_offset = height;
        } else if count == 4.0 {
            sl.bottom_line_offset = 1.0;
        } else if count == 3.0 {
            sl.top_line_offset = 1.0;
            sl.bottom_line_offset = 1.0;
        } else if count == 2.0 {
            sl.top_line_offset = 2.0;
            sl.bottom_line_offset = 1.0;
        } else if count == 1.0 {
            sl.top_line_offset = 2.0;
            sl.bottom_line_offset = 2.0;
        }
    }

    /// `NextStaffLine`. A staff line missing from its system's list gives the first one
    /// (`indexOf` -1 + 1), as in OSMD.
    pub fn next_staff_line(g: &GraphicalMusicSheet, this: StaffLineIx) -> Option<StaffLineIx> {
        let lines = &g[g[this].parent_music_system].staff_lines;
        let next = lines.iter().position(|&l| l == this).map_or(0, |i| i + 1);
        lines.get(next).copied()
    }

    /// `SkyLine`
    pub fn sky_line(&self) -> Option<&Vec<f64>> {
        self.sky_bottom_line.sky_line.as_ref()
    }

    /// `BottomLine`
    pub fn bottom_line(&self) -> Option<&Vec<f64>> {
        self.sky_bottom_line.bottom_line.as_ref()
    }

    pub fn add_slur_to_staffline(&mut self, g_slur: GraphicalSlurIx) {
        self.graphical_slurs.push(g_slur);
    }

    pub fn add_glissando_to_staffline(
        g: &mut GraphicalMusicSheet,
        this: StaffLineIx,
        g_glissando: GraphicalGlissandoIx,
    ) {
        g[this].graphical_glissandi.push(g_glissando);
        g[g_glissando].staff_line = Some(this);
    }

    /// Adds a click area right of the staff line; the symbol object itself is not kept (as in
    /// OSMD, only its box stays in the system's tree).
    pub fn add_activity_symbol_click_area(g: &mut GraphicalMusicSheet, this: StaffLineIx) {
        let activity_symbol = StaffLineActivitySymbol::new(g, this);
        let staff_line_psi = &g.boxes[g[this].position_and_shape];
        let relative = PointF2D::new(
            staff_line_psi.relative_position().x + staff_line_psi.border_right() + 0.5,
            staff_line_psi.relative_position().y + 0.5,
        );
        let bb = activity_symbol.position_and_shape;
        g.boxes[bb].set_relative_position(relative);
        let system_bb = g[g[this].parent_music_system].position_and_shape;
        g.boxes.set_parent(bb, system_bb);
    }

    /// Whether the staff line's instrument has more than one staff.
    pub fn is_part_of_multi_staff_instrument(g: &GraphicalMusicSheet, this: StaffLineIx) -> bool {
        let instrument = g.sheet.staff(g[this].parent_staff).parent_instrument;
        g.sheet.instrument(instrument).staves.len() > 1
    }

    /// The last staff entry within 5 units of `x_position` (staff line coordinates).
    pub fn find_closest_staff_entry(
        g: &GraphicalMusicSheet,
        this: StaffLineIx,
        x_position: f64,
    ) -> Option<GraphicalStaffEntryIx> {
        let mut closest_staffentry = None;
        for &graphical_measure in &g[this].measures {
            let measure_x = g.boxes[g[graphical_measure].position_and_shape].relative_position().x;
            for &graphical_staff_entry in &g[graphical_measure].staff_entries {
                let entry_x = g.boxes[g[graphical_staff_entry].position_and_shape].relative_position().x;
                if (entry_x - x_position + measure_x).abs() < 5.0 {
                    closest_staffentry = Some(graphical_staff_entry);
                }
            }
        }
        closest_staffentry
    }
}

/// `VexFlowStaffLine`'s methods.
impl StaffLine {
    pub fn add_vf_slur_to_vf_staffline(
        g: &mut GraphicalMusicSheet,
        this: StaffLineIx,
        vf_slur: crate::musical_score::graphical::vex_flow::vex_flow_slur::VexFlowSlur,
    ) {
        g[this].vf.slurs_in_vf_staff_line.push(vf_slur);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::musical_score::graphical::graphical_measure::{GraphicalMeasure, MeasureKind};
    use crate::musical_score::graphical::graphical_music_sheet::test_support::empty_graphical_sheet;
    use crate::musical_score::graphical::graphical_staff_entry::GraphicalStaffEntry;
    use crate::musical_score::graphical::music_system::MusicSystem;
    use crate::musical_score::instrument::Instrument;
    use crate::musical_score::ix::InstrumentIx;
    use crate::musical_score::voice_data::Staff;

    fn sheet_with_staff(lines: f64, is_tab: bool) -> (GraphicalMusicSheet, StaffIx) {
        let mut g = empty_graphical_sheet();
        g.sheet.instruments.push(Instrument::new(0, "P1", None));
        let mut staff = Staff::new(InstrumentIx(0), 1);
        staff.staffline_count = lines;
        staff.is_tab = is_tab;
        let s = g.sheet.push_staff(staff);
        g.sheet.instruments[0].staves.push(s);
        (g, s)
    }

    #[test]
    fn staff_line_offsets_follow_line_count() {
        for (lines, top, bottom) in
            [(5.0, 0.0, 4.0), (4.0, 0.0, 1.0), (3.0, 1.0, 1.0), (2.0, 2.0, 1.0), (1.0, 2.0, 2.0)]
        {
            let (mut g, s) = sheet_with_staff(lines, false);
            let sys = MusicSystem::create(&mut g, 0);
            let sl = StaffLine::create(&mut g, sys, s);
            assert_eq!((g[sl].top_line_offset, g[sl].bottom_line_offset), (top, bottom), "{lines} lines");
            assert_eq!(g[sl].staff_height, g.sheet.rules.staff_height);
        }
        let (mut g, s) = sheet_with_staff(5.0, true);
        let sys = MusicSystem::create(&mut g, 0);
        let sl = StaffLine::create(&mut g, sys, s);
        let h = g.sheet.rules.tab_staff_interline_height * 6.0;
        assert_eq!((g[sl].staff_height, g[sl].bottom_line_offset), (h, h));
    }

    #[test]
    fn next_staff_line_and_closest_staff_entry() {
        let (mut g, s) = sheet_with_staff(5.0, false);
        let sys = MusicSystem::create(&mut g, 0);
        let a = StaffLine::create(&mut g, sys, s);
        let b = StaffLine::create(&mut g, sys, s);
        g[sys].staff_lines = vec![a, b];
        assert_eq!(StaffLine::next_staff_line(&g, a), Some(b));
        assert_eq!(StaffLine::next_staff_line(&g, b), None);

        let m = GraphicalMeasure::create(&mut g, MeasureKind::Normal, Some(s), None, Some(a));
        g[a].measures.push(m);
        let bb = g[m].position_and_shape;
        g.boxes[bb].set_relative_position(PointF2D::new(10.0, 0.0));
        for x in [1.0, 4.0, 20.0] {
            let se = GraphicalStaffEntry::create(&mut g, m, None, None);
            let bb = g[se].position_and_shape;
            g.boxes[bb].set_relative_position(PointF2D::new(x, 0.0));
            g[m].staff_entries.push(se);
        }
        // entries at 11 and 14 are both within 5 of 12: the last one wins
        assert_eq!(StaffLine::find_closest_staff_entry(&g, a, 12.0), Some(g[m].staff_entries[1]));
        assert_eq!(StaffLine::find_closest_staff_entry(&g, a, 50.0), None);
    }
}
