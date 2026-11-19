//! Port of `src/MusicalScore/Graphical/VexFlow/VexflowStafflineNoteCalculator.ts` (OSMD 1.9.7).
//!
//! Percussion staves with few distinct pitches are drawn on one line (or spread over a few):
//! `trackNote` collects the pitches per staff while the measures are created, `positionNote`
//! maps each note to its display pitch. OSMD's static instance is
//! `GraphicalMusicSheet::staffline_note_calculator`; the rules come from the graphical sheet.

use std::collections::HashMap;

use crate::common::data_objects::{NoteEnum, Pitch};
use crate::musical_score::graphical::graphical_music_sheet::GraphicalMusicSheet;
use crate::musical_score::graphical::graphical_note::GraphicalNote;
use crate::musical_score::graphical::ix::GraphicalNoteIx;
use crate::musical_score::voice_data::instructions::clef_instruction::ClefEnum;
use crate::musical_score::voice_data::voice_entry::StemDirectionType;

#[derive(Clone, Debug, Default)]
pub struct VexflowStafflineNoteCalculator {
    /// `staffPitchListMapping`: the distinct pitches per staff index, ascending (iteration order
    /// is never observed).
    staff_pitch_list_mapping: HashMap<usize, Vec<Pitch>>,
}

/// These render on the single line by default.
const BASE_LINE_NOTE: NoteEnum = NoteEnum::B;
const BASE_LINE_OCTAVE: i32 = 1;

impl VexflowStafflineNoteCalculator {
    fn staff_index(g: &GraphicalMusicSheet, graphical_note: GraphicalNoteIx) -> usize {
        let gse = g[g[graphical_note].parent_voice_entry].parent_staff_entry.expect("note without staff entry");
        let sse = g[gse].source_staff_entry.expect("staff entry without sourceStaffEntry");
        let staff = g.sheet.source_staff_entry(sse).parent_staff.expect("staff entry without ParentStaff");
        g.sheet.staff(staff).id_in_music_sheet.expect("staff without idInMusicSheet")
    }

    /// Records the pitch of a percussion note.
    pub fn track_note(g: &mut GraphicalMusicSheet, graphical_note: GraphicalNoteIx) {
        let rules = &g.sheet.rules;
        let source = g.sheet.note(g[graphical_note].source_note);
        if g[graphical_note].clef.clef_type() != ClefEnum::Percussion
            || source.is_rest()
            || rules.percussion_one_line_cutoff == 0.0
            || rules.percussion_force_voices_one_line_cutoff == -1.0
        {
            return;
        }
        let pitch = source.pitch.clone().expect("percussion note without pitch");
        let staff_index = Self::staff_index(g, graphical_note);
        let list = g.staffline_note_calculator.staff_pitch_list_mapping.entry(staff_index).or_default();
        Self::find_or_insert(list, pitch);
    }

    fn pitch_index_of(array: &[Pitch], pitch: &Pitch) -> Option<usize> {
        array.iter().position(|p2| pitch.operator_equals(p2))
    }

    fn find_or_insert(array: &mut Vec<Pitch>, pitch: Pitch) -> usize {
        for i in 0..array.len() {
            if pitch.operator_equals(&array[i]) {
                return i;
            }
            if pitch.operator_fundamental_less_than(&array[i]) {
                array.insert(i, pitch);
                return i;
            }
        }
        array.push(pitch);
        array.len() - 1
    }

    /// Moves a percussion note to its display line (through `setAccidental`) and, for single
    /// notes, sets the wanted stem direction. Returns the note (OSMD returns the same object).
    pub fn position_note(g: &mut GraphicalMusicSheet, graphical_note: GraphicalNoteIx) -> GraphicalNoteIx {
        let staff_index = Self::staff_index(g, graphical_note);
        let source = g.sheet.note(g[graphical_note].source_note).clone();
        let Some(current_pitch_list) = g.staffline_note_calculator.staff_pitch_list_mapping.get(&staff_index).cloned()
        else {
            return graphical_note;
        };
        if source.is_rest() {
            return graphical_note;
        }
        let rules = g.sheet.rules.clone();
        let position_by_xml = rules.percussion_use_xml_display_step && source.display_step_unpitched.is_some();
        if current_pitch_list.len() as f64 > rules.percussion_one_line_cutoff
            && !position_by_xml
            && !rules.percussion_use_cajon2_note_system
        {
            return graphical_note;
        }
        let note_pitch = source.pitch.clone().expect("percussion note without pitch");
        let mut display_note = BASE_LINE_NOTE;
        let mut display_octave = BASE_LINE_OCTAVE;
        if rules.percussion_use_cajon2_note_system {
            if note_pitch.fundamental_note() == NoteEnum::C {
                display_note = NoteEnum::G;
                display_octave = 1;
            }
        } else if let (true, Some(step)) = (rules.percussion_use_xml_display_step, source.display_step_unpitched) {
            display_note = step;
            // `displayOctaveUnpitched + offset`: undefined + n is NaN, which `new Pitch` keeps
            let octave = source.display_octave_unpitched.map_or(f64::NAN, f64::from)
                + rules.percussion_one_line_xml_display_step_octave_offset;
            display_octave = octave as i32;
        }
        if current_pitch_list.len() as f64 <= rules.percussion_force_voices_one_line_cutoff {
            GraphicalNote::set_accidental(
                g,
                graphical_note,
                &Pitch::new(display_note, display_octave, note_pitch.accidental()),
            );
        } else if let Some(pitch_index) = Self::pitch_index_of(&current_pitch_list, &note_pitch) {
            let half = (current_pitch_list.len() as f64 / 2.0).ceil() as usize;
            if !rules.percussion_use_xml_display_step {
                if pitch_index >= half {
                    display_octave = 2;
                    match (pitch_index - half) % 5 {
                        1 => display_note = NoteEnum::E,
                        2 => display_note = NoteEnum::G,
                        3 => display_note = NoteEnum::B,
                        4 => {
                            display_note = NoteEnum::D;
                            display_octave = 3;
                        }
                        _ => display_note = NoteEnum::C,
                    }
                } else {
                    match pitch_index % 5 {
                        1 => display_note = NoteEnum::F,
                        2 => display_note = NoteEnum::D,
                        3 => {
                            display_note = NoteEnum::B;
                            display_octave = 0;
                        }
                        4 => {
                            display_note = NoteEnum::G;
                            display_octave = 0;
                        }
                        _ => display_note = NoteEnum::A,
                    }
                }
            }
            let mapped_pitch = Pitch::new(display_note, display_octave, note_pitch.accidental());
            GraphicalNote::set_accidental(g, graphical_note, &mapped_pitch);
            let parent_voice_entry = g[g[graphical_note].parent_voice_entry].parent_voice_entry;
            if !rules.set_wanted_stem_direction_by_xml && g.sheet.voice_entry(parent_voice_entry).notes.len() < 2 {
                let up = mapped_pitch.octave() > BASE_LINE_OCTAVE
                    || (mapped_pitch.fundamental_note() == BASE_LINE_NOTE && mapped_pitch.octave() == BASE_LINE_OCTAVE);
                g.sheet.voice_entry_mut(parent_voice_entry).wanted_stem_direction =
                    if up { StemDirectionType::Up } else { StemDirectionType::Down };
            }
        }
        graphical_note
    }

    /// The number of distinct positions on a staff.
    pub fn get_staffline_unique_position_count(&self, staff_index: usize) -> usize {
        self.staff_pitch_list_mapping.get(&staff_index).map_or(0, Vec::len)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::data_objects::AccidentalEnum;

    #[test]
    fn find_or_insert_keeps_pitches_sorted_and_unique() {
        let p = |n, o| Pitch::new(n, o, AccidentalEnum::None);
        let mut list = Vec::new();
        assert_eq!(VexflowStafflineNoteCalculator::find_or_insert(&mut list, p(NoteEnum::E, 1)), 0);
        assert_eq!(VexflowStafflineNoteCalculator::find_or_insert(&mut list, p(NoteEnum::C, 1)), 0);
        assert_eq!(VexflowStafflineNoteCalculator::find_or_insert(&mut list, p(NoteEnum::E, 1)), 1);
        assert_eq!(VexflowStafflineNoteCalculator::find_or_insert(&mut list, p(NoteEnum::G, 2)), 2);
        assert_eq!(list.len(), 3);
        assert_eq!(VexflowStafflineNoteCalculator::pitch_index_of(&list, &p(NoteEnum::G, 2)), Some(2));
        assert_eq!(VexflowStafflineNoteCalculator::pitch_index_of(&list, &p(NoteEnum::A, 2)), None);
    }
}
