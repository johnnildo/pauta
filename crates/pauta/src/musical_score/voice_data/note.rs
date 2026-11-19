//! Port of `src/MusicalScore/VoiceData/Note.ts` (OSMD 1.9.7).
//!
//! Plain getter/setter pairs are public fields named after OSMD's private field. Links are
//! arena indices into [`MusicSheet`]. `TabNote` (a subclass in OSMD) is the optional
//! [`Note::tab`] part; `Note.state` (a graphical `NoteState`) is left to the layout stream.

use crate::common::data_objects::{Fraction, NoteEnum, Pitch};
use crate::musical_score::ix::*;
use crate::musical_score::music_sheet::MusicSheet;
use crate::musical_score::voice_data::note_type::NoteType;
use crate::musical_score::voice_data::notehead::Notehead;
use crate::musical_score::voice_data::tab_note::TabNote;
use crate::musical_score::voice_data::voice_entry::StemDirectionType;

#[derive(Clone, Debug)]
pub struct Note {
    /// The transposed (!) half tone; 0 for rests without a display pitch.
    pub half_tone: f64,
    pub voice_entry: VoiceEntryIx,
    pub parent_staff_entry: Option<SourceStaffEntryIx>,
    pub length: Fraction,
    pub source_measure: SourceMeasureIx,
    /// The length given by `<type>`; differs from `length` for tuplets and tremolos.
    pub type_length: Option<Fraction>,
    pub note_type_xml: NoteType,
    pub dots_xml: Option<usize>,
    /// How many notes the tuplet of this note replaces.
    pub normal_notes: Option<f64>,
    is_rest_flag: bool,
    pub is_whole_measure_rest: bool,
    /// The untransposed source pitch; `None` for most rests.
    pub pitch: Option<Pitch>,
    pub transposed_pitch: Option<Pitch>,
    pub display_step_unpitched: Option<NoteEnum>,
    pub display_octave_unpitched: Option<i32>,
    pub beam: Option<BeamIx>,
    pub tuplet: Option<TupletIx>,
    pub tie: Option<TieIx>,
    pub glissando: Option<GlissandoIx>,
    pub slurs: Vec<SlurIx>,
    pub playback_instrument_id: Option<String>,
    pub notehead: Option<Notehead>,
    pub custom_notehead_vf_code: Option<String>,
    /// False for `print-object="no"`.
    pub print_object: bool,
    pub arpeggio: Option<ArpeggioIx>,
    pub is_cue_note: bool,
    pub is_grace_note: bool,
    pub stem_direction_xml: StemDirectionType,
    pub tremolo_info: Option<TremoloInfo>,
    pub stem_color_xml: Option<String>,
    pub notehead_color_xml: Option<String>,
    pub notehead_color: Option<String>,
    pub notehead_color_currently_rendered: Option<String>,
    pub fingering: Option<TechnicalInstructionIx>,
    pub string_instruction: Option<TechnicalInstructionIx>,
    pub note_to_graphical_note_object_id: Option<usize>,
    /// Set when this is a `TabNote`.
    pub tab: Option<TabNote>,
}

impl Note {
    pub fn new(
        voice_entry: VoiceEntryIx,
        parent_staff_entry: Option<SourceStaffEntryIx>,
        length: Fraction,
        pitch: Option<Pitch>,
        source_measure: SourceMeasureIx,
        is_rest: bool,
    ) -> Note {
        let half_tone = pitch.as_ref().map_or(0.0, Pitch::get_half_tone);
        Note {
            half_tone,
            voice_entry,
            parent_staff_entry,
            length,
            source_measure,
            type_length: None,
            note_type_xml: NoteType::Undefined,
            dots_xml: None,
            normal_notes: None,
            is_rest_flag: is_rest,
            is_whole_measure_rest: false,
            pitch,
            transposed_pitch: None,
            display_step_unpitched: None,
            display_octave_unpitched: None,
            beam: None,
            tuplet: None,
            tie: None,
            glissando: None,
            slurs: Vec::new(),
            playback_instrument_id: None,
            notehead: None,
            custom_notehead_vf_code: None,
            print_object: true,
            arpeggio: None,
            is_cue_note: false,
            is_grace_note: false,
            stem_direction_xml: StemDirectionType::Undefined,
            tremolo_info: None,
            stem_color_xml: None,
            notehead_color_xml: None,
            notehead_color: None,
            notehead_color_currently_rendered: None,
            fingering: None,
            string_instruction: None,
            note_to_graphical_note_object_id: None,
            tab: None,
        }
    }

    pub fn to_string_short(&self, octave_offset: i32) -> String {
        match &self.pitch {
            Some(p) if !self.is_rest() => p.to_string_short(octave_offset),
            _ => "rest".to_string(),
        }
    }

    pub fn note_as_string(&self) -> String {
        self.pitch.as_ref().expect("Note.NoteAsString on a note without pitch").to_string()
    }

    pub fn parent_staff(&self, sheet: &MusicSheet) -> Option<StaffIx> {
        sheet.source_staff_entry(self.parent_staff_entry?).parent_staff
    }

    pub fn tremolo_strokes(&self) -> Option<f64> {
        self.tremolo_info.and_then(|t| t.tremolo_strokes)
    }

    pub fn is_rest(&self) -> bool {
        self.is_rest_flag
    }

    /// Whole rest: length equals the measure's time signature.
    pub fn is_whole_rest(&self, sheet: &MusicSheet) -> bool {
        self.is_rest() && self.is_whole_measure_note(sheet)
    }

    pub fn is_whole_measure_note(&self, sheet: &MusicSheet) -> bool {
        let ts = sheet.source_measure(self.source_measure).active_time_signature;
        Some(self.length.real_value()) == ts.map(|t| t.real_value())
    }

    pub fn get_absolute_timestamp(&self, sheet: &MusicSheet) -> Fraction {
        Fraction::plus(
            sheet.voice_entry(self.voice_entry).timestamp,
            sheet.source_measure(self.source_measure).absolute_timestamp,
        )
    }

    /// `this` is the note's own index (OSMD compares `noteSlur.EndNote === this`).
    pub fn is_duplicate_slur(sheet: &MusicSheet, this: NoteIx, slur: SlurIx) -> bool {
        let slur = sheet.slur(slur);
        sheet.note(this).slurs.iter().any(|&s| {
            let note_slur = sheet.slur(s);
            note_slur.start_note.is_some()
                && note_slur.end_note.is_some()
                && slur.start_note.is_some()
                && slur.start_note == note_slur.start_note
                && note_slur.end_note == Some(this)
                && slur.placement_xml == note_slur.placement_xml
        })
    }

    pub fn has_tab_effects(&self) -> bool {
        self.tab.as_ref().is_some_and(TabNote::has_tab_effects)
    }
}

impl std::fmt::Display for Note {
    /// OSMD's `ToString()`.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.pitch {
            Some(p) => write!(f, "{p}, length: {}", self.length),
            None => write!(f, "rest note, length: {}", self.length),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Appearance {
    Normal,
    Grace,
    Cue,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TremoloInfo {
    pub tremolo_strokes: Option<f64>,
    /// Buzz roll (`type="unmeasured"`).
    pub tremolo_unmeasured: Option<bool>,
}
