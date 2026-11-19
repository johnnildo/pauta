//! Port of `src/MusicalScore/Graphical/GraphicalComment.ts` (OSMD 1.9.7).

use crate::musical_score::graphical::ix::GraphicalLabelIx;

#[derive(Clone, Debug)]
pub struct GraphicalComment {
    pub label: GraphicalLabelIx,
    pub settings: GraphicalLabelIx,
}

impl GraphicalComment {
    pub fn new(label: GraphicalLabelIx, settings_label: GraphicalLabelIx) -> Self {
        GraphicalComment { label, settings: settings_label }
    }
}
