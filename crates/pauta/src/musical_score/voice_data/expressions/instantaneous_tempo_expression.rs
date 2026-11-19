//! Port of `src/MusicalScore/VoiceData/Expressions/InstantaneousTempoExpression.ts` (OSMD 1.9.7).
//!
//! Tempo expressions that usually change playback speed at once (e.g. Allegro), or cover
//! large sections. A label that matches no tempo word leaves `TempoInBpm`, `TempoType` and
//! `InstTempo` undefined in OSMD: `None` for the enums, NaN for the tempo (OSMD only does
//! arithmetic and `===` comparisons with it, which NaN reproduces). `ChangeSubType` is never
//! assigned in OSMD.

use crate::common::data_objects::Fraction;
use crate::musical_score::ix::*;
use crate::musical_score::music_sheet::MusicSheet;
use crate::musical_score::voice_data::expressions::abstract_expression::PlacementEnum;
use crate::musical_score::voice_data::expressions::abstract_tempo_expression::AbstractTempoExpression;

#[derive(Clone, Debug, PartialEq)]
pub struct InstantaneousTempoExpression {
    pub base: AbstractTempoExpression,
    pub dotted: bool,
    pub beat_unit: Option<String>,
    pub is_metronome_mark: bool,
    pub tempo_type: Option<TempoType>,
    pub inst_tempo: Option<InstTempo>,
    /// `None` unless `tempo_type` is `Change` (and in OSMD 1.9.7 always `None`).
    pub change_sub_type: Option<ChangeSubType>,
    tempo_in_bpm: f64,
}

impl InstantaneousTempoExpression {
    const LIST_INSTANTANEOUS_TEMPO_LARGHISSIMO: &[&str] = &["Larghissimo", "Sehr breit", "very, very slow"];
    const LIST_INSTANTANEOUS_TEMPO_GRAVE: &[&str] = &["Grave", "Schwer", "slow and solemn"];
    const LIST_INSTANTANEOUS_TEMPO_LENTO: &[&str] = &["Lento", "Lent", "Langsam", "slowly"];
    const LIST_INSTANTANEOUS_TEMPO_LARGO: &[&str] = &["Largo", "Breit", "broadly"];
    const LIST_INSTANTANEOUS_TEMPO_LARGHETTO: &[&str] = &["Larghetto", "Etwas breit", "rather broadly"];
    const LIST_INSTANTANEOUS_TEMPO_ADAGIO: &[&str] = &["Adagio", "Langsam", "Ruhig", "slow and stately"];
    const LIST_INSTANTANEOUS_TEMPO_ADAGIETTO: &[&str] =
        &["Adagietto", "Ziemlich ruhig", "Ziemlich langsam", "rather slow"];
    const LIST_INSTANTANEOUS_TEMPO_ANDANTE_MODERATO: &[&str] = &["Andante moderato"];
    const LIST_INSTANTANEOUS_TEMPO_ANDANTE: &[&str] = &["Andante", "Gehend", "Schreitend", "at a walking pace"];
    const LIST_INSTANTANEOUS_TEMPO_ANDANTINO: &[&str] = &["Andantino", "Maestoso"];
    const LIST_INSTANTANEOUS_TEMPO_MODERATO: &[&str] = &["Moderato", "Mäßig", "Modéré", "moderately"];
    const LIST_INSTANTANEOUS_TEMPO_ALLEGRETTO: &[&str] = &["Allegretto", "Animato", "fast"];
    const LIST_INSTANTANEOUS_TEMPO_ALLEGRO_MODERATO: &[&str] = &["Allegro moderato"];
    const LIST_INSTANTANEOUS_TEMPO_ALLEGRO: &[&str] = &["Allegro", "Rapide", "Vite", "Rasch", "Schnell", "Fröhlich"];
    const LIST_INSTANTANEOUS_TEMPO_VIVACE: &[&str] =
        &["Vivace", "Allegro Assai", "Lebhaft", "Lebendig", "lively and fast"];
    const LIST_INSTANTANEOUS_TEMPO_VIVACISSIMO: &[&str] = &["Vivacissimo", "Sehr lebhaft", "Sehr lebendig"];
    const LIST_INSTANTANEOUS_TEMPO_ALLEGRISSIMO: &[&str] = &["Allegrissimo", "very fast"];
    const LIST_INSTANTANEOUS_TEMPO_PRESTO: &[&str] = &["Presto", "Sehr schnell", "Geschwind"];
    const LIST_INSTANTANEOUS_TEMPO_PRESTISSIMO: &[&str] = &["Prestissimo", "äußerst schnell"];
    const LIST_INSTANTANEOUS_TEMPO_CHANGES_GENERAL: &[&str] = &[
        "tempo primo",
        "a tempo",
        "tempo i",
        "rubato",
        "doppio movimento",
        "rallentando",
        "ritardando",
        "ritard.",
        "rit.",
        "ritard",
        "rall...",
        "accelerando",
        "accel",
    ];
    const LIST_INSTANTANEOUS_TEMPO_ADDONS: &[&str] = &[
        "assai",
        "amoroso",
        "cantabile",
        "con brio",
        "con dolore",
        "con espressione",
        "con fuoco",
        "con moto",
        "con spirito",
        "spiritoso",
        "espressivo",
        "giocoso",
        "giusto",
        "grazioso",
        "lesto",
        "lugubre",
        "maestoso",
        "ma non troppo",
        "marcato",
        "molto",
        "morendo",
        "mosso",
        "non tanto",
        "piu",
        "un poco",
        "poco",
        "quasi",
        "risoluto",
        "scherzando",
        "sostenuto",
        "teneramente",
        "tempo giusto",
        "tranquillo",
        "sehr",
        "lieblich",
        "liebevoll",
        "mit Leidenschaft",
        "mit Liebe",
        "amourös",
        "gesanglich",
        "mit Schwung",
        "mit Feuer",
        "mit Schmerz",
        "mit Ausdruck",
        "mit Bewegung",
        "geistvoll",
        "ausdrucksvoll",
        "freudig",
        "verspielt",
        "angemessen",
        "graziös",
        "mit Grazie",
        "flink",
        "behände",
        "traurig",
        "klagend",
        "majestätisch",
        "aber nicht zu sehr",
        "markant",
        "gemäßigt",
        "viel",
        "sehr",
        "ersterbend",
        "bewegt",
        "nicht zu sehr",
        "mehr",
        "ein wenig",
        "gleichsam",
        "entschlossen",
        "zupackend",
        "heiter",
        "nachdrücklich",
        "getragen",
        "gewichtig",
        "zart",
        "zärtlich",
        "im angemessenen Zeitmaß",
        "ruhig",
        "ein wenig",
        "alla marcia",
        "ad libitum",
        "alla breve",
    ];

    /// The `setTempoAndTempoType` if-chain, in its order.
    const INST_TEMPO_LISTS: [(&[&str], InstTempo); 19] = [
        (Self::LIST_INSTANTANEOUS_TEMPO_LARGHISSIMO, InstTempo::Larghissimo),
        (Self::LIST_INSTANTANEOUS_TEMPO_GRAVE, InstTempo::Grave),
        (Self::LIST_INSTANTANEOUS_TEMPO_LENTO, InstTempo::Lento),
        (Self::LIST_INSTANTANEOUS_TEMPO_LARGO, InstTempo::Largo),
        (Self::LIST_INSTANTANEOUS_TEMPO_LARGHETTO, InstTempo::Larghetto),
        (Self::LIST_INSTANTANEOUS_TEMPO_ADAGIO, InstTempo::Adagio),
        (Self::LIST_INSTANTANEOUS_TEMPO_ADAGIETTO, InstTempo::Adagietto),
        (Self::LIST_INSTANTANEOUS_TEMPO_ANDANTE_MODERATO, InstTempo::AndanteModerato),
        (Self::LIST_INSTANTANEOUS_TEMPO_ANDANTE, InstTempo::Andante),
        (Self::LIST_INSTANTANEOUS_TEMPO_ANDANTINO, InstTempo::Andantino),
        (Self::LIST_INSTANTANEOUS_TEMPO_MODERATO, InstTempo::Moderato),
        (Self::LIST_INSTANTANEOUS_TEMPO_ALLEGRETTO, InstTempo::Allegretto),
        (Self::LIST_INSTANTANEOUS_TEMPO_ALLEGRO_MODERATO, InstTempo::AllegroModerato),
        (Self::LIST_INSTANTANEOUS_TEMPO_ALLEGRO, InstTempo::Allegro),
        (Self::LIST_INSTANTANEOUS_TEMPO_VIVACE, InstTempo::Vivace),
        (Self::LIST_INSTANTANEOUS_TEMPO_VIVACISSIMO, InstTempo::Vivacissimo),
        (Self::LIST_INSTANTANEOUS_TEMPO_ALLEGRISSIMO, InstTempo::Allegrissimo),
        (Self::LIST_INSTANTANEOUS_TEMPO_PRESTO, InstTempo::Presto),
        (Self::LIST_INSTANTANEOUS_TEMPO_PRESTISSIMO, InstTempo::Prestissimo),
    ];

    /// `parentMeasure` is the parent's source measure, so the parent must already be in the
    /// sheet.
    pub fn new(
        sheet: &MusicSheet,
        label: Option<String>,
        placement: PlacementEnum,
        staff_number: f64,
        sound_tempo: f64,
        parent_multi_tempo_expression: MultiTempoExpressionIx,
        is_metronome_mark: bool,
    ) -> Self {
        let mut base = AbstractTempoExpression::new(label, placement, staff_number, parent_multi_tempo_expression);
        base.base.parent_measure = Some(sheet.multi_tempo_expression(parent_multi_tempo_expression).source_measure);
        let mut expression = InstantaneousTempoExpression {
            base,
            dotted: false,
            beat_unit: None,
            is_metronome_mark,
            tempo_type: None,
            inst_tempo: None,
            change_sub_type: None,
            tempo_in_bpm: f64::NAN,
        };
        expression.set_tempo_and_tempo_type(sound_tempo);
        expression
    }

    /// Takes an `Option` because OSMD passes the possibly undefined `InstTempo` (→ 60).
    pub fn get_default_value_for_inst_tempo(inst_tempo: Option<InstTempo>) -> f64 {
        use InstTempo::*;
        match inst_tempo {
            Some(Larghissimo) => 20.0,
            Some(Grave) => 30.0,
            Some(Lento) => 48.0,
            Some(Largo) => 52.0,
            Some(Larghetto) => 63.0,
            Some(Adagio) => 70.0,
            Some(Adagietto) => 75.0,
            Some(AndanteModerato) => 88.0,
            Some(Andante) => 92.0,
            Some(Andantino) => 96.0,
            Some(Moderato) => 106.0,
            Some(Allegretto) => 112.0,
            Some(AllegroModerato) => 118.0,
            Some(Allegro) => 130.0,
            Some(Vivace) => 140.0,
            Some(Vivacissimo) => 155.0,
            Some(Allegrissimo) => 170.0,
            Some(Presto) => 184.0,
            Some(Prestissimo) => 200.0,
            Some(LastRealTempo) | None => 60.0,
        }
    }

    /// The addons are not checked here.
    pub fn is_input_string_instantaneous_tempo(input_string: &str) -> bool {
        if input_string.is_empty() {
            return false;
        }
        Self::INST_TEMPO_LISTS
            .iter()
            .any(|(list, _)| AbstractTempoExpression::is_string_in_string_list(list, input_string))
            || AbstractTempoExpression::is_string_in_string_list(
                Self::LIST_INSTANTANEOUS_TEMPO_CHANGES_GENERAL,
                input_string,
            )
    }

    pub fn tempo_in_bpm(&self) -> f64 {
        self.tempo_in_bpm
    }

    pub fn set_tempo_in_bpm(&mut self, value: f64) {
        self.tempo_in_bpm = value;
    }

    pub fn get_absolute_timestamp(&self, sheet: &MusicSheet) -> Fraction {
        let parent = sheet.multi_tempo_expression(self.base.parent_multi_tempo_expression);
        Fraction::plus(sheet.source_measure(parent.source_measure).absolute_timestamp, parent.timestamp)
    }

    pub fn get_absolute_float_timestamp(&self, sheet: &MusicSheet) -> f64 {
        self.get_absolute_timestamp(sheet).real_value()
    }

    fn set_tempo_and_tempo_type(&mut self, mut sound_tempo: f64) {
        let label = match self.base.label.as_deref() {
            Some(l) if !l.is_empty() => l.to_string(),
            _ => {
                self.tempo_in_bpm = sound_tempo;
                self.tempo_type = Some(TempoType::MetronomeMark);
                return;
            }
        };
        for (list, inst_tempo) in Self::INST_TEMPO_LISTS {
            if AbstractTempoExpression::is_string_in_string_list(list, &label) {
                if sound_tempo == 0.0 {
                    sound_tempo = Self::get_default_value_for_inst_tempo(Some(inst_tempo));
                }
                self.tempo_in_bpm = sound_tempo;
                self.inst_tempo = Some(inst_tempo);
                self.tempo_type = Some(TempoType::Inst);
                return;
            }
        }
        if AbstractTempoExpression::is_string_in_string_list(Self::LIST_INSTANTANEOUS_TEMPO_ADDONS, &label) {
            self.tempo_in_bpm = 0.0;
            self.tempo_type = Some(TempoType::Addon);
        } else if AbstractTempoExpression::is_string_in_string_list(Self::LIST_INSTANTANEOUS_TEMPO_CHANGES_GENERAL, &label)
        {
            self.tempo_in_bpm = 0.0;
            self.tempo_type = Some(TempoType::Change);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TempoType {
    None = 0,
    MetronomeMark = 1,
    Inst = 2,
    Change = 3,
    Addon = 4,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum InstTempo {
    Larghissimo,
    Grave,
    Lento,
    Largo,
    Larghetto,
    Adagio,
    Adagietto,
    AndanteModerato,
    Andante,
    Andantino,
    Moderato,
    Allegretto,
    AllegroModerato,
    Allegro,
    Vivace,
    Vivacissimo,
    Allegrissimo,
    Presto,
    Prestissimo,
    LastRealTempo,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ChangeSubType {
    None = 0,
    Atempo = 1,
    DoppioMovimento = 2,
    Tempoprimo = 3,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::musical_score::voice_data::SourceMeasure;
    use crate::musical_score::voice_data::expressions::MultiTempoExpression;

    fn make(label: Option<&str>, sound_tempo: f64) -> InstantaneousTempoExpression {
        let mut sheet = MusicSheet::new();
        let m = sheet.add_measure(SourceMeasure::new(1));
        let mte = sheet.push_multi_tempo_expression(MultiTempoExpression::new(m, Fraction::of(0.0, 1.0)));
        InstantaneousTempoExpression::new(
            &sheet,
            label.map(str::to_string),
            PlacementEnum::Above,
            1.0,
            sound_tempo,
            mte,
            false,
        )
    }

    #[test]
    fn tempo_words_get_default_bpm() {
        let e = make(Some("Allegro"), 0.0);
        assert_eq!((e.tempo_type, e.inst_tempo, e.tempo_in_bpm()), (Some(TempoType::Inst), Some(InstTempo::Allegro), 130.0));
        assert_eq!(make(Some("Allegro"), 144.0).tempo_in_bpm(), 144.0);
        assert_eq!(make(Some("Andante moderato"), 0.0).inst_tempo, Some(InstTempo::AndanteModerato));
        assert_eq!(make(Some("Sehr breit"), 0.0).inst_tempo, Some(InstTempo::Larghissimo));
    }

    #[test]
    fn separated_word_matching_follows_list_order() {
        // " moderato" matches the Moderato list, which comes before "Allegro moderato".
        let e = make(Some("Allegro moderato"), 0.0);
        assert_eq!((e.inst_tempo, e.tempo_in_bpm()), (Some(InstTempo::Moderato), 106.0));
        // "Langsam" is in the Lento list before the Adagio list.
        assert_eq!(make(Some("  LANGSAM "), 0.0).inst_tempo, Some(InstTempo::Lento));
        // A word must be space-separated: "Allegretto" is not "Allegro".
        assert_eq!(make(Some("Allegretto"), 0.0).inst_tempo, Some(InstTempo::Allegretto));
    }

    #[test]
    fn addons_changes_and_unknown_labels() {
        let e = make(Some("poco rit."), 120.0);
        assert_eq!((e.tempo_type, e.tempo_in_bpm()), (Some(TempoType::Addon), 0.0));
        let e = make(Some("a tempo"), 120.0);
        assert_eq!((e.tempo_type, e.tempo_in_bpm(), e.change_sub_type), (Some(TempoType::Change), 0.0, None));
        let e = make(Some("*generated"), 0.0);
        assert_eq!((e.tempo_type, e.inst_tempo), (None, None));
        assert!(e.tempo_in_bpm().is_nan());
        let e = make(None, 96.0);
        assert_eq!((e.tempo_type, e.tempo_in_bpm()), (Some(TempoType::MetronomeMark), 96.0));
    }

    #[test]
    fn input_string_recognition() {
        assert!(InstantaneousTempoExpression::is_input_string_instantaneous_tempo("poco rit."));
        assert!(InstantaneousTempoExpression::is_input_string_instantaneous_tempo("Tempo I"));
        assert!(!InstantaneousTempoExpression::is_input_string_instantaneous_tempo("molto"));
        assert!(!InstantaneousTempoExpression::is_input_string_instantaneous_tempo(""));
        assert_eq!(InstantaneousTempoExpression::get_default_value_for_inst_tempo(None), 60.0);
    }
}
