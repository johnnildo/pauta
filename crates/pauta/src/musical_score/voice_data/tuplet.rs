//! Port of `src/MusicalScore/VoiceData/Tuplet.ts` (OSMD 1.9.7).

use crate::common::data_objects::Fraction;
use crate::musical_score::ix::*;
use crate::musical_score::music_sheet::MusicSheet;
use crate::musical_score::voice_data::expressions::abstract_expression::PlacementEnum;

#[derive(Clone, Debug)]
pub struct Tuplet {
    pub tuplet_label_number: f64,
    pub placement_from_xml: bool,
    pub tuplet_label_number_placement: Option<PlacementEnum>,
    pub render_tuplet_number: bool,
    /// The notes per voice entry.
    pub notes: Vec<Vec<NoteIx>>,
    /// The `<type>` duration per voice entry; `None` where OSMD pushes undefined.
    pub fractions: Vec<Option<Fraction>>,
    pub ratioed: bool,
    pub bracket: bool,
    /// `bracket="yes"`/`"no"` given in the XML.
    pub bracketed_xml_value: Option<bool>,
    /// `show-number="none"` given in the XML.
    pub show_number_none_given_in_xml: bool,
}

impl Tuplet {
    pub fn new(tuplet_label_number: f64, bracket: bool) -> Tuplet {
        Tuplet {
            tuplet_label_number,
            placement_from_xml: false,
            tuplet_label_number_placement: None,
            render_tuplet_number: true,
            notes: Vec::new(),
            fractions: Vec::new(),
            ratioed: false,
            bracket,
            bracketed_xml_value: None,
            show_number_none_given_in_xml: false,
        }
    }

    /// Whether to draw a bracket (the arguments are EngravingRules settings).
    pub fn should_be_bracketed(
        &self,
        sheet: &MusicSheet,
        use_xml_value: bool,
        tuplets_bracketed: bool,
        triplets_bracketed: bool,
        is_tab_measure: bool,
        tab_tuplets_bracketed: bool,
    ) -> bool {
        if is_tab_measure {
            return tab_tuplets_bracketed;
        }
        if use_xml_value && let Some(v) = self.bracketed_xml_value {
            return v;
        }
        let Some(starting_beam) = sheet.note(self.notes[0][0]).beam else { return true };
        if self.notes.iter().any(|ns| sheet.note(ns[0]).beam != Some(starting_beam)) {
            return true;
        }
        self.bracket
            || (self.tuplet_label_number == 3.0 && triplets_bracketed)
            || (self.tuplet_label_number != 3.0 && tuplets_bracketed)
    }

    /// Index of the voice-entry group containing `note`, 0 if absent.
    pub fn get_note_index(&self, note: NoteIx) -> usize {
        (0..self.notes.len()).rev().find(|&i| self.notes[i].contains(&note)).unwrap_or(0)
    }
}
