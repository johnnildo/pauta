//! Port of `src/MusicalScore/VoiceData/Expressions/MultiTempoExpression.ts` (OSMD 1.9.7).

use std::cmp::Ordering;

use crate::common::data_objects::Fraction;
use crate::common::enums::FontStyles;
use crate::musical_score::ix::*;
use crate::musical_score::music_sheet::MusicSheet;
use crate::musical_score::voice_data::expressions::abstract_expression::PlacementEnum;
use crate::musical_score::voice_data::expressions::abstract_tempo_expression::AbstractTempoExpression;

/// An `AbstractTempoExpression`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AbstractTempoExpressionRef {
    Instantaneous(InstantaneousTempoExpressionIx),
    Continuous(ContinuousTempoExpressionIx),
}

impl AbstractTempoExpressionRef {
    pub fn base<'a>(&self, sheet: &'a MusicSheet) -> &'a AbstractTempoExpression {
        match *self {
            AbstractTempoExpressionRef::Instantaneous(e) => &sheet.instantaneous_tempo_expression(e).base,
            AbstractTempoExpressionRef::Continuous(e) => &sheet.continuous_tempo_expression(e).base,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TempoExpressionEntry {
    pub prefix: String,
    pub expression: AbstractTempoExpressionRef,
    pub label: Option<String>,
}

#[derive(Clone, Debug)]
pub struct MultiTempoExpression {
    pub timestamp: Fraction,
    /// `SourceMeasureParent`.
    pub source_measure: SourceMeasureIx,
    pub instantaneous_tempo: Option<InstantaneousTempoExpressionIx>,
    pub continuous_tempo: Option<ContinuousTempoExpressionIx>,
    /// `EntriesList`.
    pub expressions: Vec<TempoExpressionEntry>,
    pub combined_expressions_text: Option<String>,
}

impl MultiTempoExpression {
    pub fn new(source_measure: SourceMeasureIx, timestamp: Fraction) -> Self {
        MultiTempoExpression {
            timestamp,
            source_measure,
            instantaneous_tempo: None,
            continuous_tempo: None,
            expressions: Vec::new(),
            combined_expressions_text: None,
        }
    }

    pub fn absolute_timestamp(&self, sheet: &MusicSheet) -> Fraction {
        Fraction::plus(sheet.source_measure(self.source_measure).absolute_timestamp, self.timestamp)
    }

    pub fn get_placement_of_first_entry(&self, sheet: &MusicSheet) -> PlacementEnum {
        self.expressions.first().map_or(PlacementEnum::Above, |e| e.expression.base(sheet).placement())
    }

    /// Panics without entries, where OSMD reads `expressions[0].Expression` of undefined.
    pub fn get_fontstyle_of_first_entry(&self) -> FontStyles {
        match self.expressions.first().expect("MultiTempoExpression without entries").expression {
            AbstractTempoExpressionRef::Instantaneous(_) => FontStyles::Bold,
            AbstractTempoExpressionRef::Continuous(_) => FontStyles::Italic,
        }
    }

    /// Ignored when an entry with the same label (undefined for metronome marks) exists.
    pub fn add_expression(
        sheet: &mut MusicSheet,
        this: MultiTempoExpressionIx,
        abstract_tempo_expression: AbstractTempoExpressionRef,
        prefix: &str,
    ) {
        let label = abstract_tempo_expression.base(sheet).label.clone();
        let mte = sheet.multi_tempo_expression_mut(this);
        if mte.expressions.iter().any(|e| e.label == label) {
            return;
        }
        match abstract_tempo_expression {
            AbstractTempoExpressionRef::Instantaneous(e) => mte.instantaneous_tempo = Some(e),
            AbstractTempoExpressionRef::Continuous(e) => mte.continuous_tempo = Some(e),
        }
        mte.expressions.push(TempoExpressionEntry {
            prefix: prefix.to_string(),
            expression: abstract_tempo_expression,
            label,
        });
    }

    /// By the in-measure timestamp; NaN compares equal.
    pub fn compare_to(&self, other: &MultiTempoExpression) -> Ordering {
        let (a, b) = (self.timestamp.real_value(), other.timestamp.real_value());
        if a > b {
            Ordering::Greater
        } else if a < b {
            Ordering::Less
        } else {
            Ordering::Equal
        }
    }

    pub fn clear_instantaneous_tempo(&mut self) {
        self.instantaneous_tempo = None;
    }

    pub fn clear_continuous_tempo(&mut self) {
        self.continuous_tempo = None;
    }
}
