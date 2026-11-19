//! Port of `src/MusicalScore/VoiceData/Expressions/ContinuousExpressions/ContinuousDynamicExpression.ts` (OSMD 1.9.7).
//!
//! OSMD assigns `StartMultiExpression` right after construction everywhere; here the
//! constructor takes it.

use crate::common::data_objects::Fraction;
use crate::musical_score::ix::*;
use crate::musical_score::music_sheet::MusicSheet;
use crate::musical_score::voice_data::expressions::abstract_expression::{AbstractExpression, PlacementEnum};
use crate::common::js::{js_max, js_min};

#[derive(Clone, Debug, PartialEq)]
pub struct ContinuousDynamicExpression {
    pub base: AbstractExpression,
    pub dynamic_type: Option<ContDynamicEnum>,
    pub number_xml: f64,
    pub start_multi_expression: MultiExpressionIx,
    pub end_multi_expression: Option<MultiExpressionIx>,
    pub start_volume: f64,
    pub end_volume: f64,
    pub staff_number: f64,
    label: String,
    pub is_start_of_soft_accent: bool,
    pub y_pos_xml: Option<f64>,
}

impl ContinuousDynamicExpression {
    const LIST_CONTINUOUS_DYNAMIC_INCREASING: &[&str] = &["crescendo", "cresc", "cresc.", "cres."];
    const LIST_CONTINUOUS_DYNAMIC_DECREASING: &[&str] =
        &["decrescendo", "decresc", "decr.", "diminuendo", "dim.", "dim"];

    /// OSMD's `label` defaults to `""`.
    pub fn new(
        dynamic_type: Option<ContDynamicEnum>,
        placement: PlacementEnum,
        staff_number: f64,
        measure: SourceMeasureIx,
        number_xml: f64,
        label: &str,
        start_multi_expression: MultiExpressionIx,
    ) -> Self {
        let mut base = AbstractExpression::new(placement);
        base.parent_measure = Some(measure);
        let mut expression = ContinuousDynamicExpression {
            base,
            dynamic_type,
            number_xml,
            start_multi_expression,
            end_multi_expression: None,
            start_volume: -1.0,
            end_volume: -1.0,
            staff_number,
            label: label.to_string(),
            is_start_of_soft_accent: false,
            y_pos_xml: None,
        };
        if !label.is_empty() {
            expression.set_type();
        }
        expression
    }

    pub fn placement(&self) -> PlacementEnum {
        self.base.placement
    }

    pub fn set_placement(&mut self, value: PlacementEnum) {
        self.base.placement = value;
    }

    pub fn label(&self) -> &str {
        &self.label
    }

    pub fn set_label(&mut self, value: &str) {
        self.label = value.to_string();
        self.set_type();
    }

    pub fn is_input_string_continuous_dynamic(input_string: &str) -> bool {
        if input_string.is_empty() {
            return false;
        }
        AbstractExpression::is_string_in_string_list(Self::LIST_CONTINUOUS_DYNAMIC_INCREASING, input_string)
            || AbstractExpression::is_string_in_string_list(Self::LIST_CONTINUOUS_DYNAMIC_DECREASING, input_string)
    }

    /// -1 before the start, -2 after the end (the start measure's end when open), otherwise
    /// linear between the start and end volume.
    pub fn get_interpolated_dynamic(&self, sheet: &MusicSheet, current_absolute_timestamp: Fraction) -> f64 {
        let start = sheet.multi_expression(self.start_multi_expression);
        let continuous_absolute_start_timestamp = start.absolute_timestamp(sheet);
        let continuous_absolute_end_timestamp = match self.end_multi_expression {
            Some(end) => sheet.multi_expression(end).absolute_timestamp(sheet),
            None => {
                let measure = sheet.source_measure(start.source_measure);
                Fraction::plus(measure.absolute_timestamp, measure.duration)
            }
        };
        if current_absolute_timestamp.lt(&continuous_absolute_start_timestamp) {
            return -1.0;
        }
        if continuous_absolute_end_timestamp.lt(&current_absolute_timestamp) {
            return -2.0;
        }
        let interpolation_ratio = Fraction::minus(current_absolute_timestamp, continuous_absolute_start_timestamp)
            .real_value()
            / Fraction::minus(continuous_absolute_end_timestamp, continuous_absolute_start_timestamp).real_value();
        js_max(0.0, js_min(99.9, self.start_volume + (self.end_volume - self.start_volume) * interpolation_ratio))
    }

    pub fn is_wedge(&self) -> bool {
        self.label.is_empty()
    }

    fn set_type(&mut self) {
        if AbstractExpression::is_string_in_string_list(Self::LIST_CONTINUOUS_DYNAMIC_INCREASING, &self.label) {
            self.dynamic_type = Some(ContDynamicEnum::Crescendo);
        } else if AbstractExpression::is_string_in_string_list(Self::LIST_CONTINUOUS_DYNAMIC_DECREASING, &self.label) {
            self.dynamic_type = Some(ContDynamicEnum::Diminuendo);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ContDynamicEnum {
    Crescendo = 0,
    /// Diminuendo/decrescendo; MusicXML gives a falling wedge as `type="diminuendo"`.
    Diminuendo = 1,
}

impl ContDynamicEnum {
    /// `ContDynamicEnum[key]`.
    pub fn from_key(key: &str) -> Option<ContDynamicEnum> {
        match key {
            "crescendo" => Some(ContDynamicEnum::Crescendo),
            "diminuendo" => Some(ContDynamicEnum::Diminuendo),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::musical_score::voice_data::SourceMeasure;
    use crate::musical_score::voice_data::expressions::MultiExpression;

    #[test]
    fn label_sets_type() {
        let me = MultiExpressionIx::new(0);
        let m = SourceMeasureIx::new(0);
        let new = |label: &str| ContinuousDynamicExpression::new(None, PlacementEnum::Below, 1.0, m, -1.0, label, me);
        assert_eq!(new("Cresc.").dynamic_type, Some(ContDynamicEnum::Crescendo));
        assert_eq!(new("dim").dynamic_type, Some(ContDynamicEnum::Diminuendo));
        assert_eq!(new("dim. e rit.").dynamic_type, None);
        assert!(new("").is_wedge());
        assert!(!new("cresc.").is_wedge());
        assert!(ContinuousDynamicExpression::is_input_string_continuous_dynamic("DECR."));
        assert!(!ContinuousDynamicExpression::is_input_string_continuous_dynamic("poco cresc."));
    }

    #[test]
    fn interpolates_to_end_of_start_measure_when_open() {
        let mut sheet = MusicSheet::new();
        let mut measure = SourceMeasure::new(1);
        measure.duration = Fraction::of(1.0, 1.0);
        let m = sheet.add_measure(measure);
        let me = sheet.push_multi_expression(MultiExpression::new(m, Fraction::of(1.0, 2.0)));
        let mut cde = ContinuousDynamicExpression::new(None, PlacementEnum::Below, 1.0, m, 1.0, "", me);
        cde.start_volume = 40.0;
        cde.end_volume = 80.0;
        assert_eq!(cde.get_interpolated_dynamic(&sheet, Fraction::of(3.0, 4.0)), 60.0);
        assert_eq!(cde.get_interpolated_dynamic(&sheet, Fraction::of(1.0, 4.0)), -1.0);
        assert_eq!(cde.get_interpolated_dynamic(&sheet, Fraction::of(5.0, 4.0)), -2.0);
        cde.end_volume = 200.0;
        assert_eq!(cde.get_interpolated_dynamic(&sheet, Fraction::of(1.0, 1.0)), 99.9);
    }
}
