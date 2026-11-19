//! Port of `src/MusicalScore/VoiceData/Expressions/ContinuousExpressions/OctaveShift.ts` (OSMD 1.9.7).

use crate::common::data_objects::Pitch;
use crate::musical_score::ix::*;

#[derive(Clone, Debug, PartialEq)]
pub struct OctaveShift {
    /// `Type`.
    pub octave_value: OctaveEnum,
    pub staff_number: Option<f64>,
    pub number_xml: f64,
    /// `ParentStartMultiExpression`.
    pub start_multi_expression: Option<MultiExpressionIx>,
    /// `ParentEndMultiExpression`.
    pub end_multi_expression: Option<MultiExpressionIx>,
}

impl OctaveShift {
    pub fn new(type_: &str, octave: f64) -> Self {
        let mut shift = OctaveShift {
            octave_value: OctaveEnum::None,
            staff_number: None,
            number_xml: 1.0,
            start_multi_expression: None,
            end_multi_expression: None,
        };
        shift.set_octave_shift_value(type_, octave);
        shift
    }

    fn set_octave_shift_value(&mut self, type_: &str, octave: f64) {
        self.octave_value = if octave == 1.0 && type_ == "down" {
            OctaveEnum::VA8
        } else if octave == 1.0 && type_ == "up" {
            OctaveEnum::VB8
        } else if octave == 2.0 && type_ == "down" {
            OctaveEnum::MA15
        } else if octave == 2.0 && type_ == "up" {
            OctaveEnum::MB15
        } else {
            OctaveEnum::None
        };
    }

    /// The pitch to draw for a written pitch under an octave shift (8va draws an octave
    /// lower than written). Pitches already shifted are returned as they are.
    pub fn get_pitch_from_octave_shift(pitch: Option<&Pitch>, octave_shift_value: OctaveEnum) -> Option<Pitch> {
        let pitch = pitch?;
        if pitch.octave_shift_applied == Some(true) {
            return Some(pitch.clone());
        }
        let mut result = pitch.octave();
        match octave_shift_value {
            OctaveEnum::VA8 => result -= 1,
            OctaveEnum::VB8 => result += 1,
            OctaveEnum::MA15 => result -= 2,
            OctaveEnum::MB15 => result += 2,
            OctaveEnum::None => {}
        }
        let mut octave_shift_pitch = Pitch::new(pitch.fundamental_note(), result, pitch.accidental());
        octave_shift_pitch.octave_shift_applied = Some(true);
        Some(octave_shift_pitch)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OctaveEnum {
    VA8,
    VB8,
    MA15,
    MB15,
    None,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::data_objects::{AccidentalEnum, NoteEnum};

    #[test]
    fn shift_values_and_pitches() {
        assert_eq!(OctaveShift::new("down", 1.0).octave_value, OctaveEnum::VA8);
        assert_eq!(OctaveShift::new("up", 2.0).octave_value, OctaveEnum::MB15);
        assert_eq!(OctaveShift::new("stop", 1.0).octave_value, OctaveEnum::None);
        assert_eq!(OctaveShift::new("up", 0.0).octave_value, OctaveEnum::None);
        let pitch = Pitch::new(NoteEnum::C, 2, AccidentalEnum::Sharp);
        let shifted = OctaveShift::get_pitch_from_octave_shift(Some(&pitch), OctaveEnum::VA8).unwrap();
        assert_eq!((shifted.octave(), shifted.octave_shift_applied), (1, Some(true)));
        let again = OctaveShift::get_pitch_from_octave_shift(Some(&shifted), OctaveEnum::VA8).unwrap();
        assert_eq!(again.octave(), 1);
        assert!(OctaveShift::get_pitch_from_octave_shift(None, OctaveEnum::VA8).is_none());
    }
}
