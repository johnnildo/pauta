//! Port of `src/MusicalScore/VoiceData/Notehead.ts` (OSMD 1.9.7). The back link to the
//! note is not kept; the constructor takes the note's length, which is all it reads.

use crate::common::data_objects::Fraction;

#[derive(Clone, Debug, PartialEq)]
pub struct Notehead {
    shape: NoteHeadShape,
    filled: bool,
}

impl Notehead {
    /// `new Notehead(sourceNote, shapeTypeXml, filledXml)`; `source_note_length` is
    /// `sourceNote.Length` (`None` for an undefined source note).
    pub fn new(source_note_length: Option<Fraction>, shape_type_xml: &str, filled_xml: Option<bool>) -> Notehead {
        let mut n = Notehead { shape: NoteHeadShape::Normal, filled: true };
        n.set_shape_from_xml(source_note_length, shape_type_xml, filled_xml);
        n
    }

    pub fn set_shape_from_xml(
        &mut self,
        source_note_length: Option<Fraction>,
        shape_type_xml: &str,
        filled_xml_attribute: Option<bool>,
    ) {
        self.shape = Self::shape_type_xml_to_shape(shape_type_xml);
        self.filled = match (filled_xml_attribute, source_note_length) {
            (Some(f), _) => f,
            (None, None) => true,
            (None, Some(length)) => length.denominator() > 2.0,
        };
    }

    pub fn shape(&self) -> NoteHeadShape {
        self.shape
    }

    pub fn filled(&self) -> bool {
        self.filled
    }

    pub fn shape_type_xml_to_shape(shape_type_xml: &str) -> NoteHeadShape {
        match shape_type_xml.to_lowercase().as_str() {
            "normal" => NoteHeadShape::Normal,
            "none" => NoteHeadShape::None,
            "x" => NoteHeadShape::X,
            "slash" => NoteHeadShape::Slash,
            "diamond" => NoteHeadShape::Diamond,
            // MuseScore draws "la" as a square
            "square" | "la" => NoteHeadShape::Square,
            "do" | "triangle" => NoteHeadShape::Triangle,
            "inverted triangle" => NoteHeadShape::TriangleInverted,
            "rectangle" => NoteHeadShape::Rectangle,
            "circle-x" => NoteHeadShape::Circlex,
            _ => NoteHeadShape::Normal,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NoteHeadShape {
    Circlex,
    Diamond,
    Normal,
    None,
    Rectangle,
    Slash,
    Square,
    Triangle,
    TriangleInverted,
    X,
}

#[cfg(test)]
mod tests {
    use super::*;

    // From OSMD test/MusicalScore/VoiceData/Notehead_Test.ts
    #[test]
    fn shape_type_xml_to_shape() {
        let cases = [
            ("none", NoteHeadShape::None),
            ("normal", NoteHeadShape::Normal),
            ("x", NoteHeadShape::X),
            ("diamond", NoteHeadShape::Diamond),
            ("slash", NoteHeadShape::Slash),
            ("triangle", NoteHeadShape::Triangle),
            ("inverted triangle", NoteHeadShape::TriangleInverted),
            ("square", NoteHeadShape::Square),
            ("rectangle", NoteHeadShape::Rectangle),
            ("circle-x", NoteHeadShape::Circlex),
            // case-insensitive
            ("NONE", NoteHeadShape::None),
            ("NoNe", NoteHeadShape::None),
            ("NORMAL", NoteHeadShape::Normal),
            // unknown shapes default to normal
            ("unknown", NoteHeadShape::Normal),
            ("invalid", NoteHeadShape::Normal),
        ];
        for (xml, shape) in cases {
            assert_eq!(Notehead::shape_type_xml_to_shape(xml), shape, "{xml}");
        }
    }
}
