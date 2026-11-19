//! Port of `src/MusicalScore/VoiceData/Glissando.ts` (OSMD 1.9.7).

use crate::common::data_objects::Fraction;
use crate::musical_score::graphical::bounding_box::ColDirEnum;
use crate::musical_score::ix::*;
use crate::musical_score::music_sheet::MusicSheet;

#[derive(Clone, Debug)]
pub struct Glissando {
    pub notes: Vec<NoteIx>,
    pub start_note: NoteIx,
    pub end_note: Option<NoteIx>,
    pub xml_number: f64,
    pub direction: ColDirEnum,
}

impl Glissando {
    /// The constructor: creates the glissando in the arena starting at `note`.
    pub fn create(sheet: &mut MusicSheet, note: NoteIx) -> GlissandoIx {
        let g = sheet.push_glissando(Glissando {
            notes: Vec::new(),
            start_note: note,
            end_note: None,
            xml_number: 1.0,
            direction: ColDirEnum::NotYetDefined,
        });
        Self::add_note(sheet, g, note);
        sheet.glissando_mut(g).direction = ColDirEnum::NotYetDefined;
        g
    }

    pub fn duration(&self, sheet: &MusicSheet) -> Fraction {
        let mut duration = Fraction::default();
        for &n in &self.notes {
            duration.add(&sheet.note(n).length);
        }
        duration
    }

    pub fn add_note(sheet: &mut MusicSheet, this: GlissandoIx, note: NoteIx) {
        sheet.glissando_mut(this).notes.push(note);
        sheet.note_mut(note).glissando = Some(this);
        let notes = sheet.glissando(this).notes.clone();
        if notes.len() == 2 {
            let half_tone = |n: NoteIx| sheet.note(n).pitch.as_ref().expect("glissando note pitch").get_half_tone();
            let up = half_tone(notes[0]) < half_tone(notes[1]);
            sheet.glissando_mut(this).direction = if up { ColDirEnum::Up } else { ColDirEnum::Down };
        }
    }
}
