//! Port of `src/MusicalScore/Graphical/GraphicalMeasure.ts` (OSMD 1.9.7) together with the
//! non-VexFlow fields of `VexFlow/VexFlowMeasure.ts`, `VexFlowMultiRestMeasure.ts` and
//! `VexFlowTabMeasure.ts` (one concrete type; the subclass is [`MeasureKind`]).
//!
//! The abstract methods (`resetLayout`, `addClefAtBegin`, ...) are `PHASE B` hooks;
//! `getLineWidth` is `VexFlowMeasure`'s, which needs no VexFlow object.

use crate::common::data_objects::{Fraction, PointF2D};
use crate::musical_score::graphical::graphical_music_sheet::GraphicalMusicSheet;
use crate::musical_score::graphical::graphical_object::GraphicalObjectRef;
use crate::musical_score::graphical::graphical_staff_entry::GraphicalStaffEntry;
use crate::musical_score::graphical::ix::*;
use crate::musical_score::graphical::system_lines_enum::SystemLinesEnum;
use crate::musical_score::ix::{SourceMeasureIx, StaffIx, VoiceIx};
use crate::musical_score::voice_data::instructions::clef_instruction::ClefInstruction;
use crate::musical_score::voice_data::instructions::key_instruction::KeyInstruction;
use crate::musical_score::voice_data::instructions::rhythm_instruction::RhythmInstruction;

/// VexFlow's `unitInPixels` (`VexFlowMusicSheetDrawer.ts`).
const UNIT_IN_PIXELS: f64 = 10.0;

/// Which `VexFlowMeasure` subclass.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MeasureKind {
    Normal,
    MultiRest,
    Tab,
}

#[derive(Clone, Debug)]
pub struct GraphicalMeasure {
    pub position_and_shape: BoundingBoxIx,
    pub kind: MeasureKind,
    pub first_instruction_staff_entry: Option<GraphicalStaffEntryIx>,
    pub last_instruction_staff_entry: Option<GraphicalStaffEntryIx>,
    pub parent_source_measure: Option<SourceMeasureIx>,
    pub staff_entries: Vec<GraphicalStaffEntryIx>,
    /// The clef the measure starts with.
    pub initially_active_clef: Option<ClefInstruction>,
    /// Width of the begin instructions (clef, key, rhythm); set by `resetLayout`.
    pub begin_instructions_width: f64,
    pub minimum_staff_entries_width: f64,
    /// Factor by which the staff entries are scaled to fill the system width.
    pub staff_entries_scale_factor: f64,
    pub end_instructions_width: f64,
    pub has_error: bool,
    pub has_only_rests: bool,
    pub parent_staff: Option<StaffIx>,
    pub parent_music_system: Option<MusicSystemIx>,
    /// -1 when there is no source measure (extra measures).
    pub measure_number: i64,
    pub parent_staff_line: Option<StaffLineIx>,
    pub is_extra_graphical_measure: bool,
    pub extra_graphical_measure_previous_measure: Option<GraphicalMeasureIx>,
    pub show_time_signature: bool,
    pub show_key_signature: bool,
    pub is_tab_measure: bool,
    // VexFlowMeasure
    /// Octave offset of the active clef.
    pub octave_offset: f64,
    pub has_metronome_mark: bool,
    pub vf: VexFlowMeasurePart,
}

/// VexFlow part: filled in phase B. `VexFlowMeasure`: `stave: VF.Stave`,
/// `vfVoices: {[voiceID]: VF.Voice}`, `formatVoices`, `vfTies: VF.StaveTie[]`,
/// `vfRepetitionWords`, `connectors: VF.StaveConnector[]`,
/// `beams: {[voiceID]: [Beam, VexFlowVoiceEntry[]][]}`, `autoVfBeams`, `autoTupletVfBeams`,
/// `vfbeams`, `tuplets: {[voiceID]: [Tuplet, VexFlowVoiceEntry[]][]}`, `vftuplets`;
/// `VexFlowMultiRestMeasure`/`VexFlowTabMeasure`: `multiRestElement`, `multiRestElementSVG`.
#[derive(Clone, Debug, Default)]
pub struct VexFlowMeasurePart {
    /// `stave` (`getVFStave()`); created by `resetLayout`.
    pub stave: Option<pauta_engrave::vf::StaveId>,
}

impl GraphicalMeasure {
    /// `new VexFlowMeasure(staff, sourceMeasure, staffLine)` (and the multi-rest and tab
    /// subclasses, by `kind`).
    pub fn create(
        g: &mut GraphicalMusicSheet,
        kind: MeasureKind,
        staff: Option<StaffIx>,
        parent_source_measure: Option<SourceMeasureIx>,
        staff_line: Option<StaffLineIx>,
    ) -> GraphicalMeasureIx {
        let ix = GraphicalMeasureIx::new(g.measures.len());
        let mut parent_staff = staff;
        let parent_box = match staff_line {
            Some(sl) => {
                parent_staff = Some(g[sl].parent_staff);
                Some(g[sl].position_and_shape)
            }
            None => None,
        };
        let bb = g.boxes.create(Some(GraphicalObjectRef::Measure(ix)), parent_box, false);
        g.boxes[bb].set_border_bottom(4.0);
        let measure_number =
            parent_source_measure.map_or(-1, |m| g.sheet.source_measures[m.ix()].measure_number as i64);
        g.measures.push(GraphicalMeasure {
            position_and_shape: bb,
            kind,
            first_instruction_staff_entry: None,
            last_instruction_staff_entry: None,
            parent_source_measure,
            staff_entries: Vec::new(),
            initially_active_clef: None,
            begin_instructions_width: 0.0,
            // VexFlowMeasure constructor
            minimum_staff_entries_width: -1.0,
            staff_entries_scale_factor: 0.0,
            end_instructions_width: 0.0,
            has_error: false,
            has_only_rests: false,
            parent_staff,
            parent_music_system: None,
            measure_number,
            parent_staff_line: staff_line,
            is_extra_graphical_measure: false,
            extra_graphical_measure_previous_measure: None,
            show_time_signature: true,
            show_key_signature: true,
            // VexFlowTabMeasure constructor
            is_tab_measure: kind == MeasureKind::Tab,
            octave_offset: 3.0,
            has_metronome_mark: false,
            vf: VexFlowMeasurePart::default(),
        });
        Self::reset_layout(g, ix);
        // PHASE B: VexFlowMultiRestMeasure constructor: multiRestElement = new VF.MultiMeasureRest(...)
        ix
    }

    /// `ParentStaffLine = value`: also re-parents the box.
    pub fn set_parent_staff_line(g: &mut GraphicalMusicSheet, this: GraphicalMeasureIx, value: Option<StaffLineIx>) {
        g[this].parent_staff_line = value;
        if let Some(staff_line) = value {
            let (bb, parent) = (g[this].position_and_shape, g[staff_line].position_and_shape);
            g.boxes.set_parent(bb, parent);
        }
    }

    /// Resets the geometry so the system builder can lay the measure out again.
    pub fn reset_layout(_g: &mut GraphicalMusicSheet, _this: GraphicalMeasureIx) {
        // PHASE B: VexFlowMeasure.resetLayout / VexFlowTabMeasure.resetLayout (new VF.Stave or
        // VF.TabStave, updateInstructionWidth: sets beginInstructionsWidth/endInstructionsWidth).
    }

    /// `VexFlowMeasure.getLineWidth`: extra space for repetition lines only (the other lines
    /// are counted in the instruction widths).
    pub fn get_line_width(g: &GraphicalMusicSheet, _this: GraphicalMeasureIx, line: SystemLinesEnum) -> f64 {
        match line {
            SystemLinesEnum::BoldThinDots | SystemLinesEnum::DotsThinBold => 10.0 / UNIT_IN_PIXELS,
            SystemLinesEnum::DotsBoldBoldDots => 10.0 / UNIT_IN_PIXELS + g.sheet.rules.repeat_end_start_padding,
            _ => 0.0,
        }
    }

    /// Adds the clef at the measure begin (updates `beginInstructionsWidth`).
    pub fn add_clef_at_begin(_g: &mut GraphicalMusicSheet, _this: GraphicalMeasureIx, _clef: &ClefInstruction) {
        // PHASE B: VexFlowMeasure.addClefAtBegin / VexFlowTabMeasure.addClefAtBegin
    }

    /// Adds the key at the measure begin (updates `beginInstructionsWidth`).
    pub fn add_key_at_begin(
        _g: &mut GraphicalMusicSheet,
        _this: GraphicalMeasureIx,
        _current_key: &KeyInstruction,
        _previous_key: Option<&KeyInstruction>,
        _current_clef: &ClefInstruction,
    ) {
        // PHASE B: VexFlowMeasure.addKeyAtBegin
    }

    /// Adds the time signature at the measure begin (updates `beginInstructionsWidth`).
    pub fn add_rhythm_at_begin(_g: &mut GraphicalMusicSheet, _this: GraphicalMeasureIx, _rhythm: &RhythmInstruction) {
        // PHASE B: VexFlowMeasure.addRhythmAtBegin
    }

    /// Adds the clef at the measure end (updates `endInstructionsWidth`).
    pub fn add_clef_at_end(
        _g: &mut GraphicalMusicSheet,
        _this: GraphicalMeasureIx,
        _clef: &ClefInstruction,
        _visible: bool,
    ) {
        // PHASE B: VexFlowMeasure.addClefAtEnd
    }

    /// x relative to the staff line (y is always 0).
    pub fn set_position_in_staffline(g: &mut GraphicalMusicSheet, this: GraphicalMeasureIx, x_pos: f64) {
        let bb = g[this].position_and_shape;
        g.boxes[bb].set_relative_position(PointF2D::new(x_pos, 0.0));
    }

    pub fn set_width(g: &mut GraphicalMusicSheet, this: GraphicalMeasureIx, width: f64) {
        let bb = g[this].position_and_shape;
        g.boxes[bb].set_border_right(width);
        // PHASE B: VexFlowMeasure.setWidth: stave.setWidth(width * unitInPixels)
    }

    /// Final x positions of the staff entries once `staffEntriesScaleFactor` is set.
    pub fn layout_symbols(_g: &mut GraphicalMusicSheet, _this: GraphicalMeasureIx) {
        // PHASE B: VexFlowMeasure.layoutSymbols (empty: VexFlow does the x layout)
    }

    pub fn find_graphical_staff_entry_from_timestamp(
        g: &GraphicalMusicSheet,
        this: GraphicalMeasureIx,
        relative_timestamp: &Fraction,
    ) -> Option<GraphicalStaffEntryIx> {
        g[this]
            .staff_entries
            .iter()
            .copied()
            .find(|&se| g[se].rel_in_measure_timestamp.is_some_and(|t| t.equals(relative_timestamp)))
    }

    /// The staff entry whose vertical container has the given absolute timestamp.
    pub fn find_graphical_staff_entry_from_vertical_container_timestamp(
        g: &GraphicalMusicSheet,
        this: GraphicalMeasureIx,
        absolute_timestamp: &Fraction,
    ) -> Option<GraphicalStaffEntryIx> {
        g[this].staff_entries.iter().copied().find(|&se| {
            let source = g[se].source_staff_entry.expect("staff entry without sourceStaffEntry");
            let container = g
                .sheet
                .source_staff_entry(source)
                .vertical_container_parent
                .expect("source staff entry without VerticalContainerParent");
            g.sheet.vertical_container(container).get_absolute_timestamp(&g.sheet).equals(absolute_timestamp)
        })
    }

    /// Whether the staff entries' minimum note lengths add up to the source measure duration.
    pub fn has_same_duration_with_source_measure_parent(g: &GraphicalMusicSheet, this: GraphicalMeasureIx) -> bool {
        let mut duration = Fraction::of(0.0, 1.0);
        for &se in &g[this].staff_entries {
            duration.add(&GraphicalStaffEntry::find_staff_entry_min_note_length(g, se));
        }
        let source = g[this].parent_source_measure.expect("measure without parentSourceMeasure");
        duration.equals(&g.sheet.source_measure(source).duration)
    }

    /// The voices of the measure's source staff entries, in order of appearance.
    fn source_voices(g: &GraphicalMusicSheet, this: GraphicalMeasureIx) -> Vec<VoiceIx> {
        let mut voices = Vec::new();
        for &se in &g[this].staff_entries {
            let source = g[se].source_staff_entry.expect("staff entry without sourceStaffEntry");
            for &ve in &g.sheet.source_staff_entry(source).voice_entries {
                let voice = g.sheet.voice_entry(ve).parent_voice;
                if !voices.contains(&voice) {
                    voices.push(voice);
                }
            }
        }
        voices
    }

    /// Whether the measure has more than one voice (for stem directions).
    pub fn has_multiple_voices(g: &GraphicalMusicSheet, this: GraphicalMeasureIx) -> bool {
        if g[this].staff_entries.is_empty() {
            return false;
        }
        Self::source_voices(g, this).len() > 1
    }

    pub fn is_visible(g: &GraphicalMusicSheet, this: GraphicalMeasureIx) -> bool {
        let staff = g[this].parent_staff.expect("measure without ParentStaff");
        g.sheet.staff(staff).is_visible(&g.sheet)
    }

    /// `multiRestElement !== undefined`: only `VexFlowMultiRestMeasure` sets it, in its
    /// constructor.
    pub fn is_multi_rest_measure(&self) -> bool {
        self.kind == MeasureKind::MultiRest
    }

    /// The longest voice, summing the first note length of each of its voice entries.
    pub fn get_graphical_measure_duration_from_staff_entries(
        g: &GraphicalMusicSheet,
        this: GraphicalMeasureIx,
    ) -> Fraction {
        let mut duration = Fraction::of(0.0, 1.0);
        for voice in Self::source_voices(g, this) {
            let mut voice_duration = Fraction::of(0.0, 1.0);
            for &se in &g[this].staff_entries {
                for &gve in &g[se].graphical_voice_entries {
                    let gve = &g[gve];
                    if g.sheet.voice_entry(gve.parent_voice_entry).parent_voice == voice && !gve.notes.is_empty() {
                        voice_duration.add(&g[gve.notes[0]].graphical_note_length);
                    }
                }
            }
            if duration.lt(&voice_duration) {
                duration = Fraction::create_from_fraction(&voice_duration);
            }
        }
        duration
    }

    pub fn add_graphical_staff_entry(&mut self, graphical_staff_entry: GraphicalStaffEntryIx) {
        self.staff_entries.push(graphical_staff_entry);
    }

    /// Inserts the staff entry after the last one with an earlier timestamp.
    pub fn add_graphical_staff_entry_at_timestamp(
        g: &mut GraphicalMusicSheet,
        this: GraphicalMeasureIx,
        staff_entry: Option<GraphicalStaffEntryIx>,
    ) {
        let Some(staff_entry) = staff_entry else {
            return;
        };
        let ts = |g: &GraphicalMusicSheet, se: GraphicalStaffEntryIx| {
            g[se].rel_in_measure_timestamp.expect("GraphicalMeasure.addGraphicalStaffEntryAtTimestamp: no timestamp")
        };
        let new_ts = ts(g, staff_entry);
        let entries = &g[this].staff_entries;
        if entries.is_empty() || ts(g, entries[entries.len() - 1]).lt(&new_ts) {
            g[this].staff_entries.push(staff_entry);
        } else {
            for i in (0..entries.len()).rev() {
                if ts(g, g[this].staff_entries[i]).lt(&new_ts) {
                    g[this].staff_entries.insert(i + 1, staff_entry);
                    break;
                }
                if i == 0 {
                    g[this].staff_entries.insert(i, staff_entry);
                }
            }
        }
    }

    pub fn is_piano_right_hand(g: &GraphicalMusicSheet, this: GraphicalMeasureIx) -> bool {
        Self::is_upper_staff_of_instrument(g, this)
    }

    pub fn is_piano_left_hand(g: &GraphicalMusicSheet, this: GraphicalMeasureIx) -> bool {
        Self::is_lower_staff_of_instrument(g, this)
    }

    pub fn is_upper_staff_of_instrument(g: &GraphicalMusicSheet, this: GraphicalMeasureIx) -> bool {
        let staff = g[this].parent_staff.expect("measure without ParentStaff");
        let staves = &g.sheet.instrument(g.sheet.staff(staff).parent_instrument).staves;
        if staves.len() == 1 {
            return true;
        }
        staff == staves[0]
    }

    /// False for single-staff instruments (treated as upper staff, e.g. fingerings above).
    pub fn is_lower_staff_of_instrument(g: &GraphicalMusicSheet, this: GraphicalMeasureIx) -> bool {
        let staff = g[this].parent_staff.expect("measure without ParentStaff");
        let staves = &g.sheet.instrument(g.sheet.staff(staff).parent_instrument).staves;
        if staves.len() == 1 {
            return false;
        }
        Some(&staff) == staves.last()
    }

    pub fn begins_with_line_repetition(g: &GraphicalMusicSheet, this: GraphicalMeasureIx) -> bool {
        g[this].parent_source_measure.is_some_and(|m| g.sheet.source_measure(m).begins_with_line_repetition(&g.sheet))
    }

    pub fn ends_with_line_repetition(g: &GraphicalMusicSheet, this: GraphicalMeasureIx) -> bool {
        g[this].parent_source_measure.is_some_and(|m| g.sheet.source_measure(m).ends_with_line_repetition(&g.sheet))
    }

    pub fn begins_with_word_repetition(g: &GraphicalMusicSheet, this: GraphicalMeasureIx) -> bool {
        g[this].parent_source_measure.is_some_and(|m| g.sheet.source_measure(m).begins_with_word_repetition(&g.sheet))
    }

    pub fn ends_with_word_repetition(g: &GraphicalMusicSheet, this: GraphicalMeasureIx) -> bool {
        g[this].parent_source_measure.is_some_and(|m| g.sheet.source_measure(m).ends_with_word_repetition(&g.sheet))
    }

    /// Sheet transposition plus the instrument's.
    pub fn get_transposed_halftones(g: &GraphicalMusicSheet, this: GraphicalMeasureIx) -> f64 {
        let staff = g[this].parent_staff.expect("measure without ParentStaff");
        let instrument = g.sheet.instrument(g.sheet.staff(staff).parent_instrument);
        g.sheet.transpose + instrument.transpose
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::musical_score::graphical::graphical_music_sheet::test_support::empty_graphical_sheet;

    #[test]
    fn staff_entries_are_inserted_by_timestamp() {
        let mut g = empty_graphical_sheet();
        let m = GraphicalMeasure::create(&mut g, MeasureKind::Normal, None, None, None);
        let entry = |g: &mut GraphicalMusicSheet, n: f64| {
            let se = GraphicalStaffEntry::create(g, m, None, None);
            g[se].rel_in_measure_timestamp = Some(Fraction::of(n, 4.0));
            se
        };
        let e2 = entry(&mut g, 2.0);
        let e0 = entry(&mut g, 0.0);
        let e3 = entry(&mut g, 3.0);
        let e1 = entry(&mut g, 1.0);
        let e1b = entry(&mut g, 1.0);
        for e in [e2, e0, e3, e1, e1b] {
            GraphicalMeasure::add_graphical_staff_entry_at_timestamp(&mut g, m, Some(e));
        }
        // an equal timestamp goes before the existing entry
        assert_eq!(g[m].staff_entries, vec![e0, e1b, e1, e2, e3]);
        assert_eq!(
            GraphicalMeasure::find_graphical_staff_entry_from_timestamp(&g, m, &Fraction::of(1.0, 4.0)),
            Some(e1b)
        );
    }

    #[test]
    fn line_width_and_kinds() {
        let mut g = empty_graphical_sheet();
        let m = GraphicalMeasure::create(&mut g, MeasureKind::Tab, None, None, None);
        assert!(g[m].is_tab_measure);
        assert!(!g[m].is_multi_rest_measure());
        assert_eq!(g.boxes[g[m].position_and_shape].border_bottom(), 4.0);
        assert_eq!(g[m].measure_number, -1);
        assert_eq!(GraphicalMeasure::get_line_width(&g, m, SystemLinesEnum::SingleThin), 0.0);
        assert_eq!(GraphicalMeasure::get_line_width(&g, m, SystemLinesEnum::BoldThinDots), 1.0);
        assert_eq!(
            GraphicalMeasure::get_line_width(&g, m, SystemLinesEnum::DotsBoldBoldDots),
            1.0 + g.sheet.rules.repeat_end_start_padding
        );
        GraphicalMeasure::set_width(&mut g, m, 12.5);
        assert_eq!(g.boxes[g[m].position_and_shape].border_right(), 12.5);
    }
}
