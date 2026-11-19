//! Port of `src/MusicalScore/Graphical/AccidentalCalculator.ts` (OSMD 1.9.7).
//!
//! The two dictionaries (typescript-collections `Dictionary`, declared with `AccidentalEnum`
//! values but holding half-tone alterations) are only looked up and copied wholesale, so their
//! iteration order is not observable: `HashMap`s keyed by the pitch key
//! (`FundamentalNote + Octave * 12`).

use std::collections::HashMap;

use crate::common::data_objects::{AccidentalEnum, Pitch};
use crate::musical_score::graphical::graphical_music_sheet::GraphicalMusicSheet;
use crate::musical_score::graphical::ix::GraphicalNoteIx;
use crate::musical_score::graphical::vex_flow::vex_flow_graphical_symbol_factory;
use crate::musical_score::voice_data::instructions::key_instruction::KeyInstruction;

/// Computes the accidentals to draw for notes under the current key signature.
#[derive(Clone, Debug, Default)]
pub struct AccidentalCalculator {
    key_signature_note_alterations_dict: HashMap<i32, f64>,
    current_alterations_compared_to_key_instruction_list: Vec<i32>,
    current_in_measure_note_alterations_dict: HashMap<i32, f64>,
    active_key_instruction: Option<KeyInstruction>,
    /// Set by the calculator; undefined until then.
    pub transpose: Option<f64>,
}

impl AccidentalCalculator {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn active_key_instruction(&self) -> Option<&KeyInstruction> {
        self.active_key_instruction.as_ref()
    }

    /// `ActiveKeyInstruction = value`: reloads the key signature's alterations.
    pub fn set_active_key_instruction(&mut self, value: KeyInstruction) {
        self.active_key_instruction = Some(value);
        self.react_on_key_instruction_change();
    }

    /// Called after each measure: forgets the in-measure alterations and pre-loads the key
    /// signature's.
    pub fn do_calculations_at_end_of_measure(&mut self) {
        self.current_in_measure_note_alterations_dict.clear();
        self.current_alterations_compared_to_key_instruction_list.clear();
        for (&key, &value) in &self.key_signature_note_alterations_dict {
            self.current_in_measure_note_alterations_dict.insert(key, value);
        }
    }

    /// Decides whether `graphical_note` shows an accidental for `pitch` and adds it through the
    /// symbol factory.
    pub fn check_accidental(
        &mut self,
        g: &mut GraphicalMusicSheet,
        graphical_note: GraphicalNoteIx,
        pitch: Option<&Pitch>,
    ) {
        let Some(pitch) = pitch else {
            return;
        };
        let mut pitch = pitch.clone();
        let pitch_key = pitch.fundamental_note().value() + pitch.octave() * 12;

        let source_note = g[graphical_note].source_note;
        if let Some(tie) = g.sheet.note(source_note).tie
            && source_note != g.sheet.tie(tie).start_note()
        {
            // no accidental on a continued tie note
            return;
        }

        let list = &mut self.current_alterations_compared_to_key_instruction_list;
        let is_in_current_alterations_to_key_list = list.contains(&pitch_key);
        if let Some(&in_measure) = self.current_in_measure_note_alterations_dict.get(&pitch_key) {
            if is_in_current_alterations_to_key_list {
                let index = list.iter().position(|&k| k == pitch_key).expect("checked above");
                list.remove(index);
            }
            if in_measure != pitch.accidental_half_tones() {
                let key_signature_alteration = self.key_signature_note_alterations_dict.get(&pitch_key).copied();
                if let Some(ks) = key_signature_alteration
                    && ks != pitch.accidental_half_tones()
                {
                    self.current_alterations_compared_to_key_instruction_list.push(pitch_key);
                    self.current_in_measure_note_alterations_dict.insert(pitch_key, pitch.accidental_half_tones());
                } else if pitch.accidental() != AccidentalEnum::None {
                    // an explicit accidental matching the key signature (or none for this pitch):
                    // back to the key signature's state (#1564)
                    match key_signature_alteration {
                        Some(ks) => {
                            self.current_in_measure_note_alterations_dict.insert(pitch_key, ks);
                        }
                        None => {
                            self.current_in_measure_note_alterations_dict.remove(&pitch_key);
                        }
                    }
                } else {
                    // back to natural (#1564)
                    self.current_in_measure_note_alterations_dict.insert(pitch_key, pitch.accidental_half_tones());
                }

                // undefined (NaN) after a removal
                let in_measure_alteration_accidental =
                    self.current_in_measure_note_alterations_dict.get(&pitch_key).copied().unwrap_or(f64::NAN);
                if pitch.accidental() == AccidentalEnum::None {
                    // a quarter tone stays a quarter tone on later notes; otherwise draw a natural
                    let accidental = if in_measure_alteration_accidental.abs() == 0.5 {
                        AccidentalEnum::None
                    } else {
                        AccidentalEnum::Natural
                    };
                    pitch = Self::with_accidental(&pitch, accidental);
                }
                if Self::is_alter_ambiguous_accidental(pitch.accidental()) && pitch.accidental_xml().is_none() {
                    return;
                }
                vex_flow_graphical_symbol_factory::add_graphical_accidental(g, graphical_note, &pitch);
            } else if pitch.accidental_xml().is_some()
                && self.transpose == Some(0.0)
                && !is_in_current_alterations_to_key_list
            {
                // courtesy accidental (not when transposing)
                vex_flow_graphical_symbol_factory::add_graphical_accidental(g, graphical_note, &pitch);
            }
        } else if pitch.accidental() != AccidentalEnum::None {
            if !is_in_current_alterations_to_key_list {
                list.push(pitch_key);
            }
            self.current_in_measure_note_alterations_dict.insert(pitch_key, pitch.accidental_half_tones());
            if Self::is_alter_ambiguous_accidental(pitch.accidental()) && pitch.accidental_xml().is_none() {
                return;
            }
            vex_flow_graphical_symbol_factory::add_graphical_accidental(g, graphical_note, &pitch);
        } else if is_in_current_alterations_to_key_list {
            // a natural is needed to cancel the earlier alteration
            pitch = Self::with_accidental(&pitch, AccidentalEnum::Natural);
            let index = list.iter().position(|&k| k == pitch_key).expect("checked above");
            list.remove(index);
            vex_flow_graphical_symbol_factory::add_graphical_accidental(g, graphical_note, &pitch);
        }
    }

    /// `new Pitch(FundamentalNote, Octave, accidental, undefined, false, OctaveShiftApplied)`.
    fn with_accidental(pitch: &Pitch, accidental: AccidentalEnum) -> Pitch {
        Pitch::with_details(
            pitch.fundamental_note(),
            pitch.octave(),
            accidental,
            None,
            false,
            pitch.octave_shift_applied,
        )
    }

    fn is_alter_ambiguous_accidental(accidental: AccidentalEnum) -> bool {
        accidental == AccidentalEnum::SlashFlat || accidental == AccidentalEnum::QuarterToneFlat
    }

    fn react_on_key_instruction_change(&mut self) {
        let key_instruction = self.active_key_instruction.as_ref().expect("set by the caller");
        let note_enums = key_instruction.alterated_notes().to_vec();
        let key_accidental_type = if key_instruction.key() > 0 { AccidentalEnum::Sharp } else { AccidentalEnum::Flat };
        self.key_signature_note_alterations_dict.clear();
        self.current_alterations_compared_to_key_instruction_list.clear();
        for octave in -9..9 {
            for note in &note_enums {
                self.key_signature_note_alterations_dict
                    .insert(note.value() + octave * 12, Pitch::half_tones_from_accidental(key_accidental_type));
            }
        }
        self.do_calculations_at_end_of_measure();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::data_objects::{Fraction, NoteEnum};
    use crate::musical_score::graphical::graphical_music_sheet::test_support::empty_graphical_sheet;
    use crate::musical_score::graphical::graphical_note::GraphicalNote;
    use crate::musical_score::graphical::graphical_voice_entry::GraphicalVoiceEntry;
    use crate::musical_score::ix::{SourceMeasureIx, VoiceEntryIx};
    use crate::musical_score::voice_data::Note;
    use crate::musical_score::voice_data::expressions::OctaveEnum;
    use crate::musical_score::voice_data::instructions::clef_instruction::{ClefEnum, ClefInstruction};

    /// Runs `notes` through a calculator in `key` (fifths); a `None` entry ends the measure.
    /// Returns the drawn accidental of every note.
    fn drawn(key: i32, notes: &[Option<Pitch>]) -> Vec<AccidentalEnum> {
        let mut g = empty_graphical_sheet();
        let ve = GraphicalVoiceEntry::create(&mut g, VoiceEntryIx(0), None);
        let mut calc = AccidentalCalculator::new();
        calc.transpose = Some(0.0);
        calc.set_active_key_instruction(KeyInstruction::new(key, None));
        let mut result = Vec::new();
        for pitch in notes {
            let Some(pitch) = pitch else {
                calc.do_calculations_at_end_of_measure();
                continue;
            };
            let note = g.sheet.push_note(Note::new(
                VoiceEntryIx(0),
                None,
                Fraction::of(1.0, 4.0),
                Some(pitch.clone()),
                SourceMeasureIx(0),
                false,
            ));
            let gn = GraphicalNote::create(
                &mut g,
                note,
                ve,
                ClefInstruction::new(ClefEnum::G, 0.0, 2.0),
                OctaveEnum::None,
                None,
            );
            calc.check_accidental(&mut g, gn, Some(pitch));
            result.push(g[gn].drawn_accidental);
        }
        result
    }

    fn p(note: NoteEnum, accidental: AccidentalEnum) -> Option<Pitch> {
        Some(Pitch::new(note, 1, accidental))
    }

    fn p_xml(note: NoteEnum, accidental: AccidentalEnum) -> Option<Pitch> {
        Some(Pitch::with_details(note, 1, accidental, Some("x".into()), false, None))
    }

    #[test]
    fn g_major_measure() {
        use AccidentalEnum::*;
        let r = drawn(
            1,
            &[
                p(NoteEnum::F, Sharp),
                p(NoteEnum::F, None),
                p(NoteEnum::F, None),
                p(NoteEnum::F, Sharp),
                p(NoteEnum::C, Sharp),
                p(NoteEnum::C, Sharp),
                Option::None,
                p(NoteEnum::C, None),
                p(NoteEnum::F, Sharp),
            ],
        );
        assert_eq!(r, vec![None, Natural, None, Sharp, Sharp, None, None, None]);
    }

    #[test]
    fn natural_cancels_an_alteration_outside_the_key() {
        use AccidentalEnum::*;
        // C major: C#, then C cancels it with a natural; another C needs nothing
        let r = drawn(0, &[p(NoteEnum::C, Sharp), p(NoteEnum::C, None), p(NoteEnum::C, None)]);
        assert_eq!(r, vec![Sharp, Natural, None]);
        // flats in F major: B flat is in the key, E flat is not
        let r = drawn(-1, &[p(NoteEnum::B, Flat), p(NoteEnum::E, Flat), p(NoteEnum::B, None)]);
        assert_eq!(r, vec![None, Flat, Natural]);
    }

    #[test]
    fn courtesy_and_ambiguous_accidentals_need_xml() {
        use AccidentalEnum::*;
        // a courtesy sharp given in the XML is drawn (no transposition)
        assert_eq!(drawn(1, &[p_xml(NoteEnum::F, Sharp)]), vec![Sharp]);
        // quarter-tone flat only when the XML gives it
        assert_eq!(drawn(0, &[p(NoteEnum::E, QuarterToneFlat)]), vec![None]);
        assert_eq!(drawn(0, &[p_xml(NoteEnum::E, QuarterToneFlat)]), vec![QuarterToneFlat]);
        // octaves are separate keys
        let r = drawn(0, &[p(NoteEnum::C, Sharp), Some(Pitch::new(NoteEnum::C, 2, Sharp))]);
        assert_eq!(r, vec![Sharp, Sharp]);
    }
}
