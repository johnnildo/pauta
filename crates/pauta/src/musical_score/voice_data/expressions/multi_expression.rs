//! Port of `src/MusicalScore/VoiceData/Expressions/MultiExpression.ts` (OSMD 1.9.7).
//!
//! The entries' `AbstractExpression` is an [`ExpressionRef`] to one of the four expression
//! kinds OSMD ever adds.

use std::cmp::Ordering;

use crate::common::data_objects::Fraction;
use crate::common::enums::FontStyles;
use crate::musical_score::ix::*;
use crate::musical_score::music_sheet::MusicSheet;
use crate::musical_score::voice_data::expressions::abstract_expression::{AbstractExpression, PlacementEnum};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ExpressionRef {
    InstantaneousDynamic(InstantaneousDynamicExpressionIx),
    ContinuousDynamic(ContinuousDynamicExpressionIx),
    Mood(MoodExpressionIx),
    Unknown(UnknownExpressionIx),
}

impl ExpressionRef {
    pub fn base<'a>(&self, sheet: &'a MusicSheet) -> &'a AbstractExpression {
        match *self {
            ExpressionRef::InstantaneousDynamic(e) => &sheet.instantaneous_dynamic_expression(e).base,
            ExpressionRef::ContinuousDynamic(e) => &sheet.continuous_dynamic_expression(e).base,
            ExpressionRef::Mood(e) => &sheet.mood_expression(e).base,
            ExpressionRef::Unknown(e) => &sheet.unknown_expression(e).base,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct MultiExpressionEntry {
    pub prefix: String,
    pub expression: ExpressionRef,
    pub label: String,
}

#[derive(Clone, Debug)]
pub struct MultiExpression {
    /// `SourceMeasureParent`.
    pub source_measure: SourceMeasureIx,
    pub staff_number: Option<f64>,
    pub timestamp: Fraction,
    pub end_offset_fraction: Option<Fraction>,
    /// The XML `number` attribute (e.g. of a wedge), used to pair start and stop.
    pub number_xml: Option<f64>,
    pub instantaneous_dynamic: Option<InstantaneousDynamicExpressionIx>,
    pub ending_continuous_dynamic: Option<ContinuousDynamicExpressionIx>,
    pub starting_continuous_dynamic: Option<ContinuousDynamicExpressionIx>,
    pub unknown_list: Vec<UnknownExpressionIx>,
    pub mood_list: Vec<MoodExpressionIx>,
    /// `EntriesList`.
    pub expressions: Vec<MultiExpressionEntry>,
    pub combined_expressions_text: Option<String>,
    pub octave_shift_start: Option<OctaveShiftIx>,
    pub octave_shift_end: Option<OctaveShiftIx>,
    pub pedal_start: Option<PedalIx>,
    pub pedal_end: Option<PedalIx>,
}

impl MultiExpression {
    pub fn new(source_measure: SourceMeasureIx, timestamp: Fraction) -> Self {
        MultiExpression {
            source_measure,
            staff_number: None,
            timestamp,
            end_offset_fraction: None,
            number_xml: None,
            instantaneous_dynamic: None,
            ending_continuous_dynamic: None,
            starting_continuous_dynamic: None,
            unknown_list: Vec::new(),
            mood_list: Vec::new(),
            expressions: Vec::new(),
            combined_expressions_text: None,
            octave_shift_start: None,
            octave_shift_end: None,
            pedal_start: None,
            pedal_end: None,
        }
    }

    pub fn absolute_timestamp(&self, sheet: &MusicSheet) -> Fraction {
        Fraction::plus(self.timestamp, sheet.source_measure(self.source_measure).absolute_timestamp)
    }

    pub fn get_placement_of_first_entry(&self, sheet: &MusicSheet) -> PlacementEnum {
        self.expressions.first().map_or(PlacementEnum::Above, |e| e.expression.base(sheet).placement)
    }

    pub fn get_fontstyle_of_first_entry(&self, sheet: &MusicSheet) -> FontStyles {
        match self.expressions.first().map(|e| e.expression) {
            Some(ExpressionRef::ContinuousDynamic(_) | ExpressionRef::Mood(_)) => FontStyles::Italic,
            Some(ExpressionRef::Unknown(u)) => sheet.unknown_expression(u).font_style.unwrap_or(FontStyles::Regular),
            _ => FontStyles::Regular,
        }
    }

    pub fn get_color_xml_of_first_entry(&self, sheet: &MusicSheet) -> Option<String> {
        self.expressions.first().and_then(|e| e.expression.base(sheet).color_xml.clone())
    }

    pub fn add_expression(sheet: &mut MusicSheet, this: MultiExpressionIx, abstract_expression: ExpressionRef, prefix: &str) {
        match abstract_expression {
            ExpressionRef::InstantaneousDynamic(e) => {
                if let Some(old) = sheet.multi_expression(this).instantaneous_dynamic {
                    sheet
                        .multi_expression_mut(this)
                        .remove_expression_from_entry_list(ExpressionRef::InstantaneousDynamic(old));
                }
                sheet.multi_expression_mut(this).instantaneous_dynamic = Some(e);
                sheet.instantaneous_dynamic_expression_mut(e).parent_multi_expression = this;
            }
            ExpressionRef::ContinuousDynamic(e) => sheet.multi_expression_mut(this).starting_continuous_dynamic = Some(e),
            ExpressionRef::Mood(e) => sheet.multi_expression_mut(this).mood_list.push(e),
            ExpressionRef::Unknown(e) => sheet.multi_expression_mut(this).unknown_list.push(e),
        }
        Self::add_expression_to_entry_list(sheet, this, abstract_expression, prefix);
    }

    /// By the in-measure timestamp; NaN compares equal.
    pub fn compare_to(&self, other: &MultiExpression) -> Ordering {
        let (a, b) = (self.timestamp.real_value(), other.timestamp.real_value());
        if a > b {
            Ordering::Greater
        } else if a < b {
            Ordering::Less
        } else {
            Ordering::Equal
        }
    }

    fn add_expression_to_entry_list(sheet: &mut MusicSheet, this: MultiExpressionIx, expression: ExpressionRef, prefix: &str) {
        let label = match expression {
            ExpressionRef::ContinuousDynamic(e) => sheet.continuous_dynamic_expression(e).label().to_string(),
            ExpressionRef::Mood(e) => sheet.mood_expression(e).label.clone(),
            ExpressionRef::Unknown(e) => sheet.unknown_expression(e).label.clone(),
            ExpressionRef::InstantaneousDynamic(_) => String::new(),
        };
        sheet.multi_expression_mut(this).expressions.push(MultiExpressionEntry {
            prefix: prefix.to_string(),
            expression,
            label,
        });
    }

    fn remove_expression_from_entry_list(&mut self, expression: ExpressionRef) {
        if let Some(idx) = self.expressions.iter().position(|e| e.expression == expression) {
            self.expressions.remove(idx);
        }
    }
}
