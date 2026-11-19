//! Port of `src/MusicalScore/VoiceData/Instructions/KeyInstruction.ts` (OSMD 1.9.7). The
//! `Parent` staff entry of the `AbstractNotationInstruction` base lives on the wrapping
//! [`AbstractNotationInstruction`](super::abstract_notation_instruction::AbstractNotationInstruction).

use crate::common::data_objects::{AccidentalEnum, NoteEnum, Pitch};

#[derive(Clone, Debug, PartialEq)]
pub struct KeyInstruction {
    key_type: i32,
    pub key_type_original: i32,
    /// `None` where OSMD's `KeyEnum[mode]` lookup gives undefined.
    mode: Option<KeyEnum>,
    alterated_notes: Vec<NoteEnum>,
    pub is_transposed_by: i32,
}

impl Default for KeyInstruction {
    fn default() -> Self {
        KeyInstruction::new(0, Some(KeyEnum::Major))
    }
}

impl KeyInstruction {
    const SHARP_POSITION_LIST: [NoteEnum; 7] =
        [NoteEnum::F, NoteEnum::C, NoteEnum::G, NoteEnum::D, NoteEnum::A, NoteEnum::E, NoteEnum::B];
    const FLAT_POSITION_LIST: [NoteEnum; 7] =
        [NoteEnum::B, NoteEnum::E, NoteEnum::A, NoteEnum::D, NoteEnum::G, NoteEnum::C, NoteEnum::F];

    pub fn new(key: i32, mode: Option<KeyEnum>) -> KeyInstruction {
        let mut k = KeyInstruction {
            key_type: 0,
            key_type_original: key,
            mode,
            alterated_notes: Vec::new(),
            is_transposed_by: 0,
        };
        k.set_key(key);
        k
    }

    /// `KeyInstruction.copy`.
    pub fn copy(key_instruction: &KeyInstruction) -> KeyInstruction {
        let mut k = KeyInstruction::new(key_instruction.key(), key_instruction.mode());
        k.key_type_original = key_instruction.key_type_original;
        k
    }

    pub fn get_all_possible_major_key_instructions() -> Vec<KeyInstruction> {
        (-7..7).map(|k| KeyInstruction::new(k, Some(KeyEnum::Major))).collect()
    }

    pub fn key(&self) -> i32 {
        self.key_type
    }

    pub fn set_key(&mut self, value: i32) {
        self.key_type = value;
        self.alterated_notes = self.calc_alterated_notes();
    }

    pub fn mode(&self) -> Option<KeyEnum> {
        self.mode
    }

    pub fn set_mode(&mut self, value: Option<KeyEnum>) {
        self.mode = value;
    }

    pub fn alterated_notes(&self) -> &[NoteEnum] {
        &self.alterated_notes
    }

    fn calc_alterated_notes(&self) -> Vec<NoteEnum> {
        // DIVERGENCE: OSMD pushes undefined entries for a key beyond 7 accidentals; clamped.
        let n = self.key_type.unsigned_abs().min(7) as usize;
        if self.key_type > 0 {
            Self::SHARP_POSITION_LIST[..n].to_vec()
        } else if self.key_type < 0 {
            Self::FLAT_POSITION_LIST[..n].to_vec()
        } else {
            Vec::new()
        }
    }

    pub fn will_alterate_note(&self, note: NoteEnum) -> bool {
        self.alterated_notes.contains(&note)
    }

    /// OSMD compares `indexOf(...) <= keyType`, which is also true for notes not in the
    /// list (index -1); kept.
    pub fn get_alteration_for_pitch(&self, pitch: &Pitch) -> AccidentalEnum {
        let index = self.alterated_notes.iter().position(|&n| n == pitch.fundamental_note()).map_or(-1, |i| i as i32);
        if self.key_type > 0 && index <= self.key_type {
            AccidentalEnum::Sharp
        } else if self.key_type < 0 && index <= self.key_type.abs() {
            AccidentalEnum::Flat
        } else {
            AccidentalEnum::None
        }
    }

    pub fn operator_equals(&self, key2: Option<&KeyInstruction>) -> bool {
        match key2 {
            Some(k) => self.key() == k.key() && self.mode() == k.mode(),
            None => false,
        }
    }

    pub fn operator_not_equal(&self, key2: Option<&KeyInstruction>) -> bool {
        !self.operator_equals(key2)
    }
}

impl std::fmt::Display for KeyInstruction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.mode {
            Some(m) => write!(f, "Key: {}{}", self.key_type, m as i32),
            None => write!(f, "Key: {}undefined", self.key_type),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NoteEnumToHalfToneLink {
    pub note: NoteEnum,
    pub half_tone: f64,
}

impl NoteEnumToHalfToneLink {
    pub fn new(note: NoteEnum, halftone: f64) -> Self {
        NoteEnumToHalfToneLink { note, half_tone: halftone }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum KeyEnum {
    Major = 0,
    Minor = 1,
    None = 2,
    Dorian = 3,
    Phrygian = 4,
    Lydian = 5,
    Mixolydian = 6,
    Aeolian = 7,
    Ionian = 8,
    Locrian = 9,
}

impl KeyEnum {
    /// `KeyEnum[name]`.
    pub fn from_name(name: &str) -> Option<KeyEnum> {
        Some(match name {
            "major" => KeyEnum::Major,
            "minor" => KeyEnum::Minor,
            "none" => KeyEnum::None,
            "dorian" => KeyEnum::Dorian,
            "phrygian" => KeyEnum::Phrygian,
            "lydian" => KeyEnum::Lydian,
            "mixolydian" => KeyEnum::Mixolydian,
            "aeolian" => KeyEnum::Aeolian,
            "ionian" => KeyEnum::Ionian,
            "locrian" => KeyEnum::Locrian,
            _ => return None,
        })
    }
}
