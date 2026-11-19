//! Port of `src/MusicalScore/Graphical/StaffLineActivitySymbol.ts` (OSMD 1.9.7).

use crate::musical_score::graphical::graphical_music_sheet::GraphicalMusicSheet;
use crate::musical_score::graphical::graphical_object::GraphicalObjectRef;
use crate::musical_score::graphical::ix::*;

#[derive(Clone, Debug)]
pub struct StaffLineActivitySymbol {
    pub position_and_shape: BoundingBoxIx,
    pub parent_staff_line: StaffLineIx,
}

impl StaffLineActivitySymbol {
    pub fn new(g: &mut GraphicalMusicSheet, staff_line: StaffLineIx) -> Self {
        let parent = g[staff_line].position_and_shape;
        let bb = g.boxes.create(Some(GraphicalObjectRef::StaffLineActivitySymbol(staff_line)), Some(parent), false);
        let b = &mut g.boxes[bb];
        b.set_border_right(6.0);
        b.set_border_bottom(4.5);
        b.set_border_left(-1.5);
        b.set_border_top(-1.5);
        StaffLineActivitySymbol { position_and_shape: bb, parent_staff_line: staff_line }
    }
}
