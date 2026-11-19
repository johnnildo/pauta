//! Port of `src/Common/DataObjects/MusicSheetErrors.ts` (OSMD 1.9.7).

use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MusicSheetErrors {
    /// By measure number (integer keys, so ascending).
    pub measure_errors: BTreeMap<usize, Vec<String>>,
    errors: Vec<String>,
    temp_errors: Vec<String>,
}

impl MusicSheetErrors {
    pub fn finalize_measure(&mut self, measure_number: usize) {
        let temp = std::mem::take(&mut self.temp_errors);
        self.measure_errors.entry(measure_number).or_default().extend(temp);
    }

    pub fn push_measure_error(&mut self, error_msg: impl Into<String>) {
        self.temp_errors.push(error_msg.into());
    }

    pub fn push(&mut self, error_msg: impl Into<String>) {
        self.errors.push(error_msg.into());
    }

    pub fn errors(&self) -> &[String] {
        &self.errors
    }
}
