//! Port of `src/MusicalScore/Graphical/VexFlow/VexFlowTextMeasurer.ts` (OSMD 1.9.7).
//!
//! OSMD measures label text on a 2D canvas: `context.font = VexFlowConverter.font(...)`, then
//! `measureText(text).width / fontSize`. The canvas width is the advance sum of the shaped text,
//! which pauta-engrave's [`TextMeasurer::advance_width`] reproduces with the fonts Chrome uses.
//! `rules.DefaultFontFamily` is copied at construction (callers that know the live rules pass
//! the family, see `GraphicalLabel`).

use pauta_engrave::render_context::CssFont;
use pauta_engrave::text_measurer::TextMeasurer;

use crate::common::enums::{FontStyles, Fonts};
use crate::musical_score::graphical::engraving_rules::EngravingRules;
use crate::musical_score::graphical::vex_flow::vex_flow_converter;
use crate::musical_score::interfaces::ITextMeasurer;

pub struct VexFlowTextMeasurer {
    pub font_size: f64,
    pub font_size_standard: f64,
    default_font_family: String,
    measurer: &'static TextMeasurer,
}

impl VexFlowTextMeasurer {
    pub fn new(rules: &EngravingRules) -> VexFlowTextMeasurer {
        VexFlowTextMeasurer {
            font_size: 20.0,
            font_size_standard: 20.0,
            default_font_family: rules.default_font_family.clone(),
            measurer: TextMeasurer::shared(),
        }
    }
}

/// The CSS font a canvas parses from `"style weight Npx 'family'"` (what
/// `VexFlowConverter.font` builds).
fn css_font(font: &str) -> CssFont {
    let mut parts = font.splitn(4, ' ');
    let style = parts.next().unwrap_or("normal").to_string();
    let weight = parts.next().unwrap_or("normal").to_string();
    let size = parts.next().unwrap_or("10px").to_string();
    let family = parts.next().unwrap_or("").to_string();
    CssFont { family, size, weight, style }
}

impl ITextMeasurer for VexFlowTextMeasurer {
    fn font_size(&self) -> f64 {
        self.font_size
    }

    fn font_size_standard(&self) -> f64 {
        self.font_size_standard
    }

    fn compute_text_width_to_height_ratio(
        &self,
        text: &str,
        font: Option<Fonts>,
        style: Option<FontStyles>,
        font_family: Option<&str>,
        font_size: Option<f64>,
    ) -> f64 {
        let font_size = font_size.unwrap_or(self.font_size);
        let css = vex_flow_converter::font_with_default_family(
            font_size,
            style.unwrap_or(FontStyles::Regular),
            font.unwrap_or(Fonts::TimesNewRoman),
            &self.default_font_family,
            font_family,
        );
        self.measurer.advance_width(text, &css_font(&css)) / font_size
    }

    fn set_font_size(&mut self, font_size: f64) -> f64 {
        self.font_size = font_size;
        font_size
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_the_converter_font_string() {
        let f = css_font("italic bold 20px 'Times New Roman'");
        assert_eq!(
            (f.style.as_str(), f.weight.as_str(), f.size.as_str(), f.family.as_str()),
            ("italic", "bold", "20px", "'Times New Roman'")
        );
        assert_eq!(f.size_px(), 20.0);
    }
}
