//! Port of `src/MusicalScore/ScoreIO/MusicSymbolModules/RepetitionInstructionReader.ts` (OSMD 1.9.7).
//!
//! The sheet is passed to every call instead of being stored. Where OSMD throws a TypeError
//! (a missing attribute's `.value`, `.length` of a failed `match`, an undefined direction
//! type node) the handlers return `Err`, for the caller's per-measure try/catch.

use crate::common::file_io::IXmlElement;
use crate::common::strings::string_util::StringUtil;
use crate::musical_score::ix::*;
use crate::musical_score::music_sheet::MusicSheet;
use crate::musical_score::score_io::music_symbol_modules::repetition_calculator::js_array_sort;
use crate::common::js::js_trim;
use crate::musical_score::voice_data::instructions::repetition_instruction::{
    AlignmentType, RepetitionInstruction, RepetitionInstructionComparer, RepetitionInstructionEnum as E,
};

#[derive(Clone, Debug, Default)]
pub struct RepetitionInstructionReader {
    /// All repetition instructions of the sheet, in reading order.
    pub repetition_instructions: Vec<RepetitionInstructionIx>,
    pub xml_measure_list: Vec<Vec<IXmlElement>>,
    current_measure_index: usize,
}

impl RepetitionInstructionReader {
    pub fn new() -> Self {
        RepetitionInstructionReader::default()
    }

    /// `set MusicSheet`.
    pub fn set_music_sheet(&mut self, sheet: &MusicSheet) {
        self.xml_measure_list = vec![Vec::new(); sheet.instruments.len()];
        self.repetition_instructions = Vec::new();
    }

    pub fn prepare_reading_measure(&mut self, _measure: SourceMeasureIx, current_measure_index: usize) {
        self.current_measure_index = current_measure_index;
    }

    pub fn handle_line_repetition_instructions(
        &mut self,
        sheet: &mut MusicSheet,
        barline_node: &IXmlElement,
    ) -> Result<bool, String> {
        let mut piece_ending_detected = false;
        let barline_node_elements = barline_node.elements_all();
        if barline_node_elements.is_empty() {
            return Ok(piece_ending_detected);
        }
        let mut has_repeat = false;
        let mut direction = String::new();
        let mut type_ = String::new();
        let mut style = String::new();
        let mut ending_indices: Vec<f64> = Vec::new();

        if let Some(style_node) = barline_node.element("bar-style") {
            style = style_node.value;
        }
        let location = match barline_node.attribute("location") {
            Some(l) if !barline_node.attributes().is_empty() => l.to_string(),
            _ => "right".to_string(),
        };

        for child_node in &barline_node_elements {
            if child_node.name == "repeat" && child_node.has_attributes {
                has_repeat = true;
                direction = child_node
                    .attribute("direction")
                    .ok_or("TypeError: repeat without direction attribute")?
                    .to_string();
            } else if child_node.name == "ending"
                && child_node.has_attributes
                && child_node.attribute("number").is_some()
            {
                // OSMD's `attribute("type") !== undefined` is always true (the DOM gives null).
                if child_node.attribute("print-object") == Some("no") {
                    continue;
                }
                type_ = child_node.attribute("type").ok_or("TypeError: ending without type attribute")?.to_string();
                let mut num = child_node.attribute("number").unwrap_or_default().to_string();
                if !child_node.value.is_empty() {
                    num = child_node.value.clone();
                }
                // OSMD splits on the literal string "[,+]" and `match`es a non-global "[0-9]",
                // so each piece yields only its first digit ("1, 2" gives [1], "10" gives [1]),
                // and a piece without a digit throws.
                for separated_ending_index in num.split("[,+]") {
                    let first_digit = separated_ending_index
                        .chars()
                        .find(char::is_ascii_digit)
                        .ok_or("TypeError: Cannot read properties of null (reading 'length')")?;
                    ending_indices.push(f64::from(first_digit.to_digit(10).unwrap_or_default()));
                }
            }
        }

        if style == "light-heavy" && ending_indices.is_empty() && !has_repeat {
            piece_ending_detected = true;
        }
        if has_repeat || !ending_indices.is_empty() {
            let measure_index = self.current_measure_index;
            if location == "left" {
                if type_ == "start" {
                    let instruction = RepetitionInstruction::new(
                        measure_index,
                        E::Ending,
                        AlignmentType::Begin,
                        None,
                        Some(&ending_indices),
                    );
                    self.add_instruction(sheet, instruction);
                }
                if direction == "forward" {
                    self.add_instruction(
                        sheet,
                        RepetitionInstruction::new(measure_index, E::StartLine, AlignmentType::End, None, None),
                    );
                }
            } else {
                if type_ == "stop" {
                    let instruction = RepetitionInstruction::new(
                        measure_index,
                        E::Ending,
                        AlignmentType::End,
                        None,
                        Some(&ending_indices),
                    );
                    self.add_instruction(sheet, instruction);
                } else if type_ == "discontinue" {
                    let instruction = RepetitionInstruction::new(
                        measure_index,
                        E::Ending,
                        AlignmentType::Discontinue,
                        None,
                        Some(&ending_indices),
                    );
                    self.add_instruction(sheet, instruction);
                }
                if direction == "backward" {
                    self.add_instruction(
                        sheet,
                        RepetitionInstruction::new(measure_index, E::BackJumpLine, AlignmentType::End, None, None),
                    );
                }
            }
        }
        Ok(piece_ending_detected)
    }

    pub fn handle_repetition_instructions_from_words_or_symbols(
        &mut self,
        sheet: &mut MusicSheet,
        direction_type_node: Option<&IXmlElement>,
        _relative_measure_position: f64,
    ) -> Result<bool, String> {
        let direction_type_node = direction_type_node.ok_or("TypeError: directionTypeNode is undefined")?;
        let measure_index = self.current_measure_index;
        let new_instruction =
            |type_: E| RepetitionInstruction::new(measure_index, type_, AlignmentType::End, None, None);
        if let Some(words_node) = direction_type_node.element("words") {
            let ds_reg_ex = r"d\s?\.s\.";
            let dc_reg_ex = r"d\.\s?c\.";
            let inner_text = js_trim(&words_node.value).to_lowercase();
            let contains = |word: &str, ignore_case: bool| {
                StringUtil::string_contains_separated_word(&inner_text, word, ignore_case)
            };
            let type_ = if contains(&format!("{ds_reg_ex} al fine"), true) {
                Some(E::DalSegnoAlFine)
            } else if contains(&format!("{dc_reg_ex} al coda"), true) {
                Some(E::DaCapoAlCoda)
            } else if contains(&format!("{dc_reg_ex} al fine"), true) {
                Some(E::DaCapoAlFine)
            } else if contains(dc_reg_ex, false) || contains(r"da\s?capo", true) {
                Some(E::DaCapo)
            } else if contains(ds_reg_ex, true) || contains(r"dal\s?segno", true) {
                if contains(r"al\s?coda", true) { Some(E::DalSegnoAlCoda) } else { Some(E::DalSegno) }
            } else if contains(r"to\s?coda", true) || contains("a (la )?coda", true) {
                Some(E::ToCoda)
            } else if contains("fine", true) {
                Some(E::Fine)
            } else if contains("coda", true) {
                Some(E::Coda)
            } else if contains("segno", true) {
                Some(E::Segno)
            } else {
                None
            };
            if let Some(type_) = type_ {
                self.add_instruction(sheet, new_instruction(type_));
                return Ok(true);
            }
        } else if direction_type_node.element("segno").is_some() {
            self.add_instruction(sheet, new_instruction(E::Segno));
            return Ok(true);
        } else if direction_type_node.element("coda").is_some() {
            self.add_instruction(sheet, new_instruction(E::Coda));
            return Ok(true);
        }
        Ok(false)
    }

    pub fn remove_redundant_instructions(&mut self, sheet: &mut MusicSheet) {
        let mut segno_count: i64 = 0;
        let mut coda_count: i64 = 0;
        let mut to_coda_count: i64 = 0;
        let mut dal_segna_count: i64 = 0;
        let mut index: isize = 0;
        while (index as usize) < self.repetition_instructions.len() {
            let instruction = self.repetition_instructions[index as usize];
            let (instruction_type, instruction_measure) = {
                let instr = sheet.repetition_instruction(instruction);
                (instr.type_, instr.measure_index)
            };
            match instruction_type {
                E::Coda => {
                    if to_coda_count > 0
                        && self.find_instruction_in_previous_measure(sheet, index, instruction_measure, E::ToCoda)
                    {
                        sheet.repetition_instruction_mut(instruction).type_ = E::None;
                    }
                }
                // two segnos in a row
                E::Segno if segno_count - dal_segna_count > 0 => {
                    let mut found_instruction = false;
                    for &instr in &self.repetition_instructions {
                        if instruction_measure as i64 - sheet.repetition_instruction(instr).measure_index as i64 == 1 {
                            match sheet.repetition_instruction(instr).type_ {
                                E::BackJumpLine => {
                                    sheet.repetition_instruction_mut(instr).type_ =
                                        if to_coda_count - coda_count > 0 { E::DalSegnoAlCoda } else { E::DalSegno };
                                    sheet.repetition_instruction_mut(instruction).type_ = E::None;
                                    found_instruction = true;
                                }
                                E::DalSegno | E::DalSegnoAlFine | E::DalSegnoAlCoda => {
                                    sheet.repetition_instruction_mut(instruction).type_ = E::None;
                                    found_instruction = true;
                                }
                                _ => {}
                            }
                        }
                        if found_instruction {
                            break;
                        }
                    }
                    if !found_instruction {
                        let instr = sheet.repetition_instruction_mut(instruction);
                        instr.type_ = if to_coda_count - coda_count > 0 { E::DalSegnoAlCoda } else { E::DalSegno };
                        instr.alignment = AlignmentType::End;
                        // Never 0 here: an earlier, different segno sits in an earlier measure.
                        instr.measure_index = instr.measure_index.wrapping_sub(1);
                    }
                }
                _ => {}
            }

            let current_type = sheet.repetition_instruction(instruction).type_;
            if self.backward_search_for_previous_identical_instruction(sheet, index, instruction)
                || current_type == E::None
            {
                self.repetition_instructions.remove(index as usize);
                index -= 1;
            } else {
                match current_type {
                    E::ToCoda => to_coda_count += 1,
                    E::Coda => coda_count += 1,
                    E::Segno => segno_count += 1,
                    E::DalSegnoAlFine | E::DalSegnoAlCoda => dal_segna_count += 1,
                    _ => {}
                }
            }
            index += 1;
        }
        let sheet: &MusicSheet = sheet;
        js_array_sort(&mut self.repetition_instructions, |x, y| {
            RepetitionInstructionComparer::compare(
                sheet,
                sheet.repetition_instruction(x),
                sheet.repetition_instruction(y),
            )
        });
    }

    fn find_instruction_in_previous_measure(
        &self,
        sheet: &MusicSheet,
        current_instruction_index: isize,
        current_measure_index: usize,
        searched_type: E,
    ) -> bool {
        self.repetition_instructions[..current_instruction_index as usize].iter().rev().any(|&ix| {
            let instruction = sheet.repetition_instruction(ix);
            current_measure_index as i64 - instruction.measure_index as i64 == 1 && instruction.type_ == searched_type
        })
    }

    fn backward_search_for_previous_identical_instruction(
        &self,
        sheet: &MusicSheet,
        current_instruction_index: isize,
        current_instruction: RepetitionInstructionIx,
    ) -> bool {
        let current = sheet.repetition_instruction(current_instruction);
        self.repetition_instructions[..current_instruction_index as usize]
            .iter()
            .rev()
            .any(|&ix| sheet.repetition_instruction(ix).equals(current))
    }

    fn add_instruction(&mut self, sheet: &mut MusicSheet, new_instruction: RepetitionInstruction) {
        let exists =
            self.repetition_instructions.iter().any(|&ix| new_instruction.equals(sheet.repetition_instruction(ix)));
        if !exists {
            let ix = sheet.push_repetition_instruction(new_instruction);
            self.repetition_instructions.push(ix);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reader_at(measure_index: usize) -> RepetitionInstructionReader {
        let mut reader = RepetitionInstructionReader::new();
        reader.prepare_reading_measure(SourceMeasureIx::new(0), measure_index);
        reader
    }

    fn words(sheet: &mut MusicSheet, text: &str) -> Option<E> {
        let mut reader = reader_at(3);
        let node =
            IXmlElement::parse_document(&format!("<direction-type><words>{text}</words></direction-type>")).unwrap();
        let handled = reader.handle_repetition_instructions_from_words_or_symbols(sheet, Some(&node), 0.0).unwrap();
        assert_eq!(handled, !reader.repetition_instructions.is_empty());
        reader.repetition_instructions.first().map(|&ix| sheet.repetition_instruction(ix).type_)
    }

    #[test]
    fn words_recognition() {
        let mut sheet = MusicSheet::new();
        assert_eq!(words(&mut sheet, "D.S. al Fine"), Some(E::DalSegnoAlFine));
        assert_eq!(words(&mut sheet, " D.C. al Coda "), Some(E::DaCapoAlCoda));
        assert_eq!(words(&mut sheet, "D. C. al Fine"), Some(E::DaCapoAlFine));
        assert_eq!(words(&mut sheet, "D.C."), Some(E::DaCapo));
        assert_eq!(words(&mut sheet, "Da Capo"), Some(E::DaCapo));
        assert_eq!(words(&mut sheet, "Dal Segno al Coda"), Some(E::DalSegnoAlCoda));
        assert_eq!(words(&mut sheet, "D.S."), Some(E::DalSegno));
        assert_eq!(words(&mut sheet, "To Coda"), Some(E::ToCoda));
        assert_eq!(words(&mut sheet, "a la coda"), Some(E::ToCoda));
        assert_eq!(words(&mut sheet, "Fine"), Some(E::Fine));
        assert_eq!(words(&mut sheet, "Coda"), Some(E::Coda));
        assert_eq!(words(&mut sheet, "segno"), Some(E::Segno));
        assert_eq!(words(&mut sheet, "Finale"), None);
        assert_eq!(words(&mut sheet, "dolce"), None);
    }

    #[test]
    fn symbols_and_dedup() {
        let mut sheet = MusicSheet::new();
        let mut reader = reader_at(2);
        let segno = IXmlElement::parse_document("<direction-type><segno/></direction-type>").unwrap();
        assert!(reader.handle_repetition_instructions_from_words_or_symbols(&mut sheet, Some(&segno), 0.0).unwrap());
        assert!(reader.handle_repetition_instructions_from_words_or_symbols(&mut sheet, Some(&segno), 0.0).unwrap());
        assert_eq!(reader.repetition_instructions.len(), 1);
        let ins = sheet.repetition_instruction(reader.repetition_instructions[0]);
        assert_eq!((ins.measure_index, ins.type_, ins.alignment), (2, E::Segno, AlignmentType::End));
        let dynamics = IXmlElement::parse_document("<direction-type><dynamics/></direction-type>").unwrap();
        assert!(
            !reader.handle_repetition_instructions_from_words_or_symbols(&mut sheet, Some(&dynamics), 0.0).unwrap()
        );
        assert!(reader.handle_repetition_instructions_from_words_or_symbols(&mut sheet, None, 0.0).is_err());
    }

    fn barline(sheet: &mut MusicSheet, reader: &mut RepetitionInstructionReader, xml: &str) -> Result<bool, String> {
        let node = IXmlElement::parse_document(xml).unwrap();
        reader.handle_line_repetition_instructions(sheet, &node)
    }

    fn summary(
        sheet: &MusicSheet,
        reader: &RepetitionInstructionReader,
    ) -> Vec<(usize, E, AlignmentType, Option<Vec<f64>>)> {
        reader
            .repetition_instructions
            .iter()
            .map(|&ix| {
                let i = sheet.repetition_instruction(ix);
                (i.measure_index, i.type_, i.alignment, i.ending_indices.clone())
            })
            .collect()
    }

    #[test]
    fn ending_numbers_take_first_digit_only() {
        let mut sheet = MusicSheet::new();
        let mut reader = reader_at(4);
        let xml = r#"<barline location="left"><ending number="1, 2" type="start"/></barline>"#;
        assert!(!barline(&mut sheet, &mut reader, xml).unwrap());
        let xml = r#"<barline location="right"><ending number="1" type="stop">10.</ending><repeat direction="backward"/></barline>"#;
        assert!(!barline(&mut sheet, &mut reader, xml).unwrap());
        assert_eq!(
            summary(&sheet, &reader),
            vec![
                (4, E::Ending, AlignmentType::Begin, Some(vec![1.0])),
                (4, E::Ending, AlignmentType::End, Some(vec![1.0])),
                (4, E::BackJumpLine, AlignmentType::End, None),
            ]
        );
        let xml = r#"<barline location="left"><ending number="x" type="start"/></barline>"#;
        assert!(barline(&mut sheet, &mut reader, xml).is_err());
        let xml = r#"<barline><ending number="2" type="discontinue" print-object="no"/></barline>"#;
        assert!(!barline(&mut sheet, &mut reader, xml).unwrap());
        assert_eq!(reader.repetition_instructions.len(), 3);
    }

    #[test]
    fn forward_repeat_and_final_barline() {
        let mut sheet = MusicSheet::new();
        let mut reader = reader_at(1);
        let xml =
            r#"<barline location="left"><bar-style>heavy-light</bar-style><repeat direction="forward"/></barline>"#;
        assert!(!barline(&mut sheet, &mut reader, xml).unwrap());
        // StartLine keeps the constructor's default alignment End.
        assert_eq!(summary(&sheet, &reader), vec![(1, E::StartLine, AlignmentType::End, None)]);
        assert!(barline(&mut sheet, &mut reader, "<barline><bar-style>light-heavy</bar-style></barline>").unwrap());
        assert!(!barline(&mut sheet, &mut reader, r#"<barline><repeat/></barline>"#).unwrap());
        assert!(barline(&mut sheet, &mut reader, r#"<barline><repeat times="2"/></barline>"#).is_err());
    }

    #[test]
    fn redundant_segno_becomes_dal_segno() {
        let mut sheet = MusicSheet::new();
        let mut reader = RepetitionInstructionReader::new();
        let segno = IXmlElement::parse_document("<direction-type><segno/></direction-type>").unwrap();
        let to_coda = IXmlElement::parse_document("<direction-type><words>To Coda</words></direction-type>").unwrap();
        let coda = IXmlElement::parse_document("<direction-type><coda/></direction-type>").unwrap();
        for (measure, node) in [(1, &segno), (3, &to_coda), (4, &coda), (6, &segno)] {
            reader.prepare_reading_measure(SourceMeasureIx::new(0), measure);
            reader.handle_repetition_instructions_from_words_or_symbols(&mut sheet, Some(node), 0.0).unwrap();
        }
        reader.remove_redundant_instructions(&mut sheet);
        assert_eq!(
            summary(&sheet, &reader),
            vec![
                (1, E::Segno, AlignmentType::End, None),
                (3, E::ToCoda, AlignmentType::End, None),
                (5, E::DalSegnoAlCoda, AlignmentType::End, None),
            ]
        );
    }
}
