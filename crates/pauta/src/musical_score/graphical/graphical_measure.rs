//! Port of `src/MusicalScore/Graphical/GraphicalMeasure.ts` (OSMD 1.9.7) together with the
//! non-VexFlow fields of `VexFlow/VexFlowMeasure.ts`, `VexFlowMultiRestMeasure.ts` and
//! `VexFlowTabMeasure.ts` (one concrete type; the subclass is [`MeasureKind`]).
//!
//! The VexFlow objects live in `GraphicalMusicSheet::vf`; [`VexFlowMeasurePart`] holds their
//! ids. OSMD's `formatVoices` closure is [`FormatVoices`] (its formatter is shared between the
//! measures of a source measure, hence `Rc<RefCell>`). OSMD's replaced `draw` of the first begin barline
//! (`addMeasureLine` without initial line) is pauta-engrave's
//! `Barline::osmd_draw_without_initial_line`.

use std::collections::BTreeMap;

use pauta_engrave::beam::{Beam as VfBeam, BeamConfig};
use pauta_engrave::element::ElementStyle;
use pauta_engrave::formatter::FormatOptions;
use pauta_engrave::fraction::Fraction as VfFraction;
use pauta_engrave::frethandfinger::FretHandFinger;
use pauta_engrave::gracenotegroup::GraceNoteGroup;
use pauta_engrave::modifier::{ModifierKind, Position as ModifierPosition};
use pauta_engrave::multimeasurerest::{MultiMeasureRest, MultiMeasureRestRenderOptions};
use pauta_engrave::note::Note as VfNote;
use pauta_engrave::notesubgroup::NoteSubGroup;
use pauta_engrave::render_context::RenderContext;
use pauta_engrave::stave::{BottomLine, LineConfig, Stave, StaveOptions};
use pauta_engrave::stavebarline::BarlineType;
use pauta_engrave::staveconnector::{ConnectorType, StaveConnector};
use pauta_engrave::stavemodifier::{Position as StavePosition, StaveModifierKind};
use pauta_engrave::staverepetition::{Repetition as VfRepetition, RepetitionType};
use pauta_engrave::stavetext::StaveTextOptions;
use pauta_engrave::stavetie::{StaveTie, TieKind};
use pauta_engrave::stavevolta::VoltaType;
use pauta_engrave::stem::Stem;
use pauta_engrave::stringnumber::StringNumber;
use pauta_engrave::strokes::{Stroke, StrokeOptions};
use pauta_engrave::tables::{RESOLUTION, VoiceTime};
use pauta_engrave::tabstave::TabStave;
use pauta_engrave::textnote::Justification;
use pauta_engrave::tuplet::{Tuplet as VfTuplet, TupletOptions};
use pauta_engrave::vf::{BeamId, NoteId, StaveId, TupletId, VoiceId as VfVoiceId};
use pauta_engrave::voice::{Mode as VoiceMode, Voice as VfVoice};

use crate::common::data_objects::{Fraction, PointF2D};
use crate::common::js::js_max;
use crate::musical_score::graphical::graphical_music_sheet::GraphicalMusicSheet;
use crate::musical_score::graphical::graphical_note::GraphicalNote;
use crate::musical_score::graphical::graphical_object::GraphicalObjectRef;
use crate::musical_score::graphical::graphical_staff_entry::GraphicalStaffEntry;
use crate::musical_score::graphical::ix::*;
use crate::musical_score::graphical::sky_bottom_line_calculator::SkyBottomLineCalculator;
use crate::musical_score::graphical::system_line_position::SystemLinePosition;
use crate::musical_score::graphical::system_lines_enum::SystemLinesEnum;
use crate::musical_score::graphical::vex_flow::vex_flow_converter;
use crate::musical_score::ix::{BeamIx, NoteIx, RepetitionInstructionIx, TechnicalInstructionIx, TupletIx};
use crate::musical_score::ix::{SourceMeasureIx, StaffIx, VoiceIx};
use crate::musical_score::voice_data::Beam as SourceBeam;
use crate::musical_score::voice_data::expressions::PlacementEnum;
use crate::musical_score::voice_data::instructions::clef_instruction::ClefEnum;
use crate::musical_score::voice_data::instructions::clef_instruction::ClefInstruction;
use crate::musical_score::voice_data::instructions::key_instruction::KeyInstruction;
use crate::musical_score::voice_data::instructions::repetition_instruction::{
    AlignmentType, RepetitionInstruction, RepetitionInstructionEnum,
};
use crate::musical_score::voice_data::instructions::rhythm_instruction::RhythmInstruction;
use crate::musical_score::voice_data::instructions::technical_instruction::TechnicalInstructionType;
use crate::musical_score::voice_data::note_type::NoteType;
use crate::musical_score::voice_data::voice_entry::StemDirectionType;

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

/// The VexFlow part (`VexFlowMeasure`, `VexFlowMultiRestMeasure`, `VexFlowTabMeasure` fields).
/// Maps keyed by voice id iterate ascending, as JS objects with integer keys do.
/// `vfRepetitionWords` is never filled by OSMD and left out.
#[derive(Clone, Debug, Default)]
pub struct VexFlowMeasurePart {
    /// `stave` (`getVFStave()`); created by `resetLayout`.
    pub stave: Option<StaveId>,
    /// `vfVoices`.
    pub vf_voices: BTreeMap<i64, VfVoiceId>,
    /// `formatVoices`: set by the calculator's x layout.
    pub format_voices: Option<FormatVoices>,
    /// `vfTies` (StaveTie, TabTie or TabSlide).
    pub vf_ties: Vec<StaveTie>,
    /// `connectors: VF.StaveConnector[]`.
    pub connectors: Vec<StaveConnector>,
    /// `beams: {[voiceID]: [Beam, VexFlowVoiceEntry[]][]}`.
    pub beams: BTreeMap<i64, Vec<(BeamIx, Vec<GraphicalVoiceEntryIx>)>>,
    /// `autoVfBeams`: undefined until `autoBeamNotes`.
    pub auto_vf_beams: Option<Vec<BeamId>>,
    /// `autoTupletVfBeams`.
    pub auto_tuplet_vf_beams: Option<Vec<BeamId>>,
    /// `vfbeams`.
    pub vfbeams: BTreeMap<i64, Vec<BeamId>>,
    /// `tuplets: {[voiceID]: [Tuplet, VexFlowVoiceEntry[]][]}`.
    pub tuplets: BTreeMap<i64, Vec<(TupletIx, Vec<GraphicalVoiceEntryIx>)>>,
    /// `vftuplets`: shorter than `tuplets[voiceID]` when a tuplet had fewer than two notes
    /// (OSMD then pairs them by index, as here).
    pub vftuplets: BTreeMap<i64, Vec<TupletId>>,
    /// `multiRestElement` (`VexFlowMultiRestMeasure`; `VexFlowTabMeasure` creates one per draw).
    pub multi_rest_element: Option<MultiMeasureRest>,
    /// `originalStrokeStyle`/`originalFillStyle` that `addClefAtEnd` stores on end clefs it
    /// hides, by modifier index.
    pub end_clef_original_styles: BTreeMap<usize, (Option<String>, Option<String>)>,
}

/// The `formatVoices` closure `calculateMeasureXLayout` gives every visible measure of a source
/// measure: all of them share one `VF.Formatter` and the voices of the whole vertical slice, and
/// format them to the stave of the measure it is called on.
#[derive(Clone, Debug)]
pub struct FormatVoices {
    pub formatter: std::rc::Rc<std::cell::RefCell<pauta_engrave::formatter::Formatter>>,
    pub all_voices: Vec<VfVoiceId>,
    /// `formatVoicesAlignRests` rather than `formatVoicesDefault`.
    pub align_rests: bool,
}

impl FormatVoices {
    /// `formatVoices(w, p)`: `w` is unused, as in OSMD.
    pub fn call(&self, g: &mut GraphicalMusicSheet, parent: GraphicalMeasureIx, _width: f64) {
        let stave = GraphicalMeasure::get_vf_stave(g, parent);
        let options = FormatOptions { align_rests: self.align_rests, stave: None };
        // a VexFlow error here is not caught by OSMD
        self.formatter
            .borrow_mut()
            .format_to_stave(&mut g.vf, &self.all_voices, stave, options)
            .expect("VF.Formatter.formatToStave");
    }
}

/// `StavePositionEnum` (VexFlow's `StaveModifier.Position` values).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StavePositionEnum {
    Left = 1,
    Right = 2,
    Above = 3,
    Below = 4,
    Begin = 5,
    End = 6,
}

/// An entry of `getRestFilledVexFlowStaveNotesPerVoice`: a voice entry of the measure, or one of
/// the ghost-note voice entries `createGhostGves` makes (which have no source voice entry and
/// are referenced by nothing else, so only their ghost note is kept).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RestFilledEntry {
    Gve(GraphicalVoiceEntryIx),
    Ghost(NoteId),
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
        if kind == MeasureKind::MultiRest {
            // VexFlowMultiRestMeasure's constructor resets the layout a second time
            Self::reset_layout(g, ix);
            let n = parent_source_measure
                .and_then(|m| g.sheet.source_measures[m.ix()].multiple_rest_measures)
                .unwrap_or(f64::NAN);
            g[ix].vf.multi_rest_element = Some(MultiMeasureRest::new(n, MultiMeasureRestRenderOptions::default()));
        }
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

    /// `VexFlowMeasure.getLineWidth`: extra space for repetition lines only (the other lines
    /// are counted in the instruction widths).
    pub fn get_line_width(g: &GraphicalMusicSheet, _this: GraphicalMeasureIx, line: SystemLinesEnum) -> f64 {
        match line {
            SystemLinesEnum::BoldThinDots | SystemLinesEnum::DotsThinBold => 10.0 / UNIT_IN_PIXELS,
            SystemLinesEnum::DotsBoldBoldDots => 10.0 / UNIT_IN_PIXELS + g.sheet.rules.repeat_end_start_padding,
            _ => 0.0,
        }
    }

    /// x relative to the staff line (y is always 0).
    pub fn set_position_in_staffline(g: &mut GraphicalMusicSheet, this: GraphicalMeasureIx, x_pos: f64) {
        let bb = g[this].position_and_shape;
        g.boxes[bb].set_relative_position(PointF2D::new(x_pos, 0.0));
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

/// `VexFlowMeasure`, `VexFlowMultiRestMeasure` and `VexFlowTabMeasure` (dispatch on `kind`).
impl GraphicalMeasure {
    fn stave(g: &GraphicalMusicSheet, this: GraphicalMeasureIx) -> StaveId {
        g[this].vf.stave.expect("VexFlowMeasure without stave")
    }

    /// `getVFStave()`.
    pub fn get_vf_stave(g: &GraphicalMusicSheet, this: GraphicalMeasureIx) -> StaveId {
        Self::stave(g, this)
    }

    /// `setAbsoluteCoordinates(x, y)`: the stave's position in pixels.
    pub fn set_absolute_coordinates(g: &mut GraphicalMusicSheet, this: GraphicalMeasureIx, x: f64, y: f64) {
        let stave = Self::stave(g, this);
        g.vf[stave].set_x(x).set_y(y);
    }

    /// `VexFlowMeasure.resetLayout` / `VexFlowTabMeasure.resetLayout`: a new stave, then the
    /// instruction widths.
    pub fn reset_layout(g: &mut GraphicalMusicSheet, this: GraphicalMeasureIx) {
        if g[this].kind == MeasureKind::Tab {
            // `this.ParentStaff.StafflineCount ?? 6` (OSMD would crash without a staff)
            let count = g[this].parent_staff.map_or(6.0, |s| g.sheet.staff(s).staffline_count);
            let mut options = TabStave::default_options();
            options.space_above_staff_ln = 0.0;
            options.space_below_staff_ln = 0.0;
            options.num_lines = count;
            let stave = g.vf.add_stave(TabStave::new(0.0, 0.0, 0.0, options));
            g[this].vf.stave = Some(stave);
            Self::update_instruction_width(g, this);
            return;
        }
        let mut options =
            StaveOptions { space_above_staff_ln: 0.0, space_below_staff_ln: 0.0, ..StaveOptions::default() };
        // `fill_style: this.rules.StaffLineColor`: Vex.Merge copies an undefined colour too, so
        // the stave then sets no fill or stroke style ("" is JS-falsy here)
        options.fill_style = g.sheet.rules.staff_line_color.clone().unwrap_or_default();
        let mut stave = Stave::new(0.0, 0.0, 0.0, options);
        if let Some(clef) = &g[this].initially_active_clef {
            stave.clef = vex_flow_converter::clef(clef, "default").type_;
        }
        let stave = g.vf.add_stave(stave);
        g[this].vf.stave = Some(stave);
        g[this].has_metronome_mark = false;
        if let Some(staff) = g[this].parent_staff {
            let count = g.sheet.staff(staff).staffline_count;
            Self::set_line_number(g, this, count);
        }
        g.vf[stave].set_beg_bar_type(BarlineType::None);
        if let Some(m) = g[this].parent_source_measure
            && g.sheet.source_measures[m.ix()].ending_bar_style_enum == SystemLinesEnum::None
        {
            g.vf[stave].set_end_bar_type(BarlineType::None);
        }
        Self::update_instruction_width(g, this);
    }

    /// `clean()`: drops the ties and connectors and resets the layout.
    pub fn clean(g: &mut GraphicalMusicSheet, this: GraphicalMeasureIx) {
        g[this].vf.vf_ties.clear();
        g[this].vf.connectors.clear();
        Self::reset_layout(g, this);
    }

    /// `addClefAtBegin` (`VexFlowTabMeasure`: only a tab clef).
    pub fn add_clef_at_begin(g: &mut GraphicalMusicSheet, this: GraphicalMeasureIx, clef: &ClefInstruction) {
        if g[this].kind == MeasureKind::Tab && clef.clef_type() != ClefEnum::Tab {
            return;
        }
        if !g.sheet.rules.render_clefs_at_beginning_of_staffline {
            return;
        }
        g[this].octave_offset = clef.octave_offset();
        let stave = Self::stave(g, this);
        if clef.clef_type() == ClefEnum::Tab {
            g.vf[stave].add_clef("tab", None, None, None);
        } else {
            let vfclef = vex_flow_converter::clef(clef, "default");
            g.vf[stave].add_clef(
                &vfclef.type_,
                Some(&vfclef.size),
                vfclef.annotation.as_deref(),
                Some(StavePosition::Begin),
            );
        }
        Self::update_instruction_width(g, this);
    }

    /// `setLineNumber`: staves with other than five lines (OSMD replaces `getBottomLineY`).
    pub fn set_line_number(g: &mut GraphicalMusicSheet, this: GraphicalMeasureIx, line_number: f64) {
        if line_number == 5.0 {
            return;
        }
        let stave_ix = Self::stave(g, this);
        let stave = &mut g.vf[stave_ix];
        let config = |visible: [bool; 5]| visible.iter().map(|&v| LineConfig { visible: v }).collect::<Vec<_>>();
        if line_number == 0.0 {
            stave.set_num_lines(0.0);
            stave.bottom_line_y_line = Some(BottomLine::NumLines);
        } else if line_number == 1.0 {
            stave.options.line_config = config([false, false, true, false, false]);
            stave.bottom_line_y_line = Some(BottomLine::Line(2.0));
        } else if line_number == 2.0 {
            stave.options.line_config = config([false, false, true, true, false]);
            stave.bottom_line_y_line = Some(BottomLine::Line(3.0));
        } else if line_number == 3.0 {
            stave.options.line_config = config([false, true, true, true, false]);
            stave.bottom_line_y_line = Some(BottomLine::Line(2.0));
        } else {
            stave.set_num_lines(line_number);
            stave.bottom_line_y_line = Some(BottomLine::NumLines);
        }
    }

    /// `addKeyAtBegin`.
    pub fn add_key_at_begin(
        g: &mut GraphicalMusicSheet,
        this: GraphicalMeasureIx,
        current_key: &KeyInstruction,
        previous_key: Option<&KeyInstruction>,
        _current_clef: &ClefInstruction,
    ) {
        let rules = &g.sheet.rules;
        if !rules.render_key_signatures || !g[this].show_key_signature {
            return;
        }
        if g[this].is_tab_measure && !rules.tab_key_signature_rendered && !rules.tab_key_signature_spacing_added {
            return;
        }
        if let Some(m) = g[this].parent_source_measure
            && g.sheet.source_measures[m.ix()].is_reduced_to_multi_rest
            && !rules.multiple_rest_measure_add_key_signature
        {
            return;
        }
        let hide = g[this].is_tab_measure && !rules.tab_key_signature_rendered;
        let key = vex_flow_converter::key_signature(Some(current_key)).expect("VexFlowMeasure.addKeyAtBegin: no key");
        let cancel = vex_flow_converter::key_signature(previous_key);
        let stave = Self::stave(g, this);
        g.vf[stave].set_key_signature(&key, cancel.as_deref(), None);
        if hide {
            let stave = &mut g.vf[stave];
            if let Some(m) = stave.modifiers.iter_mut().find(|m| matches!(m.kind, StaveModifierKind::KeySignature(_))) {
                m.set_style(ElementStyle { fill_style: Some("#00000000".to_string()), ..ElementStyle::default() });
                m.hidden = true;
            }
        }
        Self::update_instruction_width(g, this);
    }

    /// `addRhythmAtBegin`.
    pub fn add_rhythm_at_begin(g: &mut GraphicalMusicSheet, this: GraphicalMeasureIx, rhythm: &RhythmInstruction) {
        let rules = &g.sheet.rules;
        if g[this].is_tab_measure && !rules.tab_time_signature_rendered && !rules.tab_time_signature_spacing_added {
            return;
        }
        let hide = !g[this].show_time_signature || g[this].is_tab_measure && !rules.tab_time_signature_rendered;
        let mut time_sig = vex_flow_converter::time_signature(rhythm);
        if hide {
            time_sig.set_style(ElementStyle { fill_style: Some("#00000000".to_string()), ..ElementStyle::default() });
            time_sig.hidden = true;
        }
        let stave = Self::stave(g, this);
        g.vf[stave].add_modifier(time_sig, Some(StavePosition::Begin));
        Self::update_instruction_width(g, this);
    }

    /// `addClefAtEnd(clef, visible)`: an invisible end clef is drawn transparent, keeping
    /// its space.
    pub fn add_clef_at_end(
        g: &mut GraphicalMusicSheet,
        this: GraphicalMeasureIx,
        clef: &ClefInstruction,
        visible: bool,
    ) {
        if g[this].is_tab_measure {
            return;
        }
        let vfclef = vex_flow_converter::clef(clef, "small");
        let stave_ix = Self::stave(g, this);
        if !visible && g.vf[stave_ix].end_clef.is_some() {
            return;
        }
        g.vf[stave_ix].set_end_clef(&vfclef.type_, Some(&vfclef.size), vfclef.annotation.as_deref());
        let originals = &mut g.measures[this.ix()].vf.end_clef_original_styles;
        let stave = &mut g.vf[stave_ix];
        for (i, modifier) in stave.modifiers.iter_mut().enumerate() {
            if !visible {
                if modifier.get_category() == "clefs"
                    && modifier.get_position() == StavePosition::End
                    && let StaveModifierKind::Clef(c) = &modifier.kind
                    && c.type_ == vfclef.type_
                {
                    let transparent = "#12345600".to_string();
                    if let Some(original) = modifier.get_style() {
                        originals.insert(i, (original.stroke_style.clone(), original.fill_style.clone()));
                    }
                    modifier.set_style(ElementStyle {
                        stroke_style: Some(transparent.clone()),
                        fill_style: Some(transparent),
                        ..ElementStyle::default()
                    });
                }
            } else if let Some(style) = modifier.element.style.as_mut() {
                match originals.get(&i) {
                    Some((Some(stroke), Some(fill))) if !stroke.is_empty() && !fill.is_empty() => {
                        style.stroke_style = Some(stroke.clone());
                        style.fill_style = Some(fill.clone());
                    }
                    _ => {
                        style.stroke_style = None;
                        style.fill_style = None;
                    }
                }
            }
        }
        if let Some(m) = g[this].parent_source_measure {
            g.sheet.source_measures[m.ix()].has_end_clef = true;
        }
        Self::update_instruction_width(g, this);
    }

    /// `addMeasureLine(lineType, linePosition, renderInitialLine)`.
    pub fn add_measure_line(
        g: &mut GraphicalMusicSheet,
        this: GraphicalMeasureIx,
        line_type: SystemLinesEnum,
        line_position: SystemLinePosition,
        render_initial_line: bool,
    ) {
        let stave_ix = Self::stave(g, this);
        let stave = &mut g.vf[stave_ix];
        match line_position {
            SystemLinePosition::MeasureBegin => {
                if line_type == SystemLinesEnum::BoldThinDots {
                    if !render_initial_line {
                        // OSMD replaces `modifiers[0].draw` by one without the extra line at the
                        // stave start (and without DOUBLE_HEAVY)
                        if let StaveModifierKind::Barline(b) = &mut stave.modifiers[0].kind {
                            b.osmd_draw_without_initial_line = true;
                        }
                    }
                    stave.set_beg_bar_type(BarlineType::RepeatBegin);
                }
            }
            SystemLinePosition::MeasureEnd => {
                let t = match line_type {
                    SystemLinesEnum::DotsBoldBoldDots => Some(BarlineType::RepeatBoth),
                    SystemLinesEnum::DotsThinBold => Some(BarlineType::RepeatEnd),
                    SystemLinesEnum::DoubleThin => Some(BarlineType::Double),
                    SystemLinesEnum::ThinBold => Some(BarlineType::End),
                    SystemLinesEnum::DoubleBold => Some(BarlineType::DoubleHeavy),
                    SystemLinesEnum::None => Some(BarlineType::None),
                    _ => None,
                };
                if let Some(t) = t {
                    stave.set_end_bar_type(t);
                }
            }
        }
    }

    /// `addMeasureNumber()`: the number as stave text above.
    pub fn add_measure_number(g: &mut GraphicalMusicSheet, this: GraphicalMeasureIx) {
        let text = g[this].measure_number.to_string();
        let stave = Self::stave(g, this);
        g.vf[stave].set_text(
            &text,
            StavePosition::Above,
            StaveTextOptions { justification: Justification::Left, shift_x: 0.0, shift_y: 0.0 },
        );
    }

    /// `addWordRepetition`: segno, coda and the D.C./D.S./Fine texts; otherwise a volta.
    pub fn add_word_repetition(
        g: &mut GraphicalMusicSheet,
        this: GraphicalMeasureIx,
        repetition_instruction: RepetitionInstructionIx,
    ) {
        let ri = g.sheet.repetition_instruction(repetition_instruction).clone();
        let mut position = StavePosition::End;
        let x_shift = g[this].begin_instructions_width;
        let instruction = match ri.type_ {
            RepetitionInstructionEnum::Segno => {
                position = StavePosition::Left;
                Some(RepetitionType::SegnoLeft)
            }
            RepetitionInstructionEnum::Coda => {
                position = StavePosition::Left;
                Some(RepetitionType::CodaLeft)
            }
            RepetitionInstructionEnum::DaCapo => Some(RepetitionType::Dc),
            RepetitionInstructionEnum::DalSegno => Some(RepetitionType::Ds),
            RepetitionInstructionEnum::Fine => Some(RepetitionType::Fine),
            RepetitionInstructionEnum::ToCoda => Some(RepetitionType::ToCoda),
            RepetitionInstructionEnum::DaCapoAlFine => Some(RepetitionType::DcAlFine),
            RepetitionInstructionEnum::DaCapoAlCoda => Some(RepetitionType::DcAlCoda),
            RepetitionInstructionEnum::DalSegnoAlFine => Some(RepetitionType::DsAlFine),
            RepetitionInstructionEnum::DalSegnoAlCoda => Some(RepetitionType::DsAlCoda),
            _ => None,
        };
        if let Some(instruction) = instruction {
            let mut repetition = VfRepetition::new(instruction, x_shift, -g.sheet.rules.repetition_symbols_y_offset);
            if let StaveModifierKind::Repetition(r) = &mut repetition.kind {
                r.x_shift_as_percent_of_stave_width =
                    Some(g.sheet.rules.repetition_end_instruction_x_shift_as_percent_of_stave_width);
            }
            let stave = Self::stave(g, this);
            g.vf[stave].add_modifier(repetition, Some(position));
            return;
        }
        Self::add_volta(g, this, &ri);
    }

    /// `addVolta`: the volta goes above the skyline and lines up with the previous measure's.
    fn add_volta(g: &mut GraphicalMusicSheet, this: GraphicalMeasureIx, ri: &RepetitionInstruction) {
        if ri.type_ != RepetitionInstructionEnum::Ending {
            return;
        }
        let sm = g[this].parent_source_measure.expect("volta in a measure without source measure");
        let volta_type = match ri.alignment {
            AlignmentType::Begin => {
                if g.sheet.source_measures[sm.ix()].ends_repetition_ending(&g.sheet) {
                    VoltaType::BeginEnd
                } else {
                    VoltaType::Begin
                }
            }
            AlignmentType::Discontinue => {
                if g.sheet.source_measures[sm.ix()].begins_repetition_ending(&g.sheet) {
                    return;
                }
                VoltaType::Mid
            }
            AlignmentType::End => {
                if g.sheet.source_measures[sm.ix()].begins_repetition_ending(&g.sheet) {
                    return;
                }
                VoltaType::End
            }
            AlignmentType::Mid => VoltaType::Mid,
        };
        let staff_line = g[this].parent_staff_line.expect("volta in a measure without staff line");
        let (start, end) = Self::volta_range(g, this);
        let skyline_min_for_measure =
            SkyBottomLineCalculator::get_sky_line_min_in_range(g, staff_line, start, end) - 2.0;
        let mut new_skyline_value_for_measure = -6.1 + g.sheet.rules.volta_offset;
        let mut vex_flow_volta_height = g.sheet.rules.volta_offset;
        if skyline_min_for_measure < new_skyline_value_for_measure {
            let skyline_difference = skyline_min_for_measure - new_skyline_value_for_measure;
            vex_flow_volta_height += skyline_difference;
            new_skyline_value_for_measure = skyline_min_for_measure;
        }
        let mut prev_measure = None;
        let current_measure_number = g.sheet.source_measures[sm.ix()].measure_number as f64;
        for &temp in &g[staff_line].measures {
            let number = g[temp].measure_number as f64;
            let multi = g[temp]
                .parent_source_measure
                .and_then(|m| g.sheet.source_measures[m.ix()].multiple_rest_measures)
                .unwrap_or(f64::NAN);
            if number == current_measure_number - 1.0 || number + multi == current_measure_number {
                prev_measure = Some(temp);
            }
        }
        if let Some(prev) = prev_measure {
            let prev_stave = Self::stave(g, prev);
            let n = g.vf[prev_stave].modifiers.len();
            for i in 0..n {
                if !matches!(g.vf[prev_stave].modifiers[i].kind, StaveModifierKind::Volta(_)) {
                    continue;
                }
                let prev_line = g[prev].parent_staff_line.expect("measure without staff line");
                let (prev_start, prev_end) = Self::volta_range(g, prev);
                let prev_measure_skyline =
                    SkyBottomLineCalculator::get_sky_line_min_in_range(g, prev_line, prev_start, prev_end);
                if prev_measure_skyline <= new_skyline_value_for_measure {
                    let skyline_difference = prev_measure_skyline - new_skyline_value_for_measure;
                    vex_flow_volta_height += skyline_difference;
                    new_skyline_value_for_measure = prev_measure_skyline;
                } else {
                    if let StaveModifierKind::Volta(v) = &mut g.vf[prev_stave].modifiers[i].kind {
                        v.y_shift = vex_flow_volta_height * UNIT_IN_PIXELS;
                    }
                    SkyBottomLineCalculator::update_sky_line_in_range(
                        g,
                        prev_line,
                        prev_start,
                        prev_end,
                        new_skyline_value_for_measure,
                    )
                    .expect("VexFlowMeasure.addVolta: updateSkyLineInRange");
                }
            }
        }
        vex_flow_volta_height *= 10.0;
        let number = ri
            .ending_indices
            .as_ref()
            .and_then(|e| e.first().copied())
            .map_or_else(|| "undefined".to_string(), crate::common::js::js_number_to_string);
        let stave = Self::stave(g, this);
        g.vf[stave].set_volta_type(volta_type, &number, vex_flow_volta_height);
        SkyBottomLineCalculator::update_sky_line_in_range(g, staff_line, start, end, new_skyline_value_for_measure)
            .expect("VexFlowMeasure.addVolta: updateSkyLineInRange");
    }

    fn volta_range(g: &GraphicalMusicSheet, m: GraphicalMeasureIx) -> (f64, f64) {
        let bb = &g.boxes[g[m].position_and_shape];
        let start = bb.absolute_position().x + bb.border_margin_left() + 0.4;
        let end = js_max(bb.absolute_position().x + bb.border_margin_right(), start + 0.4);
        (start, end)
    }

    /// `setWidth`: also the stave's (in pixels).
    pub fn set_width(g: &mut GraphicalMusicSheet, this: GraphicalMeasureIx, width: f64) {
        let bb = g[this].position_and_shape;
        g.boxes[bb].set_border_right(width);
        let stave = Self::stave(g, this);
        g.vf[stave].set_width(width * UNIT_IN_PIXELS);
    }

    /// Empty: VexFlow does the x layout.
    pub fn layout_symbols(_g: &mut GraphicalMusicSheet, _this: GraphicalMeasureIx) {}

    /// `draw(ctx)`: the measure group (stave, voices, beams, tuplets, ties), then the
    /// connectors.
    pub fn draw(
        g: &mut GraphicalMusicSheet,
        this: GraphicalMeasureIx,
        ctx: &mut dyn RenderContext,
    ) -> Result<(), String> {
        if g[this].kind == MeasureKind::MultiRest {
            return Self::draw_multi_rest(g, this, ctx);
        }
        let stave = Self::stave(g, this);
        ctx.open_group(None, None, None);
        g.vf[stave].draw(ctx);
        let voices: Vec<VfVoiceId> = g[this].vf.vf_voices.values().copied().collect();
        for voice in voices {
            ctx.save();
            VfVoice::draw(&mut g.vf, voice, ctx, Some(stave)).map_err(|e| e.to_string())?;
            ctx.restore();
        }
        let beams: Vec<BeamId> = g[this].vf.vfbeams.values().flatten().copied().collect();
        for beam in beams {
            VfBeam::draw(&mut g.vf, beam, ctx).map_err(|e| e.to_string())?;
        }
        for beam in g[this].vf.auto_vf_beams.clone().unwrap_or_default() {
            VfBeam::draw(&mut g.vf, beam, ctx).map_err(|e| e.to_string())?;
        }
        if !g[this].is_tab_measure || g.sheet.rules.tuplet_numbers_in_tabs {
            for beam in g[this].vf.auto_tuplet_vf_beams.clone().unwrap_or_default() {
                VfBeam::draw(&mut g.vf, beam, ctx).map_err(|e| e.to_string())?;
            }
            let vftuplets = g[this].vf.vftuplets.clone();
            for (voice_id, vftuplets) in vftuplets {
                let tuplets = g[this].vf.tuplets.get(&voice_id).cloned().unwrap_or_default();
                for (i, (tuplet, _)) in tuplets.iter().enumerate() {
                    let Some(&vftuplet) = vftuplets.get(i) else { continue };
                    let t = g.sheet.tuplet(*tuplet);
                    let hide = !t.render_tuplet_number
                        || t.show_number_none_given_in_xml && g.sheet.rules.tuplet_number_use_show_none_xml_value;
                    g.vf[vftuplet].render_tuplet_number = !hide;
                    VfTuplet::draw(&mut g.vf, vftuplet, ctx).map_err(|e| e.to_string())?;
                }
            }
        }
        let mut ties = std::mem::take(&mut g.measures[this.ix()].vf.vf_ties);
        let mut result = Ok(());
        for tie in &mut ties {
            if matches!(tie.kind, TieKind::Slide { .. }) {
                continue; // drawn with the glissandi
            }
            if let Err(e) = tie.draw(&mut g.vf, ctx) {
                result = Err(e.to_string());
                break;
            }
        }
        g.measures[this.ix()].vf.vf_ties = ties;
        result?;
        ctx.close_group();
        let vf = &g.vf;
        for connector in &mut g.measures[this.ix()].vf.connectors {
            ctx.open_group(Some("connector"), None, None);
            connector.draw(vf, ctx);
            ctx.close_group();
        }
        Self::correct_note_positions(g, this);
        if g[this].kind == MeasureKind::Tab {
            let multi =
                g[this].parent_source_measure.and_then(|m| g.sheet.source_measures[m.ix()].multiple_rest_measures);
            if let Some(n) = multi
                && n != 0.0
                && g.sheet.rules.render_multiple_rest_measures
            {
                let mut mmr = MultiMeasureRest::new(n, MultiMeasureRestRenderOptions::default());
                mmr.set_stave(stave);
                mmr.draw(&mut g.vf, ctx);
                g[this].vf.multi_rest_element = Some(mmr);
            }
        }
        Ok(())
    }

    /// `VexFlowMultiRestMeasure.draw`.
    fn draw_multi_rest(
        g: &mut GraphicalMusicSheet,
        this: GraphicalMeasureIx,
        ctx: &mut dyn RenderContext,
    ) -> Result<(), String> {
        let stave = Self::stave(g, this);
        ctx.open_group(None, None, None);
        g.vf[stave].draw(ctx);
        ctx.open_group(Some("multirest"), None, None);
        let mut mmr = g[this].vf.multi_rest_element.take().expect("VexFlowMultiRestMeasure without multiRestElement");
        mmr.set_stave(stave);
        mmr.draw(&mut g.vf, ctx);
        g[this].vf.multi_rest_element = Some(mmr);
        ctx.close_group();
        ctx.close_group();
        let vf = &g.vf;
        for connector in &mut g.measures[this.ix()].vf.connectors {
            connector.draw(vf, ctx);
        }
        Ok(())
    }

    /// `format()`: runs `formatVoices` with the width left for the notes (in pixels);
    /// `VexFlowMultiRestMeasure` centres its rest instead.
    pub fn format(g: &mut GraphicalMusicSheet, this: GraphicalMeasureIx) {
        if g[this].kind == MeasureKind::MultiRest {
            Self::format_multi_rest(g, this);
            return;
        }
        let Some(fv) = g[this].vf.format_voices.clone() else { return };
        let width = g.boxes[g[this].position_and_shape].size().width;
        let w = (width - g[this].begin_instructions_width - g[this].end_instructions_width) * UNIT_IN_PIXELS;
        fv.call(g, this, w);
    }

    fn format_multi_rest(g: &mut GraphicalMusicSheet, this: GraphicalMeasureIx) {
        let width = g.boxes[g[this].position_and_shape].size().width;
        let begin = g[this].begin_instructions_width;
        for se in g[this].staff_entries.clone() {
            let measure_width_ex_instructions = width - begin;
            let se_bb = g[se].position_and_shape;
            g.boxes[se_bb].set_relative_x(width / 2.0 + begin / 3.0);
            g.boxes[se_bb].set_relative_y(0.0);
            let note = g[se].graphical_voice_entries.first().and_then(|&gve| g[gve].notes.first().copied());
            let note = note.expect("VexFlowMultiRestMeasure.format: staff entry without note");
            let note_bb = g[note].position_and_shape;
            let nb = &mut g.boxes[note_bb];
            nb.set_border_left(-measure_width_ex_instructions / 3.0);
            nb.set_border_right(measure_width_ex_instructions / 3.0);
            nb.set_border_top(1.0);
            nb.set_border_bottom(3.0);
            g.boxes.calculate_bounding_box(se_bb, None);
        }
    }

    /// `correctNotePositions()`: note y from the VexFlow note heads (tabs: from the string).
    pub fn correct_note_positions(g: &mut GraphicalMusicSheet, this: GraphicalMeasureIx) {
        let voices = Self::get_voices_within_measure(g, this);
        if g[this].is_tab_measure {
            for voice in voices {
                for ve in g.sheet.voice(voice).voice_entries.clone() {
                    for note in g.sheet.voice_entry(ve).notes.clone() {
                        let Some(tab) = g.sheet.note(note).tab.clone() else { continue };
                        let gnote =
                            GraphicalNote::from_note(g, note).expect("VexFlowMeasure.correctNotePositions: no GNote");
                        if tab.string_number_tab >= 0.0 {
                            let gve = g[gnote].parent_voice_entry;
                            let bb = g[gve].position_and_shape;
                            let y = (tab.string_number_tab - 1.0) * g.sheet.rules.tab_staff_interline_height_for_bboxes;
                            g.boxes[bb].set_relative_y(y);
                        }
                    }
                }
            }
            return;
        }
        for voice in voices {
            for ve in g.sheet.voice(voice).voice_entries.clone() {
                for note in g.sheet.voice_entry(ve).notes.clone() {
                    if g.sheet.note(note).is_rest() {
                        continue;
                    }
                    let Some(gnote) = GraphicalNote::from_note(g, note) else { return };
                    let Some((vfnote, _)) = g[gnote].vf.vfnote else { return };
                    let gve = g[gnote].parent_voice_entry;
                    let mut rel_pos_y = 0.0;
                    if g.sheet.voice_entry(g[gve].parent_voice_entry).stem_direction == StemDirectionType::Up
                        && g.vf[vfnote].get_duration() != "w"
                    {
                        rel_pos_y += 3.5;
                    } else {
                        rel_pos_y += 0.5;
                    }
                    let line = -GraphicalNote::notehead_line(g, gnote);
                    let last = *g[gve].notes.last().expect("voice entry without notes");
                    rel_pos_y += line + GraphicalNote::notehead_line(g, last);
                    let bb = g[gnote].position_and_shape;
                    g.boxes[bb].set_relative_y(rel_pos_y);
                }
            }
        }
    }

    /// `getVoicesWithinMeasure()`: the source voices, in staff entry order (none for a
    /// multi-rest measure).
    pub fn get_voices_within_measure(g: &GraphicalMusicSheet, this: GraphicalMeasureIx) -> Vec<VoiceIx> {
        if g[this].kind == MeasureKind::MultiRest {
            return Vec::new();
        }
        let mut voices = Vec::new();
        for &gse in &g[this].staff_entries {
            for &gve in &g[gse].graphical_voice_entries {
                let voice = g.sheet.voice_entry(g[gve].parent_voice_entry).parent_voice;
                if !voices.contains(&voice) {
                    voices.push(voice);
                }
            }
        }
        voices
    }

    pub fn get_graphical_voice_entries_per_voice(
        g: &GraphicalMusicSheet,
        this: GraphicalMeasureIx,
        voice: VoiceIx,
    ) -> Vec<GraphicalVoiceEntryIx> {
        if g[this].kind == MeasureKind::MultiRest {
            return Vec::new();
        }
        let mut voice_entries = Vec::new();
        for &gse in &g[this].staff_entries {
            for &gve in &g[gse].graphical_voice_entries {
                if g.sheet.voice_entry(g[gve].parent_voice_entry).parent_voice == voice {
                    voice_entries.push(gve);
                }
            }
        }
        voice_entries
    }

    /// `getRestFilledVexFlowStaveNotesPerVoice`: the voice's entries with ghost notes in the
    /// gaps (before, between and after them).
    pub fn get_rest_filled_vex_flow_stave_notes_per_voice(
        g: &mut GraphicalMusicSheet,
        this: GraphicalMeasureIx,
        voice: VoiceIx,
    ) -> Vec<RestFilledEntry> {
        if g[this].kind == MeasureKind::MultiRest {
            return Vec::new();
        }
        let mut latest_voice_timestamp: Option<Fraction> = None;
        let mut gv_entries: Vec<RestFilledEntry> =
            Self::get_graphical_voice_entries_per_voice(g, this, voice).into_iter().map(RestFilledEntry::Gve).collect();
        let sm = g[this].parent_source_measure.expect("VexFlowMeasure without source measure");
        let mut idx = 0;
        while idx < gv_entries.len() {
            let RestFilledEntry::Gve(gve) = gv_entries[idx] else { unreachable!("ghosts are skipped") };
            let first_note = g[g[gve].notes[0]].source_note;
            let g_notes_start_timestamp = g.sheet.note(first_note).get_absolute_timestamp(&g.sheet);
            let mut g_notes_end_timestamp = Fraction::default();
            for &gn in &g[gve].notes {
                let source = g[gn].source_note;
                let note_end =
                    Fraction::plus(g.sheet.note(source).get_absolute_timestamp(&g.sheet), g.sheet.note(source).length);
                if g_notes_end_timestamp.lt(&note_end) {
                    g_notes_end_timestamp = note_end;
                }
            }
            let gap = match latest_voice_timestamp {
                None => Fraction::minus(g_notes_start_timestamp, g.sheet.source_measures[sm.ix()].absolute_timestamp),
                Some(latest) => Fraction::minus(g_notes_start_timestamp, latest),
            };
            if gap.real_value() > 0.0 {
                let ghosts = Self::create_ghost_gves(g, &gap);
                let n = ghosts.len();
                gv_entries.splice(idx..idx, ghosts);
                idx += n;
            }
            latest_voice_timestamp = Some(g_notes_end_timestamp);
            idx += 1;
        }
        let source = &g.sheet.source_measures[sm.ix()];
        let measure_end_timestamp = Fraction::plus(source.absolute_timestamp, source.duration);
        // a voice without entries: `undefined` latest timestamp makes the length NaN
        let rest_length = latest_voice_timestamp.map(|latest| Fraction::minus(measure_end_timestamp, latest));
        if let Some(rest_length) = rest_length
            && rest_length.real_value() > 0.0
        {
            let ghosts = Self::create_ghost_gves(g, &rest_length);
            gv_entries.extend(ghosts);
        }
        gv_entries
    }

    fn create_ghost_gves(g: &mut GraphicalMusicSheet, duration: &Fraction) -> Vec<RestFilledEntry> {
        vex_flow_converter::ghost_notes(g, duration).into_iter().map(RestFilledEntry::Ghost).collect()
    }

    /// `handleBeam`: collects the voice entries of each beam per voice.
    pub fn handle_beam(
        g: &mut GraphicalMusicSheet,
        this: GraphicalMeasureIx,
        graphical_note: GraphicalNoteIx,
        beam: BeamIx,
    ) {
        if g[this].kind == MeasureKind::MultiRest {
            return;
        }
        let voice_id = Self::voice_id_of(g, graphical_note);
        let parent = g[graphical_note].parent_voice_entry;
        let beams = g.measures[this.ix()].vf.beams.entry(voice_id).or_default();
        let index = match beams.iter().rposition(|(b, _)| *b == beam) {
            Some(i) => i,
            None => {
                beams.push((beam, Vec::new()));
                beams.len() - 1
            }
        };
        if !beams[index].1.contains(&parent) {
            beams[index].1.push(parent);
        }
    }

    /// `handleTuplet`: collects the voice entries of each tuplet per voice (the tuplet is the
    /// note's own, whatever is passed).
    pub fn handle_tuplet(
        g: &mut GraphicalMusicSheet,
        this: GraphicalMeasureIx,
        graphical_note: GraphicalNoteIx,
        _tuplet: TupletIx,
    ) {
        if g[this].kind == MeasureKind::MultiRest {
            return;
        }
        let voice_id = Self::voice_id_of(g, graphical_note);
        let tuplet =
            g.sheet.note(g[graphical_note].source_note).tuplet.expect("VexFlowMeasure.handleTuplet: no tuplet");
        let parent = g[graphical_note].parent_voice_entry;
        let tuplets = g.measures[this.ix()].vf.tuplets.entry(voice_id).or_default();
        let index = match tuplets.iter().rposition(|(t, _)| *t == tuplet) {
            Some(i) => i,
            None => {
                tuplets.push((tuplet, Vec::new()));
                tuplets.len() - 1
            }
        };
        if !tuplets[index].1.contains(&parent) {
            tuplets[index].1.push(parent);
        }
    }

    fn voice_id_of(g: &GraphicalMusicSheet, graphical_note: GraphicalNoteIx) -> i64 {
        let ve = g.sheet.note(g[graphical_note].source_note).voice_entry;
        g.sheet.voice(g.sheet.voice_entry(ve).parent_voice).voice_id() as i64
    }

    fn flat_beam_options(g: &mut GraphicalMusicSheet, beam: BeamId) {
        let rules = &g.sheet.rules;
        if rules.flat_beams {
            let o = &mut g.vf[beam].render_options;
            o.flat_beams = true;
            o.flat_beam_offset = rules.flat_beam_offset;
            o.flat_beam_offset_per_beam = rules.flat_beam_offset_per_beam;
        }
    }

    /// `finalizeBeams()`: the VexFlow beams of the XML beams, then the automatic ones.
    pub fn finalize_beams(g: &mut GraphicalMusicSheet, this: GraphicalMeasureIx) {
        if g[this].kind == MeasureKind::MultiRest {
            return;
        }
        g[this].vf.vfbeams = BTreeMap::new();
        if g[this].is_tab_measure && !g.sheet.rules.tab_beams_rendered {
            return;
        }
        let mut beamed_notes: Vec<NoteId> = Vec::new();
        let all_beams = g[this].vf.beams.clone();
        for (voice_id, beams) in all_beams {
            g[this].vf.vfbeams.entry(voice_id).or_default();
            for (ps_beam, voice_entries) in beams {
                let mut beam_has_quarter_note_or_longer = false;
                for &note in &g.sheet.beam(ps_beam).notes {
                    let n = g.sheet.note(note);
                    if n.length.real_value() >= Fraction::of(1.0, 4.0).real_value()
                        && n.type_length.is_none_or(|t| t.real_value() > 0.125)
                    {
                        beam_has_quarter_note_or_longer = true;
                        break;
                    }
                }
                if beam_has_quarter_note_or_longer {
                    continue; // likely a tremolo, unsupported
                }
                let mut notes: Vec<NoteId> = Vec::new();
                let beam_voice = {
                    let first = g.sheet.beam(ps_beam).notes[0];
                    g.sheet.voice_entry(g.sheet.note(first).voice_entry).parent_voice
                };
                let mut auto_stem_beam = true;
                for &gve in &voice_entries {
                    let ve = g.sheet.voice_entry(g[gve].parent_voice_entry);
                    if ve.parent_voice == beam_voice {
                        auto_stem_beam = ve.wanted_stem_direction == StemDirectionType::Undefined;
                    }
                }
                let mut is_grace_beam = false;
                let mut stem_colors: Vec<String> = Vec::new();
                for &entry in &voice_entries {
                    if let Some(note) = g[entry].vf.vf_stave_note {
                        notes.push(note);
                        beamed_notes.push(note);
                    }
                    let ve = g.sheet.voice_entry(g[entry].parent_voice_entry);
                    if ve.is_grace {
                        is_grace_beam = true;
                    }
                    if let Some(color) = &ve.stem_color
                        && !color.is_empty()
                        && g.sheet.rules.coloring_enabled
                    {
                        stem_colors.push(color.clone());
                    }
                }
                if notes.len() > 1 {
                    let vf_beam = VfBeam::new(&mut g.vf, &notes, auto_stem_beam).expect("new VF.Beam");
                    let breaks = g.sheet.beam(ps_beam).secondary_break_indices.clone();
                    if !breaks.is_empty() {
                        g.vf[vf_beam].break_secondary_at(&breaks);
                    }
                    if is_grace_beam {
                        g.vf[vf_beam].render_options.beam_width = 3.0;
                        g.vf[vf_beam].render_options.partial_beam_length = 4.0;
                    }
                    if stem_colors.len() >= 2 && g.sheet.rules.color_beams {
                        let mut beam_color = Some(stem_colors[0].clone());
                        if stem_colors.iter().any(|c| Some(c) != beam_color.as_ref()) {
                            beam_color = None;
                        }
                        g.vf[vf_beam].set_style(Some(ElementStyle {
                            fill_style: beam_color.clone(),
                            stroke_style: beam_color,
                            ..ElementStyle::default()
                        }));
                    }
                    Self::flat_beam_options(g, vf_beam);
                    g[this].vf.vfbeams.entry(voice_id).or_default().push(vf_beam);
                }
            }
        }
        if g.sheet.rules.auto_beam_notes {
            Self::auto_beam_notes(g, this, &beamed_notes);
        }
    }

    /// `autoBeamNotes(beamedNotes)`: beams runs of unbeamed eighths and shorter between beats,
    /// and tuplets on their own. Adds auto-generated beams to the source model, as OSMD does.
    fn auto_beam_notes(g: &mut GraphicalMusicSheet, this: GraphicalMeasureIx, beamed_notes: &[NoteId]) {
        if !g.sheet.rules.auto_beam_tabs && g[this].is_tab_measure {
            return;
        }
        let mut auto_beam_id = 60.0;
        // (vfStaveNote, sourceNote)
        type LinkedNote = (Option<NoteId>, NoteIx);
        let mut notes_to_auto_beam: Vec<LinkedNote> = Vec::new();
        let mut consecutive_beamable_notes: Vec<LinkedNote> = Vec::new();
        let mut current_tuplet: Option<TupletIx> = None;
        let mut tuplet_notes_to_auto_beam: Vec<LinkedNote> = Vec::new();
        g[this].vf.auto_tuplet_vf_beams = Some(Vec::new());
        let mut separate_auto_beams: Vec<Vec<LinkedNote>> = Vec::new();
        g[this].vf.auto_vf_beams = Some(Vec::new());
        let sm = g[this].parent_source_measure.expect("VexFlowMeasure without source measure");
        let source = &g.sheet.source_measures[sm.ix()];
        let time_signature = source.active_time_signature.unwrap_or(source.duration);
        for se in g[this].staff_entries.clone() {
            for gve in g[se].graphical_voice_entries.clone() {
                let vf_stave_note = g[gve].vf.vf_stave_note;
                let g_note = g[gve].notes[0];
                let source_note = g[g_note].source_note;
                let linked_note: LinkedNote = (vf_stave_note, source_note);
                let is_on_beat =
                    g[se].rel_in_measure_timestamp.expect("staff entry without timestamp").is_on_beat(&time_signature);
                let have_two_or_more_notes_to_beam_already = consecutive_beamable_notes.len() >= 2;
                let note_is_quarter_or_longer = g.sheet.note(source_note).length.real_value()
                    - Fraction::of(1.0, 4.0).real_value()
                    > -Fraction::FLOAT_INACCURACY_TOLERANCE;
                let unbeamable_note = g.sheet.voice_entry(g[gve].parent_voice_entry).is_grace
                    || note_is_quarter_or_longer
                    || vf_stave_note.is_some_and(|n| beamed_notes.contains(&n));
                if unbeamable_note || is_on_beat {
                    if have_two_or_more_notes_to_beam_already {
                        notes_to_auto_beam.append(&mut consecutive_beamable_notes);
                        separate_auto_beams.push(std::mem::take(&mut notes_to_auto_beam));
                    }
                    consecutive_beamable_notes.clear();
                    if unbeamable_note {
                        continue;
                    }
                }
                if let Some(note_tuplet) = g.sheet.note(source_note).tuplet {
                    let mut tuplet_contains_unbeamable_note = false;
                    'outer: for notes in &g.sheet.tuplet(note_tuplet).notes {
                        for &note in notes {
                            let n = g.sheet.note(note);
                            if n.note_type_xml as i32 >= NoteType::Quarter as i32
                                || g.sheet.voice_entry(n.voice_entry).is_grace
                                || n.is_rest() && !g.sheet.rules.auto_beam_options.beam_rests.unwrap_or(false)
                            {
                                tuplet_contains_unbeamable_note = true;
                                break 'outer;
                            }
                        }
                    }
                    match current_tuplet {
                        None => current_tuplet = Some(note_tuplet),
                        Some(current) if current != note_tuplet => {
                            if tuplet_notes_to_auto_beam.len() > 1 {
                                Self::auto_tuplet_beam(g, this, &tuplet_notes_to_auto_beam, &mut auto_beam_id);
                            }
                            tuplet_notes_to_auto_beam.clear();
                            current_tuplet = Some(note_tuplet);
                        }
                        _ => {}
                    }
                    if !tuplet_contains_unbeamable_note {
                        tuplet_notes_to_auto_beam.push(linked_note);
                    }
                    continue;
                }
                current_tuplet = None;
                consecutive_beamable_notes.push(linked_note);
            }
        }
        if tuplet_notes_to_auto_beam.len() >= 2 {
            Self::auto_tuplet_beam(g, this, &tuplet_notes_to_auto_beam, &mut auto_beam_id);
        }
        if consecutive_beamable_notes.len() >= 2 {
            notes_to_auto_beam.append(&mut consecutive_beamable_notes);
            separate_auto_beams.push(notes_to_auto_beam);
        }
        let options = g.sheet.rules.auto_beam_options.clone();
        let mut config = BeamConfig {
            beam_middle_only: options.beam_middle_rests_only.unwrap_or(false),
            beam_rests: options.beam_rests.unwrap_or(false),
            maintain_stem_directions: options.maintain_stem_directions.unwrap_or(false),
            ..BeamConfig::default()
        };
        if let Some(groups) = &options.groups
            && !groups.is_empty()
        {
            config.groups = groups.iter().map(|f| VfFraction::new(f[0], f[1])).collect();
        }
        for notes_for_separate_auto_beam in separate_auto_beams {
            let beam_vf_notes: Vec<NoteId> = notes_for_separate_auto_beam
                .iter()
                .map(|(n, _)| n.expect("VexFlowMeasure.autoBeamNotes: note without vfStaveNote"))
                .collect();
            let new_beams =
                VfBeam::generate_beams(&mut g.vf, &beam_vf_notes, config.clone()).expect("VF.Beam.generateBeams");
            for vf_beam in new_beams {
                Self::flat_beam_options(g, vf_beam);
                g[this].vf.auto_vf_beams.get_or_insert_default().push(vf_beam);
            }
        }
    }

    fn auto_tuplet_beam(
        g: &mut GraphicalMusicSheet,
        this: GraphicalMeasureIx,
        tuplet_notes: &[(Option<NoteId>, NoteIx)],
        auto_beam_id: &mut f64,
    ) {
        let beam_vf_notes: Vec<NoteId> =
            tuplet_notes.iter().map(|(n, _)| n.expect("VexFlowMeasure.autoBeamNotes: no vfStaveNote")).collect();
        let vf_beam = VfBeam::new(&mut g.vf, &beam_vf_notes, true).expect("new VF.Beam");
        Self::flat_beam_options(g, vf_beam);
        g[this].vf.auto_tuplet_vf_beams.get_or_insert_default().push(vf_beam);
        let mut osmd_beam = SourceBeam::new(*auto_beam_id, 0.0);
        *auto_beam_id += 1.0;
        osmd_beam.auto_generated = true;
        let osmd_beam = g.sheet.push_beam(osmd_beam);
        for &(_, note) in tuplet_notes {
            SourceBeam::add_note_to_beam(&mut g.sheet, osmd_beam, Some(note));
        }
    }

    /// `finalizeTuplets()`: one VexFlow tuplet per collected tuplet with two notes or more.
    pub fn finalize_tuplets(g: &mut GraphicalMusicSheet, this: GraphicalMeasureIx) {
        if g[this].kind == MeasureKind::MultiRest {
            return;
        }
        g[this].vf.vftuplets = BTreeMap::new();
        let all = g[this].vf.tuplets.clone();
        for (voice_id, builders) in all {
            g[this].vf.vftuplets.entry(voice_id).or_default();
            for (tuplet, tuplet_voice_entries) in builders {
                let tuplet_stave_notes: Vec<NoteId> = tuplet_voice_entries
                    .iter()
                    .map(|&gve| g[gve].vf.vf_stave_note.expect("tuplet voice entry without vfStaveNote"))
                    .collect();
                if tuplet_stave_notes.len() <= 1 {
                    continue; // OSMD logs "Tuplet with no notes!"
                }
                let rules = &g.sheet.rules;
                let t = g.sheet.tuplet(tuplet);
                let notes_occupied = g.sheet.note(t.notes[0][0]).normal_notes;
                let bracketed = t.should_be_bracketed(
                    &g.sheet,
                    rules.tuplets_bracketed_use_xml_value,
                    rules.tuplets_bracketed,
                    rules.triplets_bracketed,
                    g[this].is_tab_measure,
                    rules.tab_tuplets_bracketed,
                );
                let mut location = VfTuplet::LOCATION_TOP;
                if t.tuplet_label_number_placement == Some(PlacementEnum::Below) {
                    location = VfTuplet::LOCATION_BOTTOM;
                }
                let mut y_offset = 0.0;
                if g[this].is_tab_measure {
                    y_offset = rules.tab_tuplet_y_offset_bottom * 10.0;
                    if location == VfTuplet::LOCATION_TOP {
                        y_offset = rules.tab_tuplet_y_offset_top * -10.0;
                        let first_note = g.sheet.note(t.notes[0][0]);
                        if first_note.has_tab_effects() {
                            y_offset -= rules.tab_tuplet_y_offset_effects * 10.0;
                        }
                    }
                }
                let options = TupletOptions {
                    bracketed: Some(bracketed),
                    location: Some(location),
                    notes_occupied,
                    num_notes: Some(t.tuplet_label_number),
                    ratioed: Some(t.ratioed),
                    y_offset: Some(y_offset),
                    ..TupletOptions::default()
                };
                let vftuplet = VfTuplet::new(&mut g.vf, &tuplet_stave_notes, options).expect("new VF.Tuplet");
                g[this].vf.vftuplets.entry(voice_id).or_default().push(vftuplet);
            }
        }
    }

    /// Empty in VexFlow.
    pub fn layout_staff_entry(_g: &mut GraphicalMusicSheet, _this: GraphicalMeasureIx, _gse: GraphicalStaffEntryIx) {}

    /// `graphicalMeasureCreatedCalculations()`: the VexFlow notes (grace note groups, in-measure
    /// clefs), beams, tuplets, voices with ghost notes for the gaps, fingerings, string
    /// numbers, arpeggios, stem directions, articulations and ornaments.
    pub fn graphical_measure_created_calculations(g: &mut GraphicalMusicSheet, this: GraphicalMeasureIx) {
        match g[this].kind {
            MeasureKind::MultiRest => return,
            MeasureKind::Tab => return Self::tab_graphical_measure_created_calculations(g, this),
            MeasureKind::Normal => {}
        }
        let mut grace_g_voice_entries_before: Vec<GraphicalVoiceEntryIx> = Vec::new();
        let mut grace_g_voice_entries_added: Vec<GraphicalVoiceEntryIx> = Vec::new();
        for gse in g[this].staff_entries.clone() {
            let mut grace_slur = false;
            grace_g_voice_entries_before = Vec::new();
            for gve in g[gse].graphical_voice_entries.clone() {
                let ve = g.sheet.voice_entry(g[gve].parent_voice_entry);
                if ve.is_grace {
                    grace_g_voice_entries_before.push(gve);
                    grace_g_voice_entries_added.push(gve);
                    if !grace_slur {
                        grace_slur = ve.grace_slur;
                    }
                    continue;
                }
                let vf_stave_note = vex_flow_converter::stave_note(g, gve);
                g[gve].vf.vf_stave_note = Some(vf_stave_note);
                if !grace_g_voice_entries_before.is_empty() {
                    let mut grace_notes = Vec::new();
                    for (i, &gve_grace) in grace_g_voice_entries_before.iter().enumerate() {
                        let slash = g.sheet.voice_entry(g[gve_grace].parent_voice_entry).grace_note_slash;
                        // more than one slash looks wrong
                        g[gve_grace].grace_slash = Some(if i > 0 { false } else { slash });
                        let grace_note = vex_flow_converter::stave_note(g, gve_grace);
                        g[gve_grace].vf.vf_stave_note = Some(grace_note);
                        grace_notes.push(grace_note);
                    }
                    let mut group =
                        GraceNoteGroup::new(&mut g.vf, &grace_notes, grace_slur).expect("new VF.GraceNoteGroup");
                    let mut x_margin = g.sheet.rules.grace_note_group_x_margin;
                    if grace_notes.len() > 1 {
                        x_margin /= 3.0;
                    }
                    if let ModifierKind::GraceNoteGroup(group) = &mut group.kind {
                        group.spacing = Some(x_margin * 10.0);
                    }
                    let group = g.vf.add_modifier(group);
                    VfNote::add_modifier(&mut g.vf, vf_stave_note, group, 0);
                    grace_g_voice_entries_before = Vec::new();
                }
            }
        }
        // grace notes at the end of the measure
        for &grace_gve in &grace_g_voice_entries_before {
            let note = vex_flow_converter::stave_note(g, grace_gve);
            g[grace_gve].vf.vf_stave_note = Some(note);
            let ve = g[grace_gve].parent_voice_entry;
            g.sheet.voice_entry_mut(ve).grace_after_main_note = true;
        }
        Self::finalize_beams(g, this);
        Self::finalize_tuplets(g, this);
        let voices = Self::get_voices_within_measure(g, this);
        if g.sheet.rules.render_fingerings {
            for gse in g[this].staff_entries.clone() {
                GraphicalStaffEntry::set_modifier_x_offsets(g, gse);
            }
        }
        let sm = g[this].parent_source_measure.expect("VexFlowMeasure without source measure");
        for voice in voices {
            let time = g.sheet.source_measures[sm.ix()].active_time_signature.expect("measure without time signature");
            let vf_voice = Self::new_vf_voice(g, time.denominator(), time.numerator());
            let voice_id = g.sheet.voice(voice).voice_id() as i64;
            g[this].vf.vf_voices.insert(voice_id, vf_voice);
            let rest_filled_entries = Self::get_rest_filled_vex_flow_stave_notes_per_voice(g, this, voice);
            for entry in rest_filled_entries {
                let gve = match entry {
                    RestFilledEntry::Ghost(ghost) => {
                        Self::fix_zero_tick_denominator(g, ghost);
                        VfVoice::add_tickable(&mut g.vf, vf_voice, ghost).expect("VF.Voice.addTickable");
                        continue;
                    }
                    RestFilledEntry::Gve(gve) => gve,
                };
                let ve = g.sheet.voice_entry(g[gve].parent_voice_entry);
                if ve.is_grace && !ve.grace_after_main_note {
                    continue;
                }
                let vf_stave_note = g[gve].vf.vf_stave_note.expect("voice entry without vfStaveNote");
                Self::fix_zero_tick_denominator(g, vf_stave_note);
                if let Some(&first) = g[gve].notes.first()
                    && g.sheet.note(g[first].source_note).tuplet.is_some()
                {
                    let graphical_length = g[first].graphical_note_length;
                    let ticks = &mut g.vf[vf_stave_note].ticks;
                    ticks.numerator = graphical_length.numerator() * RESOLUTION;
                    ticks.denominator = graphical_length.denominator();
                    ticks.simplify();
                }
                if let Some(vfse) = g[gve].parent_staff_entry
                    && let Some(clef_before) = g[vfse].vf.vf_clef_before
                {
                    if let Some(&first) = g[gve].notes.first()
                        && !g.sheet.note(g[first].source_note).print_object
                    {
                        let clef_color = g
                            .sheet
                            .rules
                            .default_color_music
                            .clone()
                            .filter(|c| !c.is_empty())
                            .unwrap_or("#000000".into());
                        g.vf[clef_before].set_style(Some(ElementStyle {
                            fill_style: Some(clef_color.clone()),
                            stroke_style: Some(clef_color),
                            ..ElementStyle::default()
                        }));
                    }
                    let clef_modifier = NoteSubGroup::new(&mut g.vf, &[clef_before]).expect("new VF.NoteSubGroup");
                    let clef_modifier = g.vf.add_modifier(clef_modifier);
                    VfNote::add_modifier(&mut g.vf, vf_stave_note, clef_modifier, 0);
                }
                let invisible = g[gve].notes.first().is_none_or(|&n| !g.sheet.note(g[n].source_note).print_object);
                if invisible {
                    VfVoice::add_tickable(&mut g.vf, vf_voice, vf_stave_note).expect("VF.Voice.addTickable");
                    continue;
                }
                if g.sheet.rules.render_fingerings {
                    let position = g.sheet.rules.fingering_position;
                    if position == PlacementEnum::Left || position == PlacementEnum::Right {
                        Self::create_fingerings(g, this, gve);
                    }
                    Self::create_string_number(g, gve);
                }
                Self::create_arpeggio(g, gve);
                VfVoice::add_tickable(&mut g.vf, vf_voice, vf_stave_note).expect("VF.Voice.addTickable");
            }
        }
        Self::set_stem_direction_from_vex_flow(g, this);
        for grace_gve in grace_g_voice_entries_added {
            Self::create_fingerings(g, this, grace_gve);
            Self::create_string_number(g, grace_gve);
            Self::create_arpeggio(g, grace_gve);
        }
        Self::create_articulations(g, this);
        Self::create_ornaments(g, this);
    }

    fn new_vf_voice(g: &mut GraphicalMusicSheet, beat_value: f64, num_beats: f64) -> VfVoiceId {
        let mut voice = VfVoice::new(VoiceTime { num_beats, beat_value, resolution: RESOLUTION });
        voice.set_mode(VoiceMode::Soft);
        g.vf.add_voice(voice)
    }

    fn fix_zero_tick_denominator(g: &mut GraphicalMusicSheet, note: NoteId) {
        if g.vf[note].get_ticks().denominator == 0.0 {
            g.vf[note].ticks.denominator = 1.0;
        }
    }

    /// `VexFlowTabMeasure.graphicalMeasureCreatedCalculations`.
    fn tab_graphical_measure_created_calculations(g: &mut GraphicalMusicSheet, this: GraphicalMeasureIx) {
        for gse in g[this].staff_entries.clone() {
            for gve in g[gse].graphical_voice_entries.clone() {
                let source = g[g[gve].notes[0]].source_note;
                if g.sheet.note(source).is_rest() {
                    let length = g.sheet.note(source).length;
                    let ghost_notes = vex_flow_converter::ghost_notes(g, &length);
                    g[gve].vf.vf_stave_note = Some(ghost_notes[0]);
                    g[gve].vf.vf_ghost_notes = Some(ghost_notes);
                } else {
                    let note = vex_flow_converter::create_tab_note(g, gve);
                    g[gve].vf.vf_stave_note = Some(note);
                }
            }
        }
        Self::finalize_tuplets(g, this);
        let voices = Self::get_voices_within_measure(g, this);
        let sm = g[this].parent_source_measure.expect("VexFlowTabMeasure without source measure");
        for voice in voices {
            let duration = g.sheet.source_measures[sm.ix()].duration;
            let vf_voice = Self::new_vf_voice(g, duration.denominator(), duration.numerator());
            let voice_id = g.sheet.voice(voice).voice_id() as i64;
            g[this].vf.vf_voices.insert(voice_id, vf_voice);
            for entry in Self::get_rest_filled_vex_flow_stave_notes_per_voice(g, this, voice) {
                let gve = match entry {
                    RestFilledEntry::Ghost(ghost) => {
                        VfVoice::add_tickable(&mut g.vf, vf_voice, ghost).expect("VF.Voice.addTickable");
                        continue;
                    }
                    RestFilledEntry::Gve(gve) => gve,
                };
                let ve = g.sheet.voice_entry(g[gve].parent_voice_entry);
                if ve.is_grace && !ve.grace_after_main_note {
                    continue;
                }
                let tickables: Vec<NoteId> = match &g[gve].vf.vf_ghost_notes {
                    Some(ghosts) => ghosts.clone(),
                    None => vec![g[gve].vf.vf_stave_note.expect("voice entry without vfStaveNote")],
                };
                let invisible = g[gve].notes.first().is_none_or(|&n| !g.sheet.note(g[n].source_note).print_object);
                if !invisible
                    && let Some(arpeggio) = g.sheet.voice_entry(g[gve].parent_voice_entry).arpeggio
                    && g[gve].notes.len() > 1
                {
                    {
                        let type_ =
                            vex_flow_converter::stroke_type_from_arpeggio_type(g.sheet.arpeggio(arpeggio).type_);
                        let stroke = Stroke::new(
                            type_,
                            StrokeOptions { all_voices: Some(g.sheet.rules.arpeggios_go_across_voices) },
                        );
                        if g.sheet.rules.render_arpeggios {
                            let stroke = g.vf.add_modifier(stroke);
                            let note = g[gve].vf.vf_stave_note.expect("voice entry without vfStaveNote");
                            VfNote::add_stroke(&mut g.vf, note, 0, stroke);
                        }
                    }
                }
                for tickable in tickables {
                    VfVoice::add_tickable(&mut g.vf, vf_voice, tickable).expect("VF.Voice.addTickable");
                }
            }
        }
    }

    fn create_arpeggio(g: &mut GraphicalMusicSheet, gve: GraphicalVoiceEntryIx) {
        let Some(arpeggio) = g.sheet.voice_entry(g[gve].parent_voice_entry).arpeggio else { return };
        if g[gve].notes.len() > 1 {
            let type_ = vex_flow_converter::stroke_type_from_arpeggio_type(g.sheet.arpeggio(arpeggio).type_);
            let stroke =
                Stroke::new(type_, StrokeOptions { all_voices: Some(g.sheet.rules.arpeggios_go_across_voices) });
            if g.sheet.rules.render_arpeggios {
                let stroke = g.vf.add_modifier(stroke);
                let note = g[gve].vf.vf_stave_note.expect("voice entry without vfStaveNote");
                VfNote::add_stroke(&mut g.vf, note, 0, stroke);
            }
        }
        // else: OSMD logs that an arpeggio across voice entries is not supported
    }

    fn set_stem_direction_from_vex_flow(g: &mut GraphicalMusicSheet, this: GraphicalMeasureIx) {
        for gse in g[this].staff_entries.clone() {
            for gve in g[gse].graphical_voice_entries.clone() {
                for gnote in g[gve].notes.clone() {
                    let Some((vfnote, _)) = g[gnote].vf.vfnote else { continue };
                    let dir = g.vf[vfnote].get_stem_direction();
                    let ve = g[gve].parent_voice_entry;
                    if dir == Stem::UP {
                        g.sheet.voice_entry_mut(ve).stem_direction = StemDirectionType::Up;
                    } else if dir == Stem::DOWN {
                        g.sheet.voice_entry_mut(ve).stem_direction = StemDirectionType::Down;
                    }
                }
            }
        }
    }

    fn create_articulations(g: &mut GraphicalMusicSheet, this: GraphicalMeasureIx) {
        for gse in g[this].staff_entries.clone() {
            for gve in g[gse].graphical_voice_entries.clone() {
                let vf_stave_note = g[gve].vf.vf_stave_note;
                let first = g[gve].notes[0];
                vex_flow_converter::generate_articulations(g, vf_stave_note, first);
            }
        }
    }

    fn create_ornaments(g: &mut GraphicalMusicSheet, this: GraphicalMeasureIx) {
        for gse in g[this].staff_entries.clone() {
            for gve in g[gse].graphical_voice_entries.clone() {
                let vf_stave_note = g[gve].vf.vf_stave_note;
                let source = g[g[gve].notes[0]].source_note;
                let ve = g.sheet.note(source).voice_entry;
                if let Some(container) = g.sheet.voice_entry(ve).ornament_container.clone() {
                    // only a voice entry with ornaments reads it (JS)
                    let vf_stave_note = vf_stave_note.expect("voice entry without vfStaveNote");
                    vex_flow_converter::generate_ornaments(g, vf_stave_note, &container);
                }
            }
        }
    }

    /// `createFingerings`: VexFlow fingerings left/right of the notes, or above/below (as
    /// string numbers without circle outside the staff).
    fn create_fingerings(g: &mut GraphicalMusicSheet, this: GraphicalMeasureIx, gve: GraphicalVoiceEntryIx) {
        if g[this].kind == MeasureKind::MultiRest {
            return;
        }
        let notes = g[gve].notes.clone();
        let number_of_fingerings =
            notes.iter().filter(|&&n| g.sheet.note(g[n].source_note).fingering.is_some()).count();
        let fingering_instructions: Vec<TechnicalInstructionIx> = g
            .sheet
            .voice_entry(g[gve].parent_voice_entry)
            .technical_instructions
            .iter()
            .copied()
            .filter(|&t| g.sheet.technical_instruction(t).type_ == TechnicalInstructionType::Fingering)
            .collect();
        if fingering_instructions.len() > number_of_fingerings {
            // several instructions per note (e.g. Sibelius)
            let mut unassigned_fingering_index = 0;
            for &note in &notes {
                let source = g[note].source_note;
                if g.sheet.note(source).fingering.is_none() {
                    if unassigned_fingering_index > fingering_instructions.len() as i64 - 1 {
                        break;
                    }
                    g.sheet.note_mut(source).fingering =
                        Some(fingering_instructions[unassigned_fingering_index as usize]);
                    unassigned_fingering_index += 1;
                } else {
                    unassigned_fingering_index += 1;
                }
            }
        }
        let mut fingering_index: i64 = -1;
        let vf_stave_note = g[gve].vf.vf_stave_note;
        // only notes with a fingering/string read it (JS)
        for &note in &notes {
            let Some(fingering) = g.sheet.note(g[note].source_note).fingering else {
                fingering_index += 1;
                continue;
            };
            fingering_index += 1;
            let fingering_instruction = g.sheet.technical_instruction(fingering).clone();
            let rules = &g.sheet.rules;
            // `undefined` placements fall to the default (left) branch
            let mut fingering_position = Some(rules.fingering_position);
            if rules.fingering_position_grace == PlacementEnum::AboveOrBelow {
                if Self::is_upper_staff_of_instrument(g, this) {
                    fingering_position = Some(PlacementEnum::Above);
                } else if Self::is_lower_staff_of_instrument(g, this) {
                    fingering_position = Some(PlacementEnum::Below);
                }
            }
            if fingering_instruction.placement != Some(PlacementEnum::NotYetDefined) {
                fingering_position = fingering_instruction.placement;
            }
            let mut offset_x = rules.fingering_offset_x;
            let base_offset = g[note].base_fingering_x_offset.unwrap_or(f64::NAN);
            let modifier_position = match fingering_position {
                Some(PlacementEnum::Right) => {
                    offset_x += base_offset * UNIT_IN_PIXELS;
                    ModifierPosition::Right
                }
                Some(PlacementEnum::Above) => ModifierPosition::Above,
                Some(PlacementEnum::Below) => ModifierPosition::Below,
                Some(PlacementEnum::NotYetDefined) => {
                    let gse = g[gve].parent_staff_entry.expect("voice entry without staff entry");
                    let sse = g[gse].source_staff_entry.expect("staff entry without source");
                    let staff = g.sheet.source_staff_entry(sse).parent_staff.expect("staff entry without staff");
                    if notes.len() > 1 || g[gse].graphical_voice_entries.len() > 1 {
                        ModifierPosition::Left
                    } else if g.sheet.staff(staff).id_in_music_sheet == Some(0) {
                        fingering_position = Some(PlacementEnum::Above);
                        ModifierPosition::Above
                    } else {
                        fingering_position = Some(PlacementEnum::Below);
                        ModifierPosition::Below
                    }
                }
                _ => {
                    offset_x -= base_offset * UNIT_IN_PIXELS;
                    ModifierPosition::Left
                }
            };
            let mut fret_finger = FretHandFinger::new(&fingering_instruction.value);
            fret_finger.set_position(modifier_position);
            FretHandFinger::set_offset_x(&mut fret_finger, offset_x);
            let above = fingering_position == Some(PlacementEnum::Above);
            if above || fingering_position == Some(PlacementEnum::Below) {
                let offset_y_sign = if above { -1.0 } else { 1.0 };
                let ordering = if above {
                    fingering_index as f64
                } else {
                    number_of_fingerings as f64 - 1.0 - fingering_index as f64
                };
                if g.sheet.rules.fingering_inside_stafflines && number_of_fingerings > 1 {
                    let per_fingering_shift = fret_finger.get_width() / 2.0;
                    let shift_count = number_of_fingerings as f64 * 2.5;
                    FretHandFinger::set_offset_y(
                        &mut fret_finger,
                        offset_y_sign * (ordering + shift_count) * per_fingering_shift,
                    );
                } else if !g.sheet.rules.fingering_inside_stafflines {
                    let mut string_number = StringNumber::new(&fingering_instruction.value);
                    StringNumber::set_radius(&mut string_number, 0.0);
                    string_number.set_position(modifier_position);
                    let width = string_number.get_width();
                    StringNumber::set_offset_y(&mut string_number, offset_y_sign * ordering * width * 2.0 / 3.0);
                    let string_number = g.vf.add_modifier(string_number);
                    VfNote::add_modifier(
                        &mut g.vf,
                        vf_stave_note.expect("voice entry without vfStaveNote"),
                        string_number,
                        fingering_index as usize,
                    );
                    continue;
                }
            }
            let fret_finger = g.vf.add_modifier(fret_finger);
            VfNote::add_modifier(
                &mut g.vf,
                vf_stave_note.expect("voice entry without vfStaveNote"),
                fret_finger,
                fingering_index as usize,
            );
        }
    }

    /// `createStringNumber`: classical string numbers (roman numerals).
    fn create_string_number(g: &mut GraphicalMusicSheet, gve: GraphicalVoiceEntryIx) {
        if !g.sheet.rules.render_string_numbers_classical {
            return;
        }
        let notes = g[gve].notes.clone();
        let vf_stave_note = g[gve].vf.vf_stave_note;
        // only notes with a fingering/string read it (JS)
        for (string_index, &note) in notes.iter().enumerate() {
            let Some(instruction) = g.sheet.note(g[note].source_note).string_instruction else { continue };
            let value = g.sheet.technical_instruction(instruction).value.clone();
            let string_number = match value.as_str() {
                "1" => "I",
                "2" => "II",
                "3" => "III",
                "4" => "IV",
                "5" => "V",
                "6" => "VI",
                other => other,
            };
            let mut vf_string_number = StringNumber::new(string_number);
            StringNumber::set_radius(&mut vf_string_number, 0.0);
            let offset_y = -g.sheet.rules.string_number_offset_y;
            let gse = g[gve].parent_staff_entry.expect("voice entry without staff entry");
            if notes.len() > 1 || g[gse].graphical_voice_entries.len() > 1 {
                let base = g[note].base_string_number_x_offset.unwrap_or(f64::NAN);
                StringNumber::set_offset_x(&mut vf_string_number, base * 13.0);
                vf_string_number.set_position(ModifierPosition::Right);
            } else {
                vf_string_number.set_position(ModifierPosition::Above);
            }
            StringNumber::set_offset_y(&mut vf_string_number, offset_y);
            let vf_string_number = g.vf.add_modifier(vf_string_number);
            VfNote::add_modifier(
                &mut g.vf,
                vf_stave_note.expect("voice entry without vfStaveNote"),
                vf_string_number,
                string_index,
            );
        }
    }

    /// `lineTo(top, lineType, xShift)`: a connector from `top`'s stave to this one.
    pub fn line_to(
        g: &mut GraphicalMusicSheet,
        this: GraphicalMeasureIx,
        top: GraphicalMeasureIx,
        line_type: Option<ConnectorType>,
        x_shift: f64,
    ) {
        let mut connector = StaveConnector::new(Self::stave(g, top), Self::stave(g, this));
        if let Some(t) = line_type {
            connector.set_type(t);
        }
        if x_shift != 0.0 {
            connector.set_x_shift(x_shift);
        }
        g[this].vf.connectors.push(connector);
    }

    /// `updateInstructionWidth()`: begin/end instruction widths from the stave modifiers.
    pub fn update_instruction_width(g: &mut GraphicalMusicSheet, this: GraphicalMeasureIx) {
        let stave_ix = Self::stave(g, this);
        let stave = &mut g.vf[stave_ix];
        let mut mods = std::mem::take(&mut stave.modifiers);
        let mut vf_begin_instructions_width = 0.0;
        let mut vf_end_instructions_width = 0.0;
        for m in &mut mods {
            if m.get_position() == StavePosition::Begin {
                vf_begin_instructions_width += m.get_width(stave) + m.get_padding(stave, None);
            } else if m.get_position() == StavePosition::End {
                vf_end_instructions_width += m.get_width(stave) + m.get_padding(stave, None);
            }
        }
        stave.modifiers = mods;
        g[this].begin_instructions_width = vf_begin_instructions_width / UNIT_IN_PIXELS;
        g[this].end_instructions_width = vf_end_instructions_width / UNIT_IN_PIXELS;
    }

    /// `addStaveTie(stavetie, graphicalTie)`.
    pub fn add_stave_tie(
        g: &mut GraphicalMusicSheet,
        this: GraphicalMeasureIx,
        mut stavetie: StaveTie,
        graphical_tie: GraphicalTieIx,
    ) {
        let tie = g[graphical_tie].tie;
        if g.sheet.tie(tie).tie_direction == PlacementEnum::Below {
            stavetie.set_direction(Some(1.0));
        }
        g[this].vf.vf_ties.push(stavetie);
        let index = g[this].vf.vf_ties.len() - 1;
        g[graphical_tie].vf.vf_tie = Some((this, index));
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

    mod vexflow {
        use super::*;
        use crate::musical_score::graphical::graphical_music_sheet::test_support::graphical_sheet_from_musicxml;
        use crate::musical_score::graphical::music_sheet_calculator::MusicSheetCalculator;
        use crate::musical_score::voice_data::instructions::key_instruction::KeyEnum;
        use pauta_engrave::formatter::Formatter;

        thread_local! { static AUTO_BEAM: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }

        fn score(measures: &[&str]) -> String {
            let mut body = String::new();
            for (i, m) in measures.iter().enumerate() {
                let attributes = if i == 0 {
                    "<attributes><divisions>2</divisions><key><fifths>2</fifths></key>\
                     <time><beats>4</beats><beat-type>4</beat-type></time><clef><sign>G</sign><line>2</line></clef></attributes>"
                } else {
                    ""
                };
                body += &format!(r#"<measure number="{}">{attributes}{m}</measure>"#, i + 1);
            }
            format!(
                r#"<?xml version="1.0" encoding="UTF-8"?><score-partwise version="3.1"><part-list><score-part id="P1"><part-name>P</part-name></score-part></part-list><part id="P1">{body}</part></score-partwise>"#
            )
        }

        fn note(step: &str, octave: i32, duration: u32, type_: &str, extra: &str) -> String {
            format!(
                "<note><pitch><step>{step}</step><octave>{octave}</octave></pitch><duration>{duration}</duration>{extra}<type>{type_}</type></note>"
            )
        }

        /// The graphical measures of the score, with the calculator's per-note beam and tuplet
        /// hooks run (`handleBeam`, `handleTuplet`), then `graphicalMeasureCreatedCalculations`.
        fn measures(xml: &str) -> (GraphicalMusicSheet, Vec<GraphicalMeasureIx>) {
            let mut g = graphical_sheet_from_musicxml(xml);
            let mut calc = MusicSheetCalculator::default();
            calc.initialize(&mut g);
            g.sheet.rules.auto_beam_notes = AUTO_BEAM.with(|a| a.get());
            let measures: Vec<GraphicalMeasureIx> = g.measure_list.iter().map(|r| r[0].unwrap()).collect();
            for &m in &measures {
                for se in g[m].staff_entries.clone() {
                    for gve in g[se].graphical_voice_entries.clone() {
                        for gn in g[gve].notes.clone() {
                            let n = g.sheet.note(g[gn].source_note).clone();
                            if let Some(beam) = n.beam {
                                GraphicalMeasure::handle_beam(&mut g, m, gn, beam);
                            }
                            if let Some(tuplet) = n.tuplet {
                                GraphicalMeasure::handle_tuplet(&mut g, m, gn, tuplet);
                            }
                        }
                    }
                }
                GraphicalMeasure::graphical_measure_created_calculations(&mut g, m);
            }
            (g, measures)
        }

        #[test]
        fn begin_instructions_width_sums_the_stave_modifiers() {
            let (mut g, ms) = measures(&score(&[&note("C", 5, 8, "whole", "")]));
            let m = ms[0];
            GraphicalMeasure::reset_layout(&mut g, m);
            let empty = g[m].begin_instructions_width;
            GraphicalMeasure::add_clef_at_begin(&mut g, m, &ClefInstruction::default());
            let with_clef = g[m].begin_instructions_width;
            let key = KeyInstruction::new(2, Some(KeyEnum::Major));
            GraphicalMeasure::add_key_at_begin(&mut g, m, &key, None, &ClefInstruction::default());
            let with_key = g[m].begin_instructions_width;
            assert!(empty < with_clef && with_clef < with_key, "{empty} {with_clef} {with_key}");
            // a fresh stave has only its begin barline (NONE): no width, 5 px padding
            assert_eq!(empty, 0.5);
            let stave = GraphicalMeasure::get_vf_stave(&g, m);
            assert_eq!(g.vf[stave].clef, "treble");
            GraphicalMeasure::set_width(&mut g, m, 20.0);
            assert_eq!(g.vf[stave].width, 200.0);
        }

        #[test]
        fn ghost_notes_fill_the_gaps_of_a_voice() {
            // voice 2 has one quarter on beat 2
            let m = [
                note("C", 5, 4, "half", "<voice>1</voice>"),
                note("C", 5, 4, "half", "<voice>1</voice>"),
                "<backup><duration>8</duration></backup><forward><duration>2</duration><voice>2</voice></forward>"
                    .to_string(),
                note("E", 4, 2, "quarter", "<voice>2</voice>"),
            ]
            .concat();
            let (mut g, ms) = measures(&score(&[&m]));
            let voices = GraphicalMeasure::get_voices_within_measure(&g, ms[0]);
            assert_eq!(g.sheet.source_measures[0].duration.real_value(), 1.0);
            assert_eq!(voices.len(), 2);
            let filled = GraphicalMeasure::get_rest_filled_vex_flow_stave_notes_per_voice(&mut g, ms[0], voices[1]);
            let kinds: Vec<&str> = filled
                .iter()
                .map(|e| match e {
                    RestFilledEntry::Gve(_) => "gve",
                    RestFilledEntry::Ghost(_) => "ghost",
                })
                .collect();
            // a quarter ghost before, the note, a half ghost after
            assert_eq!(kinds, vec!["ghost", "gve", "ghost"]);
            let RestFilledEntry::Ghost(after) = filled[2] else { unreachable!() };
            assert_eq!(g.vf[after].get_duration(), "h");
            // both voices are VexFlow voices with the whole measure's ticks
            assert_eq!(g[ms[0]].vf.vf_voices.len(), 2);
            let counts: Vec<usize> = g[ms[0]].vf.vf_voices.values().map(|&v| g.vf[v].get_tickables().len()).collect();
            assert_eq!(counts, vec![2, 3]);
        }

        #[test]
        fn xml_beams_auto_beams_and_tuplets() {
            AUTO_BEAM.with(|a| a.set(true));
            let beam = |b: &str| format!("<beam number=\"1\">{b}</beam>");
            let m1 = [
                note("C", 5, 1, "eighth", "").replace("</type>", &format!("</type>{}", beam("begin"))),
                note("D", 5, 1, "eighth", "").replace("</type>", &format!("</type>{}", beam("end"))),
                // unbeamed eighths on beat 2: auto-beamed
                note("E", 5, 1, "eighth", ""),
                note("F", 5, 1, "eighth", ""),
                note("G", 5, 4, "half", ""),
            ]
            .concat();
            let triplet = |b: &str| {
                note("A", 4, 1, "eighth", "")
                    .replace(
                        "<type>",
                        "<time-modification><actual-notes>3</actual-notes><normal-notes>2</normal-notes></time-modification><type>",
                    )
                    .replace("</note>", &format!("<notations><tuplet type=\"{b}\"/></notations></note>"))
            };
            let m2 = [
                triplet("start"),
                note("A", 4, 1, "eighth", "").replace(
                    "<type>",
                    "<time-modification><actual-notes>3</actual-notes><normal-notes>2</normal-notes></time-modification><type>",
                ),
                triplet("stop"),
                note("B", 4, 6, "half", "<dot/>"),
            ]
            .concat();
            let (g, ms) = measures(&score(&[&m1, &m2]));
            let part = &g[ms[0]].vf;
            assert_eq!(part.vfbeams.values().map(Vec::len).sum::<usize>(), 1);
            assert_eq!(part.auto_vf_beams.as_ref().map(Vec::len), Some(1));
            assert_eq!(g.vf[part.auto_vf_beams.as_ref().unwrap()[0]].get_notes().len(), 2);
            let part = &g[ms[1]].vf;
            assert_eq!(part.vftuplets.values().map(Vec::len).sum::<usize>(), 1);
            let t = part.vftuplets.values().next().unwrap()[0];
            assert_eq!(g.vf[t].num_notes, 3.0);
            assert_eq!(g.vf[t].notes_occupied, 2.0);
            // VexFlow chose the stems; OSMD reads them back into the source model
            let gve = g[g[ms[0]].staff_entries[4]].graphical_voice_entries[0];
            assert_eq!(g.sheet.voice_entry(g[gve].parent_voice_entry).stem_direction, StemDirectionType::Down);
        }

        #[test]
        fn format_runs_the_shared_formatter_over_the_note_width() {
            let m =
                [note("C", 5, 2, "quarter", ""), note("D", 5, 2, "quarter", ""), note("E", 5, 4, "half", "")].concat();
            let (mut g, ms) = measures(&score(&[&m]));
            let m = ms[0];
            let voices: Vec<VfVoiceId> = g[m].vf.vf_voices.values().copied().collect();
            let mut formatter = Formatter::new();
            formatter.join_voices(&mut g.vf, &voices).unwrap();
            let formatter = std::rc::Rc::new(std::cell::RefCell::new(formatter));
            g[m].vf.format_voices = Some(FormatVoices { formatter, all_voices: voices.clone(), align_rests: false });
            GraphicalMeasure::set_width(&mut g, m, 30.0);
            let bb = g[m].position_and_shape;
            g.boxes[bb].set_border_left(0.0);
            GraphicalMeasure::format(&mut g, m);
            let notes = g.vf[voices[0]].get_tickables().to_vec();
            let xs: Vec<f64> = notes.iter().map(|&n| g.vf[n].get_absolute_x(&g.vf)).collect();
            assert!(xs[0] < xs[1] && xs[1] < xs[2], "{xs:?}");
            let stave = GraphicalMeasure::get_vf_stave(&g, m);
            assert!(xs[2] < g.vf[stave].get_note_end_x());
        }
    }
}
