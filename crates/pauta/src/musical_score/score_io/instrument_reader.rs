//! Port of `src/MusicalScore/ScoreIO/InstrumentReader.ts` (OSMD 1.9.7).
//!
//! `readNextXmlMeasure` wraps the whole measure in a try/catch: any error stops reading the
//! rest of the measure, records "Error while reading Measure." and the reader moves on.
//! Here the measure body returns `Err` for every place where OSMD throws (including JS
//! TypeErrors from undefined values), and the caller reproduces the catch. The shared
//! `RepetitionInstructionReader` is passed in. The unused `ReaderPluginManager` is not
//! threaded through.

use std::collections::BTreeMap;

use crate::common::data_objects::Fraction;
use crate::common::file_io::IXmlElement;
use crate::common::js::{js_is_integer, js_parse_float, js_parse_int};
use crate::musical_score::exceptions::MusicSheetReadingException;
use crate::musical_score::graphical::system_lines_enum::SystemLinesEnumHelper;
use crate::musical_score::ix::*;
use crate::musical_score::music_sheet::MusicSheet;
use crate::musical_score::score_io::music_symbol_modules::chord_symbol_reader::ChordSymbolReader;
use crate::musical_score::score_io::music_symbol_modules::expression_reader::ExpressionReader;
use crate::musical_score::score_io::music_symbol_modules::repetition_instruction_reader::RepetitionInstructionReader;
use crate::musical_score::score_io::music_symbol_modules::slur_reader::SlurReader;
use crate::musical_score::score_io::voice_generator::{NoteReadParams, VoiceGenerator};
use crate::musical_score::voice_data::instructions::{
    AbstractNotationInstruction, ClefEnum, ClefInstruction, InstructionKind, KeyEnum, KeyInstruction, MidiInstrument,
    RhythmInstruction, RhythmSymbolEnum,
};
use crate::musical_score::voice_data::{
    NoteType, NoteTypeHandler, SourceMeasure, SourceStaffEntry, StemDirectionType, TremoloInfo,
};

/// Why a measure stopped reading.
#[derive(Debug)]
enum MeasureError {
    /// The divisions could not be determined: rethrown by `readNextXmlMeasure`.
    Divisions(String),
    /// Anything else: caught, the rest of the measure is skipped. OSMD only logs the message.
    Other(#[allow(dead_code)] String),
}

impl From<String> for MeasureError {
    fn from(e: String) -> Self {
        MeasureError::Other(e)
    }
}

impl From<&str> for MeasureError {
    fn from(e: &str) -> Self {
        MeasureError::Other(e.to_string())
    }
}

impl From<MusicSheetReadingException> for MeasureError {
    fn from(e: MusicSheetReadingException) -> Self {
        MeasureError::Other(e.message)
    }
}

/// A JS object key from `parseInt`: NaN is stored as the key "NaN".
fn number_key(n: f64) -> i64 {
    if n.is_nan() { i64::MIN } else { n as i64 }
}

/// Keeps parsing measures of one part with [`InstrumentReader::read_next_xml_measure`].
pub struct InstrumentReader {
    xml_measure_list: Vec<IXmlElement>,
    instrument: InstrumentIx,
    slur_reader: SlurReader,
    /// By voice number (integer keys iterate ascending).
    voice_generators_dict: BTreeMap<i64, VoiceGenerator>,
    /// Staff index to the key of its first voice generator.
    staff_main_voice_generator_dict: BTreeMap<usize, i64>,
    in_source_measure_instrument_index: usize,
    divisions: f64,
    current_measure: Option<SourceMeasureIx>,
    previous_measure: Option<SourceMeasureIx>,
    current_clef_number: f64,
    current_xml_measure_index: usize,
    current_staff: Option<StaffIx>,
    current_staff_entry: Option<SourceStaffEntryIx>,
    /// A JS array that grows on assignment past its length.
    active_clefs: Vec<Option<InstructionIx>>,
    active_key: Option<InstructionIx>,
    active_rhythm: Option<InstructionIx>,
    active_clefs_have_been_initialized: Vec<bool>,
    active_key_has_been_initialized: bool,
    /// (staff number, instruction, timestamp)
    abstract_instructions: Vec<(f64, InstructionIx, Fraction)>,
    expression_readers: Vec<ExpressionReader>,
    current_voice_generator: Option<i64>,
    max_tie_note_fraction: Fraction,
    current_multirest_start_measure: Option<SourceMeasureIx>,
    /// Undefined (NaN) until a multi-measure rest is read.
    following_multirest_measures: f64,
}

impl InstrumentReader {
    pub fn new(sheet: &MusicSheet, xml_measure_list: Vec<IXmlElement>, instrument: InstrumentIx) -> InstrumentReader {
        let staves = sheet.instrument(instrument).staves.len();
        InstrumentReader {
            xml_measure_list,
            instrument,
            slur_reader: SlurReader::new(),
            voice_generators_dict: BTreeMap::new(),
            staff_main_voice_generator_dict: BTreeMap::new(),
            in_source_measure_instrument_index: 0,
            divisions: 0.0,
            current_measure: None,
            previous_measure: None,
            current_clef_number: 1.0,
            current_xml_measure_index: 0,
            current_staff: None,
            current_staff_entry: None,
            active_clefs: vec![None; staves],
            active_key: None,
            active_rhythm: None,
            active_clefs_have_been_initialized: vec![false; staves],
            active_key_has_been_initialized: false,
            abstract_instructions: Vec::new(),
            expression_readers: (0..staves).map(|i| ExpressionReader::new(sheet, instrument, i + 1)).collect(),
            current_voice_generator: None,
            max_tie_note_fraction: Fraction::of(0.0, 1.0),
            current_multirest_start_measure: None,
            following_multirest_measures: f64::NAN,
        }
    }

    pub fn active_key(&self) -> Option<InstructionIx> {
        self.active_key
    }

    pub fn max_tie_note_fraction(&self) -> Fraction {
        self.max_tie_note_fraction
    }

    pub fn active_rhythm(&self) -> Option<InstructionIx> {
        self.active_rhythm
    }

    pub fn set_active_rhythm(&mut self, value: Option<InstructionIx>) {
        self.active_rhythm = value;
    }

    fn active_rhythm_fraction(&self, sheet: &MusicSheet) -> Option<Fraction> {
        self.active_rhythm.and_then(|r| sheet.instruction(r).rhythm()).map(|r| r.rhythm)
    }

    /// Reads the next XML measure into `current_measure`. `false` when the part has no
    /// more measures; `Err` only where OSMD rethrows (no usable divisions).
    pub fn read_next_xml_measure(
        &mut self,
        sheet: &mut MusicSheet,
        rep_reader: &mut RepetitionInstructionReader,
        current_measure: SourceMeasureIx,
        measure_start_absolute_timestamp: Fraction,
        octave_plus_one: bool,
    ) -> Result<bool, MusicSheetReadingException> {
        if self.current_xml_measure_index >= self.xml_measure_list.len() {
            return Ok(false);
        }
        self.current_measure = Some(current_measure);
        self.following_multirest_measures = js_max(self.following_multirest_measures - 1.0, 0.0);
        self.in_source_measure_instrument_index = sheet.get_global_staff_index_of_first_staff(self.instrument);
        rep_reader.prepare_reading_measure(current_measure, self.current_xml_measure_index);
        self.max_tie_note_fraction = Fraction::of(0.0, 1.0);
        match self.read_measure(sheet, rep_reader, current_measure, measure_start_absolute_timestamp, octave_plus_one) {
            Ok(()) => {}
            Err(MeasureError::Divisions(msg)) => return Err(MusicSheetReadingException::new(msg)),
            Err(MeasureError::Other(_)) => sheet.sheet_errors().push_measure_error("Error while reading Measure."),
        }
        self.previous_measure = self.current_measure;
        self.current_xml_measure_index += 1;
        Ok(true)
    }

    fn read_measure(
        &mut self,
        sheet: &mut MusicSheet,
        rep_reader: &mut RepetitionInstructionReader,
        current_measure: SourceMeasureIx,
        measure_start_absolute_timestamp: Fraction,
        octave_plus_one: bool,
    ) -> Result<(), MeasureError> {
        let mut current_fraction = Fraction::of(0.0, 1.0);
        let mut previous_fraction = Fraction::of(0.0, 1.0);
        let mut last_note_was_grace = false;
        let measure_node = self.xml_measure_list[self.current_xml_measure_index].clone();
        let xml_measure_list_arr = measure_node.elements_all();
        if sheet.rules.use_xml_measure_numbers && sheet.source_measure(current_measure).measure_number_xml.is_none() {
            let n = measure_node.attribute("number").map_or(f64::NAN, js_parse_int);
            if js_is_integer(n) {
                sheet.source_measure_mut(current_measure).measure_number_xml = Some(n as i64);
            }
        }
        if let Some(w) = measure_node.attribute("osmdWidthFactor") {
            let w = js_parse_float(w);
            if !w.is_nan() {
                sheet.source_measure_mut(current_measure).width_factor = w;
            }
        }
        let staves_len = sheet.instrument(self.instrument).staves.len();
        let last_index = xml_measure_list_arr.len().saturating_sub(1);
        for (xml_node_index, xml_node) in xml_measure_list_arr.iter().enumerate() {
            match xml_node.name.as_str() {
                "print" => {
                    if xml_node.attribute("new-system") == Some("yes") {
                        sheet.source_measure_mut(current_measure).print_new_system_xml = true;
                    }
                    if xml_node.attribute("new-page") == Some("yes") {
                        sheet.source_measure_mut(current_measure).print_new_page_xml = true;
                    }
                }
                "attributes" => {
                    if let Some(divisions_node) = xml_node.element("divisions") {
                        self.divisions = js_parse_int(&divisions_node.value);
                        if self.divisions.is_nan() {
                            self.divisions_from_notes(sheet)?;
                        }
                    }
                    if xml_node.element("divisions").is_none()
                        && self.divisions == 0.0
                        && self.current_xml_measure_index == 0
                    {
                        self.divisions_from_notes(sheet)?;
                    }
                    self.add_abstract_instruction(
                        sheet,
                        xml_node,
                        octave_plus_one,
                        Fraction::create_from_fraction(&current_fraction),
                    );
                    if current_fraction.equals(&Fraction::of(0.0, 1.0))
                        && Self::is_attributes_node_at_begin_of_measure(
                            &self.xml_measure_list[self.current_xml_measure_index],
                        )
                    {
                        self.save_abstract_instruction_list(sheet, staves_len, true)?;
                    }
                    if self.is_attributes_node_at_end_of_measure(sheet, &current_fraction) {
                        self.save_clef_instruction_at_end_of_measure(sheet);
                    }
                    // there can be several, even if redundant (osmd #1041)
                    for staff_details_node in xml_node.elements("staff-details") {
                        if let Some(staff_lines_node) = staff_details_node.element("staff-lines") {
                            let mut staff_number = 1.0;
                            if let Some(n) = staff_details_node.attribute("number") {
                                staff_number = js_parse_int(n);
                            }
                            let staff =
                                self.staff_at(sheet, staff_number - 1.0).ok_or("TypeError: staff-details staff")?;
                            sheet.staff_mut(staff).staffline_count = js_parse_int(&staff_lines_node.value);
                        }
                    }
                    if let Some(multiple_rest) =
                        xml_node.element("measure-style").and_then(|m| m.element("multiple-rest"))
                    {
                        let number = js_parse_int(&multiple_rest.value);
                        let measure = sheet.source_measure_mut(current_measure);
                        if measure.multiple_rest_measures.is_some_and(|m| m != number) {
                            // different multi-rest values per staff: ignored for now
                            measure.multiple_rest_measures = Some(0.0);
                        } else {
                            measure.multiple_rest_measures = Some(number);
                            self.current_multirest_start_measure = Some(current_measure);
                            // decremented at the start of the next measure
                            self.following_multirest_measures = number + 1.0;
                        }
                    }
                }
                "note" => {
                    self.read_note(
                        sheet,
                        xml_node,
                        current_measure,
                        measure_start_absolute_timestamp,
                        octave_plus_one,
                        &mut current_fraction,
                        &mut previous_fraction,
                        &mut last_note_was_grace,
                        staves_len,
                    )?;
                }
                "forward" => {
                    let duration = xml_node.element("duration").ok_or("TypeError: forward without duration")?;
                    let for_fraction = js_parse_int(&duration.value);
                    current_fraction.add(&Fraction::of(for_fraction, 4.0 * self.divisions));
                }
                "backup" => {
                    let duration = xml_node.element("duration").ok_or("TypeError: backup without duration")?;
                    let back_fraction = js_parse_int(&duration.value);
                    current_fraction.sub(&Fraction::of(back_fraction, 4.0 * self.divisions));
                    if current_fraction.is_negative() {
                        current_fraction = Fraction::of(0.0, 1.0);
                    }
                    previous_fraction.sub(&Fraction::of(back_fraction, 4.0 * self.divisions));
                    if previous_fraction.is_negative() {
                        previous_fraction = Fraction::of(0.0, 1.0);
                    }
                }
                "direction" => {
                    let direction_type_nodes = xml_node.elements("direction-type");
                    let mut relative_position_in_measure = f64::min(1.0, current_fraction.real_value());
                    if let Some(rhythm) = self.active_rhythm_fraction(sheet) {
                        relative_position_in_measure /= rhythm.real_value();
                    }
                    let handled = rep_reader.handle_repetition_instructions_from_words_or_symbols(
                        sheet,
                        direction_type_nodes.first(),
                        relative_position_in_measure,
                    )?;
                    if !handled {
                        let staff_index = Self::read_expression_staff_number(xml_node) - 1.0;
                        let mut reader_index = (!self.expression_readers.is_empty()).then_some(0);
                        if staff_index < self.expression_readers.len() as f64 {
                            // a negative index reads undefined in JS
                            reader_index = (staff_index >= 0.0).then_some(staff_index as usize);
                        }
                        if let Some(ri) = reader_index {
                            let measure_number = sheet.source_measure(current_measure).measure_number;
                            let reader = &mut self.expression_readers[ri];
                            if direction_type_nodes.iter().any(|dt| dt.element("octave-shift").is_some()) {
                                reader.read_expression_parameters(
                                    sheet,
                                    xml_node,
                                    self.instrument,
                                    self.divisions,
                                    current_fraction,
                                    Some(previous_fraction),
                                    measure_number,
                                    true,
                                );
                                reader.add_octave_shift(
                                    sheet,
                                    xml_node,
                                    current_measure,
                                    Fraction::create_from_fraction(&previous_fraction),
                                );
                            }
                            if direction_type_nodes.iter().any(|dt| dt.element("pedal").is_some()) {
                                reader.read_expression_parameters(
                                    sheet,
                                    xml_node,
                                    self.instrument,
                                    self.divisions,
                                    current_fraction,
                                    Some(previous_fraction),
                                    measure_number,
                                    true,
                                );
                                // a pedal ends before its timestamp in OSMD and VexFlow
                                reader.add_pedal_marking(
                                    sheet,
                                    xml_node,
                                    current_measure,
                                    Fraction::create_from_fraction(&current_fraction),
                                );
                            }
                            reader.read_expression_parameters(
                                sheet,
                                xml_node,
                                self.instrument,
                                self.divisions,
                                current_fraction,
                                Some(previous_fraction),
                                measure_number,
                                false,
                            );
                            reader.read(
                                sheet,
                                xml_node,
                                current_measure,
                                current_fraction,
                                Some(Fraction::create_from_fraction(&previous_fraction)),
                            )?;
                        }
                    }
                }
                "barline" => {
                    if rep_reader.handle_line_repetition_instructions(sheet, xml_node)? {
                        sheet.source_measure_mut(current_measure).has_end_line = true;
                    }
                    // right is the MusicXML default (osmd #1522)
                    let location = xml_node.attribute("location").unwrap_or("right");
                    if (xml_node_index == last_index || location == "right")
                        && let Some(style) = xml_node.element("bar-style").map(|b| b.value).filter(|v| !v.is_empty())
                    {
                        let measure = sheet.source_measure_mut(current_measure);
                        measure.ending_bar_style_enum =
                            SystemLinesEnumHelper::xml_barline_style_to_system_lines_enum(&style);
                        measure.ending_bar_style_xml = style;
                    }
                }
                "sound" => {
                    if let Some(tempo) = xml_node.attribute("tempo") {
                        let tempo = js_parse_float(tempo);
                        // the playback settings come from the first measure only
                        if self.current_xml_measure_index == 0 {
                            sheet.set_default_start_tempo_in_bpm(tempo);
                            sheet.has_bpm_info = true;
                        }
                    }
                }
                "harmony" => {
                    let note_staff = self.get_note_staff(sheet, xml_node);
                    self.current_staff = self.staff_at(sheet, note_staff - 1.0);
                    let ts = Fraction::create_from_fraction(&current_fraction);
                    let index = self.global_staff_index(note_staff)?;
                    let (_, sse) = SourceMeasure::find_or_create_staff_entry(
                        sheet,
                        current_measure,
                        ts,
                        index,
                        self.current_staff,
                    );
                    self.current_staff_entry = Some(sse);
                    let active_key = self.active_key.and_then(|k| sheet.instruction(k).key().cloned());
                    let container = ChordSymbolReader::read_chord_symbol(sheet, xml_node, active_key.as_ref())?;
                    sheet.source_staff_entry_mut(sse).chord_symbol_containers.push(container);
                }
                _ => {}
            }
        }
        for vg in self.voice_generators_dict.values_mut() {
            vg.check_for_open_beam(sheet);
        }
        if self.current_xml_measure_index == self.xml_measure_list.len() - 1 {
            let first_staff = sheet.get_global_staff_index_of_first_staff(self.instrument);
            for i in 0..staves_len {
                if !self.active_clefs_have_been_initialized[i] {
                    self.create_default_clef_instruction(sheet, first_staff + i);
                }
            }
            if !self.active_key_has_been_initialized {
                self.create_default_key_instruction(sheet);
            }
            for reader in &mut self.expression_readers {
                reader.close_open_expressions(sheet, current_measure, current_fraction);
            }
        }
        // without BPM info every measure gets 120; otherwise a measure inherits its predecessor's
        if !sheet.has_bpm_info {
            sheet.source_measure_mut(current_measure).tempo_in_bpm = 120.0;
        } else if sheet.source_measure(current_measure).tempo_in_bpm == 0.0
            && let Some(prev) = self.previous_measure
        {
            sheet.source_measure_mut(current_measure).tempo_in_bpm = sheet.source_measure(prev).tempo_in_bpm;
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn read_note(
        &mut self,
        sheet: &mut MusicSheet,
        xml_node: &IXmlElement,
        current_measure: SourceMeasureIx,
        measure_start_absolute_timestamp: Fraction,
        octave_plus_one: bool,
        current_fraction: &mut Fraction,
        previous_fraction: &mut Fraction,
        last_note_was_grace: &mut bool,
        staves_len: usize,
    ) -> Result<(), MeasureError> {
        // print-object="no": not rendered, but still read (playback etc.)
        let print_object = xml_node.attribute("print-object") != Some("no");
        let note_staff = self.get_note_staff(sheet, xml_node);
        self.current_staff = self.staff_at(sheet, note_staff - 1.0);
        let is_chord = xml_node.element("chord").is_some();
        if let Some(voice) = xml_node.element("voice") {
            let note_voice = js_parse_int(&voice.value);
            self.current_voice_generator =
                Some(self.get_or_create_voice_generator(sheet, note_voice, note_staff - 1.0)?);
        } else if !is_chord || self.current_voice_generator.is_none() {
            self.current_voice_generator = Some(self.get_or_create_voice_generator(sheet, 1.0, note_staff - 1.0)?);
        }
        let mut note_divisions = 0.0;
        let mut note_duration = Fraction::of(0.0, 1.0);
        let mut normal_notes = 2.0;
        let mut type_duration = None;
        let rest_note = xml_node.element("rest").is_some();
        if let Some(duration) = xml_node.element("duration") {
            note_divisions = js_parse_int(&duration.value);
            if note_divisions.is_nan() {
                sheet.sheet_errors().push_measure_error("Invalid Note Duration.");
                return Ok(());
            }
            note_duration = Fraction::of(note_divisions, 4.0 * self.divisions);
            if let Some(rhythm) = self.active_rhythm_fraction(sheet) {
                // exporters that give a whole-measure rest in 2/4 a whole note's duration
                if rest_note && note_duration.real_value() > rhythm.real_value() {
                    note_duration = Fraction::create_from_fraction(&rhythm);
                }
            }
            if note_divisions == 0.0 {
                note_duration = self.get_note_duration_from_type_node(xml_node)?;
            } else {
                type_duration = Some(self.get_note_duration_from_type_node(xml_node)?);
            }
            if let Some(time) = xml_node.element("time-modification") {
                note_duration = self.get_note_duration_for_tuplet(xml_node);
                if let Some(n) = time.element("normal-notes") {
                    normal_notes = js_parse_int(&n.value);
                }
            }
        }
        // merges all <notations> into the first (mutating the tree, as OSMD does)
        let notations_node = xml_node.combined_element("notations");
        let is_grace_note =
            xml_node.element("grace").is_some() || note_divisions == 0.0 || is_chord && *last_note_was_grace;
        let mut grace_note_slash = false;
        let mut grace_slur = false;
        if is_grace_note {
            if let Some(grace_node) = xml_node.element("grace")
                && grace_node.attribute("slash") == Some("yes")
            {
                grace_note_slash = true;
            }
            note_duration = self.get_note_duration_from_type_node(xml_node)?;
            if notations_node.as_ref().is_some_and(|n| n.element("slur").is_some()) {
                // VexFlow's GraceNoteGroup only has a boolean slur
                grace_slur = true;
            }
        }
        let (is_cue_note, note_type_xml) = Self::get_cue_note_and_note_type_xml(xml_node);
        let (stem_direction_xml, stem_color_xml, notehead_color_xml) = Self::get_stem_direction_and_colors(xml_node);
        let mut vibrato_strokes = false;
        let mut tremolo_info = None;
        if let Some(ornaments_node) = notations_node.as_ref().and_then(|n| n.element("ornaments")) {
            tremolo_info = Some(Self::get_tremolo_info(&ornaments_node));
            vibrato_strokes = Self::get_vibrato_strokes(&ornaments_node);
        }
        let music_timestamp = if is_chord {
            Fraction::create_from_fraction(previous_fraction)
        } else {
            Fraction::create_from_fraction(current_fraction)
        };
        let index = self.global_staff_index(note_staff)?;
        let (_, sse) = SourceMeasure::find_or_create_staff_entry(
            sheet,
            current_measure,
            music_timestamp,
            index,
            self.current_staff,
        );
        self.current_staff_entry = Some(sse);
        let vg_key = self.current_voice_generator.expect("voice generator");
        let vg = self.voice_generators_dict.get_mut(&vg_key).expect("voice generator");
        if !vg.has_voice_entry()
            || (!is_chord && !is_grace_note && !*last_note_was_grace)
            || (is_grace_note && !*last_note_was_grace)
            || (is_grace_note && !is_chord)
            || (!is_grace_note && *last_note_was_grace)
        {
            // rests belong to the voice too (osmd #1612)
            vg.create_voice_entry(
                sheet,
                music_timestamp,
                sse,
                !is_grace_note,
                is_grace_note,
                grace_note_slash,
                grace_slur,
            );
        }
        if !is_grace_note && !is_chord {
            *previous_fraction = Fraction::create_from_fraction(current_fraction);
            current_fraction.add(&note_duration);
        }
        if is_chord
            && let (Some(sse), Some(staff)) = (self.current_staff_entry, self.current_staff)
            && sheet.source_staff_entry(sse).parent_staff != Some(staff)
        {
            let linked = vg.check_for_staff_entry_link(sheet, index, staff, sse, current_measure)?;
            self.current_staff_entry = Some(linked);
        }
        let begin_of_measure = self.current_staff_entry.is_some_and(|s| {
            let e = sheet.source_staff_entry(s);
            e.timestamp(sheet).is_some_and(|t| t.equals(&Fraction::of(0.0, 1.0))) && !e.has_notes(sheet)
        });
        self.save_abstract_instruction_list(sheet, staves_len, begin_of_measure)?;
        let params = NoteReadParams {
            note_duration,
            type_duration,
            note_type_xml,
            normal_notes,
            rest_note,
            parent_staff_entry: self.current_staff_entry.expect("staff entry"),
            parent_measure: current_measure,
            measure_start_absolute_timestamp,
            max_tie_note_fraction: self.max_tie_note_fraction,
            chord: is_chord,
            octave_plus_one,
            print_object,
            is_cue_note,
            is_grace_note,
            stem_direction_xml,
            tremolo_info,
            stem_color_xml,
            notehead_color_xml,
            vibrato_strokes,
            dots_xml: xml_node.elements("dot").len(),
        };
        let vg = self.voice_generators_dict.get_mut(&vg_key).expect("voice generator");
        vg.read(sheet, &mut self.slur_reader, xml_node, &params);
        if notations_node.as_ref().is_some_and(|n| n.element("dynamics").is_some()) {
            let staff_number = Self::read_expression_staff_number(xml_node);
            if staff_number >= 1.0 && ((staff_number - 1.0) as usize) < self.expression_readers.len() {
                let measure_number = sheet.source_measure(current_measure).measure_number;
                let reader = &mut self.expression_readers[(staff_number - 1.0) as usize];
                reader.read_expression_parameters(
                    sheet,
                    xml_node,
                    self.instrument,
                    self.divisions,
                    *current_fraction,
                    Some(*previous_fraction),
                    measure_number,
                    false,
                );
                reader.read(sheet, xml_node, current_measure, *previous_fraction, None)?;
            }
        }
        *last_note_was_grace = is_grace_note;
        Ok(())
    }

    /// `instrument.Staves[index]`, `None` where JS reads undefined.
    fn staff_at(&self, sheet: &MusicSheet, index: f64) -> Option<StaffIx> {
        if index < 0.0 || index.is_nan() {
            return None;
        }
        sheet.instrument(self.instrument).staves.get(index as usize).copied()
    }

    /// `inSourceMeasureInstrumentIndex + noteStaff - 1`.
    fn global_staff_index(&self, note_staff: f64) -> Result<usize, MeasureError> {
        let i = self.in_source_measure_instrument_index as f64 + note_staff - 1.0;
        // DIVERGENCE: OSMD would store a staff entry under a non-index property here.
        if i < 0.0 || i.is_nan() {
            return Err("staff index out of range".into());
        }
        Ok(i as usize)
    }

    /// `readDivisionsFromNotes` and its error handling in `readNextXmlMeasure`.
    fn divisions_from_notes(&mut self, sheet: &mut MusicSheet) -> Result<(), MeasureError> {
        let name = sheet.instrument(self.instrument).name().to_string();
        let error_msg = "Invalid divisions value at Instrument: ";
        self.divisions = self.read_divisions_from_notes(&name)?;
        if self.divisions > 0.0 {
            sheet.sheet_errors().push(format!("{error_msg}{name}"));
            Ok(())
        } else {
            Err(MeasureError::Divisions(format!("{error_msg}{name}")))
        }
    }

    pub fn parse_xml_color(xml_color_string: &str) -> String {
        xml_color_string.to_string()
    }

    /// Open-tie deletion; OSMD has the call commented out (it is wrong, osmd #1530).
    pub fn do_calculations_after_duration_has_been_set(&mut self, sheet: &mut MusicSheet) {
        for vg in self.voice_generators_dict.values_mut() {
            vg.check_open_ties(sheet);
        }
    }

    /// Returns the generator's key. Like OSMD, a new generator's voice is added to the
    /// staff twice (once in its constructor).
    fn get_or_create_voice_generator(
        &mut self,
        sheet: &mut MusicSheet,
        voice_id: f64,
        staff_id: f64,
    ) -> Result<i64, MeasureError> {
        let staff = self.staff_at(sheet, staff_id).ok_or("TypeError: note staff undefined")?;
        let staff_id = staff_id as usize;
        let key = number_key(voice_id);
        if let Some(vg) = self.voice_generators_dict.get(&key) {
            let voice = vg.get_voice();
            if !sheet.staff(staff).voices.contains(&voice) {
                sheet.staff_mut(staff).voices.push(voice);
            }
        } else {
            let main =
                self.staff_main_voice_generator_dict.get(&staff_id).map(|k| self.voice_generators_dict[k].get_voice());
            let vg = VoiceGenerator::new(sheet, staff, voice_id, main);
            sheet.staff_mut(staff).voices.push(vg.get_voice());
            self.voice_generators_dict.insert(key, vg);
            if main.is_none() {
                self.staff_main_voice_generator_dict.insert(staff_id, key);
            }
        }
        Ok(key)
    }

    fn push_instruction(sheet: &mut MusicSheet, kind: InstructionKind) -> InstructionIx {
        sheet.push_instruction(AbstractNotationInstruction::new(None, kind))
    }

    fn create_default_clef_instruction(&mut self, sheet: &mut MusicSheet, staff_index: usize) {
        let first = sheet.get_first_source_measure().unwrap_or(self.current_measure.expect("measure"));
        let clef = Self::push_instruction(sheet, InstructionKind::Clef(ClefInstruction::new(ClefEnum::G, 0.0, 2.0)));
        let first_staff_entry =
            match sheet.source_measure(first).first_instructions_staff_entries.get(staff_index).copied().flatten() {
                Some(sse) => {
                    SourceStaffEntry::remove_first_instruction_of_type_clef_instruction(sheet, sse);
                    sse
                }
                None => {
                    let sse = sheet.push_source_staff_entry(SourceStaffEntry::new(None, None));
                    SourceMeasure::set_staff_entry_slot(
                        &mut sheet.source_measure_mut(first).first_instructions_staff_entries,
                        staff_index,
                        Some(sse),
                    );
                    sse
                }
            };
        sheet.instruction_mut(clef).parent = Some(first_staff_entry);
        sheet.source_staff_entry_mut(first_staff_entry).instructions.insert(0, clef);
    }

    /// The default key when the part never gives one; one instruction for all staves.
    fn create_default_key_instruction(&mut self, sheet: &mut MusicSheet) {
        let first = sheet.get_first_source_measure().unwrap_or(self.current_measure.expect("measure"));
        let key = Self::push_instruction(sheet, InstructionKind::Key(KeyInstruction::new(0, Some(KeyEnum::Major))));
        let staves = sheet.instrument(self.instrument).staves.len();
        for j in self.in_source_measure_instrument_index..self.in_source_measure_instrument_index + staves {
            match sheet.source_measure(first).first_instructions_staff_entries.get(j).copied().flatten() {
                None => {
                    let sse = sheet.push_source_staff_entry(SourceStaffEntry::new(None, None));
                    SourceMeasure::set_staff_entry_slot(
                        &mut sheet.source_measure_mut(first).first_instructions_staff_entries,
                        j,
                        Some(sse),
                    );
                    sheet.instruction_mut(key).parent = Some(sse);
                    sheet.source_staff_entry_mut(sse).instructions.push(key);
                }
                Some(sse) => {
                    sheet.instruction_mut(key).parent = Some(sse);
                    SourceStaffEntry::remove_first_instruction_of_type_key_instruction(sheet, sse);
                    let at = if Self::first_is_clef(sheet, sse) { 1 } else { 0 };
                    sheet.source_staff_entry_mut(sse).instructions.insert(at, key);
                }
            }
        }
    }

    fn first_is_clef(sheet: &MusicSheet, sse: SourceStaffEntryIx) -> bool {
        sheet
            .source_staff_entry(sse)
            .instructions
            .first()
            .is_some_and(|&i| matches!(sheet.instruction(i).kind, InstructionKind::Clef(_)))
    }

    /// OSMD looks the attributes node up with `children.indexOf(node)` on freshly created
    /// wrappers, which never matches (-1). What remains: true unless the measure's first
    /// child is a note.
    fn is_attributes_node_at_begin_of_measure(parent_node: &IXmlElement) -> bool {
        let first_note_node_index = parent_node.elements_all().iter().position(|c| c.name == "note");
        match first_note_node_index {
            Some(i) => i > 0,
            None => true,
        }
    }

    /// The node-order test never matches (wrapper identity, as above), so only the
    /// fraction test remains (`Equals(undefined)` is false).
    fn is_attributes_node_at_end_of_measure(&self, sheet: &MusicSheet, current_fraction: &Fraction) -> bool {
        self.active_rhythm_fraction(sheet).is_some_and(|rhythm| current_fraction.equals(&rhythm))
    }

    fn get_note_duration_from_type_node(&self, xml_node: &IXmlElement) -> Result<Fraction, MeasureError> {
        match xml_node.element("type") {
            Some(type_node) => Ok(NoteTypeHandler::get_note_duration_from_type(&type_node.value)?),
            None => Ok(Fraction::of(0.0, 4.0 * self.divisions)),
        }
    }

    /// Adds the clef, key and time instructions of an `<attributes>` node to the list.
    fn add_abstract_instruction(
        &mut self,
        sheet: &mut MusicSheet,
        attr_node: &IXmlElement,
        _guitar_pro: bool,
        current_fraction: Fraction,
    ) {
        if attr_node.element("divisions").is_some() && attr_node.elements_all().len() == 1 {
            return;
        }
        if let Some(chromatic) = attr_node.element("transpose").and_then(|t| t.element("chromatic")) {
            sheet.instrument_mut(self.instrument).playback_transpose = Some(js_parse_int(&chromatic.value));
        }
        for node_list in attr_node.elements("clef") {
            let mut clef_enum = ClefEnum::G;
            let mut line = 2.0;
            let mut staff_number = 1.0;
            let mut clef_octave_offset = 0.0;
            if let Some(line_node) = node_list.element("line") {
                line = js_parse_int(&line_node.value);
            }
            if let Some(sign_node) = node_list.element("sign") {
                match ClefEnum::from_name(&sign_node.value) {
                    Some(c) => {
                        clef_enum = c;
                        if c == ClefEnum::Tab {
                            clef_octave_offset = -1.0;
                        }
                    }
                    None => {
                        sheet.sheet_errors().push_measure_error("Unsupported clef. Using default.");
                        clef_enum = ClefEnum::G;
                        line = 2.0;
                    }
                }
            }
            if let Some(octave_node) = node_list.element("clef-octave-change") {
                clef_octave_offset = js_parse_int(&octave_node.value);
            }
            if node_list.has_attributes
                && let Some(n) = node_list.attribute("number")
            {
                staff_number = js_parse_int(n);
                if staff_number > self.current_clef_number {
                    staff_number = self.current_clef_number;
                }
                self.current_clef_number = staff_number + 1.0;
            }
            let clef = Self::push_instruction(
                sheet,
                InstructionKind::Clef(ClefInstruction::new(clef_enum, clef_octave_offset, line)),
            );
            self.abstract_instructions.push((staff_number, clef, current_fraction));
        }
        let is_percussion = sheet.instrument(self.instrument).midi_instrument_id() == Some(MidiInstrument::Percussion);
        if let Some(key_node) = attr_node.element("key").filter(|_| !is_percussion) {
            let mut key = 0.0;
            if let Some(fifths) = key_node.element("fifths") {
                key = js_parse_int(&fifths.value);
            }
            let mut key_enum = Some(KeyEnum::None);
            if let Some(mode) = key_node.element("mode") {
                key_enum = KeyEnum::from_name(&mode.value);
            }
            // DIVERGENCE: a NaN fifths value (unparsable) becomes 0.
            let key = if key.is_nan() { 0 } else { key as i32 };
            let k = Self::push_instruction(sheet, InstructionKind::Key(KeyInstruction::new(key, key_enum)));
            self.abstract_instructions.push((1.0, k, current_fraction));
        }
        if let Some(time_node) = attr_node.element("time") {
            let mut symbol_enum = RhythmSymbolEnum::None;
            let mut time_print_object = true;
            if time_node.has_attributes {
                match time_node.attribute("symbol") {
                    Some("common") => symbol_enum = RhythmSymbolEnum::Common,
                    Some("cut") => symbol_enum = RhythmSymbolEnum::Cut,
                    _ => {}
                }
                if time_node.attribute("print-object") == Some("no") {
                    time_print_object = false;
                }
            }
            let senza_misura = time_node.element("senza-misura").is_some();
            let mut beats_list = Vec::new();
            let mut type_list = Vec::new();
            for t in attr_node.elements("time") {
                beats_list.extend(t.elements("beats"));
                type_list.extend(t.elements("beat-type"));
            }
            let rhythm = if !senza_misura {
                let (num, denom) = if !beats_list.is_empty() && beats_list.len() == type_list.len() {
                    let mut fractions = Vec::new();
                    let mut max_denom: f64 = 0.0;
                    for (b, t) in beats_list.iter().zip(&type_list) {
                        let s = &b.value;
                        let n = if s.contains('+') { s.split('+').map(js_parse_int).sum() } else { js_parse_int(s) };
                        let d = js_parse_int(&t.value);
                        max_denom = js_max(max_denom, d);
                        fractions.push(Fraction::new(n, d, 0.0, false));
                    }
                    let mut num = 0.0;
                    for f in &fractions {
                        if f.denominator() == max_denom {
                            num += f.numerator();
                        } else {
                            num += (max_denom / f.denominator()) * f.numerator();
                        }
                    }
                    (num, max_denom)
                } else {
                    match (time_node.element("beats"), time_node.element("beat-type")) {
                        (Some(b), Some(t)) => (js_parse_int(&b.value), js_parse_int(&t.value)),
                        _ => {
                            sheet.sheet_errors().push_measure_error("Invalid rhythm. Set to default.");
                            (4.0, 4.0)
                        }
                    }
                };
                RhythmInstruction::new(Fraction::new(num, denom, 0.0, false), symbol_enum)
            } else {
                RhythmInstruction::new(Fraction::new(4.0, 4.0, 0.0, false), RhythmSymbolEnum::None)
            };
            let r = Self::push_instruction(sheet, InstructionKind::Rhythm(rhythm));
            if !senza_misura {
                sheet.instruction_mut(r).print_object = time_print_object;
            }
            self.abstract_instructions.push((1.0, r, current_fraction));
        }
    }

    fn set_active_clef(&mut self, key: f64, clef: InstructionIx) {
        let i = (key - 1.0) as usize;
        if i >= self.active_clefs.len() {
            self.active_clefs.resize(i + 1, None);
        }
        self.active_clefs[i] = Some(clef);
    }

    fn set_clef_initialized(&mut self, key: f64) {
        let i = (key - 1.0) as usize;
        if i >= self.active_clefs_have_been_initialized.len() {
            self.active_clefs_have_been_initialized.resize(i + 1, false);
        }
        self.active_clefs_have_been_initialized[i] = true;
    }

    /// Moves the pending instructions to their staff entries.
    fn save_abstract_instruction_list(
        &mut self,
        sheet: &mut MusicSheet,
        number_of_staves: usize,
        begin_of_measure: bool,
    ) -> Result<(), MeasureError> {
        let mut i = self.abstract_instructions.len();
        while i > 0 {
            i -= 1;
            let (key, value, instruction_timestamp) = self.abstract_instructions[i];
            match sheet.instruction(value).kind {
                InstructionKind::Clef(_) => {
                    self.save_clef(sheet, i, key, value, instruction_timestamp, begin_of_measure)?
                }
                InstructionKind::Key(_) => self.save_key(sheet, i, value, number_of_staves),
                InstructionKind::Rhythm(_) => self.save_rhythm(sheet, i, value, number_of_staves),
            }
        }
        Ok(())
    }

    fn active_clef_at(&self, key: f64) -> Option<InstructionIx> {
        if key < 1.0 || key.is_nan() {
            return None;
        }
        self.active_clefs.get((key - 1.0) as usize).copied().flatten()
    }

    fn save_clef(
        &mut self,
        sheet: &mut MusicSheet,
        i: usize,
        key: f64,
        clef: InstructionIx,
        instruction_timestamp: Fraction,
        begin_of_measure: bool,
    ) -> Result<(), MeasureError> {
        let key_in_range = key <= self.active_clefs.len() as f64;
        if self.current_xml_measure_index == 0 || (key_in_range && Some(clef) != self.active_clef_at(key)) {
            let current_staff_entry_matches = self.current_staff_entry.is_some_and(|sse| {
                let e = sheet.source_staff_entry(sse);
                !e.has_notes(sheet)
                    && e.parent_staff.is_some_and(|s| {
                        sheet.instrument(self.instrument).staves.iter().position(|&x| x == s).map(|p| p as f64)
                            == Some(key - 1.0)
                    })
            });
            if !begin_of_measure && current_staff_entry_matches {
                let staff_entry = self.current_staff_entry.expect("staff entry");
                // with backup/forward the instruction may belong to another timestamp
                let ts = sheet.source_staff_entry(staff_entry).timestamp(sheet).expect("timestamp");
                if (instruction_timestamp.real_value() - ts.real_value()).abs() > 0.01 {
                    return Ok(());
                }
                sheet.instruction_mut(clef).parent = Some(staff_entry);
                SourceStaffEntry::remove_first_instruction_of_type_clef_instruction(sheet, staff_entry);
                sheet.source_staff_entry_mut(staff_entry).instructions.push(clef);
                self.set_active_clef(key, clef);
                self.abstract_instructions.remove(i);
            } else if begin_of_measure {
                if instruction_timestamp.real_value() != 0.0 {
                    return Ok(());
                }
                let Some(current_measure) = self.current_measure else { return Ok(()) };
                let sse_index = (self.in_source_measure_instrument_index as f64 + key - 1.0) as usize;
                let first_sse = sheet
                    .source_measure(current_measure)
                    .first_instructions_staff_entries
                    .get(sse_index)
                    .copied()
                    .flatten();
                let key_ix = (key - 1.0) as usize;
                if self.current_xml_measure_index == 0 {
                    match first_sse {
                        None => {
                            let sse = sheet.push_source_staff_entry(SourceStaffEntry::new(None, None));
                            SourceMeasure::set_staff_entry_slot(
                                &mut sheet.source_measure_mut(current_measure).first_instructions_staff_entries,
                                sse_index,
                                Some(sse),
                            );
                            sheet.instruction_mut(clef).parent = Some(sse);
                            sheet.source_staff_entry_mut(sse).instructions.push(clef);
                            self.set_clef_initialized(key);
                        }
                        Some(sse) if !Self::first_is_clef(sheet, sse) => {
                            sheet.instruction_mut(clef).parent = Some(sse);
                            SourceStaffEntry::remove_first_instruction_of_type_clef_instruction(sheet, sse);
                            sheet.source_staff_entry_mut(sse).instructions.insert(0, clef);
                            self.set_clef_initialized(key);
                        }
                        Some(_) => {
                            let sse = sheet.push_source_staff_entry(SourceStaffEntry::new(None, None));
                            SourceMeasure::set_staff_entry_slot(
                                &mut sheet.source_measure_mut(current_measure).last_instructions_staff_entries,
                                sse_index,
                                Some(sse),
                            );
                            sheet.instruction_mut(clef).parent = Some(sse);
                            sheet.source_staff_entry_mut(sse).instructions.push(clef);
                        }
                    }
                } else if !self.active_clefs_have_been_initialized.get(key_ix).copied().unwrap_or(false) {
                    let first = SourceMeasureIx::new(0);
                    // OSMD does not store a newly created staff entry in the first measure
                    let sse = match sheet
                        .source_measure(first)
                        .first_instructions_staff_entries
                        .get(sse_index)
                        .copied()
                        .flatten()
                    {
                        Some(sse) => {
                            SourceStaffEntry::remove_first_instruction_of_type_clef_instruction(sheet, sse);
                            sse
                        }
                        None => sheet.push_source_staff_entry(SourceStaffEntry::new(None, None)),
                    };
                    sheet.instruction_mut(clef).parent = Some(sse);
                    sheet.source_staff_entry_mut(sse).instructions.insert(0, clef);
                    self.set_clef_initialized(key);
                } else {
                    let mut previous_printed_measure = self.previous_measure;
                    if self.following_multirest_measures > 0.0 && sheet.rules.render_multiple_rest_measures {
                        previous_printed_measure = self.current_multirest_start_measure;
                    }
                    let prev = previous_printed_measure.ok_or("TypeError: no previous measure")?;
                    let sse = sheet.push_source_staff_entry(SourceStaffEntry::new(None, None));
                    SourceMeasure::set_staff_entry_slot(
                        &mut sheet.source_measure_mut(prev).last_instructions_staff_entries,
                        sse_index,
                        Some(sse),
                    );
                    sheet.instruction_mut(clef).parent = Some(sse);
                    sheet.source_staff_entry_mut(sse).instructions.push(clef);
                }
                self.set_active_clef(key, clef);
                self.abstract_instructions.remove(i);
            } else {
                let duration = self.active_rhythm_fraction(sheet).ok_or("TypeError: no active rhythm")?;
                let current_measure = self.current_measure.expect("measure");
                let mut last_staff_entry_before = None;
                // see osmd #1120 and #1461
                if duration.real_value() > 0.0
                    && instruction_timestamp.real_value() / duration.real_value() > 0.90
                    && duration.real_value() != instruction_timestamp.real_value()
                {
                    let k = (key - 1.0) as usize;
                    let existing =
                        sheet.source_measure(current_measure).last_instructions_staff_entries.get(k).copied().flatten();
                    let sse = match existing {
                        Some(s) => s,
                        None => {
                            // OSMD indexes by staff number here, not the global staff index
                            let staff = self.staff_at(sheet, key - 1.0);
                            let s = sheet.push_source_staff_entry(SourceStaffEntry::new(None, staff));
                            SourceMeasure::set_staff_entry_slot(
                                &mut sheet.source_measure_mut(current_measure).last_instructions_staff_entries,
                                k,
                                Some(s),
                            );
                            s
                        }
                    };
                    last_staff_entry_before = Some(sse);
                }
                if let Some(sse) = last_staff_entry_before {
                    sheet.instruction_mut(clef).parent = Some(sse);
                    sheet.source_staff_entry_mut(sse).instructions.push(clef);
                    self.set_active_clef(key, clef);
                    self.abstract_instructions.remove(i);
                }
                // otherwise the clef may be placed later (e.g. Haydn Concertante measure 314)
            }
        } else if key_in_range && Some(clef) == self.active_clef_at(key) {
            self.abstract_instructions.remove(i);
        }
        Ok(())
    }

    fn save_key(&mut self, sheet: &mut MusicSheet, i: usize, key_instruction: InstructionIx, number_of_staves: usize) {
        let new_key = sheet.instruction(key_instruction).key().expect("key").key();
        let changed = self.active_key.is_none_or(|k| sheet.instruction(k).key().expect("key").key() != new_key);
        if !changed {
            self.abstract_instructions.remove(i);
            return;
        }
        self.active_key = Some(key_instruction);
        self.abstract_instructions.remove(i);
        let source_measure = if !self.active_key_has_been_initialized {
            self.active_key_has_been_initialized = true;
            if self.current_xml_measure_index > 0 { sheet.get_first_source_measure() } else { self.current_measure }
        } else {
            self.current_measure
        };
        let Some(source_measure) = source_measure else { return };
        for j in self.in_source_measure_instrument_index..self.in_source_measure_instrument_index + number_of_staves {
            match sheet.source_measure(source_measure).first_instructions_staff_entries.get(j).copied().flatten() {
                None => {
                    let sse = sheet.push_source_staff_entry(SourceStaffEntry::new(None, None));
                    SourceMeasure::set_staff_entry_slot(
                        &mut sheet.source_measure_mut(source_measure).first_instructions_staff_entries,
                        j,
                        Some(sse),
                    );
                    sheet.instruction_mut(key_instruction).parent = Some(sse);
                    sheet.source_staff_entry_mut(sse).instructions.push(key_instruction);
                }
                Some(sse) => {
                    sheet.instruction_mut(key_instruction).parent = Some(sse);
                    SourceStaffEntry::remove_first_instruction_of_type_key_instruction(sheet, sse);
                    if sheet.source_staff_entry(sse).instructions.is_empty() {
                        sheet.source_staff_entry_mut(sse).instructions.push(key_instruction);
                    } else {
                        let at = if Self::first_is_clef(sheet, sse) { 1 } else { 0 };
                        sheet.source_staff_entry_mut(sse).instructions.insert(at, key_instruction);
                    }
                }
            }
        }
    }

    fn save_rhythm(&mut self, sheet: &mut MusicSheet, i: usize, rhythm: InstructionIx, number_of_staves: usize) {
        if self.active_rhythm == Some(rhythm) {
            self.abstract_instructions.remove(i);
            return;
        }
        self.active_rhythm = Some(rhythm);
        self.abstract_instructions.remove(i);
        let Some(current_measure) = self.current_measure else { return };
        for j in self.in_source_measure_instrument_index..self.in_source_measure_instrument_index + number_of_staves {
            let sse = match sheet
                .source_measure(current_measure)
                .first_instructions_staff_entries
                .get(j)
                .copied()
                .flatten()
            {
                None => {
                    let sse = sheet.push_source_staff_entry(SourceStaffEntry::new(None, None));
                    SourceMeasure::set_staff_entry_slot(
                        &mut sheet.source_measure_mut(current_measure).first_instructions_staff_entries,
                        j,
                        Some(sse),
                    );
                    sse
                }
                Some(sse) => {
                    SourceStaffEntry::remove_first_instruction_of_type_rhythm_instruction(sheet, sse);
                    sse
                }
            };
            sheet.instruction_mut(rhythm).parent = Some(sse);
            sheet.source_staff_entry_mut(sse).instructions.push(rhythm);
        }
    }

    /// A clef given (exceptionally) at the end of the measure.
    fn save_clef_instruction_at_end_of_measure(&mut self, sheet: &mut MusicSheet) {
        let mut i = self.abstract_instructions.len();
        while i > 0 {
            i -= 1;
            let (key, value, _) = self.abstract_instructions[i];
            let Some(clef) = sheet.instruction(value).clef().cloned() else { continue };
            let differs = match self.active_clef_at(key).and_then(|a| sheet.instruction(a).clef().cloned()) {
                None => true,
                Some(active) => clef.clef_type() != active.clef_type() || clef.line() != active.line(),
            };
            if differs {
                let current_measure = self.current_measure.expect("measure");
                let sse = sheet.push_source_staff_entry(SourceStaffEntry::new(None, None));
                let index = (self.in_source_measure_instrument_index as f64 + key - 1.0) as usize;
                SourceMeasure::set_staff_entry_slot(
                    &mut sheet.source_measure_mut(current_measure).last_instructions_staff_entries,
                    index,
                    Some(sse),
                );
                sheet.instruction_mut(value).parent = Some(sse);
                sheet.source_staff_entry_mut(sse).instructions.push(value);
                self.set_active_clef(key, value);
                self.abstract_instructions.remove(i);
            }
        }
    }

    /// The duration from `<duration>`; the old type-based tuplet calculation is gone in OSMD.
    fn get_note_duration_for_tuplet(&self, xml_node: &IXmlElement) -> Fraction {
        let duration_value = xml_node.element("duration").map_or(f64::NAN, |d| js_parse_int(&d.value));
        Fraction::of(duration_value, self.divisions * 4.0)
    }

    fn read_expression_staff_number(xml_node: &IXmlElement) -> f64 {
        match xml_node.element("staff") {
            Some(staff_node) => js_parse_int(&staff_node.value),
            None => 1.0,
        }
    }

    /// Divisions from the type and duration of the first plain (non-tuplet) note, looking
    /// through later measures if needed.
    fn read_divisions_from_notes(&self, instrument_name: &str) -> Result<f64, MeasureError> {
        let mut divisions_from_note = 0.0;
        let mut xml_measure_index = self.current_xml_measure_index;
        loop {
            for xml_node in self.xml_measure_list[xml_measure_index].elements_all() {
                if xml_node.name == "note"
                    && xml_node.element("time-modification").is_none()
                    && let (Some(duration_node), Some(type_node)) =
                        (xml_node.element("duration"), xml_node.element("type"))
                {
                    let note_duration = js_parse_int(&duration_node.value);
                    let q = note_duration / 4.0;
                    divisions_from_note = match type_node.value.as_str() {
                        "1024th" => q * 1024.0,
                        "512th" => q * 512.0,
                        "256th" => q * 256.0,
                        "128th" => q * 128.0,
                        "64th" => q * 64.0,
                        "32nd" => q * 32.0,
                        "16th" => q * 16.0,
                        "eighth" => q * 8.0,
                        "quarter" => q * 4.0,
                        "half" => q * 2.0,
                        "whole" => q,
                        "breve" => q / 2.0,
                        "long" => q / 4.0,
                        "maxima" => q / 8.0,
                        _ => divisions_from_note,
                    };
                }
                if divisions_from_note > 0.0 {
                    return Ok(divisions_from_note);
                }
            }
            if divisions_from_note == 0.0 {
                xml_measure_index += 1;
                if xml_measure_index == self.xml_measure_list.len() {
                    return Err(MeasureError::Other(format!(
                        "Invalid divisions value at Instrument: {instrument_name}"
                    )));
                }
            } else {
                // NaN: OSMD's `while (!read)` keeps scanning the same measure forever.
                return Err(MeasureError::Other("readDivisionsFromNotes: NaN divisions".into()));
            }
        }
    }

    fn get_cue_note_and_note_type_xml(xml_node: &IXmlElement) -> (bool, NoteType) {
        let mut is_cue_note = xml_node.element("cue").is_some();
        let mut note_type_xml = NoteType::Undefined;
        if let Some(type_node) = xml_node.element("type") {
            if type_node.attribute("size") == Some("cue") {
                is_cue_note = true;
            }
            note_type_xml = NoteTypeHandler::string_to_note_type(&type_node.value);
        }
        (is_cue_note, note_type_xml)
    }

    fn get_stem_direction_type(stem_node: &IXmlElement) -> StemDirectionType {
        match stem_node.value.as_str() {
            "down" => StemDirectionType::Down,
            "up" => StemDirectionType::Up,
            "double" => StemDirectionType::Double,
            "none" => StemDirectionType::None,
            _ => StemDirectionType::Undefined,
        }
    }

    fn get_stem_direction_and_colors(xml_node: &IXmlElement) -> (StemDirectionType, Option<String>, Option<String>) {
        let mut stem_direction_xml = StemDirectionType::Undefined;
        let mut stem_color_xml = None;
        if let Some(stem_node) = xml_node.element("stem") {
            stem_direction_xml = Self::get_stem_direction_type(&stem_node);
            if let Some(c) = stem_node.attribute("color") {
                stem_color_xml = Some(Self::parse_xml_color(c));
            }
        }
        let mut notehead_color_xml =
            xml_node.element("notehead").and_then(|n| n.attribute("color").map(Self::parse_xml_color));
        let note_color_xml = xml_node.attribute("color").map(Self::parse_xml_color);
        let truthy = |s: &Option<String>| s.as_deref().is_some_and(|v| !v.is_empty());
        if truthy(&note_color_xml) && !truthy(&notehead_color_xml) {
            notehead_color_xml = note_color_xml.clone();
        }
        if truthy(&note_color_xml) && !truthy(&stem_color_xml) {
            stem_color_xml = note_color_xml;
        }
        (stem_direction_xml, stem_color_xml, notehead_color_xml)
    }

    fn get_tremolo_info(ornaments_node: &IXmlElement) -> TremoloInfo {
        let mut tremolo_strokes = None;
        let mut tremolo_unmeasured = None;
        if let Some(tremolo_node) = ornaments_node.element("tremolo")
            && let Some(t) = tremolo_node.attribute("type")
        {
            if t == "single" {
                let given = js_parse_int(&tremolo_node.value);
                if given > 0.0 {
                    tremolo_strokes = Some(given);
                }
            } else {
                tremolo_strokes = Some(0.0);
            }
            if t == "unmeasured" {
                tremolo_unmeasured = Some(true);
            }
        }
        TremoloInfo { tremolo_strokes, tremolo_unmeasured }
    }

    fn get_vibrato_strokes(ornaments_node: &IXmlElement) -> bool {
        ornaments_node.element("wavy-line").is_some_and(|v| v.attribute("type") == Some("start"))
    }

    fn get_note_staff(&self, sheet: &MusicSheet, xml_node: &IXmlElement) -> f64 {
        let mut note_staff = 1.0;
        if sheet.instrument(self.instrument).staves.len() > 1
            && let Some(staff) = xml_node.element("staff")
        {
            note_staff = js_parse_int(&staff.value);
            if note_staff.is_nan() {
                note_staff = 1.0;
            }
        }
        note_staff
    }
}

/// `Math.max`: NaN wins.
fn js_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() { f64::NAN } else { a.max(b) }
}
