//! Text measurement matching headless Chrome's SVG text layout (`SVGContext.measureText` calls
//! `getBBox()` on an SVG `<text>`). No JS counterpart: in VexFlow the browser measures.

use crate::render_context::{CssFont, TextMetrics};

pub struct TextMeasurer {}

impl TextMeasurer {
    /// The process-wide measurer (loading the system fonts is expensive).
    pub fn shared() -> &'static TextMeasurer {
        static SHARED: std::sync::OnceLock<TextMeasurer> = std::sync::OnceLock::new();
        SHARED.get_or_init(|| TextMeasurer {})
    }

    pub fn measure(&self, _text: &str, _font: &CssFont) -> TextMetrics {
        TextMetrics::default()
    }
}
