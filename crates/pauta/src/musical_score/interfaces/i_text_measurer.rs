//! Port of `src/MusicalScore/Interfaces/ITextMeasurer.ts` (OSMD 1.9.7): the text measurer the
//! graphical layer asks for label widths. Phase B implements it on pauta-engrave's
//! `TextMeasurer` (OSMD's `VexFlowTextMeasurer`).

use crate::common::enums::{FontStyles, Fonts};

pub trait ITextMeasurer {
    fn font_size(&self) -> f64;
    fn font_size_standard(&self) -> f64;
    /// Width of `text` divided by the font height.
    fn compute_text_width_to_height_ratio(
        &self,
        text: &str,
        font: Option<Fonts>,
        style: Option<FontStyles>,
        font_family: Option<&str>,
        font_size: Option<f64>,
    ) -> f64;
    fn set_font_size(&mut self, font_size: f64) -> f64;
}
