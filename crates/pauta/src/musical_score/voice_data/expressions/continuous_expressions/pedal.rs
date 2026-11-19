//! Port of `src/MusicalScore/VoiceData/Expressions/ContinuousExpressions/Pedal.ts` (OSMD 1.9.7).

use crate::musical_score::ix::*;

#[derive(Clone, Debug, PartialEq)]
pub struct Pedal {
    line: bool,
    sign: bool,
    pub staff_number: Option<f64>,
    pub parent_start_multi_expression: Option<MultiExpressionIx>,
    pub parent_end_multi_expression: Option<MultiExpressionIx>,
    pub change_end: bool,
    pub change_begin: bool,
    /// The pedal ends at the stave end (not before the end note).
    pub ends_stave: bool,
    /// The pedal begins at the stave start (not before the start note, e.g. for a whole
    /// measure rest).
    pub begins_stave: bool,
}

impl Pedal {
    /// OSMD's defaults are `line = false`, `sign = true`.
    pub fn new(line: bool, sign: bool) -> Self {
        Pedal {
            line,
            sign,
            staff_number: None,
            parent_start_multi_expression: None,
            parent_end_multi_expression: None,
            change_end: false,
            change_begin: false,
            ends_stave: false,
            begins_stave: false,
        }
    }

    pub fn is_line(&self) -> bool {
        self.line
    }

    pub fn is_sign(&self) -> bool {
        self.sign
    }
}
