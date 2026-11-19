//! Port of `src/MusicalScore/Graphical/MusicSheetCalculator.ts` (OSMD 1.9.7).
//!
//! OSMD subclasses it as `VexFlowMusicSheetCalculator`; here it is one concrete type whose
//! abstract methods are hooks phase B fills in (marked `PHASE B`). The graphical sheet the
//! calculator holds in OSMD is an argument; `rules` are `g.sheet.rules`. The static
//! `symbolFactory` is the module `vex_flow::vex_flow_graphical_symbol_factory`, the static
//! `TextMeasurer` is `GraphicalMusicSheet::text_measurer`.

use crate::musical_score::graphical::ix::*;

#[derive(Clone, Debug, Default)]
pub struct MusicSheetCalculator {
    pub staff_entries_with_graphical_ties: Vec<GraphicalStaffEntryIx>,
    pub staff_entries_with_ornaments: Vec<GraphicalStaffEntryIx>,
    pub staff_entries_with_chord_symbols: Vec<GraphicalStaffEntryIx>,
    pub staff_lines_with_lyric_words: Vec<StaffLineIx>,
    pub graphical_lyric_words: Vec<GraphicalLyricWordIx>,
    /// `musicSystems`: undefined until `calculateMusicSystems`.
    pub music_systems: Vec<MusicSystemIx>,
    /// `dynamicExpressionMap: Map<number, BoundingBox>` (insertion order).
    pub dynamic_expression_map: indexmap::IndexMap<u64, BoundingBoxIx>,
}

// TODO(wave 2): the rest of MusicSheetCalculator.ts.
