//! Port of `src/MusicalScore/VoiceData/Expressions/ContinuousExpressions/ContinuousTempoExpression.ts` (OSMD 1.9.7).
//!
//! Tempo expressions with a gradual effect (e.g. accelerando) or covering short sections
//! (e.g. meno mosso). Tempos and the time span OSMD leaves undefined until the
//! `TemposCalculator` sets them are NaN.

use std::cmp::Ordering;

use crate::common::data_objects::Fraction;
use crate::musical_score::ix::*;
use crate::musical_score::music_sheet::MusicSheet;
use crate::musical_score::voice_data::expressions::abstract_expression::PlacementEnum;
use crate::musical_score::voice_data::expressions::abstract_tempo_expression::AbstractTempoExpression;

#[derive(Clone, Debug)]
pub struct ContinuousTempoExpression {
    pub base: AbstractTempoExpression,
    absolute_end_timestamp: Option<Fraction>,
    pub absolute_time_span: f64,
    pub tempo_type: Option<ContinuousTempoType>,
    start_tempo: f64,
    end_tempo: f64,
}

impl ContinuousTempoExpression {
    const LIST_CONTINUOUS_TEMPO_FASTER: &[&str] = &["accelerando", "accel", "piu mosso", "poco piu", "stretto"];
    const LIST_CONTINUOUS_TEMPO_SLOWER: &[&str] = &[
        "poco meno",
        "meno mosso",
        "piu lento",
        "calando",
        "allargando",
        "rallentando",
        "ritardando",
        "ritenuto",
        "ritard.",
        "ritard",
        "rit.",
        "rit",
        "riten.",
        "riten",
    ];

    pub fn new(
        label: String,
        placement: PlacementEnum,
        staff_number: f64,
        parent_multi_tempo_expression: MultiTempoExpressionIx,
    ) -> Self {
        let mut expression = ContinuousTempoExpression {
            base: AbstractTempoExpression::new(Some(label), placement, staff_number, parent_multi_tempo_expression),
            absolute_end_timestamp: None,
            absolute_time_span: f64::NAN,
            tempo_type: None,
            start_tempo: f64::NAN,
            end_tempo: f64::NAN,
        };
        expression.set_tempo_type();
        expression
    }

    pub fn is_input_string_continuous_tempo(input_string: &str) -> bool {
        if input_string.is_empty() {
            return false;
        }
        let input_string = input_string.strip_suffix('.').unwrap_or(input_string);
        AbstractTempoExpression::is_string_in_string_list(Self::LIST_CONTINUOUS_TEMPO_FASTER, input_string)
            || AbstractTempoExpression::is_string_in_string_list(Self::LIST_CONTINUOUS_TEMPO_SLOWER, input_string)
    }

    pub fn is_increasing_tempo(tempo_type: ContinuousTempoType) -> bool {
        tempo_type <= ContinuousTempoType::PiuMosso
    }

    pub fn is_decreasing_tempo(tempo_type: ContinuousTempoType) -> bool {
        tempo_type >= ContinuousTempoType::Allargando && tempo_type <= ContinuousTempoType::Ritenuto
    }

    pub fn start_tempo(&self) -> f64 {
        self.start_tempo
    }

    pub fn set_start_tempo(&mut self, value: f64) {
        self.start_tempo = value;
    }

    pub fn end_tempo(&self) -> f64 {
        self.end_tempo
    }

    pub fn set_end_tempo(&mut self, value: f64) {
        self.end_tempo = value;
    }

    pub fn absolute_start_timestamp(&self, sheet: &MusicSheet) -> Fraction {
        let parent = sheet.multi_tempo_expression(self.base.parent_multi_tempo_expression);
        Fraction::plus(sheet.source_measure(parent.source_measure).absolute_timestamp, parent.timestamp)
    }

    /// Panics where OSMD would use the still undefined end (only the `TemposCalculator` sets it).
    pub fn absolute_end_timestamp(&self, _sheet: &MusicSheet) -> Fraction {
        self.absolute_end_timestamp.expect("ContinuousTempoExpression.AbsoluteEndTimestamp is undefined")
    }

    /// The setter also updates `absolute_time_span`.
    pub fn set_absolute_end_timestamp(sheet: &mut MusicSheet, this: ContinuousTempoExpressionIx, value: Fraction) {
        let start = sheet.continuous_tempo_expression(this).absolute_start_timestamp(sheet);
        let expression = sheet.continuous_tempo_expression_mut(this);
        expression.absolute_end_timestamp = Some(value);
        expression.absolute_time_span = Fraction::minus(value, start).real_value();
    }

    pub fn absolute_timestamp(&self, sheet: &MusicSheet) -> Fraction {
        sheet.multi_tempo_expression(self.base.parent_multi_tempo_expression).absolute_timestamp(sheet)
    }

    pub fn get_absolute_float_timestamp(&self, sheet: &MusicSheet) -> f64 {
        self.absolute_timestamp(sheet).real_value()
    }

    /// -1 before the start, -2 after the end, otherwise linear between the start and end tempo.
    pub fn get_interpolated_tempo(&self, sheet: &MusicSheet, current_absolute_timestamp: Fraction) -> f64 {
        let parent = sheet.multi_tempo_expression(self.base.parent_multi_tempo_expression);
        let continuous_absolute_start_timestamp =
            Fraction::plus(sheet.source_measure(parent.source_measure).absolute_timestamp, parent.timestamp);
        if current_absolute_timestamp.lt(&continuous_absolute_start_timestamp) {
            return -1.0;
        }
        let end = self.absolute_end_timestamp(sheet);
        if end.lt(&current_absolute_timestamp) {
            return -2.0;
        }
        let interpolation_ratio = Fraction::minus(current_absolute_timestamp, continuous_absolute_start_timestamp)
            .real_value()
            / Fraction::minus(end, continuous_absolute_start_timestamp).real_value();
        js_max(0.0, js_min(250.0, self.start_tempo + (self.end_tempo - self.start_tempo) * interpolation_ratio))
    }

    fn set_tempo_type(&mut self) {
        let label = self.base.label.as_deref().unwrap_or_default();
        if AbstractTempoExpression::is_string_in_string_list(Self::LIST_CONTINUOUS_TEMPO_FASTER, label) {
            self.tempo_type = Some(ContinuousTempoType::Accelerando);
        } else if AbstractTempoExpression::is_string_in_string_list(Self::LIST_CONTINUOUS_TEMPO_SLOWER, label) {
            self.tempo_type = Some(ContinuousTempoType::Ritardando);
        }
    }

    /// Tempo factors only matter to the audio player.
    pub fn get_tempo_factor(&self, _input_string: Option<&str>) -> f64 {
        1.0
    }
}

/// `Math.max` for two numbers: NaN wins, and +0 beats -0.
pub(crate) fn js_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        return f64::NAN;
    }
    match a.partial_cmp(&b) {
        Some(Ordering::Less) => b,
        Some(Ordering::Equal) if a.is_sign_negative() => b,
        _ => a,
    }
}

/// `Math.min` for two numbers: NaN wins, and -0 beats +0.
pub(crate) fn js_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        return f64::NAN;
    }
    match a.partial_cmp(&b) {
        Some(Ordering::Greater) => b,
        Some(Ordering::Equal) if a.is_sign_positive() => b,
        _ => a,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ContinuousTempoType {
    Accelerando = 0,
    Stretto = 1,
    Stringendo = 2,
    Mosso = 3,
    PiuMosso = 4,
    Allargando = 5,
    Calando = 6,
    MenoMosso = 7,
    Rallentando = 8,
    Ritardando = 9,
    Ritard = 10,
    Rit = 11,
    Ritenuto = 12,
    Rubato = 13,
    Precipitando = 14,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::musical_score::voice_data::SourceMeasure;
    use crate::musical_score::voice_data::expressions::MultiTempoExpression;

    #[test]
    fn recognizes_continuous_tempo_words() {
        assert!(ContinuousTempoExpression::is_input_string_continuous_tempo("accel."));
        assert!(ContinuousTempoExpression::is_input_string_continuous_tempo("molto rit."));
        assert!(ContinuousTempoExpression::is_input_string_continuous_tempo("Poco piu mosso"));
        assert!(!ContinuousTempoExpression::is_input_string_continuous_tempo("ritmico"));
        assert!(!ContinuousTempoExpression::is_input_string_continuous_tempo(""));
        let mte = MultiTempoExpressionIx::new(0);
        let accel = ContinuousTempoExpression::new("accel".into(), PlacementEnum::Above, 1.0, mte);
        assert_eq!(accel.tempo_type, Some(ContinuousTempoType::Accelerando));
        // Only the recognition strips the trailing dot; the type lookup does not.
        let accel = ContinuousTempoExpression::new("accel.".into(), PlacementEnum::Above, 1.0, mte);
        assert_eq!(accel.tempo_type, None);
        let rit = ContinuousTempoExpression::new("riten.".into(), PlacementEnum::Above, 1.0, mte);
        assert_eq!(rit.tempo_type, Some(ContinuousTempoType::Ritardando));
        assert!(ContinuousTempoExpression::is_increasing_tempo(ContinuousTempoType::PiuMosso));
        assert!(ContinuousTempoExpression::is_decreasing_tempo(ContinuousTempoType::Ritenuto));
        assert!(!ContinuousTempoExpression::is_decreasing_tempo(ContinuousTempoType::Rubato));
    }

    #[test]
    fn interpolates_between_start_and_end() {
        let mut sheet = MusicSheet::new();
        let mut measure = SourceMeasure::new(1);
        measure.absolute_timestamp = Fraction::of(1.0, 1.0);
        let m = sheet.add_measure(measure);
        let mte = sheet.push_multi_tempo_expression(MultiTempoExpression::new(m, Fraction::of(1.0, 4.0)));
        let mut cte = ContinuousTempoExpression::new("rit.".into(), PlacementEnum::Above, 1.0, mte);
        cte.set_start_tempo(120.0);
        cte.set_end_tempo(100.0);
        let ix = sheet.push_continuous_tempo_expression(cte);
        ContinuousTempoExpression::set_absolute_end_timestamp(&mut sheet, ix, Fraction::of(9.0, 4.0));
        let cte = sheet.continuous_tempo_expression(ix);
        assert_eq!(cte.absolute_time_span, 1.0);
        assert_eq!(cte.get_interpolated_tempo(&sheet, Fraction::of(7.0, 4.0)), 110.0);
        assert_eq!(cte.get_interpolated_tempo(&sheet, Fraction::of(5.0, 4.0)), 120.0);
        assert_eq!(cte.get_interpolated_tempo(&sheet, Fraction::of(1.0, 1.0)), -1.0);
        assert_eq!(cte.get_interpolated_tempo(&sheet, Fraction::of(10.0, 4.0)), -2.0);
    }

    #[test]
    fn js_min_max_propagate_nan() {
        assert!(js_max(0.0, js_min(250.0, f64::NAN)).is_nan());
        assert_eq!(js_max(0.0, js_min(250.0, 300.0)), 250.0);
        assert!(js_max(-0.0, 0.0).is_sign_positive());
        assert!(js_min(0.0, -0.0).is_sign_negative());
    }
}
