//! Port of `src/MusicalScore/VoiceData/ChordSymbolContainer.ts` (OSMD 1.9.7).
//!
//! The container does not keep OSMD's reference to the sheet's `EngravingRules`, and
//! `MusicSheetCalculator.transposeCalculator` (a static there) is not global state here:
//! [`ChordSymbolContainer::calculate_chord_text`] takes both as arguments.
//!
//! OSMD reads the chord kind, degree type and root/bass step by indexing the TS enum with
//! a string from the XML, which yields `undefined` for unknown names (also member names
//! for numeric strings, or `Object.prototype` members); all of these print and compare as
//! "no value", so they are `None` here.
//! DIVERGENCE: OSMD would consider two such equal non-enum values equal when matching
//! custom chords; here `None` never matches.

use crate::common::data_objects::point_f2d::js_number_to_string;
use crate::common::data_objects::{AccidentalEnum, Pitch};
use crate::musical_score::graphical::engraving_rules::EngravingRules;
use crate::musical_score::interfaces::i_transpose_calculator::ITransposeCalculator;
use crate::musical_score::voice_data::expressions::abstract_expression::PlacementEnum;
use crate::musical_score::voice_data::instructions::key_instruction::KeyInstruction;

#[derive(Clone, Debug)]
pub struct ChordSymbolContainer {
    /// `None` for a numeral chord (undefined in OSMD).
    root_pitch: Option<Pitch>,
    /// OSMD built the root pitch from a step that names no note (an undefined fundamental
    /// note, printed as ""). `root_pitch` then holds C.
    pub(crate) root_note_undefined: bool,
    chord_kind: Option<ChordSymbolEnum>,
    pub numeral_text: Option<String>,
    bass_pitch: Option<Pitch>,
    /// Like `root_note_undefined`, for the bass.
    pub(crate) bass_note_undefined: bool,
    degrees: Vec<Degree>,
    pub placement: PlacementEnum,
}

impl ChordSymbolContainer {
    /// `placement` defaults to `PlacementEnum::Above` in OSMD.
    pub fn new(
        root_pitch: Option<Pitch>,
        chord_kind: Option<ChordSymbolEnum>,
        bass_pitch: Option<Pitch>,
        chord_degrees: Vec<Degree>,
        placement: PlacementEnum,
    ) -> ChordSymbolContainer {
        ChordSymbolContainer {
            root_pitch,
            root_note_undefined: false,
            chord_kind,
            numeral_text: None,
            bass_pitch,
            bass_note_undefined: false,
            degrees: chord_degrees,
            placement,
        }
    }

    pub fn root_pitch(&self) -> Option<&Pitch> {
        self.root_pitch.as_ref()
    }

    pub fn chord_kind(&self) -> Option<ChordSymbolEnum> {
        self.chord_kind
    }

    pub fn bass_pitch(&self) -> Option<&Pitch> {
        self.bass_pitch.as_ref()
    }

    pub fn chord_degrees(&self) -> &[Degree] {
        &self.degrees
    }

    pub fn calculate_chord_text(
        chord_symbol: &ChordSymbolContainer,
        transpose_halftones: f64,
        key_instruction: Option<&KeyInstruction>,
        rules: &EngravingRules,
        transpose_calculator: Option<&dyn ITransposeCalculator>,
    ) -> String {
        if let Some(numeral_text) = &chord_symbol.numeral_text {
            return numeral_text.clone();
        }
        let transposed_root_pitch = match (transpose_calculator, &chord_symbol.root_pitch) {
            (Some(calculator), Some(root)) => {
                Some(calculator.transpose_pitch(root, key_instruction, transpose_halftones))
            }
            (_, root) => root.clone(),
        };
        if chord_symbol.chord_kind == Some(ChordSymbolEnum::None) {
            return Self::get_text_from_chord_kind_enum(rules, chord_symbol.chord_kind);
        }
        let transposed_root_pitch = transposed_root_pitch.expect("calculateChordText: RootPitch is undefined");
        let mut text = String::new();
        if !chord_symbol.root_note_undefined {
            text += Pitch::get_note_enum_string(transposed_root_pitch.fundamental_note());
        }
        if transposed_root_pitch.accidental() != AccidentalEnum::None {
            text += Self::get_text_for_accidental(rules, transposed_root_pitch.accidental());
        }

        let mut degrees: [Vec<String>; 3] = [Vec::new(), Vec::new(), Vec::new()];
        for chord_degree in &chord_symbol.degrees {
            let mut t = String::new();
            if chord_degree.alteration != AccidentalEnum::None {
                t += Self::get_text_for_accidental(rules, chord_degree.alteration);
            }
            t += &js_number_to_string(chord_degree.value);
            match chord_degree.text {
                Some(ChordDegreeText::Add) => degrees[0].push(t),
                Some(ChordDegreeText::Alter) => degrees[1].push(t),
                Some(ChordDegreeText::Subtract) => degrees[2].push(t),
                None => {}
            }
        }

        let mut chord_kind = Self::get_text_from_chord_kind_enum(rules, chord_symbol.chord_kind);
        for custom_chord in &rules.custom_chords {
            let same_kind = matches!((custom_chord.chord_kind, chord_symbol.chord_kind), (Some(a), Some(b)) if a == b);
            if !same_kind {
                continue;
            }
            let custom_degrees = custom_chord.degrees.by_type();
            let has_custom_chord_degrees = custom_degrees
                .iter()
                .zip(&degrees)
                .all(|(custom, present)| custom.iter().all(|deg| present.contains(deg)));
            if has_custom_chord_degrees {
                for (custom, present) in custom_degrees.iter().zip(degrees.iter_mut()) {
                    for deg in custom.iter() {
                        let index = present.iter().position(|d| d == deg);
                        js_splice_one(present, index);
                    }
                }
                chord_kind = custom_chord.alternate_name.clone();
            }
        }

        text += &chord_kind;
        if !degrees[0].is_empty() {
            text += &format!("({})", degrees[0].join(","));
        }
        if !degrees[1].is_empty() {
            text += &format!("(alt {})", degrees[1].join(","));
        }
        if !degrees[2].is_empty() {
            text += &format!("(omit {})", degrees[2].join(","));
        }

        if let Some(bass_pitch) = &chord_symbol.bass_pitch {
            let transposed_bass_pitch = match transpose_calculator {
                Some(calculator) => calculator.transpose_pitch(bass_pitch, key_instruction, transpose_halftones),
                None => bass_pitch.clone(),
            };
            text += "/";
            if !chord_symbol.bass_note_undefined {
                text += Pitch::get_note_enum_string(transposed_bass_pitch.fundamental_note());
            }
            text += Self::get_text_for_accidental(rules, transposed_bass_pitch.accidental());
        }
        text
    }

    fn get_text_for_accidental(rules: &EngravingRules, alteration: AccidentalEnum) -> &str {
        rules.chord_accidental_texts.get(&alteration).map_or("", String::as_str)
    }

    fn get_text_from_chord_kind_enum(rules: &EngravingRules, kind: Option<ChordSymbolEnum>) -> String {
        kind.and_then(|k| rules.chord_symbol_label_texts.get(&k)).cloned().unwrap_or_default()
    }
}

/// `array.splice(index, 1)` where `index` came from `indexOf`: a missing value (-1) removes
/// the last element.
fn js_splice_one(array: &mut Vec<String>, index: Option<usize>) {
    match index {
        Some(i) => {
            array.remove(i);
        }
        None => {
            array.pop();
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Degree {
    /// `parseInt` result: may be NaN.
    pub value: f64,
    pub alteration: AccidentalEnum,
    pub text: Option<ChordDegreeText>,
}

impl Degree {
    pub fn new(value: f64, alteration: AccidentalEnum, text: Option<ChordDegreeText>) -> Degree {
        Degree { value, alteration, text }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DegreesInfo {
    pub adds: Option<Vec<String>>,
    pub alts: Option<Vec<String>>,
    pub subs: Option<Vec<String>>,
}

impl DegreesInfo {
    /// `[adds, alts, subs]`, missing ones empty (`degrees[degType] || []`).
    fn by_type(&self) -> [&[String]; 3] {
        [&self.adds, &self.alts, &self.subs].map(|d| d.as_deref().unwrap_or(&[]))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct CustomChord {
    pub alternate_name: String,
    /// `None`: OSMD stored a non-enum value (see the module header).
    pub chord_kind: Option<ChordSymbolEnum>,
    pub degrees: DegreesInfo,
}

impl CustomChord {
    pub fn new(alternate_name: String, chord_kind: Option<ChordSymbolEnum>, degrees: DegreesInfo) -> CustomChord {
        CustomChord { alternate_name, chord_kind, degrees }
    }

    pub fn create_custom_chord(alt_name: String, chord_kind: Option<ChordSymbolEnum>, degrees: DegreesInfo) -> CustomChord {
        CustomChord::new(alt_name, chord_kind, degrees)
    }

    pub fn rename_custom_chord(alt_name: &str, new_alt_name: &str, custom_chords: &mut [CustomChord]) {
        for custom_chord in custom_chords.iter_mut() {
            if custom_chord.alternate_name == alt_name {
                custom_chord.alternate_name = new_alt_name.to_string();
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ChordDegreeText {
    Add,
    Alter,
    Subtract,
}

impl ChordDegreeText {
    pub const NAMES: [(&'static str, ChordDegreeText); 3] =
        [("add", ChordDegreeText::Add), ("alter", ChordDegreeText::Alter), ("subtract", ChordDegreeText::Subtract)];

    /// `ChordDegreeText[name]` when it yields a member.
    pub fn from_name(name: &str) -> Option<ChordDegreeText> {
        Self::NAMES.iter().find(|(n, _)| *n == name).map(|(_, v)| *v)
    }
}

/// Variant names are OSMD's member names (lower case in OSMD) in CamelCase.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ChordSymbolEnum {
    Major,
    Minor,
    Augmented,
    Diminished,
    Dominant,
    Majorseventh,
    Minorseventh,
    Diminishedseventh,
    Augmentedseventh,
    Halfdiminished,
    Majorminor,
    Majorsixth,
    Minorsixth,
    Dominantninth,
    Majorninth,
    Minorninth,
    Dominant11th,
    Major11th,
    Minor11th,
    Dominant13th,
    Major13th,
    Minor13th,
    Suspendedsecond,
    Suspendedfourth,
    Neapolitan,
    Italian,
    French,
    German,
    Pedal,
    Power,
    Tristan,
    None,
}

impl ChordSymbolEnum {
    /// OSMD's member names, in declaration order.
    pub const NAMES: [(&'static str, ChordSymbolEnum); 32] = [
        ("major", ChordSymbolEnum::Major),
        ("minor", ChordSymbolEnum::Minor),
        ("augmented", ChordSymbolEnum::Augmented),
        ("diminished", ChordSymbolEnum::Diminished),
        ("dominant", ChordSymbolEnum::Dominant),
        ("majorseventh", ChordSymbolEnum::Majorseventh),
        ("minorseventh", ChordSymbolEnum::Minorseventh),
        ("diminishedseventh", ChordSymbolEnum::Diminishedseventh),
        ("augmentedseventh", ChordSymbolEnum::Augmentedseventh),
        ("halfdiminished", ChordSymbolEnum::Halfdiminished),
        ("majorminor", ChordSymbolEnum::Majorminor),
        ("majorsixth", ChordSymbolEnum::Majorsixth),
        ("minorsixth", ChordSymbolEnum::Minorsixth),
        ("dominantninth", ChordSymbolEnum::Dominantninth),
        ("majorninth", ChordSymbolEnum::Majorninth),
        ("minorninth", ChordSymbolEnum::Minorninth),
        ("dominant11th", ChordSymbolEnum::Dominant11th),
        ("major11th", ChordSymbolEnum::Major11th),
        ("minor11th", ChordSymbolEnum::Minor11th),
        ("dominant13th", ChordSymbolEnum::Dominant13th),
        ("major13th", ChordSymbolEnum::Major13th),
        ("minor13th", ChordSymbolEnum::Minor13th),
        ("suspendedsecond", ChordSymbolEnum::Suspendedsecond),
        ("suspendedfourth", ChordSymbolEnum::Suspendedfourth),
        ("Neapolitan", ChordSymbolEnum::Neapolitan),
        ("Italian", ChordSymbolEnum::Italian),
        ("French", ChordSymbolEnum::French),
        ("German", ChordSymbolEnum::German),
        ("pedal", ChordSymbolEnum::Pedal),
        ("power", ChordSymbolEnum::Power),
        ("Tristan", ChordSymbolEnum::Tristan),
        ("none", ChordSymbolEnum::None),
    ];

    /// `ChordSymbolEnum[name]` when it yields a member.
    pub fn from_name(name: &str) -> Option<ChordSymbolEnum> {
        Self::NAMES.iter().find(|(n, _)| *n == name).map(|(_, v)| *v)
    }

    /// Whether `ChordSymbolEnum[name] !== undefined` in JS: a member name, a numeric key of
    /// the reverse mapping, or an inherited `Object.prototype` member.
    pub(crate) fn js_lookup_is_defined(name: &str) -> bool {
        const OBJECT_PROTOTYPE_MEMBERS: [&str; 12] = [
            "constructor",
            "__defineGetter__",
            "__defineSetter__",
            "hasOwnProperty",
            "__lookupGetter__",
            "__lookupSetter__",
            "isPrototypeOf",
            "propertyIsEnumerable",
            "toString",
            "valueOf",
            "__proto__",
            "toLocaleString",
        ];
        Self::from_name(name).is_some()
            || (0..Self::NAMES.len()).any(|i| i.to_string() == name)
            || OBJECT_PROTOTYPE_MEMBERS.contains(&name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::data_objects::NoteEnum;

    fn degree(value: f64, alteration: AccidentalEnum, text: ChordDegreeText) -> Degree {
        Degree::new(value, alteration, Some(text))
    }

    fn text(container: &ChordSymbolContainer) -> String {
        ChordSymbolContainer::calculate_chord_text(container, 0.0, None, &EngravingRules::default(), None)
    }

    #[test]
    fn root_kind_degrees_and_bass() {
        let c = ChordSymbolContainer::new(
            Some(Pitch::new(NoteEnum::B, 1, AccidentalEnum::Flat)),
            Some(ChordSymbolEnum::Minorseventh),
            Some(Pitch::new(NoteEnum::F, 1, AccidentalEnum::None)),
            vec![
                degree(9.0, AccidentalEnum::None, ChordDegreeText::Add),
                degree(5.0, AccidentalEnum::Sharp, ChordDegreeText::Alter),
                degree(3.0, AccidentalEnum::None, ChordDegreeText::Subtract),
            ],
            PlacementEnum::Above,
        );
        assert_eq!(text(&c), "Bbm7(9)(alt #5)(omit 3)/F");
    }

    #[test]
    fn major_has_no_label_and_none_is_nc() {
        let c = ChordSymbolContainer::new(
            Some(Pitch::new(NoteEnum::C, 1, AccidentalEnum::None)),
            Some(ChordSymbolEnum::Major),
            None,
            vec![],
            PlacementEnum::Above,
        );
        assert_eq!(text(&c), "C");
        let nc = ChordSymbolContainer::new(None, Some(ChordSymbolEnum::None), None, vec![], PlacementEnum::Above);
        assert_eq!(text(&nc), "N.C.");
    }

    #[test]
    fn custom_chords_replace_kind_and_consume_degrees() {
        let c = ChordSymbolContainer::new(
            Some(Pitch::new(NoteEnum::G, 1, AccidentalEnum::None)),
            Some(ChordSymbolEnum::Dominant),
            None,
            vec![
                degree(5.0, AccidentalEnum::Sharp, ChordDegreeText::Add),
                degree(9.0, AccidentalEnum::Flat, ChordDegreeText::Add),
                degree(9.0, AccidentalEnum::Sharp, ChordDegreeText::Add),
                degree(5.0, AccidentalEnum::Flat, ChordDegreeText::Alter),
            ],
            PlacementEnum::Above,
        );
        assert_eq!(text(&c), "G7alt");
        let sus = ChordSymbolContainer::new(
            Some(Pitch::new(NoteEnum::D, 1, AccidentalEnum::None)),
            Some(ChordSymbolEnum::Dominant),
            None,
            vec![degree(4.0, AccidentalEnum::None, ChordDegreeText::Add), degree(3.0, AccidentalEnum::None, ChordDegreeText::Subtract)],
            PlacementEnum::Above,
        );
        assert_eq!(text(&sus), "D7sus4");
    }

    #[test]
    fn repeated_custom_degree_splices_last_element() {
        let mut rules = EngravingRules::default();
        rules.custom_chords.clear();
        rules.add_chord_name("x", "major", vec!["9".into(), "9".into()], vec![], vec![]);
        let c = ChordSymbolContainer::new(
            Some(Pitch::new(NoteEnum::C, 1, AccidentalEnum::None)),
            Some(ChordSymbolEnum::Major),
            None,
            vec![degree(9.0, AccidentalEnum::None, ChordDegreeText::Add), degree(11.0, AccidentalEnum::None, ChordDegreeText::Add)],
            PlacementEnum::Above,
        );
        // second "9": indexOf is -1, splice(-1, 1) drops "11"
        assert_eq!(ChordSymbolContainer::calculate_chord_text(&c, 0.0, None, &rules, None), "Cx");
    }

    #[test]
    fn numeral_text_wins_and_nan_degree_prints() {
        let mut c = ChordSymbolContainer::new(None, Some(ChordSymbolEnum::None), None, vec![], PlacementEnum::Below);
        c.numeral_text = Some(String::new());
        assert_eq!(text(&c), "");
        let d = ChordSymbolContainer::new(
            Some(Pitch::new(NoteEnum::A, 1, AccidentalEnum::None)),
            Some(ChordSymbolEnum::Minor),
            None,
            vec![degree(f64::NAN, AccidentalEnum::None, ChordDegreeText::Add)],
            PlacementEnum::Above,
        );
        assert_eq!(text(&d), "Am(NaN)");
    }

    #[test]
    fn js_lookup() {
        assert!(ChordSymbolEnum::js_lookup_is_defined("power"));
        assert!(ChordSymbolEnum::js_lookup_is_defined("31"));
        assert!(ChordSymbolEnum::js_lookup_is_defined("toString"));
        assert!(!ChordSymbolEnum::js_lookup_is_defined("32"));
        assert!(!ChordSymbolEnum::js_lookup_is_defined("Power"));
    }
}
