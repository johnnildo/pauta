//! Port of `src/OpenSheetMusicDisplay/OSMDOptions.ts` (OSMD 1.9.7).
//!
//! Left out, being render-backend or DOM only: `BackendType`, `OSMDOptions.BackendTypeFromString`
//! and the `backend` and `autoResize` options. Optional interface members are `Option`s.

use crate::common::enums::{ColoringModes, DrawingParametersEnum, FontStyles};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CursorType {
    Standard = 0,
    ThinLeft = 1,
    ShortThinTopLeft = 2,
    CurrentArea = 3,
    CurrentAreaLeft = 4,
}

/// Options for the OpenSheetMusicDisplay constructor and `setOptions()`. None are mandatory.
#[derive(Clone, Debug, Default)]
pub struct IOSMDOptions {
    pub align_rests: Option<AlignRestOption>,
    pub auto_beam: Option<bool>,
    pub auto_beam_options: Option<AutoBeamOptions>,
    pub coloring_mode: Option<ColoringModes>,
    pub coloring_set_custom: Option<Vec<String>>,
    pub coloring_enabled: Option<bool>,
    pub color_stems_like_noteheads: Option<bool>,
    pub dark_mode: Option<bool>,
    pub default_color_music: Option<String>,
    pub default_color_notehead: Option<String>,
    pub default_color_stem: Option<String>,
    pub default_color_rest: Option<String>,
    pub default_color_label: Option<String>,
    pub default_color_title: Option<String>,
    pub default_font_family: Option<String>,
    pub default_font_style: Option<FontStyles>,
    pub disable_cursor: Option<bool>,
    pub follow_cursor: Option<bool>,
    /// `string | DrawingParametersEnum`; the enum is a string enum, so both are strings here.
    pub drawing_parameters: Option<String>,
    pub draw_credits: Option<bool>,
    pub draw_title: Option<bool>,
    pub draw_subtitle: Option<bool>,
    pub draw_composer: Option<bool>,
    pub draw_lyricist: Option<bool>,
    pub draw_metronome_marks: Option<bool>,
    pub draw_part_names: Option<bool>,
    pub draw_part_abbreviations: Option<bool>,
    pub draw_measure_numbers: Option<bool>,
    pub draw_measure_numbers_only_at_system_start: Option<bool>,
    pub draw_time_signatures: Option<bool>,
    pub measure_number_interval: Option<f64>,
    pub use_xml_measure_numbers: Option<bool>,
    pub draw_fingerings: Option<bool>,
    pub fingering_position: Option<String>,
    pub fingering_inside_stafflines: Option<bool>,
    pub draw_hidden_notes: Option<bool>,
    pub draw_lyrics: Option<bool>,
    pub draw_slurs: Option<bool>,
    pub draw_up_to_measure_number: Option<f64>,
    pub draw_up_to_system_number: Option<f64>,
    pub draw_up_to_page_number: Option<f64>,
    pub draw_from_measure_number: Option<f64>,
    pub fill_empty_measures_with_whole_rest: Option<FillEmptyMeasuresWithWholeRests>,
    pub set_wanted_stem_direction_by_xml: Option<bool>,
    pub tuplets_ratioed: Option<bool>,
    pub tuplets_bracketed: Option<bool>,
    pub triplets_bracketed: Option<bool>,
    pub page_format: Option<String>,
    pub page_background_color: Option<String>,
    pub render_single_horizontal_staffline: Option<bool>,
    pub new_system_from_xml: Option<bool>,
    pub new_system_from_new_page_in_xml: Option<bool>,
    pub new_page_from_xml: Option<bool>,
    pub on_xml_read: Option<fn(&str) -> String>,
    pub percussion_one_line_cutoff: Option<f64>,
    pub percussion_force_voices_one_line_cutoff: Option<f64>,
    pub spacing_factor_softmax: Option<f64>,
    pub spacing_between_text_lines: Option<f64>,
    pub stretch_last_system_line: Option<bool>,
    pub auto_generate_multiple_rest_measures_from_rest_measures: Option<bool>,
    pub cursors_options: Option<Vec<CursorOptions>>,
    pub preferred_sky_bottom_line_batch_calculator_backend: Option<SkyBottomLineBatchCalculatorBackendType>,
    pub sky_bottom_line_batch_min_measures: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AlignRestOption {
    Never = 0,
    Always = 1,
    Auto = 2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FillEmptyMeasuresWithWholeRests {
    No = 0,
    YesVisible = 1,
    YesInvisible = 2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SkyBottomLineBatchCalculatorBackendType {
    Plain = 0,
    WebGL = 1,
}

pub struct OSMDOptions;

impl OSMDOptions {
    /// The default options (`autoResize: true` and `backend: "svg"` are left out).
    pub fn osmd_options_standard() -> IOSMDOptions {
        IOSMDOptions {
            drawing_parameters: Some(DrawingParametersEnum::Default.as_str().to_string()),
            ..IOSMDOptions::default()
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct AutoBeamOptions {
    pub beam_rests: Option<bool>,
    pub beam_middle_rests_only: Option<bool>,
    pub maintain_stem_directions: Option<bool>,
    /// Fractions `[numerator, denominator]` to beam within a measure.
    pub groups: Option<Vec<Vec<f64>>>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CursorOptions {
    pub r#type: CursorType,
    pub color: String,
    /// 0.0 transparent to 1.0 opaque.
    pub alpha: f64,
    pub follow: bool,
}
