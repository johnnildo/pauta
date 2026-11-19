//! Port of `src/MusicalScore/VoiceData/Expressions/ContinuousExpressions/Slur.ts` (OSMD 1.9.7).

use crate::common::data_objects::Fraction;
use crate::musical_score::ix::*;
use crate::musical_score::music_sheet::MusicSheet;
use crate::musical_score::voice_data::expressions::abstract_expression::PlacementEnum;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Slur {
    pub start_note: Option<NoteIx>,
    pub end_note: Option<NoteIx>,
    /// How the slur is placed in the XML.
    pub placement_xml: Option<PlacementEnum>,
}

impl Slur {
    pub fn start_note_has_more_starting_slurs(sheet: &MusicSheet, this: SlurIx) -> bool {
        let Some(start) = sheet.slur(this).start_note else { return false };
        sheet.note(start).slurs.iter().any(|&s| s != this && sheet.slur(s).start_note == Some(start))
    }

    pub fn end_note_has_more_ending_slurs(sheet: &MusicSheet, this: SlurIx) -> bool {
        let Some(end) = sheet.slur(this).end_note else { return false };
        sheet.note(end).slurs.iter().any(|&s| s != this && sheet.slur(s).end_note == Some(end))
    }

    pub fn is_crossed(&self, sheet: &MusicSheet) -> bool {
        let staff = |n: Option<NoteIx>| sheet.note(n.expect("slur note")).parent_staff(sheet);
        staff(self.start_note) != staff(self.end_note)
    }

    /// Whether another slur on the start or end note is shorter. In the end-note loop OSMD
    /// tests `CompareTo(length)` for truthiness, i.e. any length but an equal one.
    pub fn is_slur_longer(sheet: &MusicSheet, this: SlurIx) -> bool {
        let slur = sheet.slur(this);
        let (Some(start), Some(end)) = (slur.start_note, slur.end_note) else { return false };
        let span = |s: &Slur| {
            Fraction::minus(
                sheet.note(s.end_note.unwrap()).get_absolute_timestamp(sheet),
                sheet.note(s.start_note.unwrap()).get_absolute_timestamp(sheet),
            )
        };
        let length = span(slur);
        let others =
            |n: NoteIx| {
                sheet.note(n).slurs.iter().copied().filter(move |&s| {
                    s != this && sheet.slur(s).end_note.is_some() && sheet.slur(s).start_note.is_some()
                })
            };
        if others(start).any(|s| span(sheet.slur(s)).compare_to(&length) == std::cmp::Ordering::Less) {
            return true;
        }
        others(end).any(|s| span(sheet.slur(s)).compare_to(&length) != std::cmp::Ordering::Equal)
    }
}
