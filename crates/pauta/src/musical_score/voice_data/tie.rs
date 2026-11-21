//! Port of `src/MusicalScore/VoiceData/Tie.ts` (OSMD 1.9.7).

use std::collections::BTreeMap;

use crate::common::data_objects::{Fraction, Pitch};
use crate::common::enums::TieTypes;
use crate::musical_score::ix::*;
use crate::musical_score::music_sheet::MusicSheet;
use crate::musical_score::voice_data::expressions::abstract_expression::PlacementEnum;

/// Connects notes of the same pitch that are played as one.
#[derive(Clone, Debug)]
pub struct Tie {
    pub notes: Vec<NoteIx>,
    type_: TieTypes,
    pub tie_number: i64,
    pub tie_direction: PlacementEnum,
    /// Tie direction from a note index onwards (overrides `tie_direction`).
    pub note_index_to_tie_direction: BTreeMap<usize, PlacementEnum>,
}

impl Tie {
    /// The constructor: creates the tie in the arena and adds `note` to it.
    pub fn create(sheet: &mut MusicSheet, note: NoteIx, type_: TieTypes) -> TieIx {
        let tie = sheet.push_tie(Tie {
            notes: Vec::new(),
            type_,
            tie_number: 1,
            tie_direction: PlacementEnum::NotYetDefined,
            note_index_to_tie_direction: BTreeMap::new(),
        });
        Self::add_note(sheet, tie, note);
        tie
    }

    pub fn get_tie_direction(&self, start_note: Option<NoteIx>) -> PlacementEnum {
        let Some(start_note) = start_note else { return self.tie_direction };
        match self.notes.iter().position(|&n| n == start_note) {
            // `if (directionAtIndex)`: Above is 0 in JS, so it falls back to TieDirection
            Some(i) => self
                .note_index_to_tie_direction
                .get(&i)
                .copied()
                .filter(|&d| d != PlacementEnum::Above)
                .unwrap_or(self.tie_direction),
            None => self.tie_direction,
        }
    }

    pub fn type_(&self) -> TieTypes {
        self.type_
    }

    pub fn start_note(&self) -> NoteIx {
        self.notes[0]
    }

    pub fn duration(&self, sheet: &MusicSheet) -> Fraction {
        let mut duration = Fraction::default();
        for &n in &self.notes {
            duration.add(&sheet.note(n).length);
        }
        duration
    }

    pub fn pitch<'a>(&self, sheet: &'a MusicSheet) -> Option<&'a Pitch> {
        sheet.note(self.start_note()).pitch.as_ref()
    }

    pub fn add_note(sheet: &mut MusicSheet, this: TieIx, note: NoteIx) {
        sheet.tie_mut(this).notes.push(note);
        sheet.note_mut(note).tie = Some(this);
    }
}
