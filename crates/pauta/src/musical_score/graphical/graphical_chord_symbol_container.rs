//! Port of `src/MusicalScore/Graphical/GraphicalChordSymbolContainer.ts` (OSMD 1.9.7).

use crate::musical_score::graphical::ix::{BoundingBoxIx, GraphicalLabelIx};
use crate::musical_score::ix::ChordSymbolContainerIx;

#[derive(Clone, Debug)]
pub struct GraphicalChordSymbolContainer {
    pub position_and_shape: BoundingBoxIx,
    pub chord_symbol_container: ChordSymbolContainerIx,
    pub graphical_label: GraphicalLabelIx,
}

// TODO(fork D): constructor + calculateLabel.
