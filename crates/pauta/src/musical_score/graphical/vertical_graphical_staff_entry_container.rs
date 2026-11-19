//! Port of `src/MusicalScore/Graphical/VerticalGraphicalStaffEntryContainer.ts` (OSMD 1.9.7).

use std::cmp::Ordering;

use crate::common::data_objects::Fraction;
use crate::musical_score::graphical::ix::GraphicalStaffEntryIx;

#[derive(Clone, Debug)]
pub struct VerticalGraphicalStaffEntryContainer {
    /// Undefined until set.
    pub index: Option<usize>,
    pub absolute_timestamp: Fraction,
    /// One slot per staff; `new Array(n)` holds `undefined`s.
    pub staff_entries: Vec<Option<GraphicalStaffEntryIx>>,
}

impl VerticalGraphicalStaffEntryContainer {
    pub fn new(number_of_entries: usize, absolute_timestamp: Fraction) -> Self {
        VerticalGraphicalStaffEntryContainer {
            index: None,
            absolute_timestamp,
            staff_entries: vec![None; number_of_entries],
        }
    }

    pub fn compare_by_timestamp(x: &Self, y: &Self) -> Ordering {
        let x_value = x.absolute_timestamp.real_value();
        let y_value = y.absolute_timestamp.real_value();
        if x_value < y_value {
            Ordering::Less
        } else if x_value > y_value {
            Ordering::Greater
        } else {
            Ordering::Equal
        }
    }

    pub fn get_first_non_null_staff_entry(&self) -> Option<GraphicalStaffEntryIx> {
        self.staff_entries.iter().flatten().next().copied()
    }
}
