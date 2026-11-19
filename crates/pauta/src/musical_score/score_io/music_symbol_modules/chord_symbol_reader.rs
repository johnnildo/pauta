//! Port of `src/MusicalScore/ScoreIO/MusicSymbolModules/ChordSymbolReader.ts` (OSMD 1.9.7).
//!
//! OSMD wraps every lookup in a try/catch that would push "Invalid chord symbol" to the
//! sheet errors, but none of them can throw (enum lookups and `parseInt` don't), so those
//! branches are left out. The one exception OSMD does throw, a TypeError when `<kind>` is
//! missing, is the `Err` of [`ChordSymbolReader::read_chord_symbol`].

use crate::common::data_objects::{AccidentalEnum, NoteEnum, Pitch};
use crate::common::file_io::IXmlElement;
use crate::musical_score::ix::ChordSymbolContainerIx;
use crate::musical_score::music_sheet::MusicSheet;
use crate::musical_score::sub_instrument::js_trim;
use crate::musical_score::voice_data::chord_symbol_container::{
    ChordDegreeText, ChordSymbolContainer, ChordSymbolEnum, Degree,
};
use crate::musical_score::voice_data::expressions::abstract_expression::PlacementEnum;
use crate::musical_score::voice_data::instructions::key_instruction::KeyInstruction;

pub struct ChordSymbolReader;

impl ChordSymbolReader {
    /// Reads a `<harmony>` element into a new container in `sheet.chord_symbol_containers`.
    /// `Ok(None)` where OSMD returns undefined (and pushes it into `ChordContainers`).
    /// `Err` where OSMD throws, which `InstrumentReader.readNextXmlMeasure` catches.
    pub fn read_chord_symbol(
        sheet: &mut MusicSheet,
        xml_node: &IXmlElement,
        _active_key: Option<&KeyInstruction>,
    ) -> Result<Option<ChordSymbolContainerIx>, String> {
        Ok(Self::read_container(xml_node)?.map(|container| sheet.push_chord_symbol_container(container)))
    }

    fn read_container(xml_node: &IXmlElement) -> Result<Option<ChordSymbolContainer>, String> {
        let root = xml_node.element("root");
        let kind = xml_node.element("kind");
        let numeral = xml_node.element("numeral");
        let Some(kind) = kind else {
            return Err("TypeError: Cannot read properties of undefined (reading 'attribute')".to_string());
        };
        let kind_text = kind.attribute("text");

        if root.is_none() && numeral.is_none() {
            return Ok(None);
        }

        let mut bass_pitch = None;
        let mut bass_note_undefined = false;
        if let Some(bass) = xml_node.element("bass") {
            let bass_step = bass.element("bass-step");
            let bass_alter = bass.element("bass-alter");
            let mut bass_note = Some(NoteEnum::C);
            if let Some(bass_step) = bass_step {
                bass_note = note_enum_from_name(js_trim(&bass_step.value));
            }
            let mut bass_alteration = AccidentalEnum::None;
            if let Some(bass_alter) = bass_alter {
                bass_alteration = Pitch::accidental_from_half_tones(js_parse_int(&bass_alter.value));
            }
            bass_note_undefined = bass_note.is_none();
            bass_pitch = Some(Pitch::new(bass_note.unwrap_or(NoteEnum::C), 1, bass_alteration));
        }

        let mut degrees = Vec::new();
        for degree_node in xml_node.elements("degree") {
            let degree_value = degree_node.element("degree-value");
            let degree_alter = degree_node.element("degree-alter");
            let degree_type = degree_node.element("degree-type");
            let (Some(degree_value), Some(degree_alter), Some(degree_type)) = (degree_value, degree_alter, degree_type)
            else {
                return Ok(None);
            };
            let value = js_parse_int(js_trim(&degree_value.value));
            let alter = Pitch::accidental_from_half_tones(js_parse_int(&degree_alter.value));
            let text = ChordDegreeText::from_name(&js_trim(&degree_type.value).to_lowercase());
            degrees.push(Degree::new(value, alter, text));
        }

        let mut placement = Self::read_placement(xml_node);
        if placement != PlacementEnum::Below {
            placement = PlacementEnum::Above;
        }
        if let Some(numeral) = numeral {
            let numeral_element = numeral.element("numeral-root");
            let numeral_element_text = numeral_element.as_ref().and_then(|e| e.attribute("text")).map(str::to_string);
            let numeral_string = numeral_element_text.or_else(|| numeral_element.as_ref().map(|e| e.value.clone()));
            let mut container =
                ChordSymbolContainer::new(None, Some(ChordSymbolEnum::None), bass_pitch, degrees, placement);
            container.bass_note_undefined = bass_note_undefined;
            container.numeral_text = numeral_string;
            return Ok(Some(container));
        }

        let root = root.expect("root or numeral is present");
        let root_step = root.element("root-step");
        let root_alter = root.element("root-alter");
        let Some(root_step) = root_step else {
            return Ok(None);
        };
        let root_note = note_enum_from_name(js_trim(&root_step.value));

        let mut root_alteration = AccidentalEnum::None;
        if let Some(root_alter) = root_alter {
            root_alteration = Pitch::accidental_from_half_tones(js_parse_int(&root_alter.value));
        }
        let root_pitch = Pitch::new(root_note.unwrap_or(NoteEnum::C), 1, root_alteration);

        let mut kind_value = js_trim(&kind.value).replacen('-', "", 1);
        match kind_text {
            Some("aug") => kind_value = "augmented".to_string(),
            Some("dim") => kind_value = "diminished".to_string(),
            _ => {}
        }
        let chord_kind = ChordSymbolEnum::from_name(&kind_value);

        let mut container = ChordSymbolContainer::new(Some(root_pitch), chord_kind, bass_pitch, degrees, placement);
        container.root_note_undefined = root_note.is_none();
        container.bass_note_undefined = bass_note_undefined;
        Ok(Some(container))
    }

    pub fn read_placement(node: &IXmlElement) -> PlacementEnum {
        match node.attribute("placement") {
            Some("above") => PlacementEnum::Above,
            Some("below") => PlacementEnum::Below,
            _ => PlacementEnum::NotYetDefined,
        }
    }
}

/// `NoteEnum[name]` when it yields a member.
fn note_enum_from_name(name: &str) -> Option<NoteEnum> {
    Pitch::PITCH_ENUM_VALUES.iter().copied().find(|n| Pitch::get_note_enum_string(*n) == name)
}

/// `parseInt(s, 10)`: leading whitespace, optional sign, then as many digits as there are;
/// NaN without digits.
pub(crate) fn js_parse_int(s: &str) -> f64 {
    let s = s.trim_start_matches(|c: char| (c.is_whitespace() && c != '\u{85}') || c == '\u{feff}');
    let (negative, rest) = match s.as_bytes().first() {
        Some(b'-') => (true, &s[1..]),
        Some(b'+') => (false, &s[1..]),
        _ => (false, s),
    };
    let digits_end = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len());
    if digits_end == 0 {
        return f64::NAN;
    }
    let value: f64 = rest[..digits_end].parse().expect("ASCII digits parse as f64");
    if negative { -value } else { value }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::musical_score::graphical::EngravingRules;

    fn read(xml: &str) -> Result<Option<ChordSymbolContainer>, String> {
        ChordSymbolReader::read_container(&IXmlElement::parse_document(xml).unwrap())
    }

    fn chord_text(xml: &str) -> String {
        let container = read(xml).unwrap().unwrap();
        ChordSymbolContainer::calculate_chord_text(&container, 0.0, None, &EngravingRules::default(), None)
    }

    #[test]
    fn root_kind_bass_and_degrees() {
        let xml = r#"<harmony placement="below">
            <root><root-step>B</root-step><root-alter>-1</root-alter></root>
            <kind text="m7">minor-seventh</kind>
            <bass><bass-step>F</bass-step></bass>
            <degree><degree-value>9</degree-value><degree-alter>0</degree-alter><degree-type>Add</degree-type></degree>
            <degree><degree-value> 5 </degree-value><degree-alter>1</degree-alter><degree-type>junk</degree-type></degree>
        </harmony>"#;
        let container = read(xml).unwrap().unwrap();
        assert_eq!(container.placement, PlacementEnum::Below);
        assert_eq!(container.chord_kind(), Some(ChordSymbolEnum::Minorseventh));
        assert_eq!(container.chord_degrees()[1].text, None);
        assert_eq!(chord_text(xml), "Bbm7(9)/F");
    }

    #[test]
    fn kind_text_aug_overrides_kind() {
        let xml = r#"<harmony><root><root-step>C</root-step></root><kind text="aug">major</kind></harmony>"#;
        assert_eq!(chord_text(xml), "Caug");
        let unknown = r#"<harmony><root><root-step>C</root-step></root><kind>other</kind></harmony>"#;
        assert_eq!(read(unknown).unwrap().unwrap().chord_kind(), None);
        assert_eq!(chord_text(unknown), "C");
    }

    #[test]
    fn numeral_and_missing_parts() {
        let numeral = r#"<harmony><numeral><numeral-root text="IV">4</numeral-root></numeral><kind>major</kind></harmony>"#;
        assert_eq!(chord_text(numeral), "IV");
        let no_root_text = r#"<harmony><numeral><numeral-root>4</numeral-root></numeral><kind>major</kind></harmony>"#;
        assert_eq!(chord_text(no_root_text), "4");
        let no_numeral_root = r#"<harmony><numeral/><kind>major</kind></harmony>"#;
        assert_eq!(chord_text(no_numeral_root), "N.C.");
        assert!(read(r#"<harmony><kind>major</kind></harmony>"#).unwrap().is_none());
        assert!(read(r#"<harmony><root/><kind>major</kind></harmony>"#).unwrap().is_none());
        assert!(read(r#"<harmony><root><root-step>C</root-step></root></harmony>"#).is_err());
        let partial_degree = r#"<harmony><root><root-step>C</root-step></root><kind>major</kind>
            <degree><degree-value>9</degree-value></degree></harmony>"#;
        assert!(read(partial_degree).unwrap().is_none());
    }

    #[test]
    fn invalid_root_step_prints_no_letter() {
        let xml = r#"<harmony><root><root-step>H</root-step><root-alter>1</root-alter></root><kind>minor</kind></harmony>"#;
        assert_eq!(chord_text(xml), "#m");
    }

    #[test]
    fn read_chord_symbol_pushes_into_sheet() {
        let mut sheet = MusicSheet::new();
        let xml = IXmlElement::parse_document(r#"<harmony><root><root-step>D</root-step></root><kind>none</kind></harmony>"#)
            .unwrap();
        let ix = ChordSymbolReader::read_chord_symbol(&mut sheet, &xml, None).unwrap().unwrap();
        assert_eq!(sheet.chord_symbol_container(ix).chord_kind(), Some(ChordSymbolEnum::None));
    }

    #[test]
    fn parse_int_is_lenient() {
        assert_eq!(js_parse_int(" -1abc"), -1.0);
        assert_eq!(js_parse_int("+2"), 2.0);
        assert_eq!(js_parse_int("1.5"), 1.0);
        assert!(js_parse_int("x1").is_nan());
        assert!(js_parse_int("-").is_nan());
        assert!(js_parse_int("\u{85}1").is_nan());
        assert!(js_parse_int("-0").is_sign_negative());
    }
}
