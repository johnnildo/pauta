//! Port of `src/MusicalScore/VoiceData/Expressions/InstantaneousDynamicExpression.ts` (OSMD 1.9.7).
//!
//! OSMD sets `ParentMultiExpression` in `MultiExpression.addExpression` right after
//! construction; here the constructor takes it. The static `dynamicToRelativeVolumeDict` is
//! [`InstantaneousDynamicExpression::dynamic_to_relative_volume`].

use crate::common::data_objects::Fraction;
use crate::musical_score::exceptions::InvalidEnumArgumentException;
use crate::musical_score::ix::*;
use crate::musical_score::voice_data::expressions::abstract_expression::{AbstractExpression, PlacementEnum};
use crate::musical_score::voice_data::expressions::dynamic_expression_symbol_enum::DynamicExpressionSymbolEnum;

#[derive(Clone, Debug)]
pub struct InstantaneousDynamicExpression {
    pub base: AbstractExpression,
    pub parent_multi_expression: MultiExpressionIx,
    /// `DynamicEnum[label.toLowerCase()]`: undefined for unknown labels.
    pub dynamic_enum: Option<DynamicEnum>,
    pub sound_dynamic: f64,
    pub staff_number: f64,
    /// Never assigned in OSMD, so NaN (undefined).
    length: f64,
    pub in_measure_timestamp: Option<Fraction>,
}

impl InstantaneousDynamicExpression {
    const LIST_INSTANTANEOUS_DYNAMICS: &[&str] = &[
        "pppppp", "ppppp", "pppp", "ppp", "pp", "p", "ffffff", "fffff", "ffff", "fff", "ff", "f", "mf", "mp", "sf",
        "sff", "sp", "spp", "fp", "rf", "rfz", "sfz", "sffz", "fz",
    ];

    pub fn new(
        dynamic_expression: &str,
        sound_dynamics: f64,
        placement: PlacementEnum,
        staff_number: f64,
        measure: SourceMeasureIx,
        parent_multi_expression: MultiExpressionIx,
    ) -> Self {
        let mut base = AbstractExpression::new(placement);
        base.parent_measure = Some(measure);
        InstantaneousDynamicExpression {
            base,
            parent_multi_expression,
            dynamic_enum: DynamicEnum::from_key(&dynamic_expression.to_lowercase()),
            sound_dynamic: sound_dynamics,
            staff_number,
            length: f64::NAN,
            in_measure_timestamp: None,
        }
    }

    /// `dynamicToRelativeVolumeDict.getValue`; `sff` and `other` have no entry.
    pub fn dynamic_to_relative_volume(dynamic: DynamicEnum) -> Option<f64> {
        use DynamicEnum::*;
        Some(match dynamic {
            Ffffff => 1.0,
            Fffff => 126.0 / 127.0,
            Ffff => 125.0 / 127.0,
            Fff => 124.0 / 127.0,
            Ff => 122.0 / 127.0,
            F => 108.0 / 127.0,
            Mf => 76.0 / 127.0,
            Sf | Sfp | Sfpp | Fp | Rf | Rfz | Sfz | Sffz | Fz => 0.5,
            Mp => 60.0 / 127.0,
            P => 28.0 / 127.0,
            Pp => 12.0 / 127.0,
            Ppp => 10.0 / 127.0,
            Pppp => 7.0 / 127.0,
            Ppppp => 5.0 / 127.0,
            Pppppp => 4.0 / 127.0,
            Sff | Other => return None,
        })
    }

    pub fn placement(&self) -> PlacementEnum {
        self.base.placement
    }

    pub fn set_placement(&mut self, value: PlacementEnum) {
        self.base.placement = value;
    }

    /// The `Math.abs(undefined) < 0.0001` test is false, so this stays NaN.
    pub fn length(&mut self) -> f64 {
        if self.length.abs() < 0.0001 {
            self.length = self.calculate_length();
        }
        self.length
    }

    /// NaN where OSMD's dictionary lookup gives undefined.
    pub fn midi_volume(&self) -> f64 {
        self.volume() * 127.0
    }

    /// NaN where OSMD's dictionary lookup gives undefined.
    pub fn volume(&self) -> f64 {
        self.dynamic_enum.and_then(Self::dynamic_to_relative_volume).unwrap_or(f64::NAN)
    }

    pub fn is_input_string_instantaneous_dynamic(input_string: &str) -> bool {
        if input_string.is_empty() {
            return false;
        }
        AbstractExpression::is_string_in_string_list(Self::LIST_INSTANTANEOUS_DYNAMICS, input_string)
    }

    pub fn get_dynamic_expression_symbol(&self, c: &str) -> Result<DynamicExpressionSymbolEnum, InvalidEnumArgumentException> {
        match c {
            "p" => Ok(DynamicExpressionSymbolEnum::P),
            "f" => Ok(DynamicExpressionSymbolEnum::F),
            "s" => Ok(DynamicExpressionSymbolEnum::S),
            "z" => Ok(DynamicExpressionSymbolEnum::Z),
            "m" => Ok(DynamicExpressionSymbolEnum::M),
            "r" => Ok(DynamicExpressionSymbolEnum::R),
            _ => Err(InvalidEnumArgumentException::new(format!("unknown DynamicExpressionSymbolEnum: {c}"))),
        }
    }

    fn calculate_length(&self) -> f64 {
        0.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum DynamicEnum {
    Pppppp = 0,
    Ppppp = 1,
    Pppp = 2,
    Ppp = 3,
    Pp = 4,
    P = 5,
    Mp = 6,
    Mf = 7,
    F = 8,
    Ff = 9,
    Fff = 10,
    Ffff = 11,
    Fffff = 12,
    Ffffff = 13,
    Sf = 14,
    Sff = 15,
    Sfp = 16,
    Sfpp = 17,
    Fp = 18,
    Rf = 19,
    Rfz = 20,
    Sfz = 21,
    Sffz = 22,
    Fz = 23,
    Other = 24,
}

impl DynamicEnum {
    /// `DynamicEnum[key]` (case-sensitive). DIVERGENCE: TS numeric enums also map
    /// `"0"`…`"24"` back to the member names; such keys give `None` here.
    pub fn from_key(key: &str) -> Option<DynamicEnum> {
        use DynamicEnum::*;
        Some(match key {
            "pppppp" => Pppppp,
            "ppppp" => Ppppp,
            "pppp" => Pppp,
            "ppp" => Ppp,
            "pp" => Pp,
            "p" => P,
            "mp" => Mp,
            "mf" => Mf,
            "f" => F,
            "ff" => Ff,
            "fff" => Fff,
            "ffff" => Ffff,
            "fffff" => Fffff,
            "ffffff" => Ffffff,
            "sf" => Sf,
            "sff" => Sff,
            "sfp" => Sfp,
            "sfpp" => Sfpp,
            "fp" => Fp,
            "rf" => Rf,
            "rfz" => Rfz,
            "sfz" => Sfz,
            "sffz" => Sffz,
            "fz" => Fz,
            "other" => Other,
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn expr(label: &str) -> InstantaneousDynamicExpression {
        InstantaneousDynamicExpression::new(
            label,
            0.0,
            PlacementEnum::Below,
            1.0,
            SourceMeasureIx::new(0),
            MultiExpressionIx::new(0),
        )
    }

    #[test]
    fn dynamic_enum_from_lower_cased_label() {
        assert_eq!(expr("FF").dynamic_enum, Some(DynamicEnum::Ff));
        assert_eq!(expr("sfpp").dynamic_enum, Some(DynamicEnum::Sfpp));
        assert_eq!(expr("n").dynamic_enum, None);
        assert_eq!(DynamicEnum::from_key("FF"), None);
    }

    #[test]
    fn volume_and_missing_dictionary_entries() {
        assert_eq!(expr("mf").midi_volume(), 76.0 / 127.0 * 127.0);
        assert_eq!(expr("sfz").volume(), 0.5);
        assert!(expr("sff").volume().is_nan());
        assert!(expr("niente").volume().is_nan());
        assert!(expr("p").length().is_nan());
    }

    #[test]
    fn instantaneous_dynamic_strings_match_exactly() {
        assert!(InstantaneousDynamicExpression::is_input_string_instantaneous_dynamic("SFZ"));
        assert!(!InstantaneousDynamicExpression::is_input_string_instantaneous_dynamic("sfz "));
        assert!(!InstantaneousDynamicExpression::is_input_string_instantaneous_dynamic(""));
        assert!(!InstantaneousDynamicExpression::is_input_string_instantaneous_dynamic("sfp"));
    }

    #[test]
    fn dynamic_expression_symbols() {
        let e = expr("p");
        assert_eq!(e.get_dynamic_expression_symbol("z"), Ok(DynamicExpressionSymbolEnum::Z));
        assert!(e.get_dynamic_expression_symbol("x").is_err());
    }
}
