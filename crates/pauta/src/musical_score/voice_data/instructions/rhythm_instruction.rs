//! Port of `src/MusicalScore/VoiceData/Instructions/RhythmInstruction.ts` (OSMD 1.9.7).

use crate::common::data_objects::Fraction;

/// A time signature.
#[derive(Clone, Debug)]
pub struct RhythmInstruction {
    numerator: f64,
    denominator: f64,
    pub rhythm: Fraction,
    pub symbol_enum: RhythmSymbolEnum,
}

impl RhythmInstruction {
    pub fn new(rhythm: Fraction, rhythm_symbol_enum: RhythmSymbolEnum) -> RhythmInstruction {
        RhythmInstruction {
            numerator: rhythm.numerator(),
            denominator: rhythm.denominator(),
            rhythm,
            symbol_enum: rhythm_symbol_enum,
        }
    }

    /// `clone()`: a new instruction (a new arena entry for the caller).
    pub fn clone_instruction(&self) -> RhythmInstruction {
        RhythmInstruction::new(Fraction::create_from_fraction(&self.rhythm), self.symbol_enum)
    }

    pub fn operator_equals(&self, rhythm2: Option<&RhythmInstruction>) -> bool {
        match rhythm2 {
            Some(r) => self.numerator == r.numerator && self.denominator == r.denominator,
            None => false,
        }
    }
}

impl std::fmt::Display for RhythmInstruction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Rhythm: {}", self.rhythm)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RhythmSymbolEnum {
    None = 0,
    Common = 1,
    Cut = 2,
}
