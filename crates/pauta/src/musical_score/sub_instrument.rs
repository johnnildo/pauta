//! Port of `src/MusicalScore/SubInstrument.ts` (OSMD 1.9.7). Sub-instruments are owned by
//! their [`Instrument`](super::instrument::Instrument), so the parent link is not kept.

use crate::musical_score::voice_data::instructions::clef_instruction::MidiInstrument;

/// Name fragments to MIDI instruments, in OSMD's declaration order (the first fragment
/// contained in a name wins, so order matters: "alt" before "alto").
const MIDI_INSTRUMENT: &[(&str, MidiInstrument)] = &[
    ("alt", MidiInstrument::SynthVoice),
    ("alto", MidiInstrument::SynthVoice),
    ("banjo", MidiInstrument::Banjo),
    ("bariton", MidiInstrument::SynthVoice),
    ("baritone", MidiInstrument::SynthVoice),
    ("bass", MidiInstrument::SynthVoice),
    ("blockfloete", MidiInstrument::Recorder),
    ("brass", MidiInstrument::Trombone),
    ("bratsche", MidiInstrument::Viola),
    ("cello", MidiInstrument::Cello),
    ("clarinet", MidiInstrument::Clarinet),
    ("contrabass", MidiInstrument::Contrabass),
    ("drums", MidiInstrument::Percussion),
    ("flute", MidiInstrument::Flute),
    ("floete", MidiInstrument::Flute),
    ("frenchhorn", MidiInstrument::FrenchHorn),
    ("gitarre", MidiInstrument::AcousticGuitarNylon),
    ("guitar", MidiInstrument::AcousticGuitarNylon),
    ("harfe", MidiInstrument::OrchestralHarp),
    ("harp", MidiInstrument::OrchestralHarp),
    ("klarinette", MidiInstrument::Clarinet),
    ("klavier", MidiInstrument::AcousticGrandPiano),
    ("kontrabass", MidiInstrument::Contrabass),
    ("oboe", MidiInstrument::Oboe),
    ("organ", MidiInstrument::ChurchOrgan),
    ("orgel", MidiInstrument::ChurchOrgan),
    ("orgue", MidiInstrument::ChurchOrgan),
    ("percussion", MidiInstrument::Percussion),
    ("piano", MidiInstrument::AcousticGrandPiano),
    ("piccolo", MidiInstrument::Piccolo),
    ("posaune", MidiInstrument::Trombone),
    ("recorder", MidiInstrument::Recorder),
    ("sax", MidiInstrument::TenorSax),
    ("schlagwerk", MidiInstrument::Percussion),
    ("schlagzeug", MidiInstrument::Percussion),
    ("sopran", MidiInstrument::SynthVoice),
    ("steeldrum", MidiInstrument::SteelDrums),
    ("streicher", MidiInstrument::StringEnsemble1),
    ("strings", MidiInstrument::StringEnsemble1),
    ("tenor", MidiInstrument::SynthVoice),
    ("tpt", MidiInstrument::Trumpet),
    ("trombone", MidiInstrument::Trombone),
    ("trompete", MidiInstrument::Trumpet),
    ("trumpet", MidiInstrument::Trumpet),
    ("tuba", MidiInstrument::Tuba),
    ("unnamed", MidiInstrument::AcousticGrandPiano),
    ("viola", MidiInstrument::Viola),
    ("violin", MidiInstrument::Violin),
    ("violon-c", MidiInstrument::Cello),
    ("violon.", MidiInstrument::Violin),
    ("voice", MidiInstrument::SynthVoice),
    ("woodblock", MidiInstrument::Woodblock),
];

#[derive(Clone, Debug)]
pub struct SubInstrument {
    pub id_string: Option<String>,
    /// `None` where OSMD's value is undefined or NaN.
    pub midi_instrument_id: Option<MidiInstrument>,
    pub volume: f64,
    pub pan: Option<f64>,
    pub fixed_key: f64,
    pub name: String,
}

impl SubInstrument {
    /// `parent_instrument_name` is the parent's `Name` at construction time.
    pub fn new(parent_instrument_name: &str) -> SubInstrument {
        let name = Self::parse_midi_instrument(None, parent_instrument_name);
        SubInstrument {
            id_string: None,
            midi_instrument_id: Self::lookup(&name),
            volume: 1.0,
            pan: None,
            fixed_key: -1.0,
            name,
        }
    }

    fn lookup(key: &str) -> Option<MidiInstrument> {
        MIDI_INSTRUMENT.iter().find(|(k, _)| *k == key).map(|&(_, m)| m)
    }

    pub fn is_piano_instrument(instrument: MidiInstrument) -> bool {
        matches!(
            instrument,
            MidiInstrument::AcousticGrandPiano
                | MidiInstrument::BrightAcousticPiano
                | MidiInstrument::ElectricGrandPiano
                | MidiInstrument::ElectricPiano1
                | MidiInstrument::ElectricPiano2
        )
    }

    pub fn set_midi_instrument(&mut self, instrument_type: &str, parent_instrument_name: &str) {
        self.midi_instrument_id =
            Self::lookup(&Self::parse_midi_instrument(Some(instrument_type), parent_instrument_name));
    }

    fn parse_midi_instrument(instrument_type: Option<&str>, parent_instrument_name: &str) -> String {
        for candidate in [instrument_type.unwrap_or(""), parent_instrument_name] {
            if candidate.is_empty() {
                continue;
            }
            let tmp_name = js_trim(&candidate.to_lowercase()).to_string();
            if let Some((key, _)) = MIDI_INSTRUMENT.iter().find(|(k, _)| tmp_name.contains(k)) {
                return key.to_string();
            }
        }
        "unnamed".to_string()
    }
}

/// `String.prototype.trim`: JS whitespace includes the BOM and Unicode spaces.
pub(crate) fn js_trim(s: &str) -> &str {
    s.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}')
}
