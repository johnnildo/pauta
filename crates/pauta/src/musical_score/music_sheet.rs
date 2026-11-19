//! Port of `src/MusicalScore/MusicSheet.ts` (OSMD 1.9.7).
//!
//! The sheet owns every source-model object in arenas (`Vec`s indexed by the types in
//! [`ix`](super::ix)); OSMD's object references become those indices. Where OSMD keeps an
//! ordered array that is not simply creation order (`Staves`, `Repetitions`), a separate
//! index list is kept. `MusicPartManager` is a field without a back link; its methods take
//! the sheet. `resetAllNoteStates` (graphical note state) is left to the layout stream.

use crate::common::data_objects::{Fraction, MusicSheetErrors, PlaybackSettings};
use crate::common::enums::TextAlignmentEnum;
use crate::musical_score::graphical::engraving_rules::EngravingRules;
use crate::musical_score::instrument::Instrument;
use crate::musical_score::instrumental_group::{GroupMember, InstrumentalGroup};
use crate::musical_score::ix::*;
use crate::musical_score::label::Label;
use crate::musical_score::music_parts::music_part_manager::MusicPartManager;
use crate::musical_score::music_parts::music_part_manager_iterator::MusicPartManagerIterator;
use crate::musical_score::music_source::repetition::Repetition;
use crate::musical_score::voice_data::chord_symbol_container::ChordSymbolContainer;
use crate::musical_score::voice_data::expressions::{
    ContinuousDynamicExpression, ContinuousTempoExpression, InstantaneousDynamicExpression,
    InstantaneousTempoExpression, MoodExpression, MultiExpression, MultiTempoExpression, OctaveShift, Pedal, Slur,
    UnknownExpression,
};
use crate::musical_score::voice_data::helper_objects::DynamicsContainer;
use crate::musical_score::voice_data::instructions::{
    AbstractNotationInstruction, RepetitionInstruction, TechnicalInstruction,
};
use crate::musical_score::voice_data::lyrics::{LyricWord, LyricsEntry};
use crate::musical_score::voice_data::{
    Arpeggio, Beam, Glissando, Note, SourceMeasure, SourceStaffEntry, Staff, StaffEntryLink, Tie, Tuplet,
    VerticalSourceStaffEntryContainer, Voice, VoiceEntry,
};

macro_rules! arena {
    ($($get:ident, $get_mut:ident, $push:ident, $field:ident, $ty:ty, $ix:ident;)*) => {
        impl MusicSheet {
            $(
                pub fn $get(&self, ix: $ix) -> &$ty {
                    &self.$field[ix.ix()]
                }

                pub fn $get_mut(&mut self, ix: $ix) -> &mut $ty {
                    &mut self.$field[ix.ix()]
                }

                pub fn $push(&mut self, value: $ty) -> $ix {
                    self.$field.push(value);
                    $ix::new(self.$field.len() - 1)
                }
            )*
        }
    };
}

arena! {
    note, note_mut, push_note, notes, Note, NoteIx;
    voice_entry, voice_entry_mut, push_voice_entry, voice_entries, VoiceEntry, VoiceEntryIx;
    source_staff_entry, source_staff_entry_mut, push_source_staff_entry, source_staff_entries, SourceStaffEntry, SourceStaffEntryIx;
    vertical_container, vertical_container_mut, push_vertical_container, vertical_containers, VerticalSourceStaffEntryContainer, VerticalContainerIx;
    staff, staff_mut, push_staff, staff_arena, Staff, StaffIx;
    voice, voice_mut, push_voice, voices, Voice, VoiceIx;
    instrument, instrument_mut, push_instrument, instruments, Instrument, InstrumentIx;
    instrumental_group, instrumental_group_mut, push_instrumental_group, groups, InstrumentalGroup, InstrumentalGroupIx;
    tie, tie_mut, push_tie, ties, Tie, TieIx;
    slur, slur_mut, push_slur, slurs, Slur, SlurIx;
    beam, beam_mut, push_beam, beams, Beam, BeamIx;
    tuplet, tuplet_mut, push_tuplet, tuplets, Tuplet, TupletIx;
    glissando, glissando_mut, push_glissando, glissandi, Glissando, GlissandoIx;
    arpeggio, arpeggio_mut, push_arpeggio, arpeggios, Arpeggio, ArpeggioIx;
    staff_entry_link, staff_entry_link_mut, push_staff_entry_link, staff_entry_links, StaffEntryLink, StaffEntryLinkIx;
    instruction, instruction_mut, push_instruction, instructions, AbstractNotationInstruction, InstructionIx;
    repetition_instruction, repetition_instruction_mut, push_repetition_instruction, repetition_instructions, RepetitionInstruction, RepetitionInstructionIx;
    repetition, repetition_mut, push_repetition, repetition_arena, Repetition, RepetitionIx;
    technical_instruction, technical_instruction_mut, push_technical_instruction, technical_instructions, TechnicalInstruction, TechnicalInstructionIx;
    lyrics_entry, lyrics_entry_mut, push_lyrics_entry, lyrics_entries, LyricsEntry, LyricsEntryIx;
    lyrics_word, lyrics_word_mut, push_lyrics_word, lyrics_words, LyricWord, LyricsWordIx;
    chord_symbol_container, chord_symbol_container_mut, push_chord_symbol_container, chord_symbol_containers, ChordSymbolContainer, ChordSymbolContainerIx;
    multi_expression, multi_expression_mut, push_multi_expression, multi_expressions, MultiExpression, MultiExpressionIx;
    multi_tempo_expression, multi_tempo_expression_mut, push_multi_tempo_expression, multi_tempo_expressions, MultiTempoExpression, MultiTempoExpressionIx;
    instantaneous_dynamic_expression, instantaneous_dynamic_expression_mut, push_instantaneous_dynamic_expression, instantaneous_dynamic_expressions, InstantaneousDynamicExpression, InstantaneousDynamicExpressionIx;
    continuous_dynamic_expression, continuous_dynamic_expression_mut, push_continuous_dynamic_expression, continuous_dynamic_expressions, ContinuousDynamicExpression, ContinuousDynamicExpressionIx;
    instantaneous_tempo_expression, instantaneous_tempo_expression_mut, push_instantaneous_tempo_expression, instantaneous_tempo_expressions, InstantaneousTempoExpression, InstantaneousTempoExpressionIx;
    continuous_tempo_expression, continuous_tempo_expression_mut, push_continuous_tempo_expression, continuous_tempo_expressions, ContinuousTempoExpression, ContinuousTempoExpressionIx;
    mood_expression, mood_expression_mut, push_mood_expression, mood_expressions, MoodExpression, MoodExpressionIx;
    unknown_expression, unknown_expression_mut, push_unknown_expression, unknown_expressions, UnknownExpression, UnknownExpressionIx;
    octave_shift, octave_shift_mut, push_octave_shift, octave_shifts, OctaveShift, OctaveShiftIx;
    pedal, pedal_mut, push_pedal, pedals, Pedal, PedalIx;
}

#[derive(Clone, Debug)]
pub struct MusicSheet {
    pub user_start_tempo_in_bpm: f64,
    pub page_width: f64,
    pub id_string: String,
    /// `SourceMeasures`, in order (OSMD only appends, so this is also the arena).
    pub source_measures: Vec<SourceMeasure>,
    /// The measure the reader created after the last one and dropped: OSMD never adds it,
    /// but objects read into it (when parts differ in length) still point at it.
    pub discarded_source_measure: Option<SourceMeasure>,
    pub repetition_arena: Vec<Repetition>,
    /// `Repetitions`.
    pub repetitions: Vec<RepetitionIx>,
    pub dyn_list_staves: Vec<Vec<DynamicsContainer>>,
    pub timestamp_sorted_dynamic_expressions_list: Vec<DynamicsContainer>,
    pub timestamp_sorted_tempo_expressions_list: Vec<MultiTempoExpressionIx>,
    /// Top-level groups and instruments.
    pub instrumental_groups: Vec<GroupMember>,
    pub groups: Vec<InstrumentalGroup>,
    /// `Instruments` (= `Parts`), in order; also the arena.
    pub instruments: Vec<Instrument>,
    pub playback_settings: PlaybackSettings,
    pub path: Option<String>,
    pub title: Option<Label>,
    pub subtitle: Option<Label>,
    pub composer: Option<Label>,
    pub lyricist: Option<Label>,
    pub copyright: Option<Label>,
    pub music_part_manager: MusicPartManager,
    pub music_sheet_errors: MusicSheetErrors,
    /// `Staves`: all staves by global index, filled by [`MusicSheet::fill_staff_list`].
    pub staves: Vec<StaffIx>,
    pub staff_arena: Vec<Staff>,
    selection_start: Option<Fraction>,
    pub selection_end: Option<Fraction>,
    pub transpose: f64,
    default_start_tempo_in_bpm: f64,
    pub draw_erroneous_measures: bool,
    pub has_been_opened_for_the_first_time: bool,
    current_enrolled_position: Fraction,
    pub rules: EngravingRules,
    /// Whether BPM info is present; without it each measure gets 120.
    pub has_bpm_info: bool,
    pub measure_width_factor: f64,
    pub ignore_tempo_instructions: bool,

    pub notes: Vec<Note>,
    pub voice_entries: Vec<VoiceEntry>,
    pub source_staff_entries: Vec<SourceStaffEntry>,
    pub vertical_containers: Vec<VerticalSourceStaffEntryContainer>,
    pub voices: Vec<Voice>,
    pub ties: Vec<Tie>,
    pub slurs: Vec<Slur>,
    pub beams: Vec<Beam>,
    pub tuplets: Vec<Tuplet>,
    pub glissandi: Vec<Glissando>,
    pub arpeggios: Vec<Arpeggio>,
    pub staff_entry_links: Vec<StaffEntryLink>,
    pub instructions: Vec<AbstractNotationInstruction>,
    pub repetition_instructions: Vec<RepetitionInstruction>,
    pub technical_instructions: Vec<TechnicalInstruction>,
    pub lyrics_entries: Vec<LyricsEntry>,
    pub lyrics_words: Vec<LyricWord>,
    pub chord_symbol_containers: Vec<ChordSymbolContainer>,
    pub multi_expressions: Vec<MultiExpression>,
    pub multi_tempo_expressions: Vec<MultiTempoExpression>,
    pub instantaneous_dynamic_expressions: Vec<InstantaneousDynamicExpression>,
    pub continuous_dynamic_expressions: Vec<ContinuousDynamicExpression>,
    pub instantaneous_tempo_expressions: Vec<InstantaneousTempoExpression>,
    pub continuous_tempo_expressions: Vec<ContinuousTempoExpression>,
    pub mood_expressions: Vec<MoodExpression>,
    pub unknown_expressions: Vec<UnknownExpression>,
    pub octave_shifts: Vec<OctaveShift>,
    pub pedals: Vec<Pedal>,
}

impl Default for MusicSheet {
    fn default() -> Self {
        MusicSheet::new()
    }
}

impl MusicSheet {
    pub const DEFAULT_TITLE: &'static str = "defaultTitle";

    pub fn new() -> MusicSheet {
        MusicSheet {
            user_start_tempo_in_bpm: 100.0,
            page_width: 120.0,
            id_string: "uninitialized".to_string(),
            source_measures: Vec::new(),
            discarded_source_measure: None,
            repetition_arena: Vec::new(),
            repetitions: Vec::new(),
            dyn_list_staves: Vec::new(),
            timestamp_sorted_dynamic_expressions_list: Vec::new(),
            timestamp_sorted_tempo_expressions_list: Vec::new(),
            instrumental_groups: Vec::new(),
            groups: Vec::new(),
            instruments: Vec::new(),
            playback_settings: PlaybackSettings::new(Fraction::new(4.0, 4.0, 0.0, false), 100.0),
            path: None,
            title: None,
            subtitle: None,
            composer: None,
            lyricist: None,
            copyright: None,
            music_part_manager: MusicPartManager::default(),
            music_sheet_errors: MusicSheetErrors::default(),
            staves: Vec::new(),
            staff_arena: Vec::new(),
            selection_start: None,
            selection_end: None,
            transpose: 0.0,
            default_start_tempo_in_bpm: 0.0,
            draw_erroneous_measures: false,
            has_been_opened_for_the_first_time: false,
            current_enrolled_position: Fraction::of(0.0, 1.0),
            rules: EngravingRules::default(),
            has_bpm_info: false,
            measure_width_factor: 1.0,
            ignore_tempo_instructions: false,
            notes: Vec::new(),
            voice_entries: Vec::new(),
            source_staff_entries: Vec::new(),
            vertical_containers: Vec::new(),
            voices: Vec::new(),
            ties: Vec::new(),
            slurs: Vec::new(),
            beams: Vec::new(),
            tuplets: Vec::new(),
            glissandi: Vec::new(),
            arpeggios: Vec::new(),
            staff_entry_links: Vec::new(),
            instructions: Vec::new(),
            repetition_instructions: Vec::new(),
            technical_instructions: Vec::new(),
            lyrics_entries: Vec::new(),
            lyrics_words: Vec::new(),
            chord_symbol_containers: Vec::new(),
            multi_expressions: Vec::new(),
            multi_tempo_expressions: Vec::new(),
            instantaneous_dynamic_expressions: Vec::new(),
            continuous_dynamic_expressions: Vec::new(),
            instantaneous_tempo_expressions: Vec::new(),
            continuous_tempo_expressions: Vec::new(),
            mood_expressions: Vec::new(),
            unknown_expressions: Vec::new(),
            octave_shifts: Vec::new(),
            pedals: Vec::new(),
        }
    }

    pub fn get_index_from_staff(&self, staff: StaffIx) -> Option<usize> {
        self.staff(staff).id_in_music_sheet
    }

    pub fn initialize_start_tempo_in_bpm(&mut self, start_tempo: f64) {
        self.user_start_tempo_in_bpm = start_tempo;
    }

    pub fn default_start_tempo_in_bpm(&self) -> f64 {
        self.default_start_tempo_in_bpm
    }

    pub fn set_default_start_tempo_in_bpm(&mut self, value: f64) {
        self.default_start_tempo_in_bpm = value;
        self.initialize_start_tempo_in_bpm(value);
    }

    fn label_text(label: &Option<Label>) -> String {
        label.as_ref().map(|l| l.text.clone()).unwrap_or_default()
    }

    pub fn title_string(&self) -> String {
        Self::label_text(&self.title)
    }

    pub fn set_title_string(&mut self, value: &str) {
        self.title = Some(Label::from_text(value));
    }

    pub fn subtitle_string(&self) -> String {
        Self::label_text(&self.subtitle)
    }

    pub fn set_subtitle_string(&mut self, value: &str) {
        self.subtitle = Some(Label::from_text(value));
    }

    pub fn composer_string(&self) -> String {
        Self::label_text(&self.composer)
    }

    pub fn set_composer_string(&mut self, value: &str) {
        self.composer = Some(Label::from_text(value));
    }

    pub fn lyricist_string(&self) -> String {
        Self::label_text(&self.lyricist)
    }

    pub fn set_lyricist_string(&mut self, value: &str) {
        self.lyricist = Some(Label::from_text(value));
    }

    pub fn copyright_string(&self) -> String {
        Self::label_text(&self.copyright)
    }

    pub fn set_copyright_string(&mut self, value: &str) {
        self.copyright = Some(Label::new(value, TextAlignmentEnum::CenterBottom, None, true));
    }

    pub fn sheet_errors(&mut self) -> &mut MusicSheetErrors {
        &mut self.music_sheet_errors
    }

    pub fn selection_start(&self) -> Option<Fraction> {
        self.selection_start
    }

    /// Clones, and moves the enrolled position along.
    pub fn set_selection_start(&mut self, value: Fraction) {
        self.selection_start = Some(Fraction::create_from_fraction(&value));
        self.current_enrolled_position = Fraction::create_from_fraction(&value);
    }

    pub fn source_measure(&self, ix: SourceMeasureIx) -> &SourceMeasure {
        match self.source_measures.get(ix.ix()) {
            Some(m) => m,
            None => self.discarded_source_measure.as_ref().expect("source measure index"),
        }
    }

    pub fn source_measure_mut(&mut self, ix: SourceMeasureIx) -> &mut SourceMeasure {
        match self.source_measures.get_mut(ix.ix()) {
            Some(m) => m,
            None => self.discarded_source_measure.as_mut().expect("source measure index"),
        }
    }

    /// `addMeasure`.
    pub fn add_measure(&mut self, mut measure: SourceMeasure) -> SourceMeasureIx {
        measure.measure_list_index = self.source_measures.len();
        self.source_measures.push(measure);
        SourceMeasureIx::new(self.source_measures.len() - 1)
    }

    /// Gives every instrument without voices a voice 1.
    pub fn check_for_instrument_with_no_voice(&mut self) {
        for i in 0..self.instruments.len() {
            if self.instruments[i].voices.is_empty() {
                let voice = self.push_voice(Voice::new(InstrumentIx::new(i), 1.0));
                self.instruments[i].voices.push(voice);
            }
        }
    }

    pub fn get_staff_from_index(&self, staff_index_in_music_sheet: usize) -> Option<StaffIx> {
        self.staves.get(staff_index_in_music_sheet).copied()
    }

    /// Numbers all staves globally and lists them in `staves`.
    pub fn fill_staff_list(&mut self) {
        let mut i = 0;
        for inst in 0..self.instruments.len() {
            for s in self.instruments[inst].staves.clone() {
                self.staff_mut(s).id_in_music_sheet = Some(i);
                self.staves.push(s);
                i += 1;
            }
        }
    }

    pub fn get_complete_number_of_staves(&self) -> usize {
        self.instruments.iter().map(|i| i.staves.len()).sum()
    }

    /// Like OSMD, indices past the end yield `None` entries (undefined).
    pub fn get_list_of_measures_from_indeces(&self, start: usize, end: usize) -> Vec<Option<SourceMeasureIx>> {
        (start..=end).map(|i| (i < self.source_measures.len()).then(|| SourceMeasureIx::new(i))).collect()
    }

    pub fn get_next_source_measure(&self, measure: SourceMeasureIx) -> SourceMeasureIx {
        if measure.ix() == self.source_measures.len() - 1 {
            return measure;
        }
        SourceMeasureIx::new(measure.ix() + 1)
    }

    pub fn get_first_source_measure(&self) -> Option<SourceMeasureIx> {
        (!self.source_measures.is_empty()).then(|| SourceMeasureIx::new(0))
    }

    pub fn get_last_source_measure(&self) -> Option<SourceMeasureIx> {
        self.source_measures.len().checked_sub(1).map(SourceMeasureIx::new)
    }

    pub fn get_music_sheet_instrument_index(&self, instrument: InstrumentIx) -> usize {
        instrument.ix()
    }

    pub fn get_global_staff_index_of_first_staff(&self, instrument: InstrumentIx) -> usize {
        self.instruments[..instrument.ix()].iter().map(|i| i.staves.len()).sum()
    }

    pub fn set_repetition_new_user_number_of_repetitions(&mut self, index: usize, value: f64) {
        if let Some(&r) = self.repetitions.get(index) {
            self.repetition_mut(r).set_user_number_of_repetitions(value);
        }
    }

    pub fn get_repetition_by_index(&self, index: usize) -> Option<RepetitionIx> {
        self.repetitions.get(index).copied()
    }

    pub fn compare_to(&self, other: &MusicSheet) -> std::cmp::Ordering {
        self.title_string().cmp(&other.title_string())
    }

    /// The first sorted tempo expression's BPM (instantaneous, else the continuous start
    /// tempo), or the user start tempo.
    pub fn get_expressions_start_tempo_in_bpm(&self) -> f64 {
        if let Some(&first) = self.timestamp_sorted_tempo_expressions_list.first() {
            let me = self.multi_tempo_expression(first);
            if let Some(it) = me.instantaneous_tempo {
                return self.instantaneous_tempo_expression(it).tempo_in_bpm();
            } else if let Some(ct) = me.continuous_tempo {
                return self.continuous_tempo_expression(ct).start_tempo();
            }
        }
        self.user_start_tempo_in_bpm
    }

    pub fn errors(&self) -> &std::collections::BTreeMap<usize, Vec<String>> {
        &self.music_sheet_errors.measure_errors
    }

    pub fn first_measure_number(&self) -> usize {
        self.get_first_source_measure().map_or(0, |m| self.source_measure(m).measure_number)
    }

    pub fn last_measure_number(&self) -> usize {
        self.get_last_source_measure().map_or(0, |m| self.source_measure(m).measure_number)
    }

    pub fn current_enrolled_position(&self) -> Fraction {
        Fraction::create_from_fraction(&self.current_enrolled_position)
    }

    pub fn set_current_enrolled_position(&mut self, value: Fraction) {
        self.current_enrolled_position = Fraction::create_from_fraction(&value);
    }

    pub fn full_name_string(&self) -> String {
        format!("{} {}", self.composer_string(), self.title_string())
    }

    pub fn get_enrolled_selection_start_time_stamp_workaround(&mut self) -> Fraction {
        let start = self.selection_start;
        let iter = MusicPartManager::get_iterator(self, start);
        Fraction::create_from_fraction(&iter.current_enrolled_timestamp())
    }

    pub fn sheet_end_timestamp(&self) -> Fraction {
        let last = self.source_measure(self.get_last_source_measure().expect("sheet without measures"));
        Fraction::plus(last.absolute_timestamp, last.duration)
    }

    pub fn get_source_measure_from_time_stamp(&self, time_stamp: &Fraction) -> Option<SourceMeasureIx> {
        for (i, sm) in self.source_measures.iter().enumerate() {
            for &c in &sm.vertical_source_staff_entry_containers {
                if time_stamp.equals(&self.vertical_container(c).get_absolute_timestamp(self)) {
                    return Some(SourceMeasureIx::new(i));
                }
            }
        }
        self.find_source_measure_from_time_stamp(time_stamp)
    }

    pub fn find_source_measure_from_time_stamp(&self, timestamp: &Fraction) -> Option<SourceMeasureIx> {
        self.source_measures
            .iter()
            .position(|sm| {
                sm.absolute_timestamp.lte(timestamp)
                    && timestamp.lt(&Fraction::plus(sm.absolute_timestamp, sm.duration))
            })
            .map(SourceMeasureIx::new)
    }

    pub fn get_visible_instruments(&self) -> Vec<InstrumentIx> {
        (0..self.instruments.len())
            .filter(|&i| self.instruments[i].voices.first().is_some_and(|&v| self.voice(v).visible))
            .map(InstrumentIx::new)
            .collect()
    }

    /// A fresh iterator from the selection start (`MusicPartManager.getIterator()`).
    pub fn iterator(&mut self) -> MusicPartManagerIterator {
        MusicPartManager::get_iterator(self, None)
    }
}
