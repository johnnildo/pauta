//! Port of `src/MusicalScore/VoiceData/Expressions/ContinuousExpressions/ContinuousTempoExpression.ts` (OSMD 1.9.7). STUB: filled in by the expressions port.

use crate::common::data_objects::Fraction;
use crate::musical_score::music_sheet::MusicSheet;

#[derive(Clone, Debug, Default)]
pub struct ContinuousTempoExpression {}

impl ContinuousTempoExpression {
    pub fn absolute_end_timestamp(&self, _sheet: &MusicSheet) -> Fraction {
        todo!("expressions port")
    }

    pub fn get_interpolated_tempo(&self, _sheet: &MusicSheet, _current_absolute_timestamp: Fraction) -> f64 {
        todo!("expressions port")
    }

    pub fn start_tempo(&self) -> f64 {
        todo!("expressions port")
    }
}
