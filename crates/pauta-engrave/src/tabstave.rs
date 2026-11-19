//! Port of `src/tabstave.js` (VexFlow 1.2.93 + OSMD VexFlowPatch).
//!
//! A TabStave is a [`Stave`] with other default options whose `tab` flag moves
//! `getYForGlyphs` (see [`Stave::get_y_for_glyphs`]).

use crate::stave::{Stave, StaveOptions};

pub struct TabStave;

impl TabStave {
    /// The defaults a TabStave merges its options into: the stave defaults with 13 px line
    /// spacing, 6 lines and the top text on line 1. Callers override fields with
    /// `StaveOptions { .., ..TabStave::default_options() }`.
    pub fn default_options() -> StaveOptions {
        StaveOptions { spacing_between_lines_px: 13.0, num_lines: 6.0, top_text_position: 1.0, ..StaveOptions::default() }
    }

    /// `new TabStave(x, y, width, options)`.
    #[allow(clippy::new_ret_no_self)]
    pub fn new(x: f64, y: f64, width: f64, options: StaveOptions) -> Stave {
        let mut stave = Stave::new(x, y, width, options);
        stave.element.set_attribute("type", "TabStave");
        stave.tab = true;
        stave
    }

    /// Deprecated in VexFlow.
    pub fn add_tab_glyph(stave: &mut Stave) -> &mut Stave {
        stave.add_clef("tab", None, None, None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glyphs_sit_between_the_middle_lines() {
        let stave = TabStave::new(10.0, 10.0, 300.0, TabStave::default_options());
        assert_eq!(stave.get_num_lines(), 6.0);
        assert_eq!(stave.get_y_for_glyphs(), stave.get_y_for_line(2.5));
        assert_eq!(stave.element.get_attribute("type"), Some("TabStave"));
    }
}
