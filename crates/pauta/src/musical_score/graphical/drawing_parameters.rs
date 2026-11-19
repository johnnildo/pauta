//! Port of `src/MusicalScore/Graphical/DrawingParameters.ts` (OSMD 1.9.7).
//!
//! ALIAS: OSMD's `DrawingParameters.rules` is the shared `EngravingRules` object (`osmd.rules`)
//! and the setters write through to it. Here the rules are passed to every method that writes
//! them; the `Rules` getter/setter is left out. Flags OSMD leaves `undefined` until a preset sets
//! them are `false` (OSMD only tests their truthiness).

use crate::common::enums::{ColoringModes, DrawingParametersEnum};
use crate::musical_score::graphical::engraving_rules::EngravingRules;
use crate::musical_score::voice_data::expressions::PlacementEnum;

#[derive(Clone, Debug)]
pub struct DrawingParameters {
    drawing_parameters_enum: DrawingParametersEnum,
    pub draw_highlights: bool,
    pub draw_errors: bool,
    pub draw_selection_start_symbol: bool,
    pub draw_selection_end_symbol: bool,
    pub draw_cursors: bool,
    pub draw_activity_symbols: bool,
    pub draw_scroll_indicator: bool,
    pub draw_comments: bool,
    pub draw_marked_areas: bool,
    draw_title: bool,
    draw_subtitle: bool,
    draw_lyricist: bool,
    draw_composer: bool,
    draw_copyright: bool,
    pub draw_credits: bool,
    draw_part_names: bool,
    pub coloring_mode: Option<ColoringModes>,
    fingering_position: PlacementEnum,
    /// Draw notes set invisible (`print-object="no"`).
    pub draw_hidden_notes: bool,
}

impl DrawingParameters {
    /// `new DrawingParameters(drawingParameters, rules)`.
    pub fn new(drawing_parameters: DrawingParametersEnum, rules: &mut EngravingRules) -> DrawingParameters {
        let mut parameters = DrawingParameters {
            drawing_parameters_enum: drawing_parameters,
            draw_highlights: false,
            draw_errors: false,
            draw_selection_start_symbol: false,
            draw_selection_end_symbol: false,
            draw_cursors: true,
            draw_activity_symbols: false,
            draw_scroll_indicator: false,
            draw_comments: false,
            draw_marked_areas: false,
            draw_title: true,
            draw_subtitle: true,
            draw_lyricist: true,
            draw_composer: true,
            draw_copyright: false,
            draw_credits: true,
            draw_part_names: true,
            coloring_mode: None,
            fingering_position: PlacementEnum::Left,
            draw_hidden_notes: false,
        };
        parameters.set_drawing_parameters_enum(drawing_parameters, rules);
        parameters
    }

    /// Sets the mode and the flags that go with it.
    pub fn set_drawing_parameters_enum(
        &mut self,
        drawing_parameters_enum: DrawingParametersEnum,
        rules: &mut EngravingRules,
    ) {
        self.drawing_parameters_enum = drawing_parameters_enum;
        match drawing_parameters_enum {
            DrawingParametersEnum::Allon => self.set_for_all_on(rules),
            DrawingParametersEnum::Thumbnail => self.set_for_thumbnail(),
            DrawingParametersEnum::Leadsheet => self.set_for_leadsheet(),
            DrawingParametersEnum::Compact => self.set_for_compact_mode(rules),
            DrawingParametersEnum::Compacttight => self.set_for_compact_tight_mode(rules),
            DrawingParametersEnum::Default | DrawingParametersEnum::Preview => self.set_for_default(rules),
        }
    }

    pub fn drawing_parameters_enum(&self) -> DrawingParametersEnum {
        self.drawing_parameters_enum
    }

    pub fn set_for_all_on(&mut self, rules: &mut EngravingRules) {
        self.draw_highlights = true;
        self.draw_errors = true;
        self.draw_selection_start_symbol = true;
        self.draw_selection_end_symbol = true;
        self.draw_cursors = true;
        self.draw_activity_symbols = true;
        self.draw_scroll_indicator = true;
        self.draw_comments = true;
        self.draw_marked_areas = true;
        self.set_draw_title(true, rules);
        self.set_draw_subtitle(true, rules);
        self.set_draw_composer(true, rules);
        self.set_draw_lyricist(true, rules);
        self.draw_credits = true;
        self.set_draw_part_names(true, rules);
        self.draw_hidden_notes = true;
        rules.compact_mode = false;
    }

    pub fn set_for_default(&mut self, rules: &mut EngravingRules) {
        rules.load_default_values();
        self.set_for_all_on(rules);
        self.draw_hidden_notes = false;
    }

    /// OSMD sets `drawSelectionStartSymbol` twice and leaves the end symbol as it was.
    pub fn set_for_thumbnail(&mut self) {
        self.draw_highlights = false;
        self.draw_errors = false;
        self.draw_selection_start_symbol = false;
        self.draw_selection_start_symbol = false;
        self.draw_cursors = false;
        self.draw_activity_symbols = false;
        self.draw_scroll_indicator = false;
        self.draw_comments = true;
        self.draw_marked_areas = true;
        self.draw_hidden_notes = false;
    }

    pub fn set_for_compact_mode(&mut self, rules: &mut EngravingRules) {
        rules.compact_mode = true;
        self.set_draw_credits(false, rules);
        self.draw_hidden_notes = false;
    }

    pub fn set_for_compact_tight_mode(&mut self, rules: &mut EngravingRules) {
        self.set_for_compact_mode(rules);
        self.set_draw_part_names(false, rules);
        rules.voice_spacing_multiplier_vexflow = 0.65;
        rules.voice_spacing_addend_vexflow = 2.0;
        rules.min_sky_bottom_dist_between_staves = 1.0;
        rules.min_sky_bottom_dist_between_systems = 1.0;
        rules.between_staff_distance = 2.5;
        rules.staff_distance = 3.5;
        rules.minimum_distance_between_systems = 1.0;
        rules.page_bottom_margin = 0.0;
        rules.page_left_margin = 2.0;
        rules.page_right_margin = 2.0;
    }

    pub fn set_for_leadsheet(&mut self) {
        self.draw_highlights = false;
        self.draw_errors = false;
        self.draw_selection_start_symbol = true;
        self.draw_selection_end_symbol = true;
        self.draw_cursors = true;
        self.draw_activity_symbols = false;
        self.draw_scroll_indicator = true;
        self.draw_comments = true;
        self.draw_marked_areas = true;
    }

    pub fn draw_credits(&self) -> bool {
        self.draw_credits
    }

    /// Also sets composer, title, subtitle, lyricist and copyright.
    pub fn set_draw_credits(&mut self, value: bool, rules: &mut EngravingRules) {
        self.draw_credits = value;
        self.set_draw_composer(value, rules);
        self.set_draw_title(value, rules);
        self.set_draw_subtitle(value, rules);
        self.set_draw_lyricist(value, rules);
        self.set_draw_copyright(value, rules);
    }

    pub fn draw_title(&self) -> bool {
        self.draw_title
    }

    /// Disabling the title disables the subtitle.
    pub fn set_draw_title(&mut self, value: bool, rules: &mut EngravingRules) {
        self.draw_title = value;
        rules.render_title = value;
        if !value {
            self.set_draw_subtitle(false, rules);
        }
    }

    pub fn draw_subtitle(&self) -> bool {
        self.draw_subtitle
    }

    /// Enabling the subtitle enables the title.
    pub fn set_draw_subtitle(&mut self, value: bool, rules: &mut EngravingRules) {
        self.draw_subtitle = value;
        rules.render_subtitle = value;
        if value {
            self.set_draw_title(true, rules);
        }
    }

    pub fn draw_composer(&self) -> bool {
        self.draw_composer
    }

    pub fn set_draw_composer(&mut self, value: bool, rules: &mut EngravingRules) {
        self.draw_composer = value;
        rules.render_composer = value;
    }

    pub fn draw_lyricist(&self) -> bool {
        self.draw_lyricist
    }

    pub fn set_draw_lyricist(&mut self, value: bool, rules: &mut EngravingRules) {
        self.draw_lyricist = value;
        rules.render_lyricist = value;
    }

    pub fn draw_copyright(&self) -> bool {
        self.draw_copyright
    }

    pub fn set_draw_copyright(&mut self, value: bool, rules: &mut EngravingRules) {
        self.draw_copyright = value;
        rules.render_copyright = value;
    }

    pub fn draw_part_names(&self) -> bool {
        self.draw_part_names
    }

    /// Disabling part names disables part abbreviations.
    pub fn set_draw_part_names(&mut self, value: bool, rules: &mut EngravingRules) {
        self.draw_part_names = value;
        rules.render_part_names = value;
        if !rules.render_part_names {
            rules.render_part_abbreviations = false;
        }
    }

    pub fn fingering_position(&self) -> PlacementEnum {
        self.fingering_position
    }

    pub fn set_fingering_position(&mut self, value: PlacementEnum, rules: &mut EngravingRules) {
        self.fingering_position = value;
        rules.fingering_position = value;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_turns_everything_on_but_hidden_notes() {
        let mut rules = EngravingRules { compact_mode: true, staff_distance: 99.0, ..Default::default() };
        let p = DrawingParameters::new(DrawingParametersEnum::Default, &mut rules);
        assert!(p.draw_highlights && p.draw_selection_end_symbol && p.draw_title() && p.draw_part_names());
        assert!(!p.draw_hidden_notes);
        assert!(!p.draw_copyright());
        assert!(!rules.compact_mode);
        // loadDefaultValues reset the rules
        assert_eq!(rules.staff_distance, EngravingRules::default().staff_distance);
    }

    #[test]
    fn compact_tight_turns_off_credits_and_tightens_rules() {
        let mut rules = EngravingRules::default();
        let p = DrawingParameters::new(DrawingParametersEnum::Compacttight, &mut rules);
        assert!(rules.compact_mode);
        assert!(!p.draw_credits() && !p.draw_title() && !p.draw_subtitle() && !p.draw_composer());
        assert!(!rules.render_title && !rules.render_part_names && !rules.render_part_abbreviations);
        assert_eq!((rules.staff_distance, rules.between_staff_distance, rules.page_left_margin), (3.5, 2.5, 2.0));
        assert_eq!(rules.voice_spacing_multiplier_vexflow, 0.65);
        // set from the constructor directly: flags no preset touched stay off
        assert!(!p.draw_highlights && p.draw_cursors);
    }

    #[test]
    fn title_and_subtitle_depend_on_each_other() {
        let mut rules = EngravingRules::default();
        let mut p = DrawingParameters::new(DrawingParametersEnum::Allon, &mut rules);
        assert!(p.draw_hidden_notes);
        p.set_draw_title(false, &mut rules);
        assert!(!p.draw_subtitle() && !rules.render_subtitle);
        p.set_draw_subtitle(true, &mut rules);
        assert!(p.draw_title() && rules.render_title);
    }

    #[test]
    fn thumbnail_leaves_the_selection_end_symbol() {
        let mut rules = EngravingRules::default();
        let mut p = DrawingParameters::new(DrawingParametersEnum::Allon, &mut rules);
        p.set_drawing_parameters_enum(DrawingParametersEnum::Thumbnail, &mut rules);
        assert!(!p.draw_selection_start_symbol && p.draw_selection_end_symbol && !p.draw_cursors);
        p.set_drawing_parameters_enum(DrawingParametersEnum::Leadsheet, &mut rules);
        assert!(p.draw_selection_start_symbol && !p.draw_activity_symbols);
    }
}
