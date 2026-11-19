//! Port of `src/MusicalScore/VoiceData/OrnamentContainer.ts` (OSMD 1.9.7).

use crate::common::data_objects::AccidentalEnum;
use crate::musical_score::voice_data::expressions::abstract_expression::PlacementEnum;

#[derive(Clone, Debug, PartialEq)]
pub struct OrnamentContainer {
    ornament: OrnamentEnum,
    pub placement: PlacementEnum,
    accidental_above: AccidentalEnum,
    accidental_below: AccidentalEnum,
}

impl OrnamentContainer {
    pub fn new(ornament: OrnamentEnum) -> OrnamentContainer {
        OrnamentContainer {
            ornament,
            placement: PlacementEnum::Above,
            accidental_above: AccidentalEnum::None,
            accidental_below: AccidentalEnum::None,
        }
    }

    pub fn get_ornament(&self) -> OrnamentEnum {
        self.ornament
    }

    pub fn accidental_above(&self) -> AccidentalEnum {
        self.accidental_above
    }

    pub fn set_accidental_above(&mut self, value: AccidentalEnum) {
        self.accidental_above = value;
    }

    pub fn accidental_below(&self) -> AccidentalEnum {
        self.accidental_below
    }

    pub fn set_accidental_below(&mut self, value: AccidentalEnum) {
        self.accidental_below = value;
    }
}

/// Only the members OSMD declares (the rest are commented out in the source).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OrnamentEnum {
    Trill,
    Turn,
    InvertedTurn,
    DelayedTurn,
    DelayedInvertedTurn,
    Mordent,
    InvertedMordent,
}
