//! Port of `src/Common/DataObjects/Pitch.ts` (OSMD 1.9.7).
//!
//! Half tones are `f64` because quarter-tone accidentals add fractions (and OSMD tags
//! some rare accidentals with tiny offsets such as 0.0013). Where OSMD would cast a
//! number that is no white key into `NoteEnum` and carry the invalid value on, this port
//! panics instead; that only happens for negative or fractional input.

use std::fmt;

/// White keys; the value is the half-tone offset from C.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(i32)]
pub enum NoteEnum {
    C = 0,
    D = 2,
    E = 4,
    F = 5,
    G = 7,
    A = 9,
    B = 11,
}

impl NoteEnum {
    pub fn value(self) -> i32 {
        self as i32
    }

    /// JS `<NoteEnum>value`, but `None` when the value is no white key.
    pub fn from_value(value: f64) -> Option<NoteEnum> {
        Pitch::PITCH_ENUM_VALUES.iter().copied().find(|n| f64::from(n.value()) == value)
    }

    fn index(self) -> usize {
        Pitch::PITCH_ENUM_VALUES.iter().position(|&n| n == self).expect("every NoteEnum is listed")
    }
}

/// Declared in OSMD's order. Use [`Pitch::half_tones_from_accidental`] for arithmetic.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AccidentalEnum {
    Sharp,
    Flat,
    None,
    Natural,
    DoubleSharp,
    DoubleFlat,
    TripleSharp,
    TripleFlat,
    QuarterToneSharp,
    QuarterToneFlat,
    SlashFlat,
    ThreeQuartersSharp,
    ThreeQuartersFlat,
    SlashQuarterSharp,
    SlashSharp,
    DoubleSlashFlat,
    Sori,
    Koron,
}

/// `{ halftone, overflow }` from `WrapAroundCheck` / `CalculateTransposedHalfTone`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WrappedHalfTone {
    pub halftone: f64,
    /// Octave change, not the new octave.
    pub overflow: i32,
}

/// A pitch. Octave 1 holds the middle A (440 Hz); MIDI note = half tone + 12.
#[derive(Clone, Debug)]
pub struct Pitch {
    octave: i32,
    pub octave_shift_applied: Option<bool>,
    fundamental_note: NoteEnum,
    accidental: AccidentalEnum,
    accidental_xml: Option<String>,
    /// `None` for rests (OSMD leaves it undefined).
    frequency: Option<f64>,
    half_tone: f64,
}

impl Pitch {
    pub const PITCH_ENUM_VALUES: [NoteEnum; 7] =
        [NoteEnum::C, NoteEnum::D, NoteEnum::E, NoteEnum::F, NoteEnum::G, NoteEnum::A, NoteEnum::B];

    const OCT_XML_DIFF: i32 = 3;

    fn halftone_factor() -> f64 {
        12.0 / (std::f64::consts::LN_2 / std::f64::consts::LN_10)
    }

    pub fn new(fundamental_note: NoteEnum, octave: i32, accidental: AccidentalEnum) -> Pitch {
        Self::with_details(fundamental_note, octave, accidental, None, false, None)
    }

    /// The full OSMD constructor.
    pub fn with_details(
        fundamental_note: NoteEnum,
        octave: i32,
        accidental: AccidentalEnum,
        accidental_xml: Option<String>,
        is_rest: bool,
        octave_shift_applied: Option<bool>,
    ) -> Pitch {
        let half_tone = f64::from(fundamental_note.value() + (octave + Self::OCT_XML_DIFF) * 12)
            + Self::half_tones_from_accidental(accidental);
        let mut pitch = Pitch {
            octave,
            octave_shift_applied,
            fundamental_note,
            accidental,
            accidental_xml,
            frequency: None,
            half_tone,
        };
        if !is_rest {
            pitch.frequency = Some(Self::calc_frequency(&pitch));
        }
        pitch
    }

    pub fn get_note_enum_string(note: NoteEnum) -> &'static str {
        match note {
            NoteEnum::C => "C",
            NoteEnum::D => "D",
            NoteEnum::E => "E",
            NoteEnum::F => "F",
            NoteEnum::G => "G",
            NoteEnum::A => "A",
            NoteEnum::B => "B",
        }
    }

    /// Moves `lines` staff steps (white keys) up or down. Returns the new note and the
    /// octave shift. Like OSMD, shifts of more than an octave below are not handled.
    pub fn line_shift_from_note_enum(note_enum: NoteEnum, lines: i32) -> (NoteEnum, i32) {
        if lines == 0 {
            return (note_enum, 0);
        }
        let len = Self::PITCH_ENUM_VALUES.len() as i32;
        let original_index = note_enum.index() as i32;
        let mut octave_shift = 0;
        let mut new_index = (original_index + lines) % len;
        if original_index + lines > len - 1 {
            octave_shift = 1;
        }
        if new_index < 0 {
            new_index += len;
            octave_shift = -1;
        }
        (Self::PITCH_ENUM_VALUES[new_index as usize], octave_shift)
    }

    pub fn calculate_transposed_half_tone(pitch: &Pitch, transpose: f64) -> WrappedHalfTone {
        let new_half_tone =
            f64::from(pitch.fundamental_note.value()) + pitch.accidental_half_tones() + transpose;
        Self::wrap_around_check(new_half_tone, 12.0)
    }

    /// Wraps `value` into `0..limit`, counting the octaves crossed.
    pub fn wrap_around_check(mut value: f64, limit: f64) -> WrappedHalfTone {
        let mut overflow = 0;
        while value < 0.0 {
            value += limit;
            overflow -= 1;
        }
        while value >= limit {
            value -= limit;
            overflow += 1;
        }
        WrappedHalfTone { halftone: value, overflow }
    }

    /// `Pitch.calcFrequency(pitch)`.
    pub fn calc_frequency(pitch: &Pitch) -> f64 {
        let octave_steps = f64::from(pitch.octave - 1);
        let half_tone_steps = f64::from(pitch.fundamental_note.value() - NoteEnum::A.value())
            + pitch.accidental_half_tones();
        440.0 * 2f64.powf(octave_steps) * 2f64.powf(half_tone_steps / 12.0)
    }

    /// `Pitch.calcFrequency(fractionalKey)`.
    pub fn calc_frequency_from_key(fractional_key: f64) -> f64 {
        440.0 * 2f64.powf(0.0) * 2f64.powf((fractional_key - 57.0) / 12.0)
    }

    pub fn calc_fractional_key(frequency: f64) -> f64 {
        (frequency / 440.0).ln() / std::f64::consts::LN_10 * Self::halftone_factor() + 57.0
    }

    pub fn from_frequency(frequency: f64) -> Pitch {
        let key = Self::calc_fractional_key(frequency) + 0.5;
        let octave = (key / 12.0).floor() as i32 - Self::OCT_XML_DIFF;
        let halftone = key.floor() % 12.0;
        Self::from_octave_and_halftone(octave, halftone, "from_frequency")
    }

    pub fn from_halftone(halftone: f64) -> Pitch {
        let octave = (halftone / 12.0).floor() as i32 - Self::OCT_XML_DIFF;
        Self::from_octave_and_halftone(octave, halftone % 12.0, "from_halftone")
    }

    /// Shared tail of `fromFrequency`/`fromHalftone`: black keys become the sharp of the
    /// white key below.
    fn from_octave_and_halftone(octave: i32, halftone: f64, caller: &str) -> Pitch {
        let (fundamental_note, accidental) = match NoteEnum::from_value(halftone) {
            Some(n) => (n, AccidentalEnum::None),
            None => (
                NoteEnum::from_value(halftone - 1.0)
                    .unwrap_or_else(|| panic!("Pitch::{caller}: {halftone} is not a key")),
                AccidentalEnum::Sharp,
            ),
        };
        Pitch::new(fundamental_note, octave, accidental)
    }

    /// White key at or above `halftone`.
    pub fn ceiling(halftone: f64) -> NoteEnum {
        let halftone = halftone % 12.0;
        NoteEnum::from_value(halftone)
            .or_else(|| NoteEnum::from_value(halftone + 1.0))
            .unwrap_or_else(|| panic!("Pitch::ceiling: {halftone} is not a key"))
    }

    /// White key at or below `halftone`.
    pub fn floor(halftone: f64) -> NoteEnum {
        let halftone = halftone % 12.0;
        NoteEnum::from_value(halftone)
            .or_else(|| NoteEnum::from_value(halftone - 1.0))
            .unwrap_or_else(|| panic!("Pitch::floor: {halftone} is not a key"))
    }

    /// Half-tone steps for pitch calculation. The tiny values only tag rare accidentals.
    pub fn half_tones_from_accidental(accidental: AccidentalEnum) -> f64 {
        match accidental {
            AccidentalEnum::None => 0.0,
            AccidentalEnum::Sharp => 1.0,
            AccidentalEnum::Flat => -1.0,
            AccidentalEnum::Natural => 0.0,
            AccidentalEnum::DoubleSharp => 2.0,
            AccidentalEnum::DoubleFlat => -2.0,
            AccidentalEnum::TripleSharp => 3.0,
            AccidentalEnum::TripleFlat => -3.0,
            AccidentalEnum::QuarterToneSharp => 0.5,
            AccidentalEnum::QuarterToneFlat => -0.5,
            AccidentalEnum::SlashFlat => -0.51,
            AccidentalEnum::ThreeQuartersSharp => 1.5,
            AccidentalEnum::ThreeQuartersFlat => -1.5,
            AccidentalEnum::SlashQuarterSharp => 0.0013,
            AccidentalEnum::SlashSharp => 0.0014,
            AccidentalEnum::DoubleSlashFlat => -0.0015,
            AccidentalEnum::Sori => 0.0016,
            AccidentalEnum::Koron => 0.0017,
        }
    }

    pub fn accidental_from_half_tones(half_tones: f64) -> AccidentalEnum {
        match half_tones {
            0.0 => AccidentalEnum::None,
            1.0 => AccidentalEnum::Sharp,
            -1.0 => AccidentalEnum::Flat,
            2.0 => AccidentalEnum::DoubleSharp,
            -2.0 => AccidentalEnum::DoubleFlat,
            3.0 => AccidentalEnum::TripleSharp,
            -3.0 => AccidentalEnum::TripleFlat,
            0.5 => AccidentalEnum::QuarterToneSharp,
            -0.5 => AccidentalEnum::QuarterToneFlat,
            1.5 => AccidentalEnum::ThreeQuartersSharp,
            -1.5 => AccidentalEnum::ThreeQuartersFlat,
            h if h < 0.0 && h > -1.0 => AccidentalEnum::QuarterToneFlat,
            // Values in (0, 1) and anything unhandled: OSMD returns QuarterToneSharp.
            _ => AccidentalEnum::QuarterToneSharp,
        }
    }

    /// VexFlow accidental code; `None` for `AccidentalEnum::None` (undefined in OSMD).
    pub fn accidental_vexflow(accidental: AccidentalEnum) -> Option<&'static str> {
        Some(match accidental {
            AccidentalEnum::Natural => "n",
            AccidentalEnum::Flat => "b",
            AccidentalEnum::Sharp => "#",
            AccidentalEnum::DoubleSharp => "##",
            AccidentalEnum::TripleSharp => "###",
            AccidentalEnum::DoubleFlat => "bb",
            // VexFlow has no "bbb".
            AccidentalEnum::TripleFlat => "bbs",
            AccidentalEnum::QuarterToneSharp => "+",
            AccidentalEnum::QuarterToneFlat => "d",
            AccidentalEnum::SlashFlat => "bs",
            AccidentalEnum::ThreeQuartersSharp => "++",
            AccidentalEnum::ThreeQuartersFlat => "db",
            AccidentalEnum::SlashQuarterSharp => "+-",
            AccidentalEnum::SlashSharp => "++-",
            AccidentalEnum::DoubleSlashFlat => "bss",
            AccidentalEnum::Sori => "o",
            AccidentalEnum::Koron => "k",
            AccidentalEnum::None => return None,
        })
    }

    pub fn accidental_half_tones(&self) -> f64 {
        Self::half_tones_from_accidental(self.accidental)
    }

    pub fn octave(&self) -> i32 {
        self.octave
    }

    pub fn fundamental_note(&self) -> NoteEnum {
        self.fundamental_note
    }

    pub fn accidental(&self) -> AccidentalEnum {
        self.accidental
    }

    pub fn accidental_xml(&self) -> Option<&str> {
        self.accidental_xml.as_deref()
    }

    pub fn frequency(&self) -> Option<f64> {
        self.frequency
    }

    pub fn octave_xml_difference() -> i32 {
        Self::OCT_XML_DIFF
    }

    pub fn get_half_tone(&self) -> f64 {
        self.half_tone
    }

    /// Despite the name, `factor` counts white-key steps (as in OSMD). Panics above 12,
    /// where OSMD throws; steps that leave the next octave also panic (OSMD yields an
    /// undefined note there).
    pub fn get_transposed_pitch(&self, factor: i32) -> Pitch {
        assert!(
            factor <= 12,
            "rewrite this method to handle bigger octave changes or don't use is with bigger octave changes!"
        );
        match factor.signum() {
            1 => self.get_higher_pitch_by_transpose_factor(factor),
            -1 => self.get_lower_pitch_by_transpose_factor(-factor),
            _ => self.clone(),
        }
    }

    pub fn do_enharmonic_change(&mut self) {
        let next = match self.accidental {
            AccidentalEnum::Flat | AccidentalEnum::DoubleFlat => {
                Self::get_previous_fundamental_note(self.fundamental_note)
            }
            AccidentalEnum::Sharp | AccidentalEnum::DoubleSharp => {
                Self::get_next_fundamental_note(self.fundamental_note)
            }
            _ => return,
        };
        self.fundamental_note = next;
        self.accidental = Self::accidental_from_half_tones(
            self.half_tone - f64::from(next.value() + (self.octave + Self::OCT_XML_DIFF) * 12),
        );
    }

    /// Short form such as `A4`, `Ab5`, `C#4`.
    pub fn to_string_short(&self, octave_offset: i32) -> String {
        format!(
            "{}{}{}",
            Self::get_note_enum_string(self.fundamental_note),
            Self::accidental_vexflow(self.accidental).unwrap_or(""),
            self.octave + octave_offset
        )
    }

    pub fn operator_equals(&self, p2: &Pitch) -> bool {
        self.fundamental_note == p2.fundamental_note
            && self.octave == p2.octave
            && self.accidental == p2.accidental
    }

    /// OSMD compares references here (`!(p1 === p2)`), not values; kept as identity.
    pub fn operator_not_equal(&self, p2: &Pitch) -> bool {
        !std::ptr::eq(self, p2)
    }

    /// Ignores accidentals, as in OSMD.
    pub fn operator_fundamental_greater_than(&self, p2: &Pitch) -> bool {
        if self.octave == p2.octave {
            self.fundamental_note > p2.fundamental_note
        } else {
            self.octave > p2.octave
        }
    }

    /// Ignores accidentals, as in OSMD.
    pub fn operator_fundamental_less_than(&self, p2: &Pitch) -> bool {
        if self.octave == p2.octave {
            self.fundamental_note < p2.fundamental_note
        } else {
            self.octave < p2.octave
        }
    }

    fn get_higher_pitch_by_transpose_factor(&self, factor: i32) -> Pitch {
        let len = Self::PITCH_ENUM_VALUES.len();
        let index = self.fundamental_note.index() + factor as usize;
        let mut new_octave = self.octave;
        let new_note = if index > len - 1 {
            new_octave += 1;
            Self::PITCH_ENUM_VALUES[index - len]
        } else {
            Self::PITCH_ENUM_VALUES[index]
        };
        Pitch::new(new_note, new_octave, AccidentalEnum::None)
    }

    fn get_lower_pitch_by_transpose_factor(&self, factor: i32) -> Pitch {
        let len = Self::PITCH_ENUM_VALUES.len() as i32;
        let index = self.fundamental_note.index() as i32 - factor;
        let mut new_octave = self.octave;
        let new_note = if index < 0 {
            new_octave -= 1;
            Self::PITCH_ENUM_VALUES[(len + index) as usize]
        } else {
            Self::PITCH_ENUM_VALUES[index as usize]
        };
        Pitch::new(new_note, new_octave, AccidentalEnum::None)
    }

    fn get_next_fundamental_note(fundamental: NoteEnum) -> NoteEnum {
        Self::PITCH_ENUM_VALUES[(fundamental.index() + 1) % Self::PITCH_ENUM_VALUES.len()]
    }

    fn get_previous_fundamental_note(fundamental: NoteEnum) -> NoteEnum {
        match fundamental.index() {
            0 => Self::PITCH_ENUM_VALUES[Self::PITCH_ENUM_VALUES.len() - 1],
            i => Self::PITCH_ENUM_VALUES[i - 1],
        }
    }
}

/// OSMD's `ToString()`, e.g. `Key: C#, Note: 0, octave: 1`.
impl fmt::Display for Pitch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Key: {}{}, Note: {}, octave: {}",
            Self::get_note_enum_string(self.fundamental_note),
            Self::accidental_vexflow(self.accidental).unwrap_or(""),
            self.fundamental_note.value(),
            self.octave
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::data_objects::fraction::js_round;

    const ACCIDENTALS: [AccidentalEnum; 5] = [
        AccidentalEnum::DoubleFlat,
        AccidentalEnum::Flat,
        AccidentalEnum::None,
        AccidentalEnum::Sharp,
        AccidentalEnum::DoubleSharp,
    ];

    // The tests below are ported from OSMD test/Common/DataObjects/Pitch_Test.ts.

    #[test]
    fn transpose_by_octaves() {
        let pitch = Pitch::new(NoteEnum::A, 1, AccidentalEnum::None);
        let a = Pitch::calculate_transposed_half_tone(&pitch, 12.0);
        let b = Pitch::calculate_transposed_half_tone(&pitch, 26.0);
        assert_eq!((a.overflow, a.halftone), (1, 9.0));
        assert_eq!((b.overflow, b.halftone), (2, 11.0));
    }

    #[test]
    fn frequency_is_440() {
        let pitches = [
            Pitch::new(NoteEnum::A, 1, AccidentalEnum::None),
            Pitch::new(NoteEnum::B, 1, AccidentalEnum::DoubleFlat),
            Pitch::new(NoteEnum::G, 1, AccidentalEnum::DoubleSharp),
        ];
        for p in &pitches {
            let f = p.frequency().unwrap();
            assert_eq!(f, 440.0);
            assert_eq!(Pitch::calc_frequency_from_key(Pitch::calc_fractional_key(f)), 440.0);
        }
    }

    #[test]
    fn fractional_key_matches_midi_key() {
        let cases = [
            (NoteEnum::C, 6, AccidentalEnum::Sharp, 109.0),
            (NoteEnum::B, 1, AccidentalEnum::None, 59.0),
            (NoteEnum::F, 4, AccidentalEnum::DoubleFlat, 87.0),
            (NoteEnum::E, -1, AccidentalEnum::DoubleSharp, 30.0),
            (NoteEnum::A, 1, AccidentalEnum::None, 57.0),
        ];
        for (note, octave, acc, key) in cases {
            let p = Pitch::new(note, octave, acc);
            assert_eq!(js_round(Pitch::calc_fractional_key(p.frequency().unwrap())), key);
        }
    }

    #[test]
    fn pitch_from_frequency_round_trips() {
        for note in Pitch::PITCH_ENUM_VALUES {
            for acc in ACCIDENTALS {
                let p = Pitch::new(note, 1, acc);
                let calced = Pitch::from_frequency(p.frequency().unwrap());
                assert_eq!(p.frequency(), calced.frequency(), "{p}");
            }
        }
    }

    #[test]
    fn pitch_from_halftone_round_trips() {
        for note in Pitch::PITCH_ENUM_VALUES {
            for acc in ACCIDENTALS {
                let p = Pitch::new(note, 5, acc);
                let calced = Pitch::from_halftone(p.get_half_tone());
                assert_eq!(p.get_half_tone(), calced.get_half_tone(), "{p}");
            }
        }
    }

    // Port-specific cases, worked out from the TS source.

    #[test]
    fn midi_number_is_half_tone_plus_12() {
        // piano-practice reads MIDI as halfTone + 12; OSMD octave 1 is the middle-C octave.
        assert_eq!(Pitch::new(NoteEnum::C, 1, AccidentalEnum::None).get_half_tone() + 12.0, 60.0);
        assert_eq!(Pitch::new(NoteEnum::A, 1, AccidentalEnum::None).get_half_tone() + 12.0, 69.0);
    }

    #[test]
    fn line_shift() {
        assert_eq!(Pitch::line_shift_from_note_enum(NoteEnum::D, -2), (NoteEnum::B, -1));
        assert_eq!(Pitch::line_shift_from_note_enum(NoteEnum::A, 2), (NoteEnum::C, 1));
        assert_eq!(Pitch::line_shift_from_note_enum(NoteEnum::E, 1), (NoteEnum::F, 0));
    }

    #[test]
    fn wrap_around_negative() {
        let w = Pitch::wrap_around_check(-1.0, 12.0);
        assert_eq!((w.halftone, w.overflow), (11.0, -1));
    }

    #[test]
    fn ceiling_and_floor() {
        assert_eq!(Pitch::ceiling(13.0), NoteEnum::D);
        assert_eq!(Pitch::floor(13.0), NoteEnum::C);
        assert_eq!(Pitch::floor(16.0), NoteEnum::E);
    }

    #[test]
    fn enharmonic_change() {
        let mut p = Pitch::new(NoteEnum::D, 4, AccidentalEnum::Flat);
        p.do_enharmonic_change();
        assert_eq!((p.fundamental_note(), p.accidental()), (NoteEnum::C, AccidentalEnum::Sharp));
        let mut q = Pitch::new(NoteEnum::F, 4, AccidentalEnum::Sharp);
        q.do_enharmonic_change();
        assert_eq!((q.fundamental_note(), q.accidental()), (NoteEnum::G, AccidentalEnum::Flat));
    }

    #[test]
    fn strings() {
        let p = Pitch::new(NoteEnum::C, 1, AccidentalEnum::Sharp);
        assert_eq!(p.to_string(), "Key: C#, Note: 0, octave: 1");
        assert_eq!(p.to_string_short(0), "C#1");
        assert_eq!(Pitch::new(NoteEnum::A, 4, AccidentalEnum::Flat).to_string_short(0), "Ab4");
        assert_eq!(Pitch::new(NoteEnum::A, 4, AccidentalEnum::None).to_string_short(0), "A4");
    }

    #[test]
    fn transposed_pitch_steps_white_keys() {
        let b = Pitch::new(NoteEnum::B, 1, AccidentalEnum::Flat);
        let up = b.get_transposed_pitch(1);
        assert_eq!((up.fundamental_note(), up.octave(), up.accidental()), (NoteEnum::C, 2, AccidentalEnum::None));
        let c = Pitch::new(NoteEnum::C, 1, AccidentalEnum::None);
        let down = c.get_transposed_pitch(-1);
        assert_eq!((down.fundamental_note(), down.octave()), (NoteEnum::B, 0));
    }

    #[test]
    fn rest_has_no_frequency() {
        let r = Pitch::with_details(NoteEnum::C, 0, AccidentalEnum::None, None, true, None);
        assert_eq!(r.frequency(), None);
    }

    #[test]
    fn accidental_from_half_tones_fallbacks() {
        assert_eq!(Pitch::accidental_from_half_tones(0.25), AccidentalEnum::QuarterToneSharp);
        assert_eq!(Pitch::accidental_from_half_tones(-0.25), AccidentalEnum::QuarterToneFlat);
        assert_eq!(Pitch::accidental_from_half_tones(7.0), AccidentalEnum::QuarterToneSharp);
    }
}
