//! Port of `src/MusicalScore/VoiceData/NoteType.ts` (OSMD 1.9.7).

use crate::common::data_objects::Fraction;
use crate::musical_score::exceptions::MusicSheetReadingException;

/// The `<type>` of a note.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NoteType {
    Undefined,
    _1024th,
    _512th,
    _256th,
    _128th,
    _64th,
    _32nd,
    _16th,
    Eigth,
    Quarter,
    Half,
    Whole,
    Breve,
    Long,
    Maxima,
}

pub struct NoteTypeHandler;

impl NoteTypeHandler {
    /// Note OSMD's spelling "eigth": an XML `eighth` maps to [`NoteType::Undefined`].
    pub const NOTE_TYPE_XML_VALUES: [&'static str; 15] = [
        "", "1024th", "512th", "256th", "128th", "64th", "32nd", "16th", "eigth", "quarter", "half", "whole", "breve",
        "long", "maxima",
    ];

    const ALL: [NoteType; 15] = [
        NoteType::Undefined,
        NoteType::_1024th,
        NoteType::_512th,
        NoteType::_256th,
        NoteType::_128th,
        NoteType::_64th,
        NoteType::_32nd,
        NoteType::_16th,
        NoteType::Eigth,
        NoteType::Quarter,
        NoteType::Half,
        NoteType::Whole,
        NoteType::Breve,
        NoteType::Long,
        NoteType::Maxima,
    ];

    pub fn note_type_to_string(note_type: NoteType) -> &'static str {
        Self::NOTE_TYPE_XML_VALUES[note_type as usize]
    }

    pub fn string_to_note_type(note_type: &str) -> NoteType {
        Self::NOTE_TYPE_XML_VALUES.iter().position(|&v| v == note_type).map_or(NoteType::Undefined, |i| Self::ALL[i])
    }

    pub fn get_note_duration_from_type(type_: &str) -> Result<Fraction, MusicSheetReadingException> {
        let (n, d) = match type_ {
            "1024th" => (1.0, 1024.0),
            "512th" => (1.0, 512.0),
            "256th" => (1.0, 256.0),
            "128th" => (1.0, 128.0),
            "64th" => (1.0, 64.0),
            "32th" | "32nd" => (1.0, 32.0),
            "16th" => (1.0, 16.0),
            "eighth" => (1.0, 8.0),
            "quarter" => (1.0, 4.0),
            "half" => (1.0, 2.0),
            "whole" => (1.0, 1.0),
            "breve" => (2.0, 1.0),
            "long" => (4.0, 1.0),
            "maxima" => (8.0, 1.0),
            _ => return Err(MusicSheetReadingException::new("Invalid note duration.")),
        };
        Ok(Fraction::of(n, d))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // From OSMD test/MusicalScore/VoiceData/NoteType_Test.ts
    #[test]
    fn parses_32nd() {
        assert_eq!(NoteTypeHandler::string_to_note_type("32nd"), NoteType::_32nd);
    }

    #[test]
    fn parses_all_xml_values() {
        for (i, value) in NoteTypeHandler::NOTE_TYPE_XML_VALUES.iter().enumerate() {
            assert_eq!(NoteTypeHandler::string_to_note_type(value) as usize, i);
        }
    }
}
