//! Port of `src/MusicalScore/VoiceData/Instructions/RepetitionInstruction.ts` (OSMD 1.9.7).

use std::cmp::Ordering;

use crate::musical_score::ix::*;
use crate::musical_score::music_sheet::MusicSheet;

pub struct RepetitionInstructionComparer;

impl RepetitionInstructionComparer {
    pub fn compare(sheet: &MusicSheet, x: &RepetitionInstruction, y: &RepetitionInstruction) -> i32 {
        if let (Some(xp), Some(yp)) = (x.parent_repetition, y.parent_repetition) {
            let (xp, yp) = (sheet.repetition(xp), sheet.repetition(yp));
            if x.alignment == AlignmentType::End && y.alignment == AlignmentType::End {
                match xp.start_index(sheet).cmp(&yp.start_index(sheet)) {
                    Ordering::Less => return 1,
                    Ordering::Greater => return -1,
                    Ordering::Equal => {}
                }
            }
            if x.alignment == AlignmentType::Begin && y.alignment == AlignmentType::Begin {
                match xp.end_index(sheet).cmp(&yp.end_index(sheet)) {
                    Ordering::Less => return 1,
                    Ordering::Greater => return -1,
                    Ordering::Equal => {}
                }
            }
        }
        0
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct RepetitionInstruction {
    pub measure_index: usize,
    pub ending_indices: Option<Vec<f64>>,
    pub type_: RepetitionInstructionEnum,
    pub alignment: AlignmentType,
    pub parent_repetition: Option<RepetitionIx>,
    pub times: Option<f64>,
}

impl RepetitionInstruction {
    pub fn new(
        measure_index: usize,
        type_: RepetitionInstructionEnum,
        alignment: AlignmentType,
        parent_repetition: Option<RepetitionIx>,
        ending_indices: Option<&[f64]>,
    ) -> RepetitionInstruction {
        RepetitionInstruction {
            measure_index,
            ending_indices: ending_indices.map(<[f64]>::to_vec),
            type_,
            alignment,
            parent_repetition,
            times: None,
        }
    }

    /// `CompareTo`: -1, 0 or 1.
    pub fn compare_to(&self, other: &RepetitionInstruction) -> i32 {
        use RepetitionInstructionEnum as E;
        match self.measure_index.cmp(&other.measure_index) {
            Ordering::Greater => return 1,
            Ordering::Less => return -1,
            Ordering::Equal => {}
        }
        if self.alignment == AlignmentType::Begin {
            if other.alignment == AlignmentType::End {
                return -1;
            }
            match self.type_ {
                E::Ending => return 1,
                E::StartLine => return if other.type_ == E::Ending { -1 } else { 1 },
                E::Coda | E::Segno => return if other.type_ == E::Coda { 1 } else { -1 },
                _ => {}
            }
        } else {
            if other.alignment == AlignmentType::Begin {
                return 1;
            }
            match self.type_ {
                E::Ending => return -1,
                E::Fine | E::ToCoda => return if other.type_ == E::Ending { 1 } else { -1 },
                E::ForwardJump => {
                    return if matches!(other.type_, E::Ending | E::Fine | E::ToCoda) { 1 } else { -1 };
                }
                E::DalSegnoAlFine
                | E::DaCapoAlFine
                | E::DalSegnoAlCoda
                | E::DaCapoAlCoda
                | E::DaCapo
                | E::DalSegno
                | E::BackJumpLine => return 1,
                _ => {}
            }
        }
        0
    }

    /// `equals`; OSMD's reference check on `endingIndices` only matches when both are undefined.
    pub fn equals(&self, other: &RepetitionInstruction) -> bool {
        if self.measure_index != other.measure_index || self.type_ != other.type_ || self.alignment != other.alignment {
            return false;
        }
        match (&self.ending_indices, &other.ending_indices) {
            (None, None) => true,
            (Some(a), Some(b)) => a == b,
            _ => false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RepetitionInstructionEnum {
    StartLine,
    ForwardJump,
    BackJumpLine,
    Ending,
    DaCapo,
    DalSegno,
    Fine,
    ToCoda,
    DalSegnoAlFine,
    DaCapoAlFine,
    DalSegnoAlCoda,
    DaCapoAlCoda,
    Coda,
    Segno,
    None,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AlignmentType {
    Begin,
    End,
    Mid,
    Discontinue,
}
