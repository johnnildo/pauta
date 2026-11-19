//! Port of `src/MusicalScore/ScoreIO/MusicSymbolModules/RepetitionCalculator.ts` (OSMD 1.9.7).
//!
//! OSMD's try/catch blocks are kept: every point where OSMD throws (an undefined source
//! measure, `last()` of an empty list) returns `Err`, and whatever was changed before it
//! stays changed, as in OSMD. A measure index of -1 is `usize::MAX` here (see
//! [`js_minus_one`]); it is only ever used to index the source measures, which then fails.

use crate::musical_score::ix::*;
use crate::musical_score::music_sheet::MusicSheet;
use crate::musical_score::music_source::repetition::Repetition;
use crate::musical_score::voice_data::instructions::repetition_instruction::{
    AlignmentType, RepetitionInstruction, RepetitionInstructionComparer, RepetitionInstructionEnum as E,
};
use crate::musical_score::voice_data::source_measure::SourceMeasure;

type Thrown = String;

#[derive(Clone, Debug, Default)]
pub struct RepetitionCalculator {
    repetition_instructions: Vec<RepetitionInstructionIx>,
    /// Indices into `containers`: OSMD's containers outlive their removal from this list.
    open_repetitions: Vec<usize>,
    containers: Vec<RepetitionBuildingContainer>,
    last_repetition_common_part_start_index: usize,
    current_measure: Option<SourceMeasureIx>,
    current_measure_index: usize,
}

impl RepetitionCalculator {
    pub fn new() -> Self {
        RepetitionCalculator::default()
    }

    /// Creates the repetitions and adds their instructions to the measures. `Err` where
    /// OSMD's exception escapes (a sheet without measures), which fails the whole read.
    pub fn calculate_repetitions(
        &mut self,
        sheet: &mut MusicSheet,
        repetition_instructions: &[RepetitionInstructionIx],
    ) -> Result<(), Thrown> {
        self.repetition_instructions = repetition_instructions.to_vec();
        self.open_repetitions.clear();
        self.last_repetition_common_part_start_index = 0;

        for i in 0..self.repetition_instructions.len() {
            let instruction = self.repetition_instructions[i];
            self.current_measure_index = sheet.repetition_instruction(instruction).measure_index;
            self.current_measure = (self.current_measure_index < sheet.source_measures.len())
                .then(|| SourceMeasureIx::new(self.current_measure_index));
            let _ = self.handle_repetition_instructions(sheet, instruction);
        }

        while let Some(&last) = self.open_repetitions.last() {
            if self.close_last_open_repetition(sheet, last).is_err() {
                let faulty_rep = self.rep(last);
                for &instruction in &self.repetition_instructions {
                    let instruction = sheet.repetition_instruction_mut(instruction);
                    if instruction.parent_repetition == Some(faulty_rep) {
                        instruction.parent_repetition = None;
                    }
                }
                self.open_repetitions.pop();
            }
        }

        let mut overall_repetition = false;
        let start_measure_index: usize = 0;
        let end_measure_index = sheet.source_measures.len() as i64 - 1;
        for &repetition in &sheet.repetitions {
            let repetition = sheet.repetition(repetition);
            if repetition.start_index(sheet) == start_measure_index
                && repetition.end_index(sheet) as i64 == end_measure_index
            {
                overall_repetition = true;
                break;
            }
        }
        if !overall_repetition {
            let repetition = sheet.push_repetition(Repetition::new(true));
            sheet.repetition_mut(repetition).set_from_words(true);
            let start_marker = sheet.push_repetition_instruction(RepetitionInstruction::new(
                start_measure_index,
                E::StartLine,
                AlignmentType::End,
                None,
                None,
            ));
            sheet.repetition_mut(repetition).start_marker = Some(start_marker);
            sheet.repetition_instruction_mut(start_marker).parent_repetition = Some(repetition);
            measure_at(sheet, start_measure_index)?.first_repetition_instructions.push(start_marker);
            let end_marker = sheet.push_repetition_instruction(RepetitionInstruction::new(
                end_measure_index as usize,
                E::BackJumpLine,
                AlignmentType::End,
                None,
                None,
            ));
            sheet.repetition_mut(repetition).end_marker = Some(end_marker);
            sheet.repetition_instruction_mut(end_marker).parent_repetition = Some(repetition);
            sheet.repetition_mut(repetition).backward_jump_instructions_mut().push(end_marker);
            let default_number = sheet.repetition(repetition).default_number_of_repetitions(sheet);
            sheet.repetition_mut(repetition).set_user_number_of_repetitions(default_number);
            sheet.repetitions.push(repetition);
        }

        for idx in 0..sheet.source_measures.len() {
            if sheet.source_measures[idx].first_repetition_instructions.len() > 1 {
                let mut list = std::mem::take(&mut sheet.source_measures[idx].first_repetition_instructions);
                sort_by_comparer(sheet, &mut list);
                sheet.source_measures[idx].first_repetition_instructions = list;
            }
            if sheet.source_measures[idx].last_repetition_instructions.len() > 1 {
                let mut list = std::mem::take(&mut sheet.source_measures[idx].last_repetition_instructions);
                sort_by_comparer(sheet, &mut list);
                sheet.source_measures[idx].last_repetition_instructions = list;
            }
        }
        Ok(())
    }

    /// The body of the `while (openRepetitions.length > 0)` loop's try block.
    fn close_last_open_repetition(&mut self, sheet: &mut MusicSheet, last: usize) -> Result<(), Thrown> {
        let rep = self.rep(last);
        if sheet.repetition(rep).from_words() {
            if self.containers[last].waiting_for_coda {
                let &back_jump = sheet
                    .repetition(rep)
                    .backward_jump_instructions()
                    .last()
                    .ok_or_else(|| type_error("BackwardJumpInstructions.last() is undefined"))?;
                let mut end_index = sheet.repetition_instruction(back_jump).measure_index as i64 + 1;
                if end_index >= sheet.source_measures.len() as i64 {
                    end_index = -1;
                }
                sheet.repetition_mut(rep).set_ending_start_index(2, end_index);
            } else if sheet.repetition(rep).backward_jump_instructions().is_empty() {
                self.open_repetitions.pop();
                return Ok(());
            }
        } else if sheet.repetition(rep).backward_jump_instructions().is_empty() {
            let last_measure_index = js_minus_one(sheet.source_measures.len());
            let back_jump_instruction = sheet.push_repetition_instruction(RepetitionInstruction::new(
                last_measure_index,
                E::BackJumpLine,
                AlignmentType::End,
                Some(rep),
                None,
            ));
            sheet.repetition_mut(rep).backward_jump_instructions_mut().push(back_jump_instruction);
            measure_at(sheet, last_measure_index)?.last_repetition_instructions.push(back_jump_instruction);
        }
        let last = *self.open_repetitions.last().expect("open repetition");
        self.finalize_repetition(sheet, last)
    }

    fn handle_repetition_instructions(
        &mut self,
        sheet: &mut MusicSheet,
        current_repetition_instruction: RepetitionInstructionIx,
    ) -> Result<bool, Thrown> {
        let cmi = self.current_measure_index;
        let instruction_type = sheet.repetition_instruction(current_repetition_instruction).type_;
        let instruction_measure_index = sheet.repetition_instruction(current_repetition_instruction).measure_index;
        match instruction_type {
            E::StartLine => {
                let c = self.create_new_repetition(sheet, cmi)?;
                let rep = self.rep(c);
                self.set_parent(sheet, current_repetition_instruction, rep);
                sheet.repetition_mut(rep).set_from_words(false);
                sheet.repetition_mut(rep).start_marker = Some(current_repetition_instruction);
                self.current_measure(sheet)?.first_repetition_instructions.push(current_repetition_instruction);
            }
            E::BackJumpLine => {
                let c = self.get_or_create_current_repetition2(sheet, false)?;
                let rep = self.rep(c);
                self.set_parent(sheet, current_repetition_instruction, rep);
                sheet.repetition_mut(rep).backward_jump_instructions_mut().push(current_repetition_instruction);
                self.current_measure(sheet)?.last_repetition_instructions.push(current_repetition_instruction);
                if sheet.repetition(rep).ending_parts().is_empty() {
                    self.finalize_repetition(sheet, c)?;
                }
            }
            E::Ending => {
                let mut c = self.get_or_create_current_repetition(sheet)?;
                self.set_parent(sheet, current_repetition_instruction, self.rep(c));
                let instruction = sheet.repetition_instruction(current_repetition_instruction);
                let alignment = instruction.alignment;
                let ending_indices =
                    instruction.ending_indices.clone().ok_or_else(|| type_error("endingIndices is undefined"))?;
                let is_first_ending_start = ending_indices.contains(&1.0) && alignment == AlignmentType::Begin;
                if is_first_ending_start {
                    let rep = sheet.repetition(self.rep(c));
                    if !rep.backward_jump_instructions().is_empty() || rep.ending_index_dict().contains_key(&1) {
                        let mut current_repetition = None;
                        let mut i = self.open_repetitions.len() as isize - 1;
                        while i >= 0 {
                            let open_rep = self.open_repetitions[i as usize];
                            if sheet.repetition(self.rep(open_rep)).backward_jump_instructions().is_empty() {
                                current_repetition = Some(open_rep);
                                while self.open_repetitions.len() as isize - 1 > i {
                                    let rep_to_finalize = *self.open_repetitions.last().expect("open repetition");
                                    self.finalize_repetition(sheet, rep_to_finalize)?;
                                }
                            }
                            i -= 1;
                        }
                        c = match current_repetition {
                            Some(c) => c,
                            None => {
                                let c = self.create_new_repetition(sheet, 0)?;
                                let marker = sheet.push_repetition_instruction(RepetitionInstruction::new(
                                    0,
                                    E::None,
                                    AlignmentType::End,
                                    None,
                                    None,
                                ));
                                sheet.repetition_mut(self.rep(c)).start_marker = Some(marker);
                                c
                            }
                        };
                    }
                    let rep = self.rep(c);
                    if sheet.repetition(rep).forward_jump_instruction.is_none() {
                        let forward_jump = sheet.push_repetition_instruction(RepetitionInstruction::new(
                            js_minus_one(cmi),
                            E::ForwardJump,
                            AlignmentType::End,
                            Some(rep),
                            None,
                        ));
                        sheet.repetition_mut(rep).forward_jump_instruction = Some(forward_jump);
                        measure_at(sheet, js_minus_one(cmi))?.last_repetition_instructions.push(forward_jump);
                    }
                }
                let rep = self.rep(c);
                if alignment == AlignmentType::Begin {
                    let ending_numbers: Vec<i64> = ending_indices.iter().map(|&e| e as i64).collect();
                    sheet.repetition_mut(rep).set_endings_start_index(&ending_numbers, cmi as i64);
                    self.current_measure(sheet)?.first_repetition_instructions.push(current_repetition_instruction);
                } else {
                    for &ending_index in &ending_indices {
                        sheet.repetition_mut(rep).set_ending_end_index(ending_index as i64, cmi as i64);
                        self.current_measure(sheet)?.last_repetition_instructions.push(current_repetition_instruction);
                    }
                }
            }
            E::Segno => {
                if let Some(c) = self.get_current_repetition(sheet, true)? {
                    let rep = sheet.repetition(self.rep(c));
                    if self.containers[c].segno_found
                        && let Some(&last) = rep.backward_jump_instructions().last()
                        && (sheet.repetition_instruction(last).measure_index as i64 - cmi as i64).abs() <= 1
                    {
                        return Ok(true);
                    }
                }
                let c = self.create_new_repetition(sheet, cmi)?;
                let rep = self.rep(c);
                self.set_parent(sheet, current_repetition_instruction, rep);
                sheet.repetition_mut(rep).set_from_words(true);
                self.containers[c].segno_found = true;
                sheet.repetition_mut(rep).start_marker = Some(current_repetition_instruction);
                self.current_measure(sheet)?.first_repetition_instructions.push(current_repetition_instruction);
            }
            E::Fine => {
                if self.open_repetitions.is_empty() {
                    return Ok(true);
                }
                let Some(c) = self.get_current_repetition(sheet, true)? else {
                    return Ok(true);
                };
                let rep = self.rep(c);
                self.set_parent(sheet, current_repetition_instruction, rep);
                sheet.repetition_mut(rep).set_from_words(true);
                if sheet.repetition(rep).forward_jump_instruction.is_none() {
                    self.containers[c].fine_found = true;
                    sheet.repetition_mut(rep).forward_jump_instruction = Some(current_repetition_instruction);
                    sheet.repetition_mut(rep).set_ending_start_index(2, -2);
                    self.current_measure(sheet)?.last_repetition_instructions.push(current_repetition_instruction);
                } else {
                    let fine = RepetitionInstruction::new(cmi, E::Fine, AlignmentType::End, None, None);
                    self.current_measure(sheet)?;
                    let fine = sheet.push_repetition_instruction(fine);
                    self.current_measure(sheet)?.last_repetition_instructions.push(fine);
                }
            }
            E::ToCoda => {
                if self.open_repetitions.is_empty() {
                    return Ok(true);
                }
                let Some(c) = self.get_current_repetition(sheet, true)? else {
                    return Ok(true);
                };
                let rep = self.rep(c);
                if sheet.repetition(rep).forward_jump_instruction.is_none() {
                    self.set_parent(sheet, current_repetition_instruction, rep);
                    sheet.repetition_mut(rep).set_from_words(true);
                    self.containers[c].to_coda_found = true;
                    sheet.repetition_mut(rep).forward_jump_instruction = Some(current_repetition_instruction);
                    self.current_measure(sheet)?.last_repetition_instructions.push(current_repetition_instruction);
                }
            }
            E::Coda => {
                if self.open_repetitions.is_empty() {
                    return Ok(true);
                }
                let c = self.get_or_create_current_repetition2(sheet, true)?;
                let rep = self.rep(c);
                self.set_parent(sheet, current_repetition_instruction, rep);
                if self.containers[c].waiting_for_coda {
                    self.containers[c].coda_found = true;
                    sheet.repetition_mut(rep).set_ending_start_index(2, cmi as i64);
                    self.current_measure(sheet)?.last_repetition_instructions.push(current_repetition_instruction);
                    self.finalize_repetition(sheet, c)?;
                    if cmi > 0 {
                        sheet.source_measures[cmi - 1].print_new_system_xml = true;
                    }
                } else if !self.containers[c].to_coda_found {
                    if sheet.repetition(rep).backward_jump_instructions().is_empty() {
                        self.containers[c].to_coda_found = true;
                        let to_coda = sheet.push_repetition_instruction(RepetitionInstruction::new(
                            cmi,
                            E::ToCoda,
                            AlignmentType::End,
                            Some(rep),
                            None,
                        ));
                        sheet.repetition_mut(rep).forward_jump_instruction = Some(to_coda);
                        self.current_measure(sheet)?.last_repetition_instructions.push(to_coda);
                    } else {
                        self.current_measure(sheet)?;
                        let coda = sheet.push_repetition_instruction(RepetitionInstruction::new(
                            cmi,
                            E::Coda,
                            AlignmentType::Begin,
                            None,
                            None,
                        ));
                        self.current_measure(sheet)?.last_repetition_instructions.push(coda);
                    }
                }
            }
            E::DaCapo => {
                let mut c = self.get_or_create_current_repetition(sheet)?;
                if !sheet.repetition(self.rep(c)).backward_jump_instructions().is_empty() {
                    self.finalize_repetition(sheet, c)?;
                }
                if sheet.repetition(self.rep(c)).start_index(sheet) != 0 {
                    c = self.create_new_repetition(sheet, 0)?;
                }
                let rep = self.rep(c);
                self.set_parent(sheet, current_repetition_instruction, rep);
                sheet.repetition_mut(rep).set_from_words(true);
                self.set_none_start_marker(sheet, rep);
                sheet.repetition_mut(rep).backward_jump_instructions_mut().push(current_repetition_instruction);
                self.current_measure(sheet)?.last_repetition_instructions.push(current_repetition_instruction);
                if sheet.repetition(rep).ending_parts().is_empty() {
                    self.finalize_repetition(sheet, c)?;
                }
            }
            E::DalSegno => {
                let mut c = self.get_or_create_current_repetition2(sheet, true)?;
                if !sheet.repetition(self.rep(c)).backward_jump_instructions().is_empty() {
                    self.finalize_repetition(sheet, c)?;
                    c = self.create_new_repetition(sheet, 0)?;
                    let rep = self.rep(c);
                    sheet.repetition_mut(rep).set_from_words(true);
                    self.set_none_start_marker(sheet, rep);
                }
                let rep = self.rep(c);
                self.set_parent(sheet, current_repetition_instruction, rep);
                if !self.containers[c].segno_found {
                    self.find_segno(sheet, c, instruction_measure_index)?;
                }
                if sheet.repetition(rep).ending_index_dict().contains_key(&1) {
                    sheet.repetition_mut(rep).set_ending_end_index(1, cmi as i64);
                }
                self.push_back_jump(sheet, rep, current_repetition_instruction)?;
            }
            E::DalSegnoAlFine => {
                if self.open_repetitions.is_empty() {
                    return Ok(true);
                }
                let c = self.get_or_create_current_repetition2(sheet, true)?;
                let rep = self.rep(c);
                self.set_parent(sheet, current_repetition_instruction, rep);
                if !self.containers[c].segno_found {
                    self.find_segno(sheet, c, instruction_measure_index)?;
                }
                if !self.containers[c].fine_found {
                    self.find_fine(sheet, c, instruction_measure_index)?;
                }
                self.close_first_ending_and_push_back_jump(sheet, rep, current_repetition_instruction)?;
            }
            E::DaCapoAlFine => {
                let mut c = self.get_or_create_current_repetition(sheet)?;
                if !sheet.repetition(self.rep(c)).backward_jump_instructions().is_empty() {
                    self.finalize_repetition(sheet, c)?;
                    c = self.create_new_repetition(sheet, 0)?;
                }
                let current = sheet.repetition(self.rep(c));
                if current.start_marker.is_some() && current.start_index(sheet) != 0 {
                    c = self.create_new_repetition(sheet, 0)?;
                }
                let rep = self.rep(c);
                self.set_none_start_marker(sheet, rep);
                sheet.repetition_mut(rep).set_from_words(true);
                self.set_parent(sheet, current_repetition_instruction, rep);
                if !self.containers[c].fine_found {
                    self.find_fine(sheet, c, instruction_measure_index)?;
                }
                self.close_first_ending_and_push_back_jump(sheet, rep, current_repetition_instruction)?;
            }
            E::DalSegnoAlCoda => {
                if self.open_repetitions.is_empty() {
                    return Ok(true);
                }
                let c = self.get_or_create_current_repetition2(sheet, true)?;
                let rep = self.rep(c);
                self.set_parent(sheet, current_repetition_instruction, rep);
                if !self.containers[c].segno_found {
                    self.find_segno(sheet, c, instruction_measure_index)?;
                }
                if !self.containers[c].to_coda_found {
                    self.find_to_coda(sheet, c, instruction_measure_index)?;
                }
                if self.containers[c].to_coda_found {
                    self.containers[c].waiting_for_coda = true;
                }
                self.close_first_ending_and_push_back_jump(sheet, rep, current_repetition_instruction)?;
            }
            E::DaCapoAlCoda => {
                let mut c = self.get_or_create_current_repetition(sheet)?;
                if !sheet.repetition(self.rep(c)).backward_jump_instructions().is_empty() {
                    self.finalize_repetition(sheet, c)?;
                    c = self.create_new_repetition(sheet, 0)?;
                } else if sheet.repetition(self.rep(c)).ending_parts().is_empty() {
                    c = self.create_new_repetition(sheet, 0)?;
                }
                let current = sheet.repetition(self.rep(c));
                if current.start_marker.is_some() && current.start_index(sheet) != 0 {
                    c = self.create_new_repetition(sheet, 0)?;
                }
                let rep = self.rep(c);
                self.set_none_start_marker(sheet, rep);
                sheet.repetition_mut(rep).set_from_words(true);
                self.set_parent(sheet, current_repetition_instruction, rep);
                if !self.containers[c].to_coda_found {
                    self.find_to_coda(sheet, c, instruction_measure_index)?;
                }
                if self.containers[c].to_coda_found {
                    self.containers[c].waiting_for_coda = true;
                }
                self.close_first_ending_and_push_back_jump(sheet, rep, current_repetition_instruction)?;
            }
            E::None => {}
            E::ForwardJump => {
                return Err("ArgumentOutOfRangeException: currentRepetitionInstruction".to_string());
            }
        }
        Ok(true)
    }

    fn rep(&self, container: usize) -> RepetitionIx {
        self.containers[container].repetiton_under_construction
    }

    fn set_parent(&self, sheet: &mut MusicSheet, instruction: RepetitionInstructionIx, rep: RepetitionIx) {
        sheet.repetition_instruction_mut(instruction).parent_repetition = Some(rep);
    }

    fn current_measure<'a>(&self, sheet: &'a mut MusicSheet) -> Result<&'a mut SourceMeasure, Thrown> {
        let measure = self.current_measure.ok_or_else(|| type_error("currentMeasure is undefined"))?;
        Ok(sheet.source_measure_mut(measure))
    }

    /// `startMarker = new RepetitionInstruction(0, RepetitionInstructionEnum.None, AlignmentType.Begin, rep)`.
    fn set_none_start_marker(&self, sheet: &mut MusicSheet, rep: RepetitionIx) {
        let marker = sheet.push_repetition_instruction(RepetitionInstruction::new(
            0,
            E::None,
            AlignmentType::Begin,
            Some(rep),
            None,
        ));
        sheet.repetition_mut(rep).start_marker = Some(marker);
    }

    fn push_back_jump(
        &self,
        sheet: &mut MusicSheet,
        rep: RepetitionIx,
        instruction: RepetitionInstructionIx,
    ) -> Result<(), Thrown> {
        sheet.repetition_mut(rep).backward_jump_instructions_mut().push(instruction);
        self.current_measure(sheet)?.last_repetition_instructions.push(instruction);
        Ok(())
    }

    /// OSMD's `if (!EndingIndexDict.hasOwnProperty(1)) setEndingEndIndex(1, …)` (a no-op,
    /// since that only sets an existing ending) followed by the back jump.
    fn close_first_ending_and_push_back_jump(
        &self,
        sheet: &mut MusicSheet,
        rep: RepetitionIx,
        instruction: RepetitionInstructionIx,
    ) -> Result<(), Thrown> {
        if !sheet.repetition(rep).ending_index_dict().contains_key(&1) {
            sheet.repetition_mut(rep).set_ending_end_index(1, self.current_measure_index as i64);
        }
        self.push_back_jump(sheet, rep, instruction)
    }

    fn find_segno(&mut self, sheet: &mut MusicSheet, c: usize, measure_index: usize) -> Result<(), Thrown> {
        let segno_measure_index = self.find_instruction_in_main_list_backwards(sheet, E::Segno, measure_index);
        if segno_measure_index >= 0 {
            let rep = self.rep(c);
            self.containers[c].segno_found = true;
            let marker = sheet.push_repetition_instruction(RepetitionInstruction::new(
                segno_measure_index as usize,
                E::Segno,
                AlignmentType::Begin,
                Some(rep),
                None,
            ));
            sheet.repetition_mut(rep).start_marker = Some(marker);
            measure_at(sheet, segno_measure_index as usize)?.first_repetition_instructions.insert(0, marker);
        }
        Ok(())
    }

    fn find_fine(&mut self, sheet: &mut MusicSheet, c: usize, measure_index: usize) -> Result<(), Thrown> {
        let fine_measure_index = self.find_instruction_in_main_list_backwards(sheet, E::Fine, measure_index);
        if fine_measure_index >= 0 {
            let rep = self.rep(c);
            self.containers[c].fine_found = true;
            let fine = sheet.push_repetition_instruction(RepetitionInstruction::new(
                fine_measure_index as usize,
                E::Fine,
                AlignmentType::Begin,
                Some(rep),
                None,
            ));
            sheet.repetition_mut(rep).forward_jump_instruction = Some(fine);
            sheet.repetition_mut(rep).set_ending_start_index(2, -2);
            measure_at(sheet, fine_measure_index as usize)?.last_repetition_instructions.insert(0, fine);
        }
        Ok(())
    }

    /// The ToCoda search of D.S./D.C. al Coda, falling back to the Coda sign's measure.
    fn find_to_coda(&mut self, sheet: &mut MusicSheet, c: usize, measure_index: usize) -> Result<(), Thrown> {
        let mut to_coda_measure_index = self.find_instruction_in_main_list_backwards(sheet, E::ToCoda, measure_index);
        if to_coda_measure_index < 0 {
            to_coda_measure_index = self.find_instruction_in_main_list_backwards(sheet, E::Coda, measure_index);
        }
        if to_coda_measure_index >= 0 {
            let rep = self.rep(c);
            let to_coda = sheet.push_repetition_instruction(RepetitionInstruction::new(
                to_coda_measure_index as usize,
                E::ToCoda,
                AlignmentType::Begin,
                Some(rep),
                None,
            ));
            sheet.repetition_mut(rep).forward_jump_instruction = Some(to_coda);
            measure_at(sheet, to_coda_measure_index as usize)?.last_repetition_instructions.insert(0, to_coda);
            self.containers[c].to_coda_found = true;
        }
        Ok(())
    }

    fn find_instruction_in_main_list_backwards(
        &self,
        sheet: &MusicSheet,
        instruction: E,
        start_measure_index: usize,
    ) -> i64 {
        for &ix in self.repetition_instructions.iter().rev() {
            let repetition_instruction = sheet.repetition_instruction(ix);
            if repetition_instruction.measure_index <= start_measure_index
                && repetition_instruction.type_ == instruction
            {
                return repetition_instruction.measure_index as i64;
            }
        }
        -1
    }

    /// Removes the last open repetition, whichever `rep_container` is (as OSMD does).
    fn finalize_repetition(&mut self, sheet: &mut MusicSheet, rep_container: usize) -> Result<(), Thrown> {
        let current_rep = self.rep(rep_container);
        if !sheet.repetition(current_rep).backward_jump_instructions().is_empty() {
            let mut add_repetition = true;
            let last_rep = self.get_last_finalized_repetition(sheet);
            if let Some(last_rep) = last_rep
                && sheet.repetition(current_rep).covers_identical_measures(sheet, sheet.repetition(last_rep))
            {
                if sheet.repetition(current_rep).number_of_endings() > sheet.repetition(last_rep).number_of_endings() {
                    if let Some(index) = sheet.repetitions.iter().position(|&r| r == last_rep) {
                        sheet.repetitions.remove(index);
                    }
                    Repetition::remove_from_repetition_instructions(sheet, last_rep);
                    sheet.repetitions.push(current_rep);
                }
                add_repetition = false;
                Repetition::remove_from_repetition_instructions(sheet, current_rep);
            } else {
                sheet.repetitions.push(current_rep);
            }
            if add_repetition {
                let start_marker = sheet.repetition(current_rep).start_marker.expect("Repetition.startMarker");
                if sheet.repetition_instruction(start_marker).type_ == E::None {
                    let start_index = sheet.repetition(current_rep).start_index(sheet);
                    measure_at(sheet, start_index)?.first_repetition_instructions.push(start_marker);
                }
                let mut repetitions = sheet.repetition(current_rep).default_number_of_repetitions(sheet);
                let back_jumps = sheet.repetition(current_rep).backward_jump_instructions();
                if back_jumps.len() == 1
                    && let Some(times) = sheet.repetition_instruction(back_jumps[0]).times
                    && times > 0.0
                {
                    repetitions = times;
                }
                sheet.repetition_mut(current_rep).set_user_number_of_repetitions(repetitions);
            }
        }
        self.open_repetitions.pop();
        Ok(())
    }

    fn get_current_repetition(&mut self, sheet: &mut MusicSheet, from_words: bool) -> Result<Option<usize>, Thrown> {
        let mut i = self.open_repetitions.len() as isize - 1;
        while i >= 0 {
            let current_repetition = self.open_repetitions[i as usize];
            if sheet.repetition(self.rep(current_repetition)).from_words() == from_words {
                while i < self.open_repetitions.len() as isize - 1 {
                    let last = *self.open_repetitions.last().expect("open repetition");
                    self.finalize_repetition(sheet, last)?;
                }
                return Ok(Some(current_repetition));
            }
            i -= 1;
        }
        Ok(None)
    }

    fn get_or_create_current_repetition(&mut self, sheet: &mut MusicSheet) -> Result<usize, Thrown> {
        if let Some(&last) = self.open_repetitions.last() {
            return Ok(last);
        }
        let new_rep = self.create_new_repetition(sheet, 0)?;
        let rep = self.rep(new_rep);
        self.set_none_start_marker(sheet, rep);
        Ok(new_rep)
    }

    fn get_or_create_current_repetition2(&mut self, sheet: &mut MusicSheet, from_words: bool) -> Result<usize, Thrown> {
        if let Some(found) = self.get_current_repetition(sheet, from_words)? {
            return Ok(found);
        }
        let c = self.create_new_repetition(sheet, self.last_repetition_common_part_start_index)?;
        let rep = self.rep(c);
        let marker = sheet.push_repetition_instruction(RepetitionInstruction::new(
            self.last_repetition_common_part_start_index,
            E::None,
            AlignmentType::Begin,
            Some(rep),
            None,
        ));
        sheet.repetition_mut(rep).start_marker = Some(marker);
        // protection against missing repeat begin lines (osmd-extended 117)
        self.last_repetition_common_part_start_index = self.current_measure_index + 1;
        sheet.repetition_mut(rep).set_from_words(from_words);
        Ok(c)
    }

    fn create_new_repetition(
        &mut self,
        sheet: &mut MusicSheet,
        common_part_start_index: usize,
    ) -> Result<usize, Thrown> {
        if let Some(&last) = self.open_repetitions.last() {
            let last_rep = sheet.repetition(self.rep(last));
            if !last_rep.backward_jump_instructions().is_empty() {
                let last_ending_open = last_rep
                    .ending_index_dict()
                    .keys()
                    .next_back()
                    .and_then(|&key| last_rep.ending_part(key))
                    .is_some_and(|part| part.part.end_index() < 0);
                if !last_ending_open {
                    self.finalize_repetition(sheet, last)?;
                }
            }
        }
        let current_repetition = RepetitionBuildingContainer::new(sheet);
        self.containers.push(current_repetition);
        self.last_repetition_common_part_start_index = common_part_start_index;
        self.open_repetitions.push(self.containers.len() - 1);
        Ok(self.containers.len() - 1)
    }

    fn get_last_finalized_repetition(&self, sheet: &MusicSheet) -> Option<RepetitionIx> {
        sheet.repetitions.last().copied()
    }
}

#[derive(Clone, Debug)]
pub struct RepetitionBuildingContainer {
    pub repetiton_under_construction: RepetitionIx,
    pub waiting_for_coda: bool,
    pub segno_found: bool,
    pub fine_found: bool,
    pub to_coda_found: bool,
    pub coda_found: bool,
}

impl RepetitionBuildingContainer {
    pub fn new(sheet: &mut MusicSheet) -> Self {
        RepetitionBuildingContainer {
            repetiton_under_construction: sheet.push_repetition(Repetition::new(false)),
            waiting_for_coda: false,
            segno_found: false,
            fine_found: false,
            to_coda_found: false,
            coda_found: false,
        }
    }
}

fn type_error(what: &str) -> Thrown {
    format!("TypeError: {what}")
}

/// `index - 1` where OSMD lets it reach -1: wraps to an index no measure list has.
fn js_minus_one(index: usize) -> usize {
    index.wrapping_sub(1)
}

fn measure_at(sheet: &mut MusicSheet, index: usize) -> Result<&mut SourceMeasure, Thrown> {
    sheet.source_measures.get_mut(index).ok_or_else(|| type_error("SourceMeasures[index] is undefined"))
}

fn sort_by_comparer(sheet: &MusicSheet, list: &mut [RepetitionInstructionIx]) {
    js_array_sort(list, |x, y| {
        RepetitionInstructionComparer::compare(sheet, sheet.repetition_instruction(x), sheet.repetition_instruction(y))
    });
}

/// `Array.prototype.sort(comparefn)` as V8 runs it. `RepetitionInstructionComparer.Compare`
/// is not a consistent order (it returns 0 across alignments), so the result depends on the
/// algorithm: V8's TimSort, which below 64 elements is one natural run extended by binary
/// insertion.
pub(crate) fn js_array_sort<T: Copy>(v: &mut [T], mut comparefn: impl FnMut(T, T) -> i32) {
    let n = v.len();
    if n < 2 {
        return;
    }
    if n >= 64 {
        // DIVERGENCE: V8 merges several runs with galloping here; a stable merge sort gives
        // the same order for consistent comparators. Per-measure lists never get this long.
        v.sort_by(|&a, &b| comparefn(a, b).cmp(&0));
        return;
    }
    let mut run_length = 2;
    let is_descending = comparefn(v[1], v[0]) < 0;
    let mut previous_element = v[1];
    for &current_element in &v[2..] {
        let order = comparefn(current_element, previous_element);
        if (is_descending && order >= 0) || (!is_descending && order < 0) {
            break;
        }
        previous_element = current_element;
        run_length += 1;
    }
    if is_descending {
        v[..run_length].reverse();
    }
    for start in run_length..n {
        let pivot = v[start];
        let (mut left, mut right) = (0, start);
        while left < right {
            let mid = left + ((right - left) >> 1);
            if comparefn(pivot, v[mid]) < 0 {
                right = mid;
            } else {
                left = mid + 1;
            }
        }
        v.copy_within(left..start, left + 1);
        v[left] = pivot;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::data_objects::Fraction;
    use crate::common::file_io::IXmlElement;
    use crate::musical_score::score_io::music_symbol_modules::repetition_instruction_reader::RepetitionInstructionReader;
    use crate::musical_score::voice_data::vertical_source_staff_entry_container::VerticalSourceStaffEntryContainer;

    fn sheet_with_measures(count: usize) -> MusicSheet {
        let mut sheet = MusicSheet::new();
        for i in 0..count {
            let mut measure = SourceMeasure::new(0);
            measure.measure_number = i + 1;
            measure.duration = Fraction::of(1.0, 1.0);
            measure.absolute_timestamp = Fraction::of(i as f64, 1.0);
            let m = sheet.add_measure(measure);
            let container =
                sheet.push_vertical_container(VerticalSourceStaffEntryContainer::new(m, Fraction::of(0.0, 1.0), 0));
            sheet.source_measure_mut(m).vertical_source_staff_entry_containers.push(container);
        }
        sheet
    }

    /// Feeds `(measure index, xml)` pairs through the reader (`<barline>` or
    /// `<direction-type>`), then runs the calculator as MusicSheetReader does.
    fn read(sheet: &mut MusicSheet, items: &[(usize, &str)]) {
        let mut reader = RepetitionInstructionReader::new();
        reader.set_music_sheet(sheet);
        for &(measure, xml) in items {
            reader.prepare_reading_measure(SourceMeasureIx::new(measure), measure);
            let node = IXmlElement::parse_document(xml).unwrap();
            if node.name == "barline" {
                reader.handle_line_repetition_instructions(sheet, &node).unwrap();
            } else {
                reader.handle_repetition_instructions_from_words_or_symbols(sheet, Some(&node), 0.0).unwrap();
            }
        }
        reader.remove_redundant_instructions(sheet);
        let instructions = reader.repetition_instructions.clone();
        RepetitionCalculator::new().calculate_repetitions(sheet, &instructions).unwrap();
    }

    fn played_measures(sheet: &mut MusicSheet) -> Vec<usize> {
        let mut it = sheet.iterator();
        let mut measures = Vec::new();
        while !it.end_reached() {
            measures.push(it.current_measure_index());
            it.move_to_next(sheet);
        }
        measures
    }

    fn rep_bounds(sheet: &MusicSheet) -> Vec<(usize, usize)> {
        sheet
            .repetitions
            .iter()
            .map(|&r| (sheet.repetition(r).start_index(sheet), sheet.repetition(r).end_index(sheet)))
            .collect()
    }

    const FORWARD: &str = r#"<barline location="left"><repeat direction="forward"/></barline>"#;
    const BACKWARD: &str = r#"<barline location="right"><repeat direction="backward"/></barline>"#;

    #[test]
    fn simple_repeat() {
        let mut sheet = sheet_with_measures(4);
        read(&mut sheet, &[(1, FORWARD), (2, BACKWARD)]);
        assert_eq!(rep_bounds(&sheet), vec![(1, 2), (0, 3)]);
        assert_eq!(sheet.repetition(sheet.repetitions[0]).user_number_of_repetitions(), 2.0);
        assert_eq!(played_measures(&mut sheet), vec![0, 1, 2, 1, 2, 3]);
    }

    #[test]
    fn repeat_without_start_and_voltas() {
        let mut sheet = sheet_with_measures(5);
        read(
            &mut sheet,
            &[
                (2, r#"<barline location="left"><ending number="1" type="start"/></barline>"#),
                (
                    2,
                    r#"<barline location="right"><ending number="1" type="stop"/><repeat direction="backward"/></barline>"#,
                ),
                (3, r#"<barline location="left"><ending number="2" type="start"/></barline>"#),
                (3, r#"<barline location="right"><ending number="2" type="discontinue"/></barline>"#),
            ],
        );
        assert_eq!(rep_bounds(&sheet)[0], (0, 3));
        assert_eq!(played_measures(&mut sheet), vec![0, 1, 2, 0, 1, 3, 4]);
    }

    #[test]
    fn da_capo_al_fine() {
        let mut sheet = sheet_with_measures(4);
        read(
            &mut sheet,
            &[
                (1, "<direction-type><words>Fine</words></direction-type>"),
                (3, "<direction-type><words>D.C. al Fine</words></direction-type>"),
            ],
        );
        assert_eq!(played_measures(&mut sheet), vec![0, 1, 2, 3, 0, 1]);
    }

    #[test]
    fn dal_segno_al_coda() {
        let mut sheet = sheet_with_measures(6);
        read(
            &mut sheet,
            &[
                (1, "<direction-type><segno/></direction-type>"),
                (2, "<direction-type><words>To Coda</words></direction-type>"),
                (3, "<direction-type><words>D.S. al Coda</words></direction-type>"),
                (4, "<direction-type><coda/></direction-type>"),
            ],
        );
        assert_eq!(played_measures(&mut sheet), vec![0, 1, 2, 3, 1, 2, 4, 5]);
    }

    #[test]
    fn v8_sort_with_inconsistent_comparator() {
        let mut v = [3, 1, 2];
        js_array_sort(&mut v, |a, b| a - b);
        assert_eq!(v, [1, 2, 3]);
        let mut v = [5, 4, 3, 2, 1];
        js_array_sort(&mut v, |a, b| a - b);
        assert_eq!(v, [1, 2, 3, 4, 5]);
        // Expected values from node (V8): 0 and 1 compare equal, everything else numerically.
        let cmp = |a: i32, b: i32| {
            if a.min(b) == 0 && a.max(b) == 1 { 0 } else { a - b }
        };
        for (input, expected) in
            [([2, 1, 0, 9], [1, 0, 2, 9]), ([1, 2, 0, 3], [1, 0, 2, 3]), ([3, 0, 2, 1], [0, 1, 2, 3])]
        {
            let mut v = input;
            js_array_sort(&mut v, cmp);
            assert_eq!(v, expected);
        }
    }
}
