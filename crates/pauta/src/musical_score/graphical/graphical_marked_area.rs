//! Port of `src/MusicalScore/Graphical/GraphicalMarkedArea.ts` (OSMD 1.9.7).

use crate::musical_score::graphical::ix::{GraphicalLabelIx, GraphicalRectangleIx};

#[derive(Clone, Debug)]
pub struct GraphicalMarkedArea {
    pub system_rectangle: GraphicalRectangleIx,
    pub label_rectangle: Option<GraphicalRectangleIx>,
    pub label: Option<GraphicalLabelIx>,
    pub settings: Option<GraphicalLabelIx>,
}

impl GraphicalMarkedArea {
    pub fn new(
        system_rectangle: GraphicalRectangleIx,
        label_rectangle: Option<GraphicalRectangleIx>,
        label: Option<GraphicalLabelIx>,
        settings_label: Option<GraphicalLabelIx>,
    ) -> Self {
        GraphicalMarkedArea { system_rectangle, label_rectangle, label, settings: settings_label }
    }
}
