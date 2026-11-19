//! Port of `src/MusicalScore/VoiceData/Expressions/MoodExpression.ts` (OSMD 1.9.7).

use crate::common::enums::FontStyles;
use crate::musical_score::voice_data::expressions::abstract_expression::{AbstractExpression, PlacementEnum};

#[derive(Clone, Debug, PartialEq)]
pub struct MoodExpression {
    pub base: AbstractExpression,
    /// `Mood`; undefined when the label matches no mood.
    pub mood_type: Option<MoodEnum>,
    pub label: String,
    pub staff_number: f64,
    pub font_style: Option<FontStyles>,
}

impl MoodExpression {
    const LIST_MOOD_AFFETTUOSO: &[&str] = &["affettuoso"];
    const LIST_MOOD_AGITATO: &[&str] = &["agitato"];
    const LIST_MOOD_APPASSIONATO: &[&str] = &["appassionato"];
    const LIST_MOOD_ANIMATO: &[&str] = &["animato", "lively"];
    const LIST_MOOD_BRILLANTE: &[&str] = &["brillante"];
    const LIST_MOOD_CANTABILE: &[&str] = &["cantabile"];
    const LIST_MOOD_DOLCE: &[&str] = &["dolce"];
    const LIST_MOOD_ENERGICO: &[&str] = &["energico"];
    const LIST_MOOD_EROICO: &[&str] = &["eroico"];
    const LIST_MOOD_ESPRESSIVO: &[&str] = &["espressivo"];
    const LIST_MOOD_FURIOSO: &[&str] = &["furioso"];
    const LIST_MOOD_GIOCOSO: &[&str] = &["giocoso"];
    const LIST_MOOD_GIOIOSO: &[&str] = &["gioioso"];
    const LIST_MOOD_LACRIMOSO: &[&str] = &["lacrimoso"];
    const LIST_MOOD_GRANDIOSO: &[&str] = &["grandioso"];
    const LIST_MOOD_GRAZIOSO: &[&str] = &["grazioso"];
    const LIST_MOOD_LEGGIERO: &[&str] = &["leggiero"];
    const LIST_MOOD_MAESTOSO: &[&str] = &["maestoso"];
    const LIST_MOOD_MALINCONICO: &[&str] = &["malinconico"];
    const LIST_MOOD_MARCATO: &[&str] = &["marcato"];
    const LIST_MOOD_MARZIALE: &[&str] = &["marziale"];
    const LIST_MOOD_MESTO: &[&str] = &["mesto"];
    const LIST_MOOD_MORENDO: &[&str] = &["morendo"];
    const LIST_MOOD_NOBILMENTE: &[&str] = &["nobilmente"];
    const LIST_MOOD_PATETICO: &[&str] = &["patetico"];
    const LIST_MOOD_PESANTE: &[&str] = &["pesante"];
    const LIST_MOOD_SAUTILLE: &[&str] = &["sautille"];
    const LIST_MOOD_SALTANDO: &[&str] = &["saltando"];
    const LIST_MOOD_SCHERZANDO: &[&str] = &["scherzando"];
    const LIST_MOOD_SOSTENUTO: &[&str] = &["sostenuto"];
    const LIST_MOOD_SPICCATO: &[&str] = &["spiccato"];
    const LIST_MOOD_TENEREZZA: &[&str] = &["tenerezza"];
    const LIST_MOOD_TRANQUILLAMENTE: &[&str] = &["tranquillamente"];
    const LIST_MOOD_TRIONFANTE: &[&str] = &["trionfante"];

    /// The `setMoodType` / `isInputStringMood` chains, in their order.
    const MOOD_LISTS: [(&[&str], MoodEnum); 34] = [
        (Self::LIST_MOOD_AFFETTUOSO, MoodEnum::Affettuoso),
        (Self::LIST_MOOD_AGITATO, MoodEnum::Agitato),
        (Self::LIST_MOOD_ANIMATO, MoodEnum::Animato),
        (Self::LIST_MOOD_APPASSIONATO, MoodEnum::Appassionato),
        (Self::LIST_MOOD_BRILLANTE, MoodEnum::Brillante),
        (Self::LIST_MOOD_CANTABILE, MoodEnum::Cantabile),
        (Self::LIST_MOOD_DOLCE, MoodEnum::Dolce),
        (Self::LIST_MOOD_ENERGICO, MoodEnum::Energico),
        (Self::LIST_MOOD_EROICO, MoodEnum::Eroico),
        (Self::LIST_MOOD_ESPRESSIVO, MoodEnum::Espressivo),
        (Self::LIST_MOOD_FURIOSO, MoodEnum::Furioso),
        (Self::LIST_MOOD_GIOCOSO, MoodEnum::Giocoso),
        (Self::LIST_MOOD_GIOIOSO, MoodEnum::Gioioso),
        (Self::LIST_MOOD_GRANDIOSO, MoodEnum::Grandioso),
        (Self::LIST_MOOD_GRAZIOSO, MoodEnum::Grazioso),
        (Self::LIST_MOOD_LACRIMOSO, MoodEnum::Lacrimoso),
        (Self::LIST_MOOD_LEGGIERO, MoodEnum::Leggiero),
        (Self::LIST_MOOD_MAESTOSO, MoodEnum::Maestoso),
        (Self::LIST_MOOD_MALINCONICO, MoodEnum::Malinconico),
        (Self::LIST_MOOD_MARCATO, MoodEnum::Marcato),
        (Self::LIST_MOOD_MARZIALE, MoodEnum::Marziale),
        (Self::LIST_MOOD_MESTO, MoodEnum::Mesto),
        (Self::LIST_MOOD_MORENDO, MoodEnum::Morendo),
        (Self::LIST_MOOD_NOBILMENTE, MoodEnum::Nobilmente),
        (Self::LIST_MOOD_PATETICO, MoodEnum::Patetico),
        (Self::LIST_MOOD_PESANTE, MoodEnum::Pesante),
        (Self::LIST_MOOD_SALTANDO, MoodEnum::Saltando),
        (Self::LIST_MOOD_SAUTILLE, MoodEnum::Sautille),
        (Self::LIST_MOOD_SCHERZANDO, MoodEnum::Scherzando),
        (Self::LIST_MOOD_SOSTENUTO, MoodEnum::Sostenuto),
        (Self::LIST_MOOD_SPICCATO, MoodEnum::Spiccato),
        (Self::LIST_MOOD_TENEREZZA, MoodEnum::Tenerezza),
        (Self::LIST_MOOD_TRANQUILLAMENTE, MoodEnum::Tranquillamente),
        (Self::LIST_MOOD_TRIONFANTE, MoodEnum::Trionfante),
    ];

    pub fn new(label: String, placement: PlacementEnum, staff_number: f64) -> Self {
        let mut expression = MoodExpression {
            base: AbstractExpression::new(placement),
            mood_type: None,
            label,
            staff_number,
            font_style: None,
        };
        expression.set_mood_type();
        expression
    }

    pub fn is_input_string_mood(input_string: &str) -> bool {
        if input_string.is_empty() {
            return false;
        }
        Self::MOOD_LISTS.iter().any(|(list, _)| AbstractExpression::is_string_in_string_list(list, input_string))
    }

    pub fn placement(&self) -> PlacementEnum {
        self.base.placement
    }

    pub fn set_placement(&mut self, value: PlacementEnum) {
        self.base.placement = value;
    }

    fn set_mood_type(&mut self) {
        if let Some((_, mood)) =
            Self::MOOD_LISTS.iter().find(|(list, _)| AbstractExpression::is_string_in_string_list(list, &self.label))
        {
            self.mood_type = Some(*mood);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MoodEnum {
    Affettuoso = 0,
    Agitato = 1,
    Appassionato = 2,
    Animato = 3,
    Brillante = 4,
    Cantabile = 5,
    Dolce = 6,
    Energico = 7,
    Eroico = 8,
    Espressivo = 9,
    Furioso = 10,
    Giocoso = 11,
    Gioioso = 12,
    Lacrimoso = 13,
    Grandioso = 14,
    Grazioso = 15,
    Leggiero = 16,
    Maestoso = 17,
    Malinconico = 18,
    Marcato = 19,
    Marziale = 20,
    Mesto = 21,
    Morendo = 22,
    Nobilmente = 23,
    Patetico = 24,
    Pesante = 25,
    Sautille = 26,
    Saltando = 27,
    Scherzando = 28,
    Sostenuto = 29,
    Spiccato = 30,
    Tenerezza = 31,
    Tranquillamente = 32,
    Trionfante = 33,
    Vivace = 34,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moods_match_whole_label() {
        assert!(MoodExpression::is_input_string_mood("Dolce"));
        assert!(!MoodExpression::is_input_string_mood("dolce e cantabile"));
        assert!(!MoodExpression::is_input_string_mood("vivace"));
        assert_eq!(MoodExpression::new("Lively".into(), PlacementEnum::Above, 1.0).mood_type, Some(MoodEnum::Animato));
        assert_eq!(MoodExpression::new("x".into(), PlacementEnum::Above, 1.0).mood_type, None);
    }
}
