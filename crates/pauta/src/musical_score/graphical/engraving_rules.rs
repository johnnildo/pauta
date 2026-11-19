//! Port of `src/MusicalScore/Graphical/EngravingRules.ts` (OSMD 1.9.7). STUB: only the
//! settings the reader and cursor read so far; replaced by the full port.

#[derive(Clone, Debug)]
pub struct EngravingRules {
    pub sheet_composer_subtitle_use_legacy_parsing: bool,
    pub percussion_xml_display_step_note_value_shift: i32,
    pub new_part_and_system_after_final_barline: bool,
    pub tuplets_ratioed: bool,
    pub tuplets_ratioed_use_xml_value: bool,
    pub cursor_ignore_repetitions: bool,
    pub max_measure_to_draw_index: f64,
    pub max_measure_to_draw_number: f64,
    pub min_measure_to_draw_index: f64,
    pub min_measure_to_draw_number: f64,
    pub use_xml_measure_numbers: bool,
    pub render_multiple_rest_measures: bool,
    pub use_interpolated_tempo_for_accelerando_etc: bool,
}

impl Default for EngravingRules {
    fn default() -> Self {
        EngravingRules {
            sheet_composer_subtitle_use_legacy_parsing: false,
            percussion_xml_display_step_note_value_shift: 0,
            new_part_and_system_after_final_barline: false,
            tuplets_ratioed: false,
            tuplets_ratioed_use_xml_value: true,
            cursor_ignore_repetitions: false,
            max_measure_to_draw_index: f64::MAX,
            max_measure_to_draw_number: f64::MAX,
            min_measure_to_draw_index: 0.0,
            min_measure_to_draw_number: 0.0,
            use_xml_measure_numbers: true,
            render_multiple_rest_measures: true,
            use_interpolated_tempo_for_accelerando_etc: false,
        }
    }
}
