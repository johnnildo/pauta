//! Port of `src/MusicalScore/Graphical/GraphicalMusicSheet.ts` (OSMD 1.9.7).
//!
//! The graphical sheet owns the source [`MusicSheet`] (OSMD's `ParentMusicSheet`, whose
//! `Rules` every graphical object shares) and every graphical object, in arenas indexed by the
//! types in [`ix`](super::ix): `g[ix]` reads any of them. OSMD's ordered lists (`MusicPages`,
//! `MeasureList`, ...) are separate `Vec`s of indices. Model state OSMD writes into the
//! source objects during layout but that refers to graphical objects
//! (`SourceMeasure.VerticalMeasureList`) is kept here.
//!
//! The calculator (`GetCalculator`) and drawer are not fields: they hold the graphical sheet
//! in OSMD and take it as an argument here.

use std::ops::{Index, IndexMut};

use crate::musical_score::graphical::abstract_graphical_expression::GraphicalExpression;
use crate::musical_score::graphical::bounding_box::{BoundingBox, BoundingBoxArena};
use crate::musical_score::graphical::graphical_chord_symbol_container::GraphicalChordSymbolContainer;
use crate::musical_score::graphical::graphical_glissando::GraphicalGlissando;
use crate::musical_score::graphical::graphical_label::GraphicalLabel;
use crate::musical_score::graphical::graphical_line::GraphicalLine;
use crate::musical_score::graphical::graphical_lyric_entry::GraphicalLyricEntry;
use crate::musical_score::graphical::graphical_lyric_word::GraphicalLyricWord;
use crate::musical_score::graphical::graphical_measure::GraphicalMeasure;
use crate::musical_score::graphical::graphical_music_page::GraphicalMusicPage;
use crate::musical_score::graphical::graphical_note::GraphicalNote;
use crate::musical_score::graphical::graphical_octave_shift::GraphicalOctaveShift;
use crate::musical_score::graphical::graphical_pedal::GraphicalPedal;
use crate::musical_score::graphical::graphical_rectangle::GraphicalRectangle;
use crate::musical_score::graphical::graphical_slur::GraphicalSlur;
use crate::musical_score::graphical::graphical_staff_entry::GraphicalStaffEntry;
use crate::musical_score::graphical::graphical_staff_entry_link::GraphicalStaffEntryLink;
use crate::musical_score::graphical::graphical_tie::GraphicalTie;
use crate::musical_score::graphical::graphical_voice_entry::GraphicalVoiceEntry;
use crate::musical_score::graphical::ix::*;
use crate::musical_score::graphical::music_system::MusicSystem;
use crate::musical_score::graphical::selection_end_symbol::SelectionEndSymbol;
use crate::musical_score::graphical::selection_start_symbol::SelectionStartSymbol;
use crate::musical_score::graphical::staff_line::StaffLine;
use crate::musical_score::graphical::system_line::SystemLine;
use crate::musical_score::graphical::vertical_graphical_staff_entry_container::VerticalGraphicalStaffEntryContainer;
use crate::musical_score::graphical::vex_flow::vex_flow_instrument_bracket::InstrumentBracket;
use crate::musical_score::interfaces::ITextMeasurer;
use crate::musical_score::music_sheet::MusicSheet;

macro_rules! graphical_arenas {
    ($($field:ident, $ty:ty, $ix:ident;)*) => {
        $(
            impl Index<$ix> for GraphicalMusicSheet {
                type Output = $ty;
                fn index(&self, ix: $ix) -> &$ty {
                    &self.$field[ix.ix()]
                }
            }

            impl IndexMut<$ix> for GraphicalMusicSheet {
                fn index_mut(&mut self, ix: $ix) -> &mut $ty {
                    &mut self.$field[ix.ix()]
                }
            }
        )*
    };
}

graphical_arenas! {
    pages, GraphicalMusicPage, GraphicalMusicPageIx;
    systems, MusicSystem, MusicSystemIx;
    staff_lines, StaffLine, StaffLineIx;
    measures, GraphicalMeasure, GraphicalMeasureIx;
    staff_entries, GraphicalStaffEntry, GraphicalStaffEntryIx;
    voice_entries, GraphicalVoiceEntry, GraphicalVoiceEntryIx;
    notes, GraphicalNote, GraphicalNoteIx;
    labels, GraphicalLabel, GraphicalLabelIx;
    vertical_containers, VerticalGraphicalStaffEntryContainer, VerticalGraphicalStaffEntryContainerIx;
    ties, GraphicalTie, GraphicalTieIx;
    slurs, GraphicalSlur, GraphicalSlurIx;
    glissandi, GraphicalGlissando, GraphicalGlissandoIx;
    lyric_entries, GraphicalLyricEntry, GraphicalLyricEntryIx;
    lyric_words, GraphicalLyricWord, GraphicalLyricWordIx;
    staff_entry_links, GraphicalStaffEntryLink, GraphicalStaffEntryLinkIx;
    octave_shifts, GraphicalOctaveShift, GraphicalOctaveShiftIx;
    pedals, GraphicalPedal, GraphicalPedalIx;
    expressions, GraphicalExpression, GraphicalExpressionIx;
    chord_symbol_containers, GraphicalChordSymbolContainer, GraphicalChordSymbolContainerIx;
    system_lines, SystemLine, SystemLineIx;
    rectangles, GraphicalRectangle, GraphicalRectangleIx;
    instrument_brackets, InstrumentBracket, InstrumentBracketIx;
}

impl Index<BoundingBoxIx> for GraphicalMusicSheet {
    type Output = BoundingBox;
    fn index(&self, ix: BoundingBoxIx) -> &BoundingBox {
        &self.boxes[ix]
    }
}

impl IndexMut<BoundingBoxIx> for GraphicalMusicSheet {
    fn index_mut(&mut self, ix: BoundingBoxIx) -> &mut BoundingBox {
        &mut self.boxes[ix]
    }
}

pub struct GraphicalMusicSheet {
    /// `ParentMusicSheet`.
    pub sheet: MusicSheet,
    /// OSMD's static `MusicSheetCalculator.TextMeasurer`.
    pub text_measurer: Box<dyn ITextMeasurer>,
    pub boxes: BoundingBoxArena,

    // arenas (creation order; see the ordered lists below for OSMD's arrays)
    pub pages: Vec<GraphicalMusicPage>,
    pub systems: Vec<MusicSystem>,
    pub staff_lines: Vec<StaffLine>,
    pub measures: Vec<GraphicalMeasure>,
    pub staff_entries: Vec<GraphicalStaffEntry>,
    pub voice_entries: Vec<GraphicalVoiceEntry>,
    pub notes: Vec<GraphicalNote>,
    pub labels: Vec<GraphicalLabel>,
    pub vertical_containers: Vec<VerticalGraphicalStaffEntryContainer>,
    pub ties: Vec<GraphicalTie>,
    pub slurs: Vec<GraphicalSlur>,
    pub glissandi: Vec<GraphicalGlissando>,
    pub lyric_entries: Vec<GraphicalLyricEntry>,
    pub lyric_words: Vec<GraphicalLyricWord>,
    pub staff_entry_links: Vec<GraphicalStaffEntryLink>,
    pub octave_shifts: Vec<GraphicalOctaveShift>,
    pub pedals: Vec<GraphicalPedal>,
    pub expressions: Vec<GraphicalExpression>,
    pub chord_symbol_containers: Vec<GraphicalChordSymbolContainer>,
    pub system_lines: Vec<SystemLine>,
    pub rectangles: Vec<GraphicalRectangle>,
    pub instrument_brackets: Vec<InstrumentBracket>,

    // GraphicalMusicSheet's own fields
    /// `MusicPages`.
    pub music_pages: Vec<GraphicalMusicPageIx>,
    /// `MeasureList[sourceMeasureIndex][staffIndex]`; `undefined` entries are `None`.
    pub measure_list: Vec<Vec<Option<GraphicalMeasureIx>>>,
    /// `VerticalGraphicalStaffEntryContainers`.
    pub vertical_graphical_staff_entry_containers: Vec<VerticalGraphicalStaffEntryContainerIx>,
    pub title: Option<GraphicalLabelIx>,
    pub subtitle: Option<GraphicalLabelIx>,
    pub composer: Option<GraphicalLabelIx>,
    pub lyricist: Option<GraphicalLabelIx>,
    pub copyright: Option<GraphicalLabelIx>,
    pub cursors: Vec<GraphicalLine>,
    pub selection_start_symbol: Option<SelectionStartSymbol>,
    pub selection_end_symbol: Option<SelectionEndSymbol>,
    pub min_allowed_system_width: Option<f64>,
    pub number_of_staves: usize,
    pub lead_sheet: bool,

    // model state OSMD keeps on source objects
    /// `SourceMeasure.VerticalMeasureList`, by source measure index.
    pub vertical_measure_lists: Vec<Vec<Option<GraphicalMeasureIx>>>,
}

impl GraphicalMusicSheet {
    /// `new GraphicalMusicSheet(musicSheet, calculator)` without the calculator: the caller runs
    /// `MusicSheetCalculator::initialize` on the new sheet.
    pub fn new(sheet: MusicSheet, text_measurer: Box<dyn ITextMeasurer>) -> GraphicalMusicSheet {
        let number_of_staves = sheet.staves.len();
        GraphicalMusicSheet {
            sheet,
            text_measurer,
            boxes: BoundingBoxArena::new(),
            pages: Vec::new(),
            systems: Vec::new(),
            staff_lines: Vec::new(),
            measures: Vec::new(),
            staff_entries: Vec::new(),
            voice_entries: Vec::new(),
            notes: Vec::new(),
            labels: Vec::new(),
            vertical_containers: Vec::new(),
            ties: Vec::new(),
            slurs: Vec::new(),
            glissandi: Vec::new(),
            lyric_entries: Vec::new(),
            lyric_words: Vec::new(),
            staff_entry_links: Vec::new(),
            octave_shifts: Vec::new(),
            pedals: Vec::new(),
            expressions: Vec::new(),
            chord_symbol_containers: Vec::new(),
            system_lines: Vec::new(),
            rectangles: Vec::new(),
            instrument_brackets: Vec::new(),
            music_pages: Vec::new(),
            measure_list: Vec::new(),
            vertical_graphical_staff_entry_containers: Vec::new(),
            title: None,
            subtitle: None,
            composer: None,
            lyricist: None,
            copyright: None,
            cursors: Vec::new(),
            selection_start_symbol: None,
            selection_end_symbol: None,
            min_allowed_system_width: None,
            number_of_staves,
            lead_sheet: false,
            vertical_measure_lists: Vec::new(),
        }
    }

    /// `ParentMusicSheet.Rules`.
    pub fn rules(&self) -> &crate::musical_score::graphical::engraving_rules::EngravingRules {
        &self.sheet.rules
    }

    // TODO(fork E): the rest of GraphicalMusicSheet.ts.
}

#[cfg(test)]
pub(crate) mod test_support {
    use super::*;
    use crate::common::enums::{FontStyles, Fonts};

    /// Every character is half as wide as the font is high.
    pub struct HalfWidthTextMeasurer;

    impl ITextMeasurer for HalfWidthTextMeasurer {
        fn font_size(&self) -> f64 {
            20.0
        }

        fn font_size_standard(&self) -> f64 {
            20.0
        }

        fn compute_text_width_to_height_ratio(
            &self,
            text: &str,
            _font: Option<Fonts>,
            _style: Option<FontStyles>,
            _font_family: Option<&str>,
            _font_size: Option<f64>,
        ) -> f64 {
            text.chars().count() as f64 * 0.5
        }

        fn set_font_size(&mut self, font_size: f64) -> f64 {
            font_size
        }
    }

    pub fn empty_graphical_sheet() -> GraphicalMusicSheet {
        GraphicalMusicSheet::new(MusicSheet::new(), Box::new(HalfWidthTextMeasurer))
    }

    /// A graphical sheet over a sheet read from MusicXML (by M1's `OpenSheetMusicDisplay::load`).
    pub fn graphical_sheet_from_musicxml(xml: &str) -> GraphicalMusicSheet {
        use crate::open_sheet_music_display::{LoadContent, OpenSheetMusicDisplay};
        let mut osmd = OpenSheetMusicDisplay::new();
        osmd.load(LoadContent::Str(xml), "Untitled Score").expect("test MusicXML loads");
        GraphicalMusicSheet::new(osmd.sheet().expect("sheet").clone(), Box::new(HalfWidthTextMeasurer))
    }
}

// Ported by fork F for MusicSystemBuilder (the owner, fork E, may replace this).
mod fork_f_system_builder {
    use super::*;
    use crate::musical_score::ix::*;

    impl GraphicalMusicSheet {
        pub fn get_visible_staves_indices_from_source_measure(&self, visible_measures: &[GraphicalMeasureIx]) -> Vec<usize> {
            let mut visible_instruments: Vec<InstrumentIx> = Vec::new();
            for &m in visible_measures {
                let instrument = self.sheet.staff(self[m].parent_staff.unwrap()).parent_instrument;
                if !visible_instruments.contains(&instrument) {
                    visible_instruments.push(instrument);
                }
            }
            let mut result = Vec::new();
            for instrument in visible_instruments {
                let index = self.sheet.get_global_staff_index_of_first_staff(instrument);
                for j in 0..self.sheet.instrument(instrument).staves.len() {
                    result.push(index + j);
                }
            }
            result
        }

        pub fn get_graphical_measure_from_source_measure_and_index(
            &self,
            source_measure: SourceMeasureIx,
            staff_index: usize,
        ) -> Option<GraphicalMeasureIx> {
            for list in &self.measure_list {
                if list.first().copied().flatten().and_then(|m| self[m].parent_source_measure) == Some(source_measure) {
                    return list.get(staff_index).copied().flatten();
                }
            }
            None
        }
    }
}
