//! Port of `src/MusicalScore/ScoreIO/MusicSymbolModules/SlurReader.ts` (OSMD 1.9.7).

use std::collections::BTreeMap;

use crate::common::file_io::IXmlElement;
use crate::common::js::js_parse_int;
use crate::musical_score::ix::*;
use crate::musical_score::music_sheet::MusicSheet;
use crate::musical_score::voice_data::Glissando;
use crate::musical_score::voice_data::expressions::{PlacementEnum, Slur};
use crate::musical_score::voice_data::note::Note;

/// One per instrument; slurs open across voices.
#[derive(Clone, Debug, Default)]
pub struct SlurReader {
    /// By slur number. Keys from `parseInt` can be NaN, which a JS object stores as "NaN".
    open_slur_dict: BTreeMap<SlurKey, SlurIx>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum SlurKey {
    Number(i64),
    NaN,
}

impl SlurKey {
    fn of(n: f64) -> SlurKey {
        if n.is_nan() { SlurKey::NaN } else { SlurKey::Number(n as i64) }
    }
}

impl SlurReader {
    pub fn new() -> Self {
        SlurReader::default()
    }

    /// Errors inside are caught and reported as a measure error, as in OSMD.
    pub fn add_slur(&mut self, sheet: &mut MusicSheet, slur_nodes: &[IXmlElement], current_note: NoteIx) {
        if self.try_add_slur(sheet, slur_nodes, current_note).is_err() {
            sheet.sheet_errors().push_measure_error("Error while reading slur.");
        }
    }

    fn try_add_slur(
        &mut self,
        sheet: &mut MusicSheet,
        slur_nodes: &[IXmlElement],
        current_note: NoteIx,
    ) -> Result<(), ()> {
        for slur_node in slur_nodes {
            if slur_node.attributes().is_empty() {
                continue;
            }
            // `slurNode.attribute("type").value` throws when the attribute is missing
            let type_ = slur_node.attribute("type").ok_or(())?;
            let mut slur_number = 1.0;
            if let Some(n) = slur_node.attribute("number") {
                slur_number = js_parse_int(n);
            }
            let mut placement = PlacementEnum::NotYetDefined;
            match slur_node.attribute("placement") {
                Some("above") => placement = PlacementEnum::Above,
                Some("below") => placement = PlacementEnum::Below,
                _ => {}
            }
            // the alternative Sibelius uses
            match slur_node.attribute("orientation") {
                Some("over") => placement = PlacementEnum::Above,
                Some("under") => placement = PlacementEnum::Below,
                _ => {}
            }
            let key = SlurKey::of(slur_number);
            if type_ == "start" {
                let slur = match self.open_slur_dict.get(&key) {
                    Some(&s) => s,
                    None => {
                        let s = sheet.push_slur(Slur::default());
                        self.open_slur_dict.insert(key, s);
                        s
                    }
                };
                let s = sheet.slur_mut(slur);
                s.start_note = Some(current_note);
                s.placement_xml = Some(placement);
            } else if type_ == "stop" {
                let Some(&slur) = self.open_slur_dict.get(&key) else { continue };
                if slur_node.name == "slide" || slur_node.name == "glissando" {
                    let start_note = sheet.slur(slur).start_note.ok_or(())?;
                    let glissando = Glissando::create(sheet, start_note);
                    Glissando::add_note(sheet, glissando, current_note);
                    sheet.glissando_mut(glissando).end_note = Some(current_note);
                    sheet.note_mut(current_note).glissando = Some(glissando);
                } else {
                    sheet.slur_mut(slur).end_note = Some(current_note);
                    if !Note::is_duplicate_slur(sheet, current_note, slur) {
                        sheet.note_mut(current_note).slurs.push(slur);
                        let start = sheet.slur(slur).start_note.ok_or(())?;
                        sheet.note_mut(start).slurs.push(slur);
                    }
                }
                self.open_slur_dict.remove(&key);
            }
        }
        Ok(())
    }
}
