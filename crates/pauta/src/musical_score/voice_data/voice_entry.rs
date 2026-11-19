//! Port of `src/MusicalScore/VoiceData/VoiceEntry.ts` (OSMD 1.9.7).

use indexmap::IndexMap;

use crate::common::data_objects::{AccidentalEnum, Fraction, Pitch};
use crate::musical_score::ix::*;
use crate::musical_score::music_sheet::MusicSheet;
use crate::musical_score::voice_data::articulation::Articulation;
use crate::musical_score::voice_data::instructions::key_instruction::KeyInstruction;
use crate::musical_score::voice_data::note::Note;
use crate::musical_score::voice_data::ornament_container::{OrnamentContainer, OrnamentEnum};

/// The notes of one voice at one timestamp.
#[derive(Clone, Debug)]
pub struct VoiceEntry {
    pub parent_voice: VoiceIx,
    pub parent_source_staff_entry: Option<SourceStaffEntryIx>,
    /// Relative to the source measure.
    pub timestamp: Fraction,
    pub notes: Vec<NoteIx>,
    /// The entry has (only) grace notes.
    pub is_grace: bool,
    /// The grace notes come after a main note (at the end of a measure).
    pub grace_after_main_note: bool,
    /// Acciaccatura (slashed, played before the beat).
    pub grace_note_slash: bool,
    pub grace_slur: bool,
    pub articulations: Vec<Articulation>,
    pub technical_instructions: Vec<TechnicalInstructionIx>,
    /// Keyed by verse number, in insertion order (typescript-collections `Dictionary`).
    pub lyrics_entries: IndexMap<String, LyricsEntryIx>,
    pub arpeggio: Option<ArpeggioIx>,
    pub ornament_container: Option<OrnamentContainer>,
    /// Stem direction handed to VexFlow when a staff has more than one voice.
    pub wanted_stem_direction: StemDirectionType,
    pub stem_direction_xml: StemDirectionType,
    pub stem_direction: StemDirectionType,
    pub stem_color_xml: Option<String>,
    pub stem_color: Option<String>,
}

impl VoiceEntry {
    /// The constructor: adds the entry to the arena and to `parent_source_staff_entry`.
    pub fn create(
        sheet: &mut MusicSheet,
        timestamp: Fraction,
        parent_voice: VoiceIx,
        parent_source_staff_entry: Option<SourceStaffEntryIx>,
        is_grace: bool,
        grace_note_slash: bool,
        grace_slur: bool,
    ) -> VoiceEntryIx {
        let ve = VoiceEntry {
            parent_voice,
            parent_source_staff_entry,
            timestamp,
            notes: Vec::new(),
            is_grace,
            grace_after_main_note: false,
            grace_note_slash,
            grace_slur,
            articulations: Vec::new(),
            technical_instructions: Vec::new(),
            lyrics_entries: IndexMap::new(),
            arpeggio: None,
            ornament_container: None,
            wanted_stem_direction: StemDirectionType::Undefined,
            stem_direction_xml: StemDirectionType::Undefined,
            stem_direction: StemDirectionType::Undefined,
            stem_color_xml: None,
            stem_color: None,
        };
        let ix = sheet.push_voice_entry(ve);
        if let Some(sse) = parent_source_staff_entry {
            let list = &mut sheet.source_staff_entry_mut(sse).voice_entries;
            if !list.contains(&ix) {
                list.push(ix);
            }
        }
        ix
    }

    pub fn has_articulation(&self, articulation: &Articulation) -> bool {
        self.articulations.iter().any(|a| a.equals(articulation))
    }

    pub fn is_supported_articulation(articulation: ArticulationEnum) -> bool {
        use ArticulationEnum::*;
        matches!(
            articulation,
            Accent
                | Strongaccent
                | Softaccent
                | Invertedstrongaccent
                | Staccato
                | Staccatissimo
                | Spiccato
                | Tenuto
                | Fermata
                | Invertedfermata
                | Breathmark
                | Caesura
                | Lefthandpizzicato
                | Naturalharmonic
                | Snappizzicato
                | Upbow
                | Downbow
                | Bend
        )
    }

    pub fn has_tie(&self, sheet: &MusicSheet) -> bool {
        self.notes.iter().any(|&n| sheet.note(n).tie.is_some())
    }

    pub fn has_slur(&self, sheet: &MusicSheet) -> bool {
        self.notes.iter().any(|&n| !sheet.note(n).slurs.is_empty())
    }

    pub fn is_staccato(&self) -> bool {
        self.articulations.iter().any(|a| a.articulation_enum == ArticulationEnum::Staccato)
    }

    pub fn is_accent(&self) -> bool {
        self.articulations
            .iter()
            .any(|a| matches!(a.articulation_enum, ArticulationEnum::Accent | ArticulationEnum::Strongaccent))
    }

    pub fn get_verse_number_for_lyric_entry(&self, lyrics_entry: LyricsEntryIx) -> String {
        let mut verse_number = "1".to_string();
        for (key, &value) in &self.lyrics_entries {
            if value == lyrics_entry {
                verse_number = key.clone();
            }
        }
        verse_number
    }

    /// Expands an ornament into the voice entries it is played as. `this` provides the base
    /// note, `voice_entry_with_ornament` (defaulting to `this`) the ornament, voice and timestamp.
    /// Returns `None` when there is no ornament (OSMD returns undefined).
    pub fn create_voice_entries_for_ornament(
        sheet: &mut MusicSheet,
        this: VoiceEntryIx,
        voice_entry_with_ornament: Option<VoiceEntryIx>,
        active_key: &KeyInstruction,
    ) -> Option<Vec<VoiceEntryIx>> {
        let with_ornament = voice_entry_with_ornament.unwrap_or(this);
        let ornament = sheet.voice_entry(with_ornament).ornament_container.clone()?;
        let base_note = sheet.voice_entry(this).notes[0];
        let base_length = sheet.note(base_note).length;
        let base_voice = sheet.voice_entry(with_ornament).parent_voice;
        let base_timestamp = sheet.voice_entry(with_ornament).timestamp;
        let base_pitch = sheet.note(base_note).pitch.clone().expect("ornament on a note without pitch");
        let base_measure = sheet.note(base_note).source_measure;
        let mut b = OrnamentBuilder::new(
            sheet,
            base_note,
            base_voice,
            base_measure,
            Fraction::create_from_fraction(&base_timestamp),
        );
        let higher = || base_pitch.get_transposed_pitch(1);
        let lower = || base_pitch.get_transposed_pitch(-1);
        let quarter = || Fraction::of(base_length.numerator(), base_length.denominator() * 4.0);
        match ornament.get_ornament() {
            OrnamentEnum::Trill => {
                let length = Fraction::of(base_length.numerator(), base_length.denominator() * 8.0);
                let higher_pitch = higher();
                let mut alteration = active_key.get_alteration_for_pitch(&higher_pitch);
                if ornament.accidental_above() != AccidentalEnum::None {
                    alteration = ornament.accidental_above();
                }
                b.length = length;
                for i in 0..8 {
                    b.set_timestamp(Fraction::plus(
                        base_timestamp,
                        Fraction::of(f64::from(i) * length.numerator(), length.denominator()),
                    ));
                    if i % 2 == 0 {
                        b.base();
                    } else {
                        b.altered(&higher_pitch, alteration);
                    }
                }
            }
            OrnamentEnum::Turn | OrnamentEnum::InvertedTurn => {
                b.length = quarter();
                let (lower_pitch, higher_pitch) = (lower(), higher());
                let lower_alt = active_key.get_alteration_for_pitch(&lower_pitch);
                let higher_alt = active_key.get_alteration_for_pitch(&higher_pitch);
                let (first, first_alt, second, second_alt) = if ornament.get_ornament() == OrnamentEnum::Turn {
                    (&higher_pitch, higher_alt, &lower_pitch, lower_alt)
                } else {
                    (&lower_pitch, lower_alt, &higher_pitch, higher_alt)
                };
                b.altered(first, first_alt);
                b.add_to_timestamp();
                b.base();
                b.add_to_timestamp();
                b.altered(second, second_alt);
                b.add_to_timestamp();
                b.base();
            }
            OrnamentEnum::DelayedTurn | OrnamentEnum::DelayedInvertedTurn => {
                b.length = Fraction::of(base_length.numerator(), base_length.denominator() * 2.0);
                let (lower_pitch, higher_pitch) = (lower(), higher());
                let lower_alt = active_key.get_alteration_for_pitch(&lower_pitch);
                let higher_alt = active_key.get_alteration_for_pitch(&higher_pitch);
                let (first, first_alt, second, second_alt) = if ornament.get_ornament() == OrnamentEnum::DelayedTurn {
                    (&higher_pitch, higher_alt, &lower_pitch, lower_alt)
                } else {
                    (&lower_pitch, lower_alt, &higher_pitch, higher_alt)
                };
                b.base();
                b.set_timestamp(Fraction::plus(base_timestamp, b.length));
                b.set_length_denominator(base_length.denominator() * 8.0);
                b.altered(first, first_alt);
                b.add_to_timestamp();
                b.base();
                b.add_to_timestamp();
                b.altered(second, second_alt);
                b.add_to_timestamp();
                b.base();
            }
            OrnamentEnum::Mordent | OrnamentEnum::InvertedMordent => {
                b.length = quarter();
                let pitch = if ornament.get_ornament() == OrnamentEnum::Mordent { higher() } else { lower() };
                let alteration = active_key.get_alteration_for_pitch(&pitch);
                b.base();
                b.add_to_timestamp();
                b.altered(&pitch, alteration);
                b.set_length_denominator(base_length.denominator() * 2.0);
                b.set_timestamp(Fraction::plus(base_timestamp, b.length));
                b.base();
            }
        }
        Some(b.voice_entries)
    }
}

/// State of `createVoiceEntriesForOrnament`. ALIAS: OSMD hands the same `length` and
/// `currentTimestamp` objects to every note/voice entry it creates and then mutates them
/// in place (`length.Denominator = …`, `currentTimestamp.Add(…)`), so earlier entries see
/// the later values; the `*_sharers` lists replay that.
struct OrnamentBuilder<'a> {
    sheet: &'a mut MusicSheet,
    base_note: NoteIx,
    base_voice: VoiceIx,
    base_measure: SourceMeasureIx,
    timestamp: Fraction,
    timestamp_sharers: Vec<VoiceEntryIx>,
    length: Fraction,
    length_sharers: Vec<NoteIx>,
    voice_entries: Vec<VoiceEntryIx>,
}

impl<'a> OrnamentBuilder<'a> {
    fn new(
        sheet: &'a mut MusicSheet,
        base_note: NoteIx,
        base_voice: VoiceIx,
        base_measure: SourceMeasureIx,
        timestamp: Fraction,
    ) -> Self {
        OrnamentBuilder {
            sheet,
            base_note,
            base_voice,
            base_measure,
            timestamp,
            timestamp_sharers: Vec::new(),
            length: Fraction::default(),
            length_sharers: Vec::new(),
            voice_entries: Vec::new(),
        }
    }

    fn set_timestamp(&mut self, timestamp: Fraction) {
        self.timestamp = timestamp;
        self.timestamp_sharers.clear();
    }

    fn add_to_timestamp(&mut self) {
        self.timestamp.add(&self.length);
        for &ve in &self.timestamp_sharers {
            self.sheet.voice_entry_mut(ve).timestamp = self.timestamp;
        }
    }

    fn set_length_denominator(&mut self, denominator: f64) {
        self.length.set_denominator(denominator);
        for &n in &self.length_sharers {
            self.sheet.note_mut(n).length = self.length;
        }
    }

    fn push(&mut self, staff_entry: Option<SourceStaffEntryIx>, pitch: Pitch) {
        let ve = VoiceEntry::create(self.sheet, self.timestamp, self.base_voice, staff_entry, false, false, false);
        let note = self.sheet.push_note(Note::new(ve, None, self.length, Some(pitch), self.base_measure, false));
        self.sheet.voice_entry_mut(ve).notes.push(note);
        self.voice_entries.push(ve);
        self.timestamp_sharers.push(ve);
        self.length_sharers.push(note);
    }

    fn base(&mut self) {
        let base = self.sheet.note(self.base_note);
        let p = base.pitch.as_ref().expect("ornament base pitch");
        let pitch = Pitch::new(p.fundamental_note(), p.octave(), p.accidental());
        let staff_entry = base.parent_staff_entry;
        self.push(staff_entry, pitch);
    }

    fn altered(&mut self, pitch: &Pitch, alteration: AccidentalEnum) {
        self.push(None, Pitch::new(pitch.fundamental_note(), pitch.octave(), alteration));
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ArticulationEnum {
    Accent,
    Strongaccent,
    Softaccent,
    Marcatoup,
    Marcatodown,
    Invertedstrongaccent,
    Staccato,
    Staccatissimo,
    Spiccato,
    Tenuto,
    Fermata,
    Invertedfermata,
    Breathmark,
    Caesura,
    Lefthandpizzicato,
    Naturalharmonic,
    Snappizzicato,
    Upbow,
    Downbow,
    Scoop,
    Plop,
    Doit,
    Falloff,
    Stress,
    Unstress,
    Detachedlegato,
    Otherarticulation,
    Bend,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StemDirectionType {
    Undefined = -1,
    Up = 0,
    Down = 1,
    None = 2,
    Double = 3,
}
