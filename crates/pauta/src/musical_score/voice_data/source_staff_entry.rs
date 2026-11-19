//! Port of `src/MusicalScore/VoiceData/SourceStaffEntry.ts` (OSMD 1.9.7).

use crate::common::data_objects::Fraction;
use crate::musical_score::ix::*;
use crate::musical_score::music_sheet::MusicSheet;
use crate::musical_score::voice_data::instructions::abstract_notation_instruction::InstructionKind;

/// All voice entries at one timestamp on one staff. Measure-begin/end instruction holders
/// are staff entries without container and staff.
#[derive(Clone, Debug, Default)]
pub struct SourceStaffEntry {
    pub parent_staff: Option<StaffIx>,
    pub vertical_container_parent: Option<VerticalContainerIx>,
    pub voice_entries: Vec<VoiceEntryIx>,
    pub staff_entry_link: Option<StaffEntryLinkIx>,
    pub instructions: Vec<InstructionIx>,
    /// OSMD pushes the reader's result even when it is undefined.
    pub chord_symbol_containers: Vec<Option<ChordSymbolContainerIx>>,
}

impl SourceStaffEntry {
    pub fn new(vertical_container_parent: Option<VerticalContainerIx>, parent_staff: Option<StaffIx>) -> Self {
        SourceStaffEntry { parent_staff, vertical_container_parent, ..Default::default() }
    }

    pub fn timestamp(&self, sheet: &MusicSheet) -> Option<Fraction> {
        self.vertical_container_parent.map(|c| sheet.vertical_container(c).timestamp)
    }

    pub fn absolute_timestamp(&self, sheet: &MusicSheet) -> Option<Fraction> {
        self.vertical_container_parent.map(|c| {
            let container = sheet.vertical_container(c);
            Fraction::plus(sheet.source_measure(container.parent_measure).absolute_timestamp, container.timestamp)
        })
    }

    fn remove_instructions(
        &mut self,
        sheet_kinds: &[InstructionKindTag],
        tag: InstructionKindTag,
        first_only: bool,
    ) -> usize {
        let mut removed = 0;
        let mut i = 0;
        let mut kinds = sheet_kinds.to_vec();
        while i < self.instructions.len() {
            if kinds[i] == tag {
                self.instructions.remove(i);
                kinds.remove(i);
                removed += 1;
                if first_only {
                    break;
                }
            } else {
                i += 1;
            }
        }
        removed
    }

    fn kinds(sheet: &MusicSheet, this: SourceStaffEntryIx) -> Vec<InstructionKindTag> {
        sheet
            .source_staff_entry(this)
            .instructions
            .iter()
            .map(|&i| InstructionKindTag::of(&sheet.instruction(i).kind))
            .collect()
    }

    fn remove_of_type(
        sheet: &mut MusicSheet,
        this: SourceStaffEntryIx,
        tag: InstructionKindTag,
        first_only: bool,
    ) -> usize {
        let kinds = Self::kinds(sheet, this);
        sheet.source_staff_entry_mut(this).remove_instructions(&kinds, tag, first_only)
    }

    pub fn remove_all_instructions_of_type_clef_instruction(sheet: &mut MusicSheet, this: SourceStaffEntryIx) -> usize {
        Self::remove_of_type(sheet, this, InstructionKindTag::Clef, false)
    }

    pub fn remove_first_instruction_of_type_clef_instruction(sheet: &mut MusicSheet, this: SourceStaffEntryIx) -> bool {
        Self::remove_of_type(sheet, this, InstructionKindTag::Clef, true) > 0
    }

    pub fn remove_all_instructions_of_type_key_instruction(sheet: &mut MusicSheet, this: SourceStaffEntryIx) -> usize {
        Self::remove_of_type(sheet, this, InstructionKindTag::Key, false)
    }

    pub fn remove_first_instruction_of_type_key_instruction(sheet: &mut MusicSheet, this: SourceStaffEntryIx) -> bool {
        Self::remove_of_type(sheet, this, InstructionKindTag::Key, true) > 0
    }

    pub fn remove_all_instructions_of_type_rhythm_instruction(
        sheet: &mut MusicSheet,
        this: SourceStaffEntryIx,
    ) -> usize {
        Self::remove_of_type(sheet, this, InstructionKindTag::Rhythm, false)
    }

    pub fn remove_first_instruction_of_type_rhythm_instruction(
        sheet: &mut MusicSheet,
        this: SourceStaffEntryIx,
    ) -> bool {
        Self::remove_of_type(sheet, this, InstructionKindTag::Rhythm, true) > 0
    }

    pub fn calculate_min_note_length(&self, sheet: &MusicSheet) -> Fraction {
        let mut duration = Fraction::of(f64::MAX, 1.0);
        for &ve in &self.voice_entries {
            for &n in &sheet.voice_entry(ve).notes {
                let length = sheet.note(n).length;
                if length.lt(&duration) {
                    duration = length;
                }
            }
        }
        duration
    }

    /// With `until_end_of_tie`, a tied note counts with the rest of its tie.
    pub fn calculate_max_note_length(&self, sheet: &MusicSheet, until_end_of_tie: bool) -> Fraction {
        let mut duration = Fraction::of(0.0, 1.0);
        for &ve in &self.voice_entries {
            for &n in &sheet.voice_entry(ve).notes {
                let note = sheet.note(n);
                match note.tie {
                    Some(tie) if until_end_of_tie => {
                        let mut tie_rest_duration = Fraction::create_from_fraction(&note.length);
                        let mut add_following_notes = false;
                        for &tn in &sheet.tie(tie).notes {
                            if tn == n {
                                add_following_notes = true;
                                continue;
                            }
                            if add_following_notes {
                                tie_rest_duration.add(&sheet.note(tn).length);
                            }
                        }
                        if duration.lt(&tie_rest_duration) {
                            duration = tie_rest_duration;
                        }
                    }
                    _ => {
                        if duration.lt(&note.length) {
                            duration = note.length;
                        }
                    }
                }
            }
        }
        duration
    }

    pub fn has_notes(&self, sheet: &MusicSheet) -> bool {
        self.voice_entries.iter().any(|&ve| !sheet.voice_entry(ve).notes.is_empty())
    }

    pub fn has_tie(&self, sheet: &MusicSheet) -> bool {
        self.voice_entries.iter().any(|&ve| sheet.voice_entry(ve).has_tie(sheet))
    }

    pub fn find_linked_notes(sheet: &MusicSheet, this: SourceStaffEntryIx, linked_notes: &mut Vec<NoteIx>) {
        for &ve in &sheet.source_staff_entry(this).voice_entries {
            for &n in &sheet.voice_entry(ve).notes {
                if sheet.note(n).parent_staff_entry == Some(this) {
                    linked_notes.push(n);
                }
            }
        }
    }

    pub fn has_only_rests(&self, sheet: &MusicSheet) -> bool {
        self.voice_entries.iter().all(|&ve| sheet.voice_entry(ve).notes.iter().all(|&n| sheet.note(n).is_rest()))
    }
}

/// `instanceof` tag of an instruction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum InstructionKindTag {
    Clef,
    Key,
    Rhythm,
}

impl InstructionKindTag {
    pub(crate) fn of(kind: &InstructionKind) -> Self {
        match kind {
            InstructionKind::Clef(_) => Self::Clef,
            InstructionKind::Key(_) => Self::Key,
            InstructionKind::Rhythm(_) => Self::Rhythm,
        }
    }
}
