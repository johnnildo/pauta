//! Port of `src/MusicalScore/Graphical/SkyBottomLineCalculationResult.ts` (OSMD 1.9.7).

/// A skyline and a bottomline for one measure.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SkyBottomLineCalculationResult {
    pub sky_line: Vec<f64>,
    pub bottom_line: Vec<f64>,
}

impl SkyBottomLineCalculationResult {
    pub fn new(sky_line: Vec<f64>, bottom_line: Vec<f64>) -> Self {
        SkyBottomLineCalculationResult { sky_line, bottom_line }
    }
}
