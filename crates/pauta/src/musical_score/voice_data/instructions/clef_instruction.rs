//! Port of `src/MusicalScore/VoiceData/Instructions/ClefInstruction.ts` (OSMD 1.9.7).

use crate::common::data_objects::{AccidentalEnum, NoteEnum, Pitch};

#[derive(Clone, Debug)]
pub struct ClefInstruction {
    clef_type: ClefEnum,
    line: f64,
    octave_offset: f64,
    clef_pitch: Pitch,
    reference_cy_position: f64,
}

impl Default for ClefInstruction {
    fn default() -> Self {
        ClefInstruction::new(ClefEnum::G, 0.0, 2.0)
    }
}

impl ClefInstruction {
    pub fn new(clef_type: ClefEnum, octave_offset: f64, line: f64) -> ClefInstruction {
        let (clef_pitch, reference_cy_position) = Self::calc_parameters(clef_type, octave_offset, line);
        ClefInstruction { clef_type, line, octave_offset, clef_pitch, reference_cy_position }
    }

    pub fn get_default_clef_from_midi_instrument(instrument: MidiInstrument) -> ClefInstruction {
        use MidiInstrument::*;
        match instrument {
            AcousticGrandPiano | ElectricBassFinger | ElectricBassPick | FretlessBass | SlapBass1 | SlapBass2
            | SynthBass1 | SynthBass2 | Contrabass => ClefInstruction::new(ClefEnum::F, 0.0, 4.0),
            _ => ClefInstruction::new(ClefEnum::G, 0.0, 2.0),
        }
    }

    pub fn get_all_possible_clefs() -> Vec<ClefInstruction> {
        let mut clef_list = Vec::new();
        for i in 0..=2 {
            clef_list.push(ClefInstruction::new(ClefEnum::G, f64::from(i), 2.0));
        }
        for j in -2..=0 {
            clef_list.push(ClefInstruction::new(ClefEnum::F, f64::from(j), 4.0));
        }
        clef_list
    }

    pub fn is_supported_clef(clef: Option<ClefEnum>) -> bool {
        clef.is_some()
    }

    pub fn clef_type(&self) -> ClefEnum {
        self.clef_type
    }

    /// Like OSMD, does not recompute the clef pitch and reference position.
    pub fn set_clef_type(&mut self, value: ClefEnum) {
        self.clef_type = value;
    }

    pub fn line(&self) -> f64 {
        self.line
    }

    pub fn set_line(&mut self, value: f64) {
        self.line = value;
    }

    pub fn octave_offset(&self) -> f64 {
        self.octave_offset
    }

    pub fn set_octave_offset(&mut self, value: f64) {
        self.octave_offset = value;
    }

    pub fn clef_pitch(&self) -> &Pitch {
        &self.clef_pitch
    }

    pub fn set_clef_pitch(&mut self, value: Pitch) {
        self.clef_pitch = value;
    }

    pub fn reference_cy_position(&self) -> f64 {
        self.reference_cy_position
    }

    pub fn set_reference_cy_position(&mut self, value: f64) {
        self.reference_cy_position = value;
    }

    /// OSMD compares `clefPitch` by reference, so two distinct instructions are equal only
    /// when they are the same object; `same` says whether they are.
    pub fn equals(&self, other: &ClefInstruction, same: bool) -> bool {
        same && self.line == other.line
    }

    pub fn calc_parameters(clef_type: ClefEnum, octave_offset: f64, line: f64) -> (Pitch, f64) {
        let oct = octave_offset as i32;
        match clef_type {
            ClefEnum::G => (Pitch::new(NoteEnum::G, 1 + oct, AccidentalEnum::None), (5.0 - line) + 2.0),
            ClefEnum::F => (Pitch::new(NoteEnum::F, oct, AccidentalEnum::None), (5.0 - line) + 1.5),
            ClefEnum::C => (Pitch::new(NoteEnum::C, 1 + oct, AccidentalEnum::None), 5.0 - line),
            ClefEnum::Percussion => (Pitch::new(NoteEnum::C, 2, AccidentalEnum::None), 2.0),
            ClefEnum::Tab => (Pitch::new(NoteEnum::G, 0, AccidentalEnum::None), 0.0),
        }
    }
}

impl std::fmt::Display for ClefInstruction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ClefType: {}", self.clef_type as i32)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ClefEnum {
    G = 0,
    F = 1,
    C = 2,
    Percussion = 3,
    Tab = 4,
}

impl ClefEnum {
    /// `ClefEnum[name]` for a MusicXML `<sign>`; `None` where OSMD gets undefined.
    pub fn from_name(name: &str) -> Option<ClefEnum> {
        match name {
            "G" => Some(ClefEnum::G),
            "F" => Some(ClefEnum::F),
            "C" => Some(ClefEnum::C),
            "percussion" => Some(ClefEnum::Percussion),
            "TAB" => Some(ClefEnum::Tab),
            _ => None,
        }
    }
}

/// General MIDI programs (0-based), plus `None` and `Percussion`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MidiInstrument {
    None = -1,
    AcousticGrandPiano,
    BrightAcousticPiano,
    ElectricGrandPiano,
    HonkyTonkPiano,
    ElectricPiano1,
    ElectricPiano2,
    Harpsichord,
    Clavinet,
    Celesta,
    Glockenspiel,
    MusicBox,
    Vibraphone,
    Marimba,
    Xylophone,
    TubularBells,
    Dulcimer,
    DrawbarOrgan,
    PercussiveOrgan,
    RockOrgan,
    ChurchOrgan,
    ReedOrgan,
    Accordion,
    Harmonica,
    TangoAccordion,
    AcousticGuitarNylon,
    AcousticGuitarSteel,
    ElectricGuitarJazz,
    ElectricGuitarClean,
    ElectricGuitarMuted,
    OverdrivenGuitar,
    DistortionGuitar,
    GuitarHarmonics,
    AcousticBass,
    ElectricBassFinger,
    ElectricBassPick,
    FretlessBass,
    SlapBass1,
    SlapBass2,
    SynthBass1,
    SynthBass2,
    Violin,
    Viola,
    Cello,
    Contrabass,
    TremoloStrings,
    PizzicatoStrings,
    OrchestralHarp,
    Timpani,
    StringEnsemble1,
    StringEnsemble2,
    SynthStrings1,
    SynthStrings2,
    ChoirAahs,
    VoiceOohs,
    SynthVoice,
    OrchestraHit,
    Trumpet,
    Trombone,
    Tuba,
    MutedTrumpet,
    FrenchHorn,
    BrassSection,
    SynthBrass1,
    SynthBrass2,
    SopranoSax,
    AltoSax,
    TenorSax,
    BaritoneSax,
    Oboe,
    EnglishHorn,
    Bassoon,
    Clarinet,
    Piccolo,
    Flute,
    Recorder,
    PanFlute,
    BlownBottle,
    Shakuhachi,
    Whistle,
    Ocarina,
    Lead1Square,
    Lead2Sawtooth,
    Lead3Calliope,
    Lead4Chiff,
    Lead5Charang,
    Lead6Voice,
    Lead7Fifths,
    Lead8BassLead,
    Pad1NewAge,
    Pad2Warm,
    Pad3Polysynth,
    Pad4Choir,
    Pad5Bowed,
    Pad6Metallic,
    Pad7Halo,
    Pad8Sweep,
    Fx1Rain,
    Fx2Soundtrack,
    Fx3Crystal,
    Fx4Atmosphere,
    Fx5Brightness,
    Fx6Goblins,
    Fx7Echoes,
    Fx8Scifi,
    Sitar,
    Banjo,
    Shamisen,
    Koto,
    Kalimba,
    BagPipe,
    Fiddle,
    Shanai,
    TinkleBell,
    Agogo,
    SteelDrums,
    Woodblock,
    TaikoDrum,
    MelodicTom,
    SynthDrum,
    ReverseCymbal,
    GuitarFretNoise,
    BreathNoise,
    Seashore,
    BirdTweet,
    TelephoneRing,
    Helicopter,
    Applause,
    Gunshot,
    Percussion = 128,
}

impl MidiInstrument {
    /// `<MidiInstrument>value`; `None` for values OSMD would carry as plain numbers.
    pub fn from_value(value: f64) -> Option<MidiInstrument> {
        if value == 128.0 {
            return Some(MidiInstrument::Percussion);
        }
        if value == -1.0 {
            return Some(MidiInstrument::None);
        }
        if !(0.0..=127.0).contains(&value) || value.fract() != 0.0 {
            return None;
        }
        let i = value as i32;
        GM_PROGRAMS.iter().copied().find(|&m| m as i32 == i)
    }
}

const GM_PROGRAMS: [MidiInstrument; 128] = {
    use MidiInstrument::*;
    [
        AcousticGrandPiano,
        BrightAcousticPiano,
        ElectricGrandPiano,
        HonkyTonkPiano,
        ElectricPiano1,
        ElectricPiano2,
        Harpsichord,
        Clavinet,
        Celesta,
        Glockenspiel,
        MusicBox,
        Vibraphone,
        Marimba,
        Xylophone,
        TubularBells,
        Dulcimer,
        DrawbarOrgan,
        PercussiveOrgan,
        RockOrgan,
        ChurchOrgan,
        ReedOrgan,
        Accordion,
        Harmonica,
        TangoAccordion,
        AcousticGuitarNylon,
        AcousticGuitarSteel,
        ElectricGuitarJazz,
        ElectricGuitarClean,
        ElectricGuitarMuted,
        OverdrivenGuitar,
        DistortionGuitar,
        GuitarHarmonics,
        AcousticBass,
        ElectricBassFinger,
        ElectricBassPick,
        FretlessBass,
        SlapBass1,
        SlapBass2,
        SynthBass1,
        SynthBass2,
        Violin,
        Viola,
        Cello,
        Contrabass,
        TremoloStrings,
        PizzicatoStrings,
        OrchestralHarp,
        Timpani,
        StringEnsemble1,
        StringEnsemble2,
        SynthStrings1,
        SynthStrings2,
        ChoirAahs,
        VoiceOohs,
        SynthVoice,
        OrchestraHit,
        Trumpet,
        Trombone,
        Tuba,
        MutedTrumpet,
        FrenchHorn,
        BrassSection,
        SynthBrass1,
        SynthBrass2,
        SopranoSax,
        AltoSax,
        TenorSax,
        BaritoneSax,
        Oboe,
        EnglishHorn,
        Bassoon,
        Clarinet,
        Piccolo,
        Flute,
        Recorder,
        PanFlute,
        BlownBottle,
        Shakuhachi,
        Whistle,
        Ocarina,
        Lead1Square,
        Lead2Sawtooth,
        Lead3Calliope,
        Lead4Chiff,
        Lead5Charang,
        Lead6Voice,
        Lead7Fifths,
        Lead8BassLead,
        Pad1NewAge,
        Pad2Warm,
        Pad3Polysynth,
        Pad4Choir,
        Pad5Bowed,
        Pad6Metallic,
        Pad7Halo,
        Pad8Sweep,
        Fx1Rain,
        Fx2Soundtrack,
        Fx3Crystal,
        Fx4Atmosphere,
        Fx5Brightness,
        Fx6Goblins,
        Fx7Echoes,
        Fx8Scifi,
        Sitar,
        Banjo,
        Shamisen,
        Koto,
        Kalimba,
        BagPipe,
        Fiddle,
        Shanai,
        TinkleBell,
        Agogo,
        SteelDrums,
        Woodblock,
        TaikoDrum,
        MelodicTom,
        SynthDrum,
        ReverseCymbal,
        GuitarFretNoise,
        BreathNoise,
        Seashore,
        BirdTweet,
        TelephoneRing,
        Helicopter,
        Applause,
        Gunshot,
    ]
};
