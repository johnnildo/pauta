//! Port of `src/MusicalScore/ScoreIO/MusicSheetReader.ts` (OSMD 1.9.7).
//!
//! While a measure is read it sits in `MusicSheet::discarded_source_measure` (index
//! `source_measures.len()`), because OSMD only adds it to the sheet once all parts have
//! read it. The unused `ReaderPluginManager` is kept for API parity only.

use indexmap::IndexMap;

use crate::common::data_objects::Fraction;
use crate::common::enums::TextAlignmentEnum;
use crate::common::file_io::IXmlElement;
use crate::common::js::{js_max, js_parse_float, js_parse_int, js_trim};
use crate::musical_score::exceptions::MusicSheetReadingException;
use crate::musical_score::graphical::engraving_rules::EngravingRules;
use crate::musical_score::instrument::Instrument;
use crate::musical_score::instrumental_group::{GroupMember, InstrumentalGroup};
use crate::musical_score::interfaces::IAfterSheetReadingModule;
use crate::musical_score::ix::*;
use crate::musical_score::label::Label;
use crate::musical_score::music_sheet::MusicSheet;
use crate::musical_score::score_io::instrument_reader::InstrumentReader;
use crate::musical_score::score_io::music_symbol_module_factory::MusicSymbolModuleFactory;
use crate::musical_score::score_io::music_symbol_modules::repetition_calculator::RepetitionCalculator;
use crate::musical_score::score_io::music_symbol_modules::repetition_instruction_reader::RepetitionInstructionReader;
use crate::musical_score::score_io::reader_plugin_manager::ReaderPluginManager;
use crate::musical_score::sub_instrument::SubInstrument;
use crate::musical_score::voice_data::instructions::{
    AbstractNotationInstruction, InstructionKind, MidiInstrument, RhythmInstruction, RhythmSymbolEnum,
};
use crate::musical_score::voice_data::{SourceMeasure, SourceStaffEntry};

pub struct MusicSheetReader {
    repetition_instruction_reader: RepetitionInstructionReader,
    repetition_calculator: RepetitionCalculator,
    after_sheet_reading_modules: Vec<Box<dyn IAfterSheetReadingModule>>,
    complete_number_of_staves: usize,
    current_measure: Option<SourceMeasureIx>,
    previous_measure: Option<SourceMeasureIx>,
    current_fraction: Fraction,
    plugin_manager: ReaderPluginManager,
    pub rules: EngravingRules,
}

impl MusicSheetReader {
    pub fn new(after_sheet_reading_modules: Vec<Box<dyn IAfterSheetReadingModule>>, rules: EngravingRules) -> Self {
        MusicSheetReader {
            repetition_instruction_reader: MusicSymbolModuleFactory::create_repetition_instruction_reader(),
            repetition_calculator: MusicSymbolModuleFactory::create_repetition_calculator(),
            after_sheet_reading_modules,
            complete_number_of_staves: 0,
            current_measure: None,
            previous_measure: None,
            current_fraction: Fraction::of(0.0, 1.0),
            plugin_manager: ReaderPluginManager::default(),
            rules,
        }
    }

    pub fn plugin_manager(&mut self) -> &mut ReaderPluginManager {
        &mut self.plugin_manager
    }

    pub fn complete_number_of_staves(&self) -> usize {
        self.complete_number_of_staves
    }

    /// Reads a MusicXML `score-partwise` element. `None` where OSMD logs an error and
    /// returns undefined.
    pub fn create_music_sheet(&mut self, root: &IXmlElement, path: &str) -> Option<MusicSheet> {
        self.try_create_music_sheet(root, path).ok()
    }

    fn try_create_music_sheet(
        &mut self,
        root: &IXmlElement,
        path: &str,
    ) -> Result<MusicSheet, MusicSheetReadingException> {
        let mut sheet = MusicSheet::new();
        let mut source_measure_counter = 0;
        sheet.path = Some(path.to_string());
        sheet.rules = self.rules.clone();
        // custom attribute, like osmdWidthFactor for single measures
        if let Some(w) = root.attribute("osmdMeasureWidthFactor") {
            let w = js_parse_float(w);
            if !w.is_nan() {
                sheet.measure_width_factor = w;
            }
        }
        self.push_sheet_labels(&mut sheet, root, path);
        let part_list_node =
            root.element("part-list").ok_or_else(|| MusicSheetReadingException::new("Undefined partListNode"))?;
        let part_inst = root.elements("part");
        let part_list = part_list_node.elements_all();
        let mut instrument_readers = self.initialize_reading(&mut sheet, &part_list, &part_inst)?;
        let mut could_read_measure = true;
        self.current_fraction = Fraction::of(0.0, 1.0);
        // Guitar Pro (and Sibelius, apparently) write octaves one too low
        let software =
            root.element("identification").and_then(|i| i.element("encoding")).and_then(|e| e.element("software"));
        let octave_plus_one_encoding = software.is_some_and(|s| s.value == "Guitar Pro 5");
        while could_read_measure {
            // changing NewPartAndSystemAfterFinalBarline needs a reload to renumber
            if let Some(m) = self.current_measure
                && sheet.source_measure(m).has_end_line
                && self.rules.new_part_and_system_after_final_barline
            {
                source_measure_counter = 0;
            }
            sheet.discarded_source_measure = Some(SourceMeasure::new(self.complete_number_of_staves));
            let measure = SourceMeasureIx::new(sheet.source_measures.len());
            self.current_measure = Some(measure);
            for reader in &mut instrument_readers {
                if !could_read_measure {
                    break;
                }
                could_read_measure = reader
                    .read_next_xml_measure(
                        &mut sheet,
                        &mut self.repetition_instruction_reader,
                        measure,
                        self.current_fraction,
                        octave_plus_one_encoding,
                    )
                    .map_err(|e| MusicSheetReadingException::with_inner("Error while reading instruments.", &e))?;
            }
            if could_read_measure {
                let m = sheet.discarded_source_measure.take().expect("measure being read");
                sheet.add_measure(m);
                self.check_if_rhythm_instructions_are_set_and_equal(&mut sheet, &mut instrument_readers)?;
                self.check_source_measure_for_null_entries(&mut sheet);
                source_measure_counter =
                    self.set_source_measure_duration(&mut sheet, &instrument_readers, source_measure_counter)?;
                let current_fraction = Fraction::create_from_fraction(&self.current_fraction);
                sheet.source_measure_mut(measure).absolute_timestamp = current_fraction;
                let number = sheet.source_measure(measure).measure_number;
                sheet.sheet_errors().finalize_measure(number);
                let duration = sheet.source_measure(measure).duration;
                self.current_fraction.add(&duration);
                self.previous_measure = Some(measure);
            }
        }
        self.repetition_instruction_reader.remove_redundant_instructions(&mut sheet);
        let instructions = self.repetition_instruction_reader.repetition_instructions.clone();
        self.repetition_calculator
            .calculate_repetitions(&mut sheet, &instructions)
            .map_err(MusicSheetReadingException::new)?;
        sheet.check_for_instrument_with_no_voice();
        sheet.fill_staff_list();
        for module in &mut self.after_sheet_reading_modules {
            module.calculate(&mut sheet);
        }
        // `userStartTempoInBPM || DefaultStartTempoInBpm`
        if sheet.user_start_tempo_in_bpm == 0.0 || sheet.user_start_tempo_in_bpm.is_nan() {
            sheet.user_start_tempo_in_bpm = sheet.default_start_tempo_in_bpm();
        }
        Ok(sheet)
    }

    fn initialize_reading(
        &mut self,
        sheet: &mut MusicSheet,
        part_list: &[IXmlElement],
        part_inst: &[IXmlElement],
    ) -> Result<Vec<InstrumentReader>, MusicSheetReadingException> {
        let instrument_dict = self.create_instrument_groups(sheet, part_list)?;
        self.complete_number_of_staves = Self::get_complete_number_of_staves_from_xml(part_inst)?;
        if !part_inst.is_empty() {
            self.repetition_instruction_reader.set_music_sheet(sheet);
            self.current_fraction = Fraction::of(0.0, 1.0);
            self.current_measure = None;
            self.previous_measure = None;
        }
        let mut readers = Vec::new();
        let mut counter = 0;
        for node in part_inst {
            let Some(id) = node.attribute("id") else { continue };
            let instrument = *instrument_dict
                .get(id)
                .ok_or_else(|| MusicSheetReadingException::new("TypeError: part without score-part"))?;
            let xml_measure_list = node.elements("measure");
            let number_of_staves = match Self::get_instrument_number_of_staves_from_xml(node) {
                Ok(n) => n,
                Err(_) => {
                    let name = sheet.instrument(instrument).name().to_string();
                    sheet.sheet_errors().push(format!("Invalid number of staves at instrument: {name}"));
                    continue;
                }
            };
            Instrument::create_staves(sheet, instrument, number_of_staves);
            readers.push(InstrumentReader::new(sheet, xml_measure_list.clone(), instrument));
            let list = &mut self.repetition_instruction_reader.xml_measure_list;
            if counter >= list.len() {
                list.resize(counter + 1, Vec::new());
            }
            list[counter] = xml_measure_list;
            counter += 1;
        }
        Ok(readers)
    }

    fn rhythm_of(sheet: &MusicSheet, i: InstructionIx) -> &RhythmInstruction {
        sheet.instruction(i).rhythm().expect("rhythm instruction")
    }

    fn last_instruction(sheet: &MusicSheet, sse: SourceStaffEntryIx) -> Option<InstructionIx> {
        sheet.source_staff_entry(sse).instructions.last().copied()
    }

    fn is_rhythm(sheet: &MusicSheet, i: Option<InstructionIx>) -> bool {
        i.is_some_and(|i| matches!(sheet.instruction(i).kind, InstructionKind::Rhythm(_)))
    }

    fn push_rhythm(sheet: &mut MusicSheet, rhythm: RhythmInstruction) -> InstructionIx {
        sheet.push_instruction(AbstractNotationInstruction::new(None, InstructionKind::Rhythm(rhythm)))
    }

    /// Makes all staves of the measure carry the same (largest) time signature; a 4/4 or
    /// 2/2 given both as symbol and as fraction ends up as fraction.
    fn check_if_rhythm_instructions_are_set_and_equal(
        &self,
        sheet: &mut MusicSheet,
        instrument_readers: &mut [InstrumentReader],
    ) -> Result<(), MusicSheetReadingException> {
        let measure = self.current_measure.expect("measure");
        let n = self.complete_number_of_staves;
        let first_sse = |sheet: &MusicSheet, i: usize| {
            sheet.source_measure(measure).first_instructions_staff_entries.get(i).copied().flatten()
        };
        let mut rhythm_instructions: Vec<InstructionIx> = Vec::new();
        for i in 0..n {
            if let Some(sse) = first_sse(sheet, i) {
                let last = Self::last_instruction(sheet, sse);
                if Self::is_rhythm(sheet, last) {
                    rhythm_instructions.push(last.unwrap());
                }
            }
        }
        let mixed = Self::are_rhythm_instructions_mixed(sheet, &rhythm_instructions);
        let mut max_rhythm_value = 0.0;
        let mut index: Option<usize> = None;
        for (idx, &ri) in rhythm_instructions.iter().enumerate() {
            let r = Self::rhythm_of(sheet, ri);
            if r.rhythm.real_value() > max_rhythm_value {
                if mixed && r.symbol_enum != RhythmSymbolEnum::None {
                    continue;
                }
                max_rhythm_value = r.rhythm.real_value();
                // `indexOf` finds the first occurrence of the same object
                index = rhythm_instructions.iter().position(|&x| x == ri).or(Some(idx));
            }
        }
        if !rhythm_instructions.is_empty() && rhythm_instructions.len() < n {
            let index = index.ok_or_else(|| MusicSheetReadingException::new("TypeError: rhythmInstructions[-1]"))?;
            let rhythm_instruction = Self::rhythm_of(sheet, rhythm_instructions[index]).clone_instruction();
            for i in 0..n {
                if let Some(sse) = first_sse(sheet, i)
                    && !Self::is_rhythm(sheet, Self::last_instruction(sheet, sse))
                {
                    SourceStaffEntry::remove_all_instructions_of_type_rhythm_instruction(sheet, sse);
                    let r = Self::push_rhythm(sheet, rhythm_instruction.clone_instruction());
                    sheet.source_staff_entry_mut(sse).instructions.push(r);
                }
                if first_sse(sheet, i).is_none() {
                    let sse = sheet.push_source_staff_entry(SourceStaffEntry::new(None, None));
                    SourceMeasure::set_staff_entry_slot(
                        &mut sheet.source_measure_mut(measure).first_instructions_staff_entries,
                        i,
                        Some(sse),
                    );
                    let r = Self::push_rhythm(sheet, rhythm_instruction.clone_instruction());
                    sheet.source_staff_entry_mut(sse).instructions.push(r);
                }
            }
            // the shared clone is not in any staff entry
            let shared = Self::push_rhythm(sheet, rhythm_instruction);
            for reader in instrument_readers.iter_mut() {
                reader.set_active_rhythm(Some(shared));
            }
        }
        if rhythm_instructions.is_empty() && measure.ix() == 0 {
            let rhythm_instruction = Self::push_rhythm(
                sheet,
                RhythmInstruction::new(Fraction::new(4.0, 4.0, 0.0, false), RhythmSymbolEnum::None),
            );
            for i in 0..n {
                let sse = match first_sse(sheet, i) {
                    None => {
                        let sse = sheet.push_source_staff_entry(SourceStaffEntry::new(None, None));
                        SourceMeasure::set_staff_entry_slot(
                            &mut sheet.source_measure_mut(measure).first_instructions_staff_entries,
                            i,
                            Some(sse),
                        );
                        sse
                    }
                    Some(sse) => {
                        SourceStaffEntry::remove_all_instructions_of_type_rhythm_instruction(sheet, sse);
                        sse
                    }
                };
                sheet.source_staff_entry_mut(sse).instructions.push(rhythm_instruction);
            }
            for reader in instrument_readers.iter_mut() {
                reader.set_active_rhythm(Some(rhythm_instruction));
            }
        }
        for &ri in &rhythm_instructions {
            let value = Self::rhythm_of(sheet, ri).rhythm.real_value();
            if value < max_rhythm_value {
                // OSMD indexes the staves by the position in rhythmInstructions ("TODO Test correctness")
                let pos = rhythm_instructions.iter().position(|&x| x == ri).unwrap();
                if let Some(sse) = first_sse(sheet, pos)
                    && Self::is_rhythm(sheet, Self::last_instruction(sheet, sse))
                {
                    let index =
                        index.ok_or_else(|| MusicSheetReadingException::new("TypeError: rhythmInstructions[-1]"))?;
                    let clone = Self::rhythm_of(sheet, rhythm_instructions[index]).clone_instruction();
                    let r = Self::push_rhythm(sheet, clone);
                    let instrs = &mut sheet.source_staff_entry_mut(sse).instructions;
                    let last = instrs.len() - 1;
                    instrs[last] = r;
                }
            }
            let r = Self::rhythm_of(sheet, ri);
            if (r.rhythm.real_value() - max_rhythm_value).abs() < 0.000001
                && r.symbol_enum != RhythmSymbolEnum::None
                && mixed
            {
                sheet.instruction_mut(ri).rhythm_mut().unwrap().symbol_enum = RhythmSymbolEnum::None;
            }
        }
        Ok(())
    }

    /// True for 4/4 next to common time (or 2/2 next to cut time).
    fn are_rhythm_instructions_mixed(sheet: &MusicSheet, rhythm_instructions: &[InstructionIx]) -> bool {
        let Some(&first) = rhythm_instructions.first() else { return false };
        let first = Self::rhythm_of(sheet, first);
        rhythm_instructions[1..].iter().any(|&ri| {
            let r = Self::rhythm_of(sheet, ri);
            (r.rhythm.real_value() - first.rhythm.real_value()).abs() < 0.000001 && r.symbol_enum != first.symbol_enum
        })
    }

    /// Sets the measure duration from the longest part and the active time signature.
    fn set_source_measure_duration(
        &self,
        sheet: &mut MusicSheet,
        instrument_readers: &[InstrumentReader],
        mut source_measure_counter: usize,
    ) -> Result<usize, MusicSheetReadingException> {
        let measure = self.current_measure.expect("measure");
        let mut active_rhythm = Fraction::of(0.0, 1.0);
        let mut instruments_max_tie_note_fractions = Vec::new();
        for reader in instrument_readers {
            instruments_max_tie_note_fractions.push(reader.max_tie_note_fraction());
            let r = reader
                .active_rhythm()
                .and_then(|r| sheet.instruction(r).rhythm())
                .ok_or_else(|| MusicSheetReadingException::new("TypeError: ActiveRhythm undefined"))?
                .rhythm;
            if active_rhythm.lt(&r) {
                active_rhythm = Fraction::new(r.numerator(), r.denominator(), 0.0, false);
            }
        }
        let mut instruments_durations =
            SourceMeasure::calculate_instruments_duration(sheet, measure, &instruments_max_tie_note_fractions);
        // ALIAS: `maxInstrumentDuration` is one of `instrumentsDurations` (or a fresh 0/1);
        // `max_index` tracks which, so the in-place `expand` and the identity test below
        // see the same object as in OSMD.
        let mut max_instrument_duration = Fraction::of(0.0, 1.0);
        let mut max_index = None;
        for (i, d) in instruments_durations.iter().enumerate() {
            if max_instrument_duration.lt(d) {
                max_instrument_duration = *d;
                max_index = Some(i);
            }
        }
        if Fraction::equal(&max_instrument_duration, &active_rhythm) {
            Self::check_fractions_for_equivalence(&mut max_instrument_duration, &active_rhythm);
        } else if max_instrument_duration.lt(&active_rhythm) {
            // reverseCheck returns maxInstDuration itself (see SourceMeasure::reverse_check)
            max_instrument_duration = SourceMeasure::reverse_check(sheet, measure, max_instrument_duration);
            Self::check_fractions_for_equivalence(&mut max_instrument_duration, &active_rhythm);
        }
        if let Some(i) = max_index {
            instruments_durations[i] = max_instrument_duration;
        }
        let implicit = self.check_if_measure_is_implicit(sheet, &max_instrument_duration, &active_rhythm);
        sheet.source_measure_mut(measure).implicit_measure = implicit;
        // a pickup measure keeps number 0; later implicit measures still count
        if !implicit || source_measure_counter > 0 {
            source_measure_counter += 1;
        }
        let m = sheet.source_measure_mut(measure);
        m.duration = max_instrument_duration;
        m.active_time_signature = Some(active_rhythm);
        m.measure_number = source_measure_counter;
        let all_same = Self::all_instruments_have_same_duration(&instruments_durations, &max_instrument_duration);
        for (i, d) in instruments_durations.iter().enumerate() {
            if (implicit && max_index != Some(i)) || !Fraction::equal(d, &active_rhythm) && !all_same {
                let first = sheet.get_global_staff_index_of_first_staff(InstrumentIx::new(i));
                for staff_index in 0..sheet.instruments[i].staves.len() {
                    if !self.graphical_measure_is_empty(sheet, first + staff_index) {
                        sheet.source_measure_mut(measure).set_error_in_graphical_measure(first + staff_index, true);
                        sheet.sheet_errors().push_measure_error("Given Notes don't correspond to measure duration.");
                    }
                }
            }
        }
        Ok(source_measure_counter)
    }

    /// E.g. a 1/1 measure in 4/4 becomes 4/4 (`expand`, which keeps the real value).
    fn check_fractions_for_equivalence(max_instrument_duration: &mut Fraction, active_rhythm: &Fraction) {
        if active_rhythm.denominator() > max_instrument_duration.denominator() {
            let factor = active_rhythm.denominator() / max_instrument_duration.denominator();
            max_instrument_duration.expand(factor);
        }
    }

    fn check_if_measure_is_implicit(
        &self,
        sheet: &MusicSheet,
        max_instrument_duration: &Fraction,
        active_rhythm: &Fraction,
    ) -> bool {
        match self.previous_measure {
            None => max_instrument_duration.lt(active_rhythm),
            Some(prev) => {
                Fraction::plus(sheet.source_measure(prev).duration, *max_instrument_duration).equals(active_rhythm)
            }
        }
    }

    /// OSMD's `maxInstrumentDuration !== new Fraction(0, 1)` is always true.
    fn all_instruments_have_same_duration(
        instruments_durations: &[Fraction],
        max_instrument_duration: &Fraction,
    ) -> bool {
        instruments_durations.iter().all(|d| d.equals(max_instrument_duration))
    }

    fn graphical_measure_is_empty(&self, sheet: &MusicSheet, index: usize) -> bool {
        let measure = sheet.source_measure(self.current_measure.expect("measure"));
        measure.vertical_source_staff_entry_containers.iter().all(|&c| sheet.vertical_container(c).get(index).is_none())
    }

    /// Removes voice entries without notes, then empty staff entries and containers (left
    /// over e.g. from the tie algorithm).
    fn check_source_measure_for_null_entries(&self, sheet: &mut MusicSheet) {
        let measure = self.current_measure.expect("measure");
        let containers = sheet.source_measure(measure).vertical_source_staff_entry_containers.clone();
        for &c in containers.iter().rev() {
            let len = sheet.vertical_container(c).staff_entries.len();
            for j in (0..len).rev() {
                let Some(sse) = sheet.vertical_container(c).staff_entries[j] else { continue };
                let ves = sheet.source_staff_entry(sse).voice_entries.clone();
                for &ve in ves.iter().rev() {
                    if sheet.voice_entry(ve).notes.is_empty() {
                        let voice = sheet.voice_entry(ve).parent_voice;
                        let list = &mut sheet.voice_mut(voice).voice_entries;
                        if let Some(p) = list.iter().position(|&x| x == ve) {
                            list.remove(p);
                        }
                        let list = &mut sheet.source_staff_entry_mut(sse).voice_entries;
                        if let Some(p) = list.iter().position(|&x| x == ve) {
                            list.remove(p);
                        }
                    }
                }
                let e = sheet.source_staff_entry(sse);
                if e.voice_entries.is_empty() && e.chord_symbol_containers.is_empty() {
                    sheet.vertical_container_mut(c).staff_entries[j] = None;
                }
            }
        }
        for &c in containers.iter().rev() {
            if sheet.vertical_container(c).staff_entries.iter().all(Option::is_none) {
                let list = &mut sheet.source_measure_mut(measure).vertical_source_staff_entry_containers;
                if let Some(p) = list.iter().position(|&x| x == c) {
                    list.remove(p);
                }
            }
        }
    }

    /// Title, subtitle, composer, lyricist and copyright.
    fn push_sheet_labels(&self, sheet: &mut MusicSheet, root: &IXmlElement, file_path: &str) {
        self.read_composer(sheet, root);
        self.read_title(sheet, root);
        self.read_copyright(sheet, root);
        if sheet.title.is_none() || sheet.composer.is_none() || sheet.subtitle.is_none() {
            // errors here are logged by OSMD and ignored
            let _ = self.read_title_and_composer_from_credits(sheet, root);
        }
        if sheet.title.is_none() {
            let bar_i = [file_path.rfind('/'), file_path.rfind('\\')].into_iter().flatten().max().unwrap_or(0);
            let filename = &file_path[bar_i..];
            let first = filename.split('.').next().unwrap_or("");
            sheet.title = Some(Label::from_text(first));
        }
    }

    fn present_attrs_with_value(elem: &IXmlElement, val: &str) -> bool {
        elem.attributes().iter().any(|a| a.value == val)
    }

    fn read_composer(&self, sheet: &mut MusicSheet, root: &IXmlElement) {
        let Some(identification) = root.element("identification") else { return };
        for creator in identification.elements("creator") {
            if creator.has_attributes {
                if Self::present_attrs_with_value(&creator, "composer") {
                    sheet.composer = Some(Label::from_text(js_trim(&creator.value)));
                    continue;
                }
                if Self::present_attrs_with_value(&creator, "lyricist")
                    || Self::present_attrs_with_value(&creator, "poet")
                {
                    sheet.lyricist = Some(Label::from_text(js_trim(&creator.value)));
                }
            }
        }
    }

    fn read_copyright(&self, sheet: &mut MusicSheet, root: &IXmlElement) {
        let Some(id_element) = root.elements("identification").into_iter().next() else { return };
        if let Some(r) = id_element.elements("rights").into_iter().find(|r| !r.value.is_empty()) {
            sheet.copyright = Some(Label::new(r.value.clone(), TextAlignmentEnum::CenterBottom, None, true));
        }
    }

    fn read_title_and_composer_from_credits(&self, sheet: &mut MusicSheet, root: &IXmlElement) -> Result<(), String> {
        if self.rules.sheet_composer_subtitle_use_legacy_parsing {
            return self.read_title_and_composer_from_credits_legacy(sheet, root);
        }
        let system_y_coordinates = Self::compute_system_y_coordinates(root);
        if system_y_coordinates == 0.0 {
            return Ok(());
        }
        let mut final_title: Option<String> = None;
        let mut final_subtitle: Option<String> = None;
        let mut final_composer: Option<String> = None;
        for credit in root.elements("credit") {
            let Some(page) = credit.attribute("page") else { return Ok(()) };
            if page != "1" {
                continue;
            }
            let type_child = credit.element("credit-type");
            let mut is_subtitle = type_child.as_ref().is_some_and(|t| t.value == "subtitle");
            let mut is_composer = !is_subtitle && type_child.as_ref().is_some_and(|t| t.value == "composer");
            let mut is_subtitle_or_composer = is_subtitle || is_composer;
            for credit_child in credit.elements("credit-words") {
                let value = js_trim(&credit_child.value).to_string();
                if value == "Copyright ©" {
                    continue; // a MuseScore default
                }
                let justify = credit_child.attribute("justify");
                if justify == Some("right") {
                    is_composer = true;
                    is_subtitle_or_composer = true;
                } else if justify == Some("center") && final_title.as_deref().is_some_and(|t| !t.is_empty()) {
                    is_subtitle = true;
                    is_subtitle_or_composer = true;
                }
                let credit_y = credit_child.attribute("default-y");
                let credit_y_info = credit_y.map_or(JS_MIN_VALUE, js_parse_float);
                if (credit_y.is_some() && credit_y_info > system_y_coordinates) || is_subtitle_or_composer {
                    if final_title.as_deref().is_none_or(str::is_empty) && !is_subtitle_or_composer {
                        final_title = Some(value);
                    } else if is_composer || justify == Some("right") {
                        final_composer = Some(match final_composer {
                            Some(c) if !c.is_empty() => format!("{c}\n{value}"),
                            _ => value,
                        });
                    } else if is_subtitle || justify != Some("right") && justify != Some("left") {
                        final_subtitle = Some(match final_subtitle {
                            Some(s) if !s.is_empty() => format!("{s}\n{value}"),
                            _ => value,
                        });
                    } else if justify == Some("left") {
                        if sheet.lyricist.is_none() {
                            sheet.lyricist = Some(Label::from_text(value));
                        }
                        break;
                    }
                }
            }
        }
        if sheet.title.is_none()
            && let Some(t) = final_title.filter(|t| !t.is_empty())
        {
            sheet.title = Some(Label::from_text(js_trim(&t)));
        }
        if sheet.subtitle.is_none()
            && let Some(s) = final_subtitle.filter(|s| !s.is_empty())
        {
            sheet.subtitle = Some(Label::from_text(js_trim(&s)));
        }
        if let Some(c) = final_composer.filter(|c| !c.is_empty()) {
            let override_composer = match &sheet.composer {
                None => true,
                // the credits are more likely the rendering intent, unless the metadata has more lines
                Some(existing) => c.matches('\n').count().min(1) + 1 > existing.text.matches('\n').count().min(1),
            };
            if override_composer {
                sheet.composer = Some(Label::from_text(js_trim(&c)));
            }
        }
        Ok(())
    }

    /// Deprecated pre-1.8.6 parsing (`SheetComposerSubtitleUseLegacyParsing`).
    fn read_title_and_composer_from_credits_legacy(
        &self,
        sheet: &mut MusicSheet,
        root: &IXmlElement,
    ) -> Result<(), String> {
        let system_y_coordinates = Self::compute_system_y_coordinates(root);
        if system_y_coordinates == 0.0 {
            return Ok(());
        }
        let mut largest_title_credit_size = 1.0;
        let mut final_title: Option<String> = None;
        let mut largest_credit_y_info = 0.0;
        let mut final_subtitle: Option<String> = None;
        let mut possible_title: Option<String> = None;
        for credit in root.elements("credit") {
            let Some(page) = credit.attribute("page") else { return Ok(()) };
            if page != "1" {
                continue;
            }
            let credit_child = credit.element("credit-words").ok_or("TypeError: credit without credit-words")?;
            let Some(justify) = credit_child.attribute("justify") else { break };
            let credit_y = credit_child.attribute("default-y");
            let credit_y_info = credit_y.map_or(JS_MIN_VALUE, js_parse_float);
            let is_subtitle = credit.element("credit-type").is_some_and(|t| t.value == "subtitle");
            if (credit_y.is_some() && credit_y_info > system_y_coordinates) || is_subtitle {
                if sheet.title.is_none()
                    && !is_subtitle
                    && let Some(size) = credit_child.attribute("font-size").filter(|s| !s.is_empty())
                {
                    let size = js_parse_float(size);
                    if largest_title_credit_size < size {
                        largest_title_credit_size = size;
                        final_title = Some(credit_child.value.clone());
                    }
                }
                if sheet.subtitle.is_none() && (justify != "right" && justify != "left" || is_subtitle) {
                    if largest_credit_y_info < credit_y_info {
                        largest_credit_y_info = credit_y_info;
                        if possible_title.as_deref().is_some_and(|p| !p.is_empty()) {
                            final_subtitle = possible_title.take();
                        }
                        possible_title = Some(credit_child.value.clone());
                    } else {
                        final_subtitle = Some(match final_subtitle {
                            Some(s) if !s.is_empty() => format!("{s}\n{}", credit_child.value),
                            _ => credit_child.value.clone(),
                        });
                    }
                }
                match justify {
                    "right" if sheet.composer.is_none() => {
                        sheet.composer = Some(Label::from_text(js_trim(&credit_child.value)))
                    }
                    "left" if sheet.lyricist.is_none() => {
                        sheet.lyricist = Some(Label::from_text(js_trim(&credit_child.value)))
                    }
                    _ => {}
                }
            }
        }
        if sheet.title.is_none()
            && let Some(t) = final_title.filter(|t| !t.is_empty())
        {
            sheet.title = Some(Label::from_text(js_trim(&t)));
        }
        if sheet.subtitle.is_none()
            && let Some(s) = final_subtitle.filter(|s| !s.is_empty())
        {
            sheet.subtitle = Some(Label::from_text(js_trim(&s)));
        }
        Ok(())
    }

    fn compute_system_y_coordinates(root: &IXmlElement) -> f64 {
        let Some(defaults) = root.element("defaults") else { return 0.0 };
        // a missing <page-height> under <page-layout> throws in OSMD and returns 0
        let paper_height = match defaults.element("page-layout") {
            None => 0.0,
            Some(layout) => match layout.element("page-height") {
                Some(h) => js_parse_float(&h.value),
                None => return 0.0,
            },
        };
        let mut top_system_distance = 0.0;
        'parts: for part in root.elements("part") {
            for measure in part.elements("measure") {
                if let Some(print) = measure.element("print") {
                    for syslab in print.elements("system-layout") {
                        if let Some(t) = syslab.element("top-system-distance") {
                            top_system_distance = js_parse_float(&t.value);
                            break 'parts;
                        }
                    }
                    break;
                }
            }
        }
        if let Some(t) = defaults.element("system-layout").and_then(|s| s.element("top-system-distance")) {
            top_system_distance = js_parse_float(&t.value);
        }
        if top_system_distance == 0.0 {
            return 0.0;
        }
        paper_height - top_system_distance
    }

    fn read_title(&self, sheet: &mut MusicSheet, root: &IXmlElement) {
        let title_node = root.element("work");
        if let Some(t) = title_node.as_ref().and_then(|w| w.element("work-title")).filter(|t| !t.value.is_empty()) {
            sheet.title = Some(Label::from_text(js_trim(&t.value)));
        }
        let mut final_sub_title = String::new();
        if let Some(movement) = root.element("movement-title") {
            if sheet.title.is_none() {
                sheet.title = Some(Label::from_text(js_trim(&movement.value)));
            } else {
                final_sub_title = js_trim(&movement.value).to_string();
            }
        }
        if let Some(n) = title_node.as_ref().and_then(|w| w.element("work-number")) {
            let work_number = n.value;
            if !work_number.is_empty() {
                if final_sub_title.is_empty() {
                    final_sub_title = work_number;
                } else {
                    final_sub_title = format!("{final_sub_title}, {work_number}");
                }
            }
        }
        if !final_sub_title.is_empty() {
            sheet.subtitle = Some(Label::from_text(final_sub_title));
        }
    }

    /// The instruments and part groups of the `<part-list>`; returns id to instrument.
    fn create_instrument_groups(
        &self,
        sheet: &mut MusicSheet,
        entry_list: &[IXmlElement],
    ) -> Result<IndexMap<String, InstrumentIx>, MusicSheetReadingException> {
        let mut instrument_id = 0;
        let mut instrument_dict = IndexMap::new();
        let mut current_group: Option<InstrumentalGroupIx> = None;
        let err = || MusicSheetReadingException::new("Error while reading Instruments");
        for node in entry_list {
            if node.name == "score-part" {
                let id_string = node.attribute("id").ok_or_else(err)?.to_string();
                let instrument =
                    sheet.push_instrument(Instrument::new(instrument_id, id_string.clone(), current_group));
                instrument_id += 1;
                for part_element in node.elements_all() {
                    // per-element errors are logged and skipped in OSMD
                    let _ = Self::read_part_element(sheet, instrument, &part_element);
                }
                if sheet.instrument(instrument).sub_instruments.is_empty() {
                    let name = sheet.instrument(instrument).name().to_string();
                    sheet.instrument_mut(instrument).sub_instruments.push(SubInstrument::new(&name));
                }
                instrument_dict.insert(id_string, instrument);
                match current_group {
                    Some(g) => {
                        sheet.instrumental_group_mut(g).instrumental_groups.push(GroupMember::Instrument(instrument))
                    }
                    None => sheet.instrumental_groups.push(GroupMember::Instrument(instrument)),
                }
            } else if node.name == "part-group" {
                let type_ = node.attribute("type").ok_or_else(err)?;
                if type_ == "start" {
                    let group = sheet.push_instrumental_group(InstrumentalGroup::new("group", current_group));
                    match current_group {
                        Some(g) => sheet.instrumental_group_mut(g).instrumental_groups.push(GroupMember::Group(group)),
                        None => sheet.instrumental_groups.push(GroupMember::Group(group)),
                    }
                    current_group = Some(group);
                } else if type_ == "stop"
                    && let Some(g) = current_group
                {
                    if sheet.instrumental_group(g).instrumental_groups.len() == 1 {
                        let instr = sheet.instrumental_group(g).instrumental_groups[0];
                        let parent_list = match sheet.instrumental_group(g).parent() {
                            Some(p) => &mut sheet.instrumental_group_mut(p).instrumental_groups,
                            None => &mut sheet.instrumental_groups,
                        };
                        parent_list.push(instr);
                        if let Some(pos) = parent_list.iter().position(|&m| m == GroupMember::Group(g)) {
                            parent_list.remove(pos);
                        }
                    }
                    current_group = sheet.instrumental_group(g).parent();
                }
            }
        }
        for i in 0..sheet.instruments.len() {
            if sheet.instruments[i].name().is_empty() {
                let name = format!("Instr. {}", sheet.instruments[i].id_string());
                sheet.instruments[i].set_name(name);
            }
        }
        Ok(instrument_dict)
    }

    fn read_part_element(
        sheet: &mut MusicSheet,
        instrument: InstrumentIx,
        part_element: &IXmlElement,
    ) -> Result<(), String> {
        match part_element.name.as_str() {
            "part-name" => {
                let inst = sheet.instrument_mut(instrument);
                inst.set_name(part_element.value.clone());
                if part_element.attribute("print-object") == Some("no") {
                    inst.name_label.print = false;
                }
            }
            "part-abbreviation" => {
                sheet.instrument_mut(instrument).part_abbreviation = Some(part_element.value.clone())
            }
            "score-instrument" => {
                let name = sheet.instrument(instrument).name().to_string();
                let mut sub = SubInstrument::new(&name);
                sub.id_string =
                    Some(part_element.first_attribute.as_ref().ok_or("TypeError: firstAttribute")?.value.clone());
                if let Some(sub_element) = part_element.element("instrument-name") {
                    sub.name = sub_element.value.clone();
                    sub.set_midi_instrument(&sub_element.value, &name);
                }
                sheet.instrument_mut(instrument).sub_instruments.push(sub);
            }
            "midi-instrument" => {
                let first_attr =
                    part_element.first_attribute.as_ref().ok_or("TypeError: firstAttribute")?.value.clone();
                let inst = sheet.instrument(instrument);
                let mut sub = inst.get_sub_instrument(&first_attr);
                if let Some(i) = inst
                    .sub_instruments
                    .iter()
                    .position(|s| s.id_string.as_deref() == Some(part_element.value.as_str()))
                {
                    sub = Some(i);
                }
                for instrument_element in part_element.elements_all() {
                    // errors per element are logged and skipped
                    let _ = Self::read_midi_element(sheet, instrument, sub, &instrument_element);
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn read_midi_element(
        sheet: &mut MusicSheet,
        instrument: InstrumentIx,
        sub: Option<usize>,
        element: &IXmlElement,
    ) -> Result<(), String> {
        let sub_ix = || sub.ok_or_else(|| "TypeError: subInstrument undefined".to_string());
        match element.name.as_str() {
            "midi-channel" => {
                if js_parse_int(&element.value) == 10.0 {
                    sheet.instrument_mut(instrument).set_midi_instrument_id(Some(MidiInstrument::Percussion));
                }
            }
            "midi-program" => {
                let inst = sheet.instrument(instrument);
                if !inst.sub_instruments.is_empty() && inst.midi_instrument_id() != Some(MidiInstrument::Percussion) {
                    let s = sub_ix()?;
                    let v = js_max(0.0, js_parse_int(&element.value) - 1.0);
                    sheet.instrument_mut(instrument).sub_instruments[s].midi_instrument_id =
                        MidiInstrument::from_value(v);
                }
            }
            "midi-unpitched" => {
                let s = sub_ix()?;
                sheet.instrument_mut(instrument).sub_instruments[s].fixed_key =
                    js_max(0.0, js_parse_int(&element.value));
            }
            "volume" => {
                let s = sub_ix()?;
                sheet.instrument_mut(instrument).sub_instruments[s].volume = js_parse_float(&element.value) / 127.0;
            }
            "pan" => {
                let s = sub_ix()?;
                sheet.instrument_mut(instrument).sub_instruments[s].pan = Some(js_parse_float(&element.value) / 64.0);
            }
            _ => {}
        }
        Ok(())
    }

    /// Staves of all parts, from each part's first measure.
    fn get_complete_number_of_staves_from_xml(part_inst: &[IXmlElement]) -> Result<usize, MusicSheetReadingException> {
        let mut num = 0.0;
        for part_node in part_inst {
            if let Some(xml_measure) = part_node.elements("measure").first() {
                match xml_measure.element("attributes").and_then(|a| a.element("staves")) {
                    None => num += 1.0,
                    Some(staves) => num += js_parse_int(&staves.value),
                }
            }
        }
        if num.is_nan() || num <= 0.0 {
            return Err(MusicSheetReadingException::new("Invalid number of staves."));
        }
        Ok(num as usize)
    }

    fn get_instrument_number_of_staves_from_xml(part_node: &IXmlElement) -> Result<usize, MusicSheetReadingException> {
        let mut num = 0.0;
        if let Some(xml_measure) = part_node.element("measure") {
            num = match xml_measure.element("attributes").and_then(|a| a.element("staves")) {
                None => 1.0,
                Some(staves) => js_parse_int(&staves.value),
            };
        }
        if num.is_nan() || num <= 0.0 {
            return Err(MusicSheetReadingException::new("Invalid number of Staves."));
        }
        Ok(num as usize)
    }
}

/// JS `Number.MIN_VALUE` (the smallest subnormal).
const JS_MIN_VALUE: f64 = 5e-324;
