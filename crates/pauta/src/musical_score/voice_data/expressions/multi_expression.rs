//! Port of `src/MusicalScore/VoiceData/Expressions/MultiExpression.ts` (OSMD 1.9.7). STUB: filled in by the expressions port.

use crate::common::data_objects::Fraction;
use crate::musical_score::music_sheet::MusicSheet;

#[derive(Clone, Debug, Default)]
pub struct MultiExpression {}

impl MultiExpression {
    pub fn absolute_timestamp(&self, _sheet: &MusicSheet) -> Fraction {
        todo!("expressions port")
    }
}
