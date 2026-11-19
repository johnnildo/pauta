//! Port of `src/MusicalScore/Graphical/SkyBottomLineCalculator.ts` (OSMD 1.9.7).
//!
//! Owned by its [`StaffLine`](super::staff_line::StaffLine); methods that read the staff line
//! take the graphical sheet and the staff line's index.

use crate::musical_score::graphical::ix::StaffLineIx;

#[derive(Clone, Debug)]
pub struct SkyBottomLineCalculator {
    pub staff_line_parent: StaffLineIx,
    /// Undefined until calculated.
    pub sky_line: Option<Vec<f64>>,
    pub bottom_line: Option<Vec<f64>>,
}

impl SkyBottomLineCalculator {
    pub fn new(staff_line_parent: StaffLineIx) -> Self {
        SkyBottomLineCalculator { staff_line_parent, sky_line: None, bottom_line: None }
    }

    // TODO(fork B): the rest of SkyBottomLineCalculator.ts.
}
