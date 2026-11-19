//! Port of `src/MusicalScore/VoiceData/HelperObjects/DynamicsContainer.ts` (OSMD 1.9.7).

use std::cmp::Ordering;

use crate::common::data_objects::Fraction;
use crate::musical_score::ix::*;
use crate::musical_score::music_sheet::MusicSheet;

/// A dynamic expression (continuous or instantaneous) with its staff.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DynamicsContainer {
    pub continuous_dynamic_expression: Option<ContinuousDynamicExpressionIx>,
    pub instantaneous_dynamic_expression: Option<InstantaneousDynamicExpressionIx>,
    pub staff_number: usize,
}

/// The constructor argument `ContinuousDynamicExpression | InstantaneousDynamicExpression`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DynamicExpressionRef {
    Continuous(ContinuousDynamicExpressionIx),
    Instantaneous(InstantaneousDynamicExpressionIx),
}

impl DynamicsContainer {
    pub fn new(dynamic_expression: DynamicExpressionRef, staff_number: usize) -> Self {
        let (continuous, instantaneous) = match dynamic_expression {
            DynamicExpressionRef::Continuous(c) => (Some(c), None),
            DynamicExpressionRef::Instantaneous(i) => (None, Some(i)),
        };
        DynamicsContainer {
            continuous_dynamic_expression: continuous,
            instantaneous_dynamic_expression: instantaneous,
            staff_number,
        }
    }

    pub fn compare(sheet: &MusicSheet, a: &DynamicsContainer, b: &DynamicsContainer) -> Ordering {
        a.par_absolute_timestamp(sheet).compare_to(&b.par_absolute_timestamp(sheet))
    }

    pub fn par_multi_expression(&self, sheet: &MusicSheet) -> Option<MultiExpressionIx> {
        if let Some(c) = self.continuous_dynamic_expression {
            return Some(sheet.continuous_dynamic_expression(c).start_multi_expression);
        }
        if let Some(i) = self.instantaneous_dynamic_expression {
            return Some(sheet.instantaneous_dynamic_expression(i).parent_multi_expression);
        }
        None
    }

    /// `parMultiExpression().AbsoluteTimestamp`.
    pub fn par_absolute_timestamp(&self, sheet: &MusicSheet) -> Fraction {
        let me = self.par_multi_expression(sheet).expect("DynamicsContainer without expression");
        sheet.multi_expression(me).absolute_timestamp(sheet)
    }
}
