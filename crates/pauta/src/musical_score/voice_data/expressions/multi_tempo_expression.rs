//! Port of `src/MusicalScore/VoiceData/Expressions/MultiTempoExpression.ts` (OSMD 1.9.7). STUB: filled in by the expressions port.

use crate::common::data_objects::Fraction;
use crate::musical_score::ix::*;
use crate::musical_score::music_sheet::MusicSheet;

#[derive(Clone, Debug, Default)]
pub struct MultiTempoExpression {
    pub instantaneous_tempo: Option<InstantaneousTempoExpressionIx>,
    pub continuous_tempo: Option<ContinuousTempoExpressionIx>,
}

impl MultiTempoExpression {
    pub fn absolute_timestamp(&self, _sheet: &MusicSheet) -> Fraction {
        todo!("expressions port")
    }
}
