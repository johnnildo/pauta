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

use std::cmp::Ordering;
use std::ops::{Index, IndexMut};

use crate::common::data_objects::{Fraction, PointF2D};
use crate::common::js::{js_max, js_min};
use crate::musical_score::graphical::drawing_enums::OutlineAndFillStyleEnum;
use crate::musical_score::graphical::graphical_object::GraphicalObjectRef;
use crate::musical_score::graphical::music_sheet_calculator::MusicSheetCalculator;
use crate::musical_score::ix::{InstructionIx, InstrumentIx, SourceMeasureIx, SourceStaffEntryIx};
use crate::musical_score::voice_data::instructions::clef_instruction::ClefInstruction;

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
    /// The VexFlow objects of this layout (staves, notes, beams, ...); the `vf` parts of the
    /// graphical objects hold ids into it.
    pub vf: pauta_engrave::vf::Vf,
    /// OSMD's static `MusicSheetCalculator.stafflineNoteCalculator`.
    pub staffline_note_calculator:
        crate::musical_score::graphical::vex_flow::vexflow_staffline_note_calculator::VexflowStafflineNoteCalculator,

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
            vf: pauta_engrave::vf::Vf::new(),
            staffline_note_calculator: Default::default(),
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
}

impl GraphicalMusicSheet {
    /// `transformRelativeToAbsolutePosition` (static in OSMD).
    pub fn transform_relative_to_absolute_position(&mut self) {
        for i in 0..self.music_pages.len() {
            let page = self.music_pages[i];
            let page_absolute = self[page].set_music_page_absolute_position(i, &self.sheet.rules);
            let bb = self[page].position_and_shape;
            self.boxes.calculate_absolute_positions_recursive(bb, page_absolute.x, page_absolute.y);
        }
    }

    /// `Initialize`
    pub fn initialize(&mut self) {
        self.vertical_graphical_staff_entry_containers = Vec::new();
        self.music_pages = Vec::new();
        self.measure_list = Vec::new();
    }

    /// `reCalculate`: OSMD's `this.calculator.calculate()`.
    pub fn re_calculate(&mut self, calculator: &mut MusicSheetCalculator) {
        calculator.calculate(self);
    }

    pub fn enforce_redraw_of_music_systems(&mut self) {
        for i in 0..self.music_pages.len() {
            let page = self.music_pages[i];
            for j in 0..self[page].music_systems.len() {
                let system = self[page].music_systems[j];
                self[system].needs_to_be_redrawn = true;
            }
        }
    }

    /// `getClickedObject`: OSMD returns from inside the loop, so only the first page is searched.
    pub fn get_clicked_object(&self, position_on_music_sheet: PointF2D) -> Option<GraphicalObjectRef> {
        let page = *self.music_pages.first()?;
        self.boxes.get_clicked_object_of_type(self[page].position_and_shape, position_on_music_sheet)
    }

    /// Looks backwards from `measure_index` (only multi-rest measures leave gaps).
    pub fn find_graphical_measure(&self, measure_index: usize, staff_index: usize) -> Option<GraphicalMeasureIx> {
        (0..=measure_index)
            .rev()
            .find_map(|i| self.measure_list.get(i).and_then(|row| row.get(staff_index)).copied().flatten())
    }

    pub fn find_graphical_measure_by_measure_number(
        &self,
        measure_number: i64,
        staff_index: usize,
    ) -> Option<GraphicalMeasureIx> {
        if measure_number < 0 {
            return None;
        }
        for i in (0..=measure_number as usize).rev() {
            if let Some(row) = self.measure_list.get(i)
                && let Some(measure) = row.get(staff_index).copied().flatten()
                && self[measure].measure_number == measure_number
            {
                return Some(measure);
            }
        }
        None
    }

    /// Searches the measure list from `measure_index` on for the graphical counterpart of
    /// `source_staff_entry` in the given staff.
    pub fn find_graphical_staff_entry_from_measure_list(
        &self,
        staff_index: usize,
        measure_index: usize,
        source_staff_entry: SourceStaffEntryIx,
    ) -> Option<GraphicalStaffEntryIx> {
        for i in measure_index..self.measure_list.len() {
            let Some(graphical_measure) = self.measure_list[i].get(staff_index).copied().flatten() else {
                continue;
            };
            for &gse in &self[graphical_measure].staff_entries {
                if self[gse].source_staff_entry == Some(source_staff_entry) {
                    return Some(gse);
                }
            }
        }
        None
    }

    /// The next staff entry to the right, possibly the first of the next measure.
    pub fn find_next_graphical_staff_entry(
        &self,
        staff_index: usize,
        measure_index: usize,
        graphical_staff_entry: GraphicalStaffEntryIx,
    ) -> Option<GraphicalStaffEntryIx> {
        let graphical_measure = self[graphical_staff_entry].parent_measure;
        let entries = &self[graphical_measure].staff_entries;
        // indexOf: -1 when missing, which still passes the first test
        let index = entries.iter().position(|&e| e == graphical_staff_entry).map_or(-1, |i| i as i64);
        if index < entries.len() as i64 - 1 {
            return Some(entries[(index + 1) as usize]);
        } else if measure_index + 1 < self.measure_list.len() {
            let next_measure = self.measure_list[measure_index + 1]
                .get(staff_index)
                .copied()
                .flatten()
                .expect("GraphicalMusicSheet.findNextGraphicalStaffEntry: no next measure");
            if let Some(&first) = self[next_measure].staff_entries.first() {
                return Some(first);
            }
        }
        None
    }

    /// The first visible measure of each measure index in `start..=end`.
    pub fn get_first_visible_measures_list_from_indices(&self, start: usize, end: usize) -> Vec<GraphicalMeasureIx> {
        let mut graphical_measures = Vec::new();
        let number_of_staves = self.measure_list[0].len();
        for i in start..=end {
            for j in 0..number_of_staves {
                let measure = self.measure_list[i][j].expect("GraphicalMusicSheet: undefined measure");
                if GraphicalMeasure::is_visible(self, measure) {
                    graphical_measures.push(measure);
                    break;
                }
            }
        }
        graphical_measures
    }

    /// Groups consecutive measures with the same staff line. Always starts with one (possibly
    /// empty) group.
    pub fn order_measures_by_staff_line(&self, measures: &[GraphicalMeasureIx]) -> Vec<Vec<GraphicalMeasureIx>> {
        let mut ordered_measures: Vec<Vec<GraphicalMeasureIx>> = vec![Vec::new()];
        for i in 0..measures.len() {
            if i == 0 {
                ordered_measures.last_mut().unwrap().push(measures[0]);
            } else if self[measures[i]].parent_staff_line == self[measures[i - 1]].parent_staff_line {
                ordered_measures.last_mut().unwrap().push(measures[i]);
            } else {
                // OSMD's `orderedMeasures.indexOf(mList) === -1` never holds: the list was pushed
                // when it was created
                ordered_measures.push(vec![measures[i]]);
            }
        }
        ordered_measures
    }

    /// The clefs active at the start of the first source measure (default: treble clef).
    pub fn initialize_active_clefs(&self) -> Vec<ClefInstruction> {
        let mut active_clefs = Vec::new();
        if let Some(first) = self.sheet.get_first_source_measure() {
            let first_source_measure = self.sheet.source_measure(first);
            for i in 0..first_source_measure.complete_number_of_staves() {
                let mut clef = ClefInstruction::default();
                if let Some(Some(entry)) = first_source_measure.first_instructions_staff_entries.get(i) {
                    for &instruction in &self.sheet.source_staff_entry(*entry).instructions {
                        if let Some(c) = self.sheet.instruction(instruction).clef() {
                            clef = c.clone();
                        }
                    }
                }
                active_clefs.push(clef);
            }
        }
        active_clefs
    }

    /// The first key instruction at the start of the first source measure.
    pub fn get_main_key(&self) -> Option<InstructionIx> {
        let first = self.sheet.get_first_source_measure()?;
        let first_source_measure = self.sheet.source_measure(first);
        for i in 0..first_source_measure.complete_number_of_staves() {
            let entry = first_source_measure
                .first_instructions_staff_entries
                .get(i)
                .copied()
                .flatten()
                .expect("GraphicalMusicSheet.GetMainKey: FirstInstructionsStaffEntries[i] undefined");
            for &instruction in &self.sheet.source_staff_entry(entry).instructions {
                if self.sheet.instruction(instruction).key().is_some() {
                    return Some(instruction);
                }
            }
        }
        None
    }

    /// Finds the vertical container at `timestamp`, or creates it at its sorted position.
    pub fn get_or_create_vertical_container(
        &mut self,
        timestamp: Fraction,
    ) -> Option<VerticalGraphicalStaffEntryContainerIx> {
        let list = &self.vertical_graphical_staff_entry_containers;
        if list.is_empty() || self[*list.last().unwrap()].absolute_timestamp.lt(&timestamp) {
            let container = self.push_vertical_container(timestamp);
            self.vertical_graphical_staff_entry_containers.push(container);
            return Some(container);
        }
        for i in (0..self.vertical_graphical_staff_entry_containers.len()).rev() {
            let existing = self.vertical_graphical_staff_entry_containers[i];
            if self[existing].absolute_timestamp.lt(&timestamp) {
                let container = self.push_vertical_container(timestamp);
                self.vertical_graphical_staff_entry_containers.insert(i + 1, container);
                return Some(container);
            }
            if self[existing].absolute_timestamp.equals(&timestamp) {
                return Some(existing);
            }
        }
        None
    }

    fn push_vertical_container(&mut self, timestamp: Fraction) -> VerticalGraphicalStaffEntryContainerIx {
        self.vertical_containers.push(VerticalGraphicalStaffEntryContainer::new(self.number_of_staves, timestamp));
        VerticalGraphicalStaffEntryContainerIx::new(self.vertical_containers.len() - 1)
    }

    /// Binary search (`CollectionUtil.binarySearch`) for the container at `timestamp`.
    pub fn get_vertical_container_from_timestamp(
        &self,
        timestamp: Fraction,
        start_index: usize,
    ) -> Option<VerticalGraphicalStaffEntryContainerIx> {
        let list = &self.vertical_graphical_staff_entry_containers;
        let probe = VerticalGraphicalStaffEntryContainer::new(0, timestamp);
        let index = binary_search(list.len(), start_index, |mid| {
            VerticalGraphicalStaffEntryContainer::compare_by_timestamp(&self[list[mid]], &probe)
        });
        index.map(|i| list[i])
    }

    /// The (fractional) index of `music_timestamp` among the vertical containers, interpolated
    /// between neighbours; past the last container, its longest note decides.
    pub fn get_interpolated_index_in_vertical_containers(&self, music_timestamp: Fraction) -> f64 {
        let containers = &self.vertical_graphical_staff_entry_containers;
        if containers.len() == 1 {
            return 0.0;
        }
        let ts = |i: usize| self[containers[i]].absolute_timestamp;
        let mut left_index: usize = 0;
        let mut right_index: usize = containers.len() - 1;
        let left_ts: Fraction;
        let right_ts: Fraction;
        if music_timestamp.lte(&ts(containers.len() - 1)) {
            while right_index - left_index > 1 {
                let middle_index = (right_index + left_index) / 2;
                if ts(left_index).equals(&music_timestamp) {
                    right_index = left_index;
                    break;
                } else if ts(right_index).equals(&music_timestamp) {
                    left_index = right_index;
                    break;
                } else if ts(middle_index).equals(&music_timestamp) {
                    return middle_index as f64;
                } else if music_timestamp.lt(&ts(middle_index)) {
                    right_index = middle_index;
                } else {
                    left_index = middle_index;
                }
            }
            if left_index == right_index {
                return left_index as f64;
            }
            left_ts = ts(left_index);
            right_ts = ts(right_index);
        } else {
            left_ts = ts(containers.len() - 1);
            right_ts = Fraction::plus(self.get_longest_staff_entry_duration(containers.len() - 1), left_ts);
            right_index = containers.len();
        }
        let diff = right_ts.real_value() - left_ts.real_value();
        let diff_ts = right_ts.real_value() - music_timestamp.real_value();
        let found_index = right_index as f64 - (diff_ts / diff);
        js_min(found_index, (self.vertical_graphical_staff_entry_containers.len() as f64) - 1.0)
    }

    /// The global staff indices of all staves of the instruments the given measures belong to.
    pub fn get_visible_staves_indices_from_source_measure(
        &self,
        visible_measures: &[GraphicalMeasureIx],
    ) -> Vec<usize> {
        let mut visible_instruments: Vec<InstrumentIx> = Vec::new();
        let mut visible_staves_indices = Vec::new();
        for &graphical_measure in visible_measures {
            let staff = self[graphical_measure].parent_staff.expect("GraphicalMeasure without ParentStaff");
            let instrument = self.sheet.staff(staff).parent_instrument;
            if !visible_instruments.contains(&instrument) {
                visible_instruments.push(instrument);
            }
        }
        for &instrument in &visible_instruments {
            let index = self.sheet.get_global_staff_index_of_first_staff(instrument);
            for j in 0..self.sheet.instrument(instrument).staves.len() {
                visible_staves_indices.push(index + j);
            }
        }
        visible_staves_indices
    }

    pub fn get_graphical_measure_from_source_measure_and_index(
        &self,
        source_measure: SourceMeasureIx,
        staff_index: usize,
    ) -> Option<GraphicalMeasureIx> {
        for row in &self.measure_list {
            if let Some(Some(first)) = row.first()
                && self[*first].parent_source_measure == Some(source_measure)
            {
                return row.get(staff_index).copied().flatten();
            }
        }
        None
    }

    /// The last measure of the staff (the last drawn one if `last_rendered`), skipping
    /// undefined entries backwards.
    pub fn get_last_graphical_measure_from_index(
        &self,
        staff_index: usize,
        last_rendered: bool,
    ) -> Option<GraphicalMeasureIx> {
        let mut measure_index = self.measure_list.len() as f64 - 1.0;
        if last_rendered {
            measure_index = js_min(measure_index, self.sheet.rules.max_measure_to_draw_index);
        }
        let at = |i: f64| {
            assert!(i >= 0.0, "GraphicalMusicSheet.getLastGraphicalMeasureFromIndex: no measure");
            self.measure_list[i as usize].get(staff_index).copied().flatten()
        };
        let mut measure = at(measure_index);
        while measure.is_none() && measure_index >= 0.0 {
            measure_index -= 1.0;
            measure = at(measure_index);
        }
        at(measure_index)
    }

    /// `getMeasureIndex(graphicalMeasure, measureIndex, inListIndex)`: the two out parameters are
    /// lost in TS (numbers are passed by value), so only the found flag is returned.
    pub fn get_measure_index(&self, graphical_measure: GraphicalMeasureIx) -> bool {
        self.measure_list.iter().any(|row| row.contains(&Some(graphical_measure)))
    }

    /// Searches growing square regions around `click_position` until objects of the class are
    /// found, then returns the one whose position is closest.
    pub fn get_nearest_graphical_object(
        &self,
        click_position: PointF2D,
        is_of_class: &dyn Fn(GraphicalObjectRef) -> bool,
        mut start_search_area: f64,
        max_search_area: f64,
        search_area_increment: f64,
        should_be_included_test: Option<&dyn Fn(GraphicalObjectRef) -> bool>,
    ) -> Option<GraphicalObjectRef> {
        let mut found_entries: Vec<GraphicalObjectRef> = Vec::new();
        while found_entries.is_empty() && start_search_area <= max_search_area {
            let mut region = BoundingBox::new(None, false);
            region.set_border_left(click_position.x - start_search_area);
            region.set_border_top(click_position.y - start_search_area);
            region.set_border_right(click_position.x + start_search_area);
            region.set_border_bottom(click_position.y + start_search_area);
            region.set_absolute_position(PointF2D::new(click_position.x, click_position.y));
            // region.calculateAbsolutePosition(): without parent the absolute position becomes the
            // relative one, (0, 0)
            let rel = region.relative_position();
            region.set_absolute_x(rel.x);
            region.set_absolute_y(rel.y);
            for &page in &self.music_pages {
                let entries =
                    self.boxes.get_objects_in_region(self[page].position_and_shape, &region, false, is_of_class);
                for entry in entries {
                    if should_be_included_test.is_none_or(|test| test(entry)) {
                        found_entries.push(entry);
                    }
                }
            }
            start_search_area += search_area_increment;
        }
        self.closest(&found_entries, click_position, |_| true)
    }

    /// The first object closer than all before it (ties keep the earlier one); `consider` may skip
    /// candidates once a first one is chosen.
    fn closest(
        &self,
        found: &[GraphicalObjectRef],
        click_position: PointF2D,
        consider: impl Fn(GraphicalObjectRef) -> bool,
    ) -> Option<GraphicalObjectRef> {
        let mut closest: Option<GraphicalObjectRef> = None;
        for &object in found {
            match closest {
                None => closest = Some(object),
                Some(c) => {
                    if !consider(object) {
                        continue;
                    }
                    let delta_new = calculate_distance(self.object_absolute_position(object), click_position);
                    let delta_old = calculate_distance(self.object_absolute_position(c), click_position);
                    if delta_new < delta_old {
                        closest = Some(object);
                    }
                }
            }
        }
        closest
    }

    /// `object.PositionAndShape.AbsolutePosition` of a box's data object.
    pub fn object_absolute_position(&self, object: GraphicalObjectRef) -> PointF2D {
        self.boxes[self.object_position_and_shape(object)].absolute_position()
    }

    /// `object.PositionAndShape` of a box's data object.
    pub fn object_position_and_shape(&self, object: GraphicalObjectRef) -> BoundingBoxIx {
        match object {
            GraphicalObjectRef::Page(ix) => self[ix].position_and_shape,
            GraphicalObjectRef::MusicSystem(ix) => self[ix].position_and_shape,
            GraphicalObjectRef::StaffLine(ix) => self[ix].position_and_shape,
            GraphicalObjectRef::Measure(ix) => self[ix].position_and_shape,
            GraphicalObjectRef::StaffEntry(ix) => self[ix].position_and_shape,
            GraphicalObjectRef::VoiceEntry(ix) => self[ix].position_and_shape,
            GraphicalObjectRef::Note(ix) => self[ix].position_and_shape,
            GraphicalObjectRef::Label(ix) => self[ix].position_and_shape,
            GraphicalObjectRef::Expression(ix) => self[ix].position_and_shape,
            GraphicalObjectRef::ChordSymbolContainer(ix) => self[ix].position_and_shape,
            GraphicalObjectRef::OctaveShift(ix) => self[ix].position_and_shape,
            GraphicalObjectRef::Pedal(ix) => self[ix].position_and_shape,
            GraphicalObjectRef::Rectangle(ix) => self[ix].position_and_shape,
            GraphicalObjectRef::SystemLine(ix) => self[ix].position_and_shape,
            GraphicalObjectRef::InstrumentBracket(ix) => self[ix].position_and_shape,
            GraphicalObjectRef::SelectionStartSymbol => {
                self.selection_start_symbol.as_ref().expect("no selection start symbol").position_and_shape
            }
            GraphicalObjectRef::SelectionEndSymbol => {
                self.selection_end_symbol.as_ref().expect("no selection end symbol").position_and_shape
            }
            GraphicalObjectRef::StaffLineActivitySymbol(_) => {
                panic!("StaffLineActivitySymbol boxes are not reachable from the sheet")
            }
        }
    }

    /// The nearest voice entry whose staff entry has a timestamp.
    pub fn get_nearest_voice_entry(&self, click_position: PointF2D) -> Option<GraphicalVoiceEntryIx> {
        let found = self.get_nearest_graphical_object(
            click_position,
            &|o| matches!(o, GraphicalObjectRef::VoiceEntry(_)),
            5.0,
            20.0,
            5.0,
            Some(&|o| match o {
                GraphicalObjectRef::VoiceEntry(ve) => {
                    self[ve].parent_staff_entry.is_some_and(|se| self[se].rel_in_measure_timestamp.is_some())
                }
                _ => false,
            }),
        );
        match found {
            Some(GraphicalObjectRef::VoiceEntry(ve)) => Some(ve),
            _ => None,
        }
    }

    /// The note of the nearest voice entry closest to the click (Manhattan distance);
    /// `max_click_dist` is unused, as in OSMD.
    pub fn get_nearest_note(&self, click_position: PointF2D, _max_click_dist: PointF2D) -> Option<GraphicalNoteIx> {
        let nearest_voice_entry = self.get_nearest_voice_entry(click_position)?;
        let mut closest_note = None;
        let mut closest_dist = JS_MAX_SAFE_INTEGER;
        for &note in &self[nearest_voice_entry].notes {
            let pos = self.boxes[self[note].position_and_shape].absolute_position();
            let dist_x = (pos.x - click_position.x).abs();
            let dist_y = (pos.y - click_position.y).abs();
            if dist_x + dist_y < closest_dist {
                closest_note = Some(note);
                closest_dist = dist_x + dist_y;
            }
        }
        closest_note
    }

    /// SVG pixels to OSMD units (`unitInPixels` = 10).
    pub fn svg_to_osmd(&self, point: PointF2D) -> PointF2D {
        let mut pt = PointF2D::new(point.x, point.y);
        pt.x /= 10.0;
        pt.y /= 10.0;
        pt
    }

    /// `GetClickableLabel`: the single object (of any class: the TS cast filters nothing) lying
    /// inside the 8x8 region around the click, on the first page with exactly one.
    pub fn get_clickable_label(&self, click_position: PointF2D) -> Option<GraphicalObjectRef> {
        let initial_search_area_x = 4.0;
        let initial_search_area_y = 4.0;
        let mut region = BoundingBox::new(None, false);
        region.set_border_left(click_position.x - initial_search_area_x);
        region.set_border_top(click_position.y - initial_search_area_y);
        region.set_border_right(click_position.x + initial_search_area_x);
        region.set_border_bottom(click_position.y + initial_search_area_y);
        region.set_absolute_position(PointF2D::new(0.0, 0.0));
        for &page in &self.music_pages {
            let entries = self.boxes.get_objects_in_region(self[page].position_and_shape, &region, true, &|_| true);
            if entries.len() == 1 {
                return Some(entries[0]);
            }
        }
        None
    }

    /// The nearest staff entry within 10 units; after the first candidate, entries without
    /// `relInMeasureTimestamp` are skipped.
    pub fn get_nearest_staff_entry(&self, click_position: PointF2D) -> Option<GraphicalStaffEntryIx> {
        let region = search_region(click_position, 10.0);
        let mut found_entries = Vec::new();
        for &page in &self.music_pages {
            found_entries.extend(self.boxes.get_objects_in_region(
                self[page].position_and_shape,
                &region,
                false,
                &|o| matches!(o, GraphicalObjectRef::StaffEntry(_)),
            ));
        }
        let closest = self.closest(&found_entries, click_position, |o| match o {
            GraphicalObjectRef::StaffEntry(se) => self[se].rel_in_measure_timestamp.is_some(),
            _ => true,
        });
        match closest {
            Some(GraphicalObjectRef::StaffEntry(se)) => Some(se),
            _ => None,
        }
    }

    /// `GetNearestObject<T>(clickPosition, className)` within 10 units.
    pub fn get_nearest_object(
        &self,
        click_position: PointF2D,
        is_of_class: &dyn Fn(GraphicalObjectRef) -> bool,
    ) -> Option<GraphicalObjectRef> {
        let region = search_region(click_position, 10.0);
        let mut found_entries = Vec::new();
        for &page in &self.music_pages {
            found_entries.extend(self.boxes.get_objects_in_region(
                self[page].position_and_shape,
                &region,
                false,
                is_of_class,
            ));
        }
        self.closest(&found_entries, click_position, |_| true)
    }

    pub fn get_possible_comment_anchor(&self, click_position: PointF2D) -> Option<SourceStaffEntryIx> {
        let entry = self.get_nearest_staff_entry(click_position)?;
        self[entry].source_staff_entry
    }

    /// `getClickedObjectOfType<T>`: the first data object on any page whose box holds the point
    /// (the TS cast filters nothing).
    pub fn get_clicked_object_of_type(&self, position_on_music_sheet: PointF2D) -> Option<GraphicalObjectRef> {
        self.music_pages.iter().find_map(|&page| {
            self.boxes.get_clicked_object_of_type(self[page].position_and_shape, position_on_music_sheet)
        })
    }

    /// DIVERGENCE: OSMD calls `getAbsoluteTimestamp()` on whatever object was clicked, which
    /// throws for anything but a staff entry (in practice always: the page box comes first);
    /// here that case returns `None`.
    pub fn try_get_timestamp_from_position(&self, position_on_music_sheet: PointF2D) -> Option<Fraction> {
        match self.get_clicked_object_of_type(position_on_music_sheet)? {
            GraphicalObjectRef::StaffEntry(se) => Some(GraphicalStaffEntry::get_absolute_timestamp(self, se)),
            _ => None,
        }
    }

    pub fn try_get_clickable_label(&self, position_on_music_sheet: PointF2D) -> Option<GraphicalObjectRef> {
        self.get_clickable_label(position_on_music_sheet)
    }

    pub fn try_get_time_stamp_from_position(&self, position_on_music_sheet: PointF2D) -> Option<Fraction> {
        let entry = self.get_nearest_staff_entry(position_on_music_sheet)?;
        Some(GraphicalStaffEntry::get_absolute_timestamp(self, entry))
    }

    /// The leftmost visible staff entry of the container at `index`. OSMD's try/catch ends the
    /// search at an entry without source staff entry (and at a missing container).
    pub fn get_staff_entry(&self, index: usize) -> Option<GraphicalStaffEntryIx> {
        let container = *self.vertical_graphical_staff_entry_containers.get(index)?;
        let mut staff_entry: Option<GraphicalStaffEntryIx> = None;
        for &entry in &self[container].staff_entries {
            let Some(entry) = entry else {
                continue;
            };
            let Some(sse) = self[entry].source_staff_entry else {
                break; // TypeError, caught
            };
            if !self.source_staff_entry_staff_is_visible(sse) {
                continue;
            }
            match staff_entry {
                None => staff_entry = Some(entry),
                Some(se) => {
                    if self.boxes[self[se].position_and_shape].relative_position().x
                        > self.boxes[self[entry].position_and_shape].relative_position().x
                    {
                        staff_entry = Some(entry);
                    }
                }
            }
        }
        staff_entry
    }

    fn source_staff_entry_staff_is_visible(&self, sse: SourceStaffEntryIx) -> bool {
        let staff = self.sheet.source_staff_entry(sse).parent_staff.expect("SourceStaffEntry without ParentStaff");
        self.sheet.staff(staff).is_visible(&self.sheet)
    }

    fn container_has_visible_entry(&self, i: usize) -> bool {
        let container = self.vertical_graphical_staff_entry_containers[i];
        self[container].staff_entries.iter().flatten().any(|&entry| {
            let sse = self[entry].source_staff_entry.expect("GraphicalStaffEntry without sourceStaffEntry");
            self.source_staff_entry_staff_is_visible(sse)
        })
    }

    /// The closest earlier container with a visible staff entry, or -1.
    pub fn get_previous_visible_container_index(&self, index: usize) -> i64 {
        (0..index).rev().find(|&i| self.container_has_visible_entry(i)).map_or(-1, |i| i as i64)
    }

    /// The closest later container with a visible staff entry, or -1.
    pub fn get_next_visible_container_index(&self, index: usize) -> i64 {
        (index + 1..self.vertical_graphical_staff_entry_containers.len())
            .find(|&i| self.container_has_visible_entry(i))
            .map_or(-1, |i| i as i64)
    }

    pub fn find_closest_left_staff_entry(
        &self,
        fractional_index: f64,
        search_only_visible_entries: bool,
    ) -> Option<GraphicalStaffEntryIx> {
        let mut left_index = fractional_index.floor();
        left_index = js_min(self.vertical_graphical_staff_entry_containers.len() as f64 - 1.0, left_index);
        let mut i = left_index;
        while i >= 0.0 {
            if let Some(found_entry) = self.get_staff_entry(i as usize) {
                if !search_only_visible_entries {
                    return Some(found_entry);
                }
                let sse = self[found_entry].source_staff_entry.expect("GraphicalStaffEntry without sourceStaffEntry");
                if self.source_staff_entry_staff_is_visible(sse) {
                    return Some(found_entry);
                }
            }
            i -= 1.0;
        }
        None
    }

    pub fn find_closest_right_staff_entry(
        &self,
        fractional_index: f64,
        return_only_visible_entries: bool,
    ) -> Option<GraphicalStaffEntryIx> {
        let right_index = js_max(0.0, fractional_index.ceil());
        let mut i = right_index;
        while i < self.vertical_graphical_staff_entry_containers.len() as f64 {
            if let Some(found_entry) = self.get_staff_entry(i as usize) {
                if !return_only_visible_entries {
                    return Some(found_entry);
                }
                let sse = self[found_entry].source_staff_entry.expect("GraphicalStaffEntry without sourceStaffEntry");
                if self.source_staff_entry_staff_is_visible(sse) {
                    return Some(found_entry);
                }
            }
            i += 1.0;
        }
        None
    }

    /// The cursor line (width 3) at `music_timestamp`, over the whole system.
    pub fn calculate_cursor_line_at_timestamp(
        &self,
        music_timestamp: Fraction,
        style_enum: OutlineAndFillStyleEnum,
    ) -> Option<GraphicalLine> {
        let (x_pos, corresponding_music_system) = self.calculate_x_position_from_timestamp(music_timestamp);
        let system = corresponding_music_system?;
        let last_staff_line = *self[system].staff_lines.last()?;
        let y_coordinate = self.boxes[self[system].position_and_shape].absolute_position().y;
        let height = self.boxes[self[last_staff_line].position_and_shape].relative_position().y + 4.0;
        Some(GraphicalLine::new(
            PointF2D::new(x_pos, y_coordinate),
            PointF2D::new(x_pos, y_coordinate + height),
            3.0,
            style_enum,
            None,
        ))
    }

    /// The x position of `time_stamp`, interpolated between the staff entries around it (or the
    /// system borders), and the system it lies in.
    pub fn calculate_x_position_from_timestamp(&self, time_stamp: Fraction) -> (f64, Option<MusicSystemIx>) {
        let fractional_index = self.get_interpolated_index_in_vertical_containers(time_stamp);
        let previous_staff_entry = self.find_closest_left_staff_entry(fractional_index, true);
        let next_staff_entry = self.find_closest_right_staff_entry(fractional_index, true);
        let current_time_stamp = time_stamp.real_value();
        if previous_staff_entry.is_none() && next_staff_entry.is_none() {
            return (0.0, None);
        }
        let system_of = |se: GraphicalStaffEntryIx| -> Option<MusicSystemIx> {
            self[self[se].parent_measure].parent_staff_line.map(|sl| self[sl].parent_music_system)
        };
        let abs_x = |se: GraphicalStaffEntryIx| self.boxes[self[se].position_and_shape].absolute_position().x;
        let abs_ts = |se: GraphicalStaffEntryIx| GraphicalStaffEntry::get_absolute_timestamp(self, se).real_value();
        let previous_staff_entry_music_system = system_of(previous_staff_entry.or(next_staff_entry).unwrap());
        let next_staff_entry_music_system = system_of(next_staff_entry.or(previous_staff_entry).unwrap());
        if previous_staff_entry_music_system == next_staff_entry_music_system {
            let current_music_system = previous_staff_entry_music_system;
            let mut fraction: f64;
            let previous_staff_entry_position_x: f64;
            let next_staff_entry_position_x: f64;
            match (previous_staff_entry, next_staff_entry) {
                (None, Some(next)) => {
                    previous_staff_entry_position_x = abs_x(next);
                    next_staff_entry_position_x = previous_staff_entry_position_x;
                    fraction = 0.0;
                }
                (Some(previous), None) => {
                    previous_staff_entry_position_x = abs_x(previous);
                    next_staff_entry_position_x = MusicSystem::get_right_border_absolute_x_position(
                        self,
                        current_music_system.expect("staff entry without music system"),
                    );
                    let sm = self[self[previous].parent_measure].parent_source_measure.expect("no parentSourceMeasure");
                    let sm = self.sheet.source_measure(sm);
                    fraction = (current_time_stamp - abs_ts(previous))
                        / (Fraction::plus(sm.absolute_timestamp, sm.duration).real_value() - abs_ts(previous));
                }
                (Some(previous), Some(next)) => {
                    previous_staff_entry_position_x = abs_x(previous);
                    next_staff_entry_position_x = abs_x(next);
                    if previous == next {
                        fraction = 0.0;
                    } else {
                        fraction = (current_time_stamp - abs_ts(previous)) / (abs_ts(next) - abs_ts(previous));
                    }
                }
                (None, None) => unreachable!(),
            }
            fraction = js_min(1.0, js_max(0.0, fraction));
            let interpolated_x_position = previous_staff_entry_position_x
                + fraction * (next_staff_entry_position_x - previous_staff_entry_position_x);
            (interpolated_x_position, current_music_system)
        } else {
            let next = next_staff_entry.expect("GraphicalMusicSheet.calculateXPositionFromTimestamp: nextStaffEntry");
            let next_sm = self[self[next].parent_measure].parent_source_measure.expect("no parentSourceMeasure");
            let next_system_left_border_time_stamp = self.sheet.source_measure(next_sm).absolute_timestamp.real_value();
            // `previousStaffEntryMusicSystem.StaffLines[0]`: fix for a draw range whose previous
            // system was not rendered
            if current_time_stamp < next_system_left_border_time_stamp
                && !self[previous_staff_entry_music_system.expect("previous staff entry without music system")]
                    .staff_lines
                    .is_empty()
            {
                let previous_system = previous_staff_entry_music_system.unwrap();
                let current_music_system = Some(previous_system);
                let previous = previous_staff_entry.expect("previousStaffEntry");
                let previous_staff_entry_position_x = abs_x(previous);
                let previous_system_right_border_x =
                    MusicSystem::get_right_border_absolute_x_position(self, previous_system);
                let mut fraction =
                    (current_time_stamp - abs_ts(previous)) / (next_system_left_border_time_stamp - abs_ts(previous));
                fraction = js_min(1.0, js_max(0.0, fraction));
                let interpolated_x_position = previous_staff_entry_position_x
                    + fraction * (previous_system_right_border_x - previous_staff_entry_position_x);
                (interpolated_x_position, current_music_system)
            } else {
                let current_music_system = next_staff_entry_music_system;
                let next_staff_entry_position_x = abs_x(next);
                let next_system_left_border_x = MusicSystem::get_left_border_absolute_x_position(
                    self,
                    current_music_system.expect("next staff entry without music system"),
                );
                let mut fraction = (current_time_stamp - next_system_left_border_time_stamp)
                    / (abs_ts(next) - next_system_left_border_time_stamp);
                fraction = js_min(1.0, js_max(0.0, fraction));
                let interpolated_x_position =
                    next_system_left_border_x + fraction * (next_staff_entry_position_x - next_system_left_border_x);
                (interpolated_x_position, current_music_system)
            }
        }
    }

    pub fn get_number_of_visible_instruments(&self) -> usize {
        (0..self.sheet.instruments.len()).filter(|&i| self.sheet.instruments[i].is_visible(&self.sheet)).count()
    }

    pub fn get_number_of_followed_instruments(&self) -> usize {
        (0..self.sheet.instruments.len()).filter(|&i| self.sheet.instruments[i].following(&self.sheet)).count()
    }

    /// The graphical staff entry of `source_staff_entry`, through its source measure's
    /// `VerticalMeasureList`.
    pub fn get_graphical_from_source_staff_entry(
        &self,
        source_staff_entry: SourceStaffEntryIx,
    ) -> Option<GraphicalStaffEntryIx> {
        let sse = self.sheet.source_staff_entry(source_staff_entry);
        let container = sse.vertical_container_parent.expect("SourceStaffEntry without VerticalContainerParent");
        let parent_measure = self.sheet.vertical_container(container).parent_measure;
        let vertical_measure_list = self.vertical_measure_lists.get(parent_measure.ix())?;
        let staff = sse.parent_staff.expect("SourceStaffEntry without ParentStaff");
        let id = self.sheet.staff(staff).id_in_music_sheet.expect("Staff without idInMusicSheet");
        let graphical_measure = vertical_measure_list.get(id).copied().flatten()?;
        let timestamp = sse.timestamp(&self.sheet).expect("SourceStaffEntry without Timestamp");
        GraphicalMeasure::find_graphical_staff_entry_from_timestamp(self, graphical_measure, &timestamp)
    }

    /// The longest note length in the container at `index`.
    fn get_longest_staff_entry_duration(&self, index: usize) -> Fraction {
        let mut max_length = Fraction::of(0.0, 1.0);
        let container = self.vertical_graphical_staff_entry_containers[index];
        for &graphical_staff_entry in self[container].staff_entries.iter().flatten() {
            let max_length_in_staff_entry =
                GraphicalStaffEntry::find_staff_entry_max_note_length(self, graphical_staff_entry);
            if max_length.lt(&max_length_in_staff_entry) {
                max_length = max_length_in_staff_entry;
            }
        }
        max_length
    }
}

/// `Number.MAX_SAFE_INTEGER`.
const JS_MAX_SAFE_INTEGER: f64 = 9007199254740991.0;

/// `CalculateDistance`: the squared distance.
fn calculate_distance(pt1: PointF2D, pt2: PointF2D) -> f64 {
    let delta_x = pt1.x - pt2.x;
    let delta_y = pt1.y - pt2.y;
    (delta_x * delta_x) + (delta_y * delta_y)
}

/// A detached box spanning `area` around the point, at absolute (0, 0).
fn search_region(click_position: PointF2D, area: f64) -> BoundingBox {
    let mut region = BoundingBox::new(None, false);
    region.set_border_left(click_position.x - area);
    region.set_border_top(click_position.y - area);
    region.set_border_right(click_position.x + area);
    region.set_border_bottom(click_position.y + area);
    region.set_absolute_position(PointF2D::new(0.0, 0.0));
    region
}

/// `CollectionUtil.binarySearch` over `0..len` from `start_index`; `cmp(mid)` compares the
/// element at `mid` with the one searched for. OSMD returns `-mid` when nothing matches, and
/// `-0 >= 0`: a miss whose last probe was index 0 reads as a hit at 0. That is reproduced.
pub fn binary_search(len: usize, start_index: usize, cmp: impl Fn(usize) -> Ordering) -> Option<usize> {
    let mut start_index = start_index as i64;
    let mut end_index = len as i64 - 1;
    let mut mid: i64 = 1;
    let mut last_mid_checked: i64 = -1;
    while start_index <= end_index {
        mid = (start_index + end_index).div_euclid(2);
        if mid == last_mid_checked {
            break;
        }
        let c = cmp(mid as usize);
        if c == Ordering::Equal {
            return Some(mid as usize);
        }
        if c == Ordering::Less {
            start_index = mid + 1;
        }
        if c == Ordering::Greater {
            end_index = mid;
        }
        last_mid_checked = mid;
    }
    // `-mid >= 0` only for mid 0
    (mid == 0).then_some(0)
}

/// `SystemImageProperties` (unused by OSMD's render path).
#[derive(Clone, Debug)]
pub struct SystemImageProperties {
    pub position_in_pixels: PointF2D,
    pub system_image_id: f64,
    pub system: MusicSystemIx,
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
        // the reader only: OSMD's load() would also run the calculator's initialize on the sheet
        use crate::common::file_io::IXmlElement;
        use crate::musical_score::score_io::music_sheet_reader::MusicSheetReader;
        use crate::musical_score::score_io::music_symbol_modules::tempos_calculator::TemposCalculator;
        let root = IXmlElement::parse_document(xml.trim()).expect("test MusicXML parses");
        let mut reader = MusicSheetReader::new(
            vec![Box::new(TemposCalculator)],
            crate::musical_score::graphical::EngravingRules::default(),
        );
        let sheet = reader.create_music_sheet(&root, "Untitled Score").expect("test MusicXML loads");
        GraphicalMusicSheet::new(sheet, Box::new(HalfWidthTextMeasurer))
    }

    /// A sheet with one instrument and its staff (`StaffIx(0)`, which `StaffLine::create`
    /// reads) and nothing else.
    pub fn graphical_sheet_with_one_staff() -> GraphicalMusicSheet {
        GraphicalMusicSheet::new(sheet_with_one_staff(), Box::new(HalfWidthTextMeasurer))
    }

    fn sheet_with_one_staff() -> MusicSheet {
        use crate::musical_score::instrument::Instrument;
        use crate::musical_score::voice_data::Staff;
        let mut sheet = MusicSheet::new();
        let instrument = sheet.push_instrument(Instrument::new(0, "P1", None));
        let staff = sheet.push_staff(Staff::new(instrument, 1));
        sheet.instrument_mut(instrument).staves.push(staff);
        sheet.staves.push(staff);
        sheet
    }

    /// A sheet with one instrument and one staff: page 0 > system 0 at (5, 10) > staff line at
    /// (0, 2) with two measures at x 0 and 5; absolute positions calculated.
    pub struct HandBuilt {
        pub g: GraphicalMusicSheet,
        pub page: GraphicalMusicPageIx,
        pub system: MusicSystemIx,
        pub staff_line: StaffLineIx,
        pub measures: [GraphicalMeasureIx; 2],
    }

    pub fn hand_built_sheet() -> HandBuilt {
        use crate::common::data_objects::PointF2D;
        use crate::musical_score::graphical::graphical_measure::MeasureKind;
        use crate::musical_score::graphical::graphical_music_page::GraphicalMusicPage;
        let mut g = graphical_sheet_with_one_staff();
        let staff = g.sheet.staves[0];
        let page = GraphicalMusicPage::create(&mut g);
        g.music_pages.push(page);
        let system = MusicSystem::create(&mut g, 0);
        g[system].parent = Some(page);
        g[page].music_systems.push(system);
        let (page_bb, system_bb) = (g[page].position_and_shape, g[system].position_and_shape);
        g.boxes.set_parent(system_bb, page_bb);
        g.boxes[system_bb].set_relative_position(PointF2D::new(5.0, 10.0));
        g.boxes[system_bb].set_border_right(100.0);
        g.boxes[system_bb].set_border_bottom(10.0);
        let staff_line = StaffLine::create(&mut g, system, staff);
        g[system].staff_lines.push(staff_line);
        let sl_bb = g[staff_line].position_and_shape;
        g.boxes[sl_bb].set_relative_position(PointF2D::new(0.0, 2.0));
        g.boxes[sl_bb].set_border_right(10.0);
        let mut measures = Vec::new();
        for i in 0..2 {
            let m = GraphicalMeasure::create(&mut g, MeasureKind::Normal, Some(staff), None, Some(staff_line));
            let m_bb = g[m].position_and_shape;
            g.boxes[m_bb].set_relative_position(PointF2D::new(5.0 * i as f64, 0.0));
            g.boxes[m_bb].set_border_right(5.0);
            g[staff_line].measures.push(m);
            measures.push(m);
        }
        g.transform_relative_to_absolute_position();
        HandBuilt { g, page, system, staff_line, measures: [measures[0], measures[1]] }
    }
}

#[cfg(test)]
mod tests {
    use super::test_support::*;
    use super::*;

    fn ts(n: f64, d: f64) -> Fraction {
        Fraction::of(n, d)
    }

    #[test]
    fn vertical_containers_stay_sorted_and_are_found() {
        let mut g = empty_graphical_sheet();
        let b = g.get_or_create_vertical_container(ts(0.0, 1.0)).unwrap();
        let c = g.get_or_create_vertical_container(ts(1.0, 2.0)).unwrap();
        let a = g.get_or_create_vertical_container(ts(1.0, 4.0)).unwrap();
        assert_eq!(g.get_or_create_vertical_container(ts(2.0, 8.0)), Some(a));
        // nothing is ever inserted before the first container
        assert_eq!(g.get_or_create_vertical_container(ts(-1.0, 8.0)), None);
        assert_eq!(g.vertical_graphical_staff_entry_containers, vec![b, a, c]);
        assert_eq!(g.get_vertical_container_from_timestamp(ts(1.0, 2.0), 0), Some(c));
        assert_eq!(g.get_vertical_container_from_timestamp(ts(3.0, 4.0), 0), None);
        // a miss whose last probe is index 0 returns -0, which OSMD reads as a hit at 0
        assert_eq!(g.get_vertical_container_from_timestamp(ts(-1.0, 4.0), 0), Some(b));
        assert_eq!(binary_search(0, 0, |_| Ordering::Equal), None);
    }

    #[test]
    fn interpolated_index_between_containers() {
        let mut g = empty_graphical_sheet();
        for t in [ts(0.0, 1.0), ts(1.0, 4.0), ts(1.0, 2.0)] {
            g.get_or_create_vertical_container(t);
        }
        assert_eq!(g.get_interpolated_index_in_vertical_containers(ts(1.0, 8.0)), 0.5);
        assert_eq!(g.get_interpolated_index_in_vertical_containers(ts(1.0, 4.0)), 1.0);
        assert_eq!(g.get_interpolated_index_in_vertical_containers(ts(3.0, 8.0)), 1.5);
        assert_eq!(g.get_interpolated_index_in_vertical_containers(ts(1.0, 2.0)), 2.0);
    }

    #[test]
    fn measure_lookups() {
        let mut hb = hand_built_sheet();
        let [m1, m2] = hb.measures;
        let g = &mut hb.g;
        g.measure_list = vec![vec![Some(m1)], vec![None], vec![Some(m2)]];
        assert_eq!(g.find_graphical_measure(1, 0), Some(m1));
        assert_eq!(g.find_graphical_measure(5, 0), Some(m2));
        assert_eq!(g.find_graphical_measure(0, 3), None);
        assert!(g.get_measure_index(m2));
        assert_eq!(g.get_last_graphical_measure_from_index(0, true), Some(m2));
        g.measure_list.pop();
        assert_eq!(g.get_last_graphical_measure_from_index(0, true), Some(m1));
        // a second staff line splits the order
        let staff = g[m1].parent_staff.unwrap();
        let other = StaffLine::create(g, hb.system, staff);
        g[m2].parent_staff_line = Some(other);
        assert_eq!(g.order_measures_by_staff_line(&[m1, m1, m2]), vec![vec![m1, m1], vec![m2]]);
        assert_eq!(g.order_measures_by_staff_line(&[]), vec![Vec::<GraphicalMeasureIx>::new()]);
    }

    #[test]
    fn nearest_staff_entry_skips_entries_without_timestamp_after_the_first() {
        let mut hb = hand_built_sheet();
        let g = &mut hb.g;
        let [m1, m2] = hb.measures;
        let far = GraphicalStaffEntry::create(g, m1, None, None);
        let near = GraphicalStaffEntry::create(g, m2, None, None);
        let (far_bb, near_bb) = (g[far].position_and_shape, g[near].position_and_shape);
        g.boxes[far_bb].set_relative_position(PointF2D::new(1.0, 0.0));
        g.boxes[near_bb].set_relative_position(PointF2D::new(1.0, 0.0));
        g.transform_relative_to_absolute_position();
        // far at (6, 12), near at (11, 12)
        let click = PointF2D::new(11.0, 12.0);
        assert_eq!(g.get_nearest_staff_entry(click), Some(far));
        g[near].rel_in_measure_timestamp = Some(ts(0.0, 1.0));
        assert_eq!(g.get_nearest_staff_entry(click), Some(near));
        assert_eq!(
            g.get_nearest_object(click, &|o| matches!(o, GraphicalObjectRef::Measure(_))),
            Some(GraphicalObjectRef::Measure(m2))
        );
        // the page box has no size here; the system box is the first to hold the point
        assert_eq!(g.get_clicked_object_of_type(click), Some(GraphicalObjectRef::MusicSystem(hb.system)));
        assert!(g.try_get_timestamp_from_position(click).is_none());
    }
}
