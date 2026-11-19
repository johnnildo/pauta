//! Port of `src/MusicalScore/Instrument.ts` (OSMD 1.9.7). An instrument is a part; its
//! `InstrumentalGroup` base fields (name, parent) are fields here.

use crate::musical_score::instrumental_group::InstrumentalGroup;
use crate::musical_score::ix::*;
use crate::musical_score::label::Label;
use crate::musical_score::music_sheet::MusicSheet;
use crate::musical_score::sub_instrument::SubInstrument;
use crate::musical_score::voice_data::instructions::clef_instruction::MidiInstrument;

#[derive(Clone, Debug)]
pub struct Instrument {
    /// The `InstrumentalGroup` base.
    pub group: InstrumentalGroup,
    pub transpose: f64,
    pub highlight: bool,
    pub voices: Vec<VoiceIx>,
    pub staves: Vec<StaffIx>,
    pub name_label: Label,
    id_string: String,
    id: usize,
    pub has_lyrics: bool,
    pub has_chord_symbols: bool,
    pub playback_transpose: Option<f64>,
    pub lyric_verses_numbers: Vec<String>,
    pub sub_instruments: Vec<SubInstrument>,
    pub part_abbreviation: Option<String>,
}

impl Instrument {
    pub fn new(id: usize, id_string: impl Into<String>, parent: Option<InstrumentalGroupIx>) -> Instrument {
        let id_string = id_string.into();
        Instrument {
            group: InstrumentalGroup::new(String::new(), parent),
            transpose: 0.0,
            highlight: false,
            voices: Vec::new(),
            staves: Vec::new(),
            name_label: Label::from_text(id_string.clone()),
            id_string,
            id,
            has_lyrics: false,
            has_chord_symbols: false,
            playback_transpose: None,
            lyric_verses_numbers: Vec::new(),
            sub_instruments: Vec::new(),
            part_abbreviation: None,
        }
    }

    pub fn name(&self) -> &str {
        &self.name_label.text
    }

    pub fn set_name(&mut self, value: impl Into<String>) {
        self.name_label.text = value.into();
    }

    pub fn id_string(&self) -> &str {
        &self.id_string
    }

    pub fn id(&self) -> usize {
        self.id
    }

    pub fn midi_instrument_id(&self) -> Option<MidiInstrument> {
        self.sub_instruments[0].midi_instrument_id
    }

    pub fn set_midi_instrument_id(&mut self, value: Option<MidiInstrument>) {
        self.sub_instruments[0].midi_instrument_id = value;
    }

    pub fn volume(&self) -> f64 {
        self.sub_instruments[0].volume
    }

    pub fn set_volume(&mut self, value: f64) {
        for s in &mut self.sub_instruments {
            s.volume = value;
        }
    }

    pub fn get_sub_instrument(&self, sub_instrument_id_string: &str) -> Option<usize> {
        self.sub_instruments.iter().position(|s| s.id_string.as_deref() == Some(sub_instrument_id_string))
    }

    /// Visibility of the first voice; false without voices.
    pub fn visible(&self, sheet: &MusicSheet) -> bool {
        self.voices.first().is_some_and(|&v| sheet.voice(v).visible)
    }

    pub fn is_visible(&self, sheet: &MusicSheet) -> bool {
        self.visible(sheet) && self.staves.iter().any(|&s| sheet.staff(s).visible)
    }

    pub fn set_visible(sheet: &mut MusicSheet, this: InstrumentIx, value: bool) {
        for v in sheet.instrument(this).voices.clone() {
            sheet.voice_mut(v).visible = value;
        }
    }

    pub fn audible(&self, sheet: &MusicSheet) -> bool {
        self.voices.iter().any(|&v| sheet.voice(v).audible)
    }

    pub fn set_audible(sheet: &mut MusicSheet, this: InstrumentIx, value: bool) {
        for v in sheet.instrument(this).voices.clone() {
            sheet.voice_mut(v).audible = value;
        }
        for s in sheet.instrument(this).staves.clone() {
            sheet.staff_mut(s).audible = value;
        }
    }

    pub fn following(&self, sheet: &MusicSheet) -> bool {
        self.voices.iter().any(|&v| sheet.voice(v).following)
    }

    pub fn set_following(sheet: &mut MusicSheet, this: InstrumentIx, value: bool) {
        for v in sheet.instrument(this).voices.clone() {
            sheet.voice_mut(v).following = value;
        }
        for s in sheet.instrument(this).staves.clone() {
            sheet.staff_mut(s).following = value;
        }
    }

    pub fn set_voice_audible(sheet: &mut MusicSheet, this: InstrumentIx, voice_id: f64, audible: bool) {
        if let Some(v) = sheet.instrument(this).voices.iter().copied().find(|&v| sheet.voice(v).voice_id() == voice_id)
        {
            sheet.voice_mut(v).audible = audible;
        }
    }

    pub fn set_voice_following(sheet: &mut MusicSheet, this: InstrumentIx, voice_id: f64, following: bool) {
        if let Some(v) = sheet.instrument(this).voices.iter().copied().find(|&v| sheet.voice(v).voice_id() == voice_id)
        {
            sheet.voice_mut(v).following = following;
        }
    }

    /// `staff_id` is 1-based.
    pub fn set_staff_audible(sheet: &mut MusicSheet, this: InstrumentIx, staff_id: usize, audible: bool) {
        Self::set_staff_flag(sheet, this, staff_id, audible, |s| &mut s.audible, |v| &mut v.audible);
    }

    /// `staff_id` is 1-based.
    pub fn set_staff_follow(sheet: &mut MusicSheet, this: InstrumentIx, staff_id: usize, follow: bool) {
        Self::set_staff_flag(sheet, this, staff_id, follow, |s| &mut s.following, |v| &mut v.following);
    }

    /// Shared body of `SetStaffAudible`/`SetStaffFollow`: a voice is switched off only if
    /// no other enabled staff carries it.
    fn set_staff_flag(
        sheet: &mut MusicSheet,
        this: InstrumentIx,
        staff_id: usize,
        value: bool,
        staff_flag: fn(&mut crate::musical_score::voice_data::staff::Staff) -> &mut bool,
        voice_flag: fn(&mut crate::musical_score::voice_data::voice::Voice) -> &mut bool,
    ) {
        let staves = sheet.instrument(this).staves.clone();
        let staff = staves[staff_id - 1];
        *staff_flag(sheet.staff_mut(staff)) = value;
        for voice in sheet.staff(staff).voices.clone() {
            if value {
                *voice_flag(sheet.voice_mut(voice)) = true;
                continue;
            }
            let mut in_other_staves = false;
            for &st in &staves {
                let other_enabled = *staff_flag(&mut sheet.staff(st).clone());
                if sheet.staff(st).id() == staff_id || !other_enabled {
                    continue;
                }
                if sheet.staff(st).voices.contains(&voice) {
                    in_other_staves = true;
                }
            }
            if !in_other_staves {
                *voice_flag(sheet.voice_mut(voice)) = false;
            }
        }
    }

    pub fn are_all_voice_visible(&self, sheet: &MusicSheet) -> bool {
        self.voices.iter().all(|&v| sheet.voice(v).visible)
    }

    /// Creates the staves in the sheet's staff arena.
    pub fn create_staves(sheet: &mut MusicSheet, this: InstrumentIx, number_of_staves: usize) {
        for i in 0..number_of_staves {
            let staff = sheet.push_staff(crate::musical_score::voice_data::staff::Staff::new(this, i + 1));
            sheet.instrument_mut(this).staves.push(staff);
        }
    }
}

impl std::fmt::Display for Instrument {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} , id: {}, idstring: {}", self.name(), self.id, self.id_string)
    }
}
