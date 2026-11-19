//! Port of `src/MusicalScore/Graphical/AbstractGraphicalInstruction.ts` (OSMD 1.9.7).
//!
//! OSMD has no subclass of it and never fills `GraphicalStaffEntry.graphicalInstructions`;
//! the type is kept so that list has an element type.

use crate::musical_score::graphical::ix::{BoundingBoxIx, GraphicalStaffEntryIx};

#[derive(Clone, Debug)]
pub struct AbstractGraphicalInstruction {
    pub position_and_shape: Option<BoundingBoxIx>,
    pub parent: GraphicalStaffEntryIx,
}
