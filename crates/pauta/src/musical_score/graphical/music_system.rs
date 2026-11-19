//! Port of `src/MusicalScore/Graphical/MusicSystem.ts` (OSMD 1.9.7) together with
//! `VexFlow/VexFlowMusicSystem.ts`'s fields (one concrete type).

use indexmap::IndexMap;

use crate::musical_score::graphical::graphical_comment::GraphicalComment;
use crate::musical_score::graphical::graphical_marked_area::GraphicalMarkedArea;
use crate::musical_score::graphical::graphical_music_sheet::GraphicalMusicSheet;
use crate::musical_score::graphical::graphical_object::GraphicalObjectRef;
use crate::musical_score::graphical::ix::*;
use crate::musical_score::ix::InstrumentIx;

#[derive(Clone, Debug)]
pub struct MusicSystem {
    pub position_and_shape: BoundingBoxIx,
    pub needs_to_be_redrawn: bool,
    pub parent: Option<GraphicalMusicPageIx>,
    pub id: usize,
    pub staff_lines: Vec<StaffLineIx>,
    pub graphical_measures: Vec<Vec<GraphicalMeasureIx>>,
    /// `Dictionary<Instrument, GraphicalLabel>`: keyed by `Instrument.toString()` (unique),
    /// iterated in insertion order.
    pub labels: IndexMap<InstrumentIx, GraphicalLabelIx>,
    pub measure_number_labels: Vec<GraphicalLabelIx>,
    pub max_label_length: f64,
    pub instrument_brackets: Vec<InstrumentBracketIx>,
    pub group_brackets: Vec<InstrumentBracketIx>,
    pub graphical_marked_areas: Vec<GraphicalMarkedArea>,
    pub graphical_comments: Vec<GraphicalComment>,
    pub system_lines: Vec<SystemLineIx>,
    pub breaks_page: bool,
}

impl MusicSystem {
    /// `new VexFlowMusicSystem(id, rules)` (the factory's `createMusicSystem`).
    pub fn create(g: &mut GraphicalMusicSheet, id: usize) -> MusicSystemIx {
        let ix = MusicSystemIx::new(g.systems.len());
        let bb = g.boxes.create(Some(GraphicalObjectRef::MusicSystem(ix)), None, false);
        g.systems.push(MusicSystem {
            position_and_shape: bb,
            needs_to_be_redrawn: true,
            parent: None,
            id,
            staff_lines: Vec::new(),
            graphical_measures: Vec::new(),
            labels: IndexMap::new(),
            measure_number_labels: Vec::new(),
            max_label_length: 0.0,
            instrument_brackets: Vec::new(),
            group_brackets: Vec::new(),
            graphical_marked_areas: Vec::new(),
            graphical_comments: Vec::new(),
            system_lines: Vec::new(),
            breaks_page: false,
        });
        ix
    }
}
