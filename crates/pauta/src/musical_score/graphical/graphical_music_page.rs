//! Port of `src/MusicalScore/Graphical/GraphicalMusicPage.ts` (OSMD 1.9.7).
//!
//! `Parent` (the graphical sheet) is implicit: pages live in its arena.

use crate::common::data_objects::PointF2D;
use crate::musical_score::graphical::engraving_rules::EngravingRules;
use crate::musical_score::graphical::graphical_music_sheet::GraphicalMusicSheet;
use crate::musical_score::graphical::graphical_object::GraphicalObjectRef;
use crate::musical_score::graphical::ix::*;

#[derive(Clone, Debug)]
pub struct GraphicalMusicPage {
    pub position_and_shape: BoundingBoxIx,
    pub music_systems: Vec<MusicSystemIx>,
    pub labels: Vec<GraphicalLabelIx>,
    /// Undefined until the calculator numbers the pages.
    pub page_number: Option<f64>,
}

impl GraphicalMusicPage {
    /// `new GraphicalMusicPage(parent)`
    pub fn create(g: &mut GraphicalMusicSheet) -> GraphicalMusicPageIx {
        let ix = GraphicalMusicPageIx::new(g.pages.len());
        let bb = g.boxes.create(Some(GraphicalObjectRef::Page(ix)), None, false);
        g.pages.push(GraphicalMusicPage {
            position_and_shape: bb,
            music_systems: Vec::new(),
            labels: Vec::new(),
            page_number: None,
        });
        ix
    }

    /// Always the origin: OSMD renders each page on its own canvas.
    pub fn set_music_page_absolute_position(&self, _page_index: usize, _rules: &EngravingRules) -> PointF2D {
        PointF2D::new(0.0, 0.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PagePlacementEnum {
    Down,
    Right,
    RightDown,
}
