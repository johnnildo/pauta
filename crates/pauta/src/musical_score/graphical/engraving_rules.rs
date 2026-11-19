//! Port of `src/MusicalScore/Graphical/EngravingRules.ts` (OSMD 1.9.7).
//!
//! Fields follow the TS declaration order, defaults the order of `loadDefaultValues`.
//! `NoteToGraphicalNoteMap` maps a note's object id to a graphical-note handle (`usize`)
//! that the layout stream defines; `GNote` returns that handle. Settings that OSMD leaves
//! `undefined` by default, or checks for `undefined`, are `Option`s; colours are `Option`
//! throughout. There is no browser, so `setPreferredSkyBottomLineBackendAutomatically` sees
//! an empty `navigator.vendor` and `userAgent`.

use indexmap::IndexMap;

use crate::common::data_objects::AccidentalEnum;
use crate::common::enums::{ColoringModes, FontStyles, TextAlignmentEnum};
use crate::musical_score::graphical::graphical_music_page::PagePlacementEnum;
use crate::musical_score::voice_data::Note;
use crate::musical_score::voice_data::chord_symbol_container::{ChordSymbolEnum, CustomChord, DegreesInfo};
use crate::musical_score::voice_data::expressions::abstract_expression::PlacementEnum;
use crate::open_sheet_music_display::osmd_options::{
    AlignRestOption, AutoBeamOptions, FillEmptyMeasuresWithWholeRests, SkyBottomLineBatchCalculatorBackendType,
};

/// Rendering and engraving options, more fine-grained than `IOSMDOptions`.
#[derive(Clone, Debug)]
pub struct EngravingRules {
    pub sampling_unit: f64,
    pub staccato_shortening_factor: f64,
    pub sheet_title_height: f64,
    pub sheet_subtitle_height: f64,
    pub sheet_minimum_distance_between_title_and_subtitle: f64,
    pub sheet_composer_height: f64,
    pub sheet_author_height: f64,
    pub sheet_copyright_height: f64,
    pub sheet_copyright_margin: f64,
    pub sheet_composer_subtitle_use_legacy_parsing: bool,
    pub compact_mode: bool,
    pub page_placement_enum: PagePlacementEnum,
    pub page_height: f64,
    pub page_top_margin: f64,
    pub page_top_margin_narrow: f64,
    pub page_bottom_margin: f64,
    pub page_left_margin: f64,
    pub page_right_margin: f64,
    pub title_top_distance: f64,
    pub title_bottom_distance: f64,
    pub system_left_margin: f64,
    pub system_right_margin: f64,
    pub system_labels_right_margin: f64,
    pub system_composer_distance: f64,
    pub system_lyricist_distance: f64,
    pub instrument_label_text_height: f64,
    pub minimum_distance_between_systems: f64,
    pub min_sky_bottom_dist_between_systems: f64,
    pub last_system_max_scaling_factor: f64,
    pub staff_distance: f64,
    pub between_staff_distance: f64,
    pub staff_height: f64,
    pub tab_staff_interline_height: f64,
    pub tab_staff_interline_height_for_bboxes: f64,
    pub between_staff_lines_distance: f64,
    pub auto_beam_notes: bool,
    pub auto_beam_options: AutoBeamOptions,
    pub auto_beam_tabs: bool,
    pub beam_width: f64,
    pub beam_space_width: f64,
    pub beam_forward_length: f64,
    pub flat_beams: bool,
    pub flat_beam_offset: f64,
    pub flat_beam_offset_per_beam: f64,
    pub clef_left_margin: f64,
    pub clef_right_margin: f64,
    pub percussion_one_line_cutoff: f64,
    pub percussion_force_voices_one_line_cutoff: f64,
    pub percussion_use_xml_display_step: bool,
    pub percussion_xml_display_step_note_value_shift: i32,
    pub percussion_one_line_xml_display_step_octave_offset: f64,
    pub percussion_use_cajon2_note_system: bool,
    pub between_key_symbols_distance: f64,
    pub key_right_margin: f64,
    pub rhythm_right_margin: f64,
    pub show_rhythm_again_after_part_end_or_final_barline: bool,
    pub new_part_and_system_after_final_barline: bool,
    pub in_staff_clef_scaling_factor: f64,
    pub distance_between_natural_and_symbol_when_cancelling: f64,
    pub note_helper_lines_offset: f64,
    pub measure_left_margin: f64,
    pub measure_right_margin: f64,
    pub distance_between_last_instruction_and_repetition_barline: f64,
    pub arpeggio_distance: f64,
    pub ideal_stem_length: f64,
    pub stem_note_head_border_y_offset: f64,
    pub stem_width: f64,
    pub stem_margin: f64,
    pub stem_min_length: f64,
    pub stem_max_length: f64,
    pub beam_slope_max_angle: f64,
    pub stem_min_allowed_distance_between_note_head_and_beam_line: f64,
    pub set_wanted_stem_direction_by_xml: bool,
    pub grace_note_scaling_factor: f64,
    pub grace_note_x_offset: f64,
    pub grace_note_group_x_margin: f64,
    pub wedge_opening_length: f64,
    pub wedge_measure_end_opening_length: f64,
    pub wedge_measure_begin_opening_length: f64,
    pub wedge_placement_above_y: f64,
    pub wedge_placement_below_y: f64,
    pub wedge_horizontal_margin: f64,
    pub wedge_vertical_margin: f64,
    pub distance_offset_between_two_horizontally_crossed_wedges: f64,
    pub wedge_min_length: f64,
    pub wedge_end_distance_between_timestamps_factor: f64,
    pub articulation_above_note_for_stem_up: bool,
    pub soft_accent_wedge_padding: f64,
    pub soft_accent_size_factor: f64,
    pub distance_between_adjacent_dynamics: f64,
    pub tempo_change_measure_validity: f64,
    pub tempo_continous_factor: f64,
    pub staccato_scaling_factor: f64,
    pub between_dots_distance: f64,
    pub ornament_accidental_scaling_factor: f64,
    pub chord_symbol_text_height: f64,
    pub chord_symbol_text_alignment_top: TextAlignmentEnum,
    pub chord_symbol_text_alignment_bottom: TextAlignmentEnum,
    pub chord_symbol_bottom_margin: f64,
    pub chord_symbol_relative_x_offset: f64,
    pub chord_symbol_extra_x_shift_for_short_chord_symbols: f64,
    pub chord_symbol_extra_x_shift_width_threshold: f64,
    pub chord_symbol_x_spacing: f64,
    pub chord_overlap_allowed_into_next_measure: f64,
    pub chord_symbol_y_offset: f64,
    pub chord_symbol_y_padding: f64,
    pub chord_symbol_y_alignment: bool,
    pub chord_symbol_y_alignment_scope: String,
    pub chord_symbol_whole_measure_rest_x_offset: f64,
    pub chord_symbol_whole_measure_rest_x_offset_measure1: f64,
    pub chord_symbol_label_texts: IndexMap<ChordSymbolEnum, String>,
    pub chord_accidental_texts: IndexMap<AccidentalEnum, String>,
    pub custom_chords: Vec<CustomChord>,
    pub repetition_symbols_y_offset: f64,
    pub repetition_end_instruction_x_shift_as_percent_of_stave_width: f64,
    pub rehearsal_mark_x_offset: f64,
    pub rehearsal_mark_x_offset_default: f64,
    pub rehearsal_mark_x_offset_system_start_measure: f64,
    pub rehearsal_mark_y_offset: f64,
    pub rehearsal_mark_y_offset_default: f64,
    pub rehearsal_mark_y_offset_added_for_rehearsal_marks: f64,
    pub rehearsal_mark_font_size: f64,
    pub measure_number_label_height: f64,
    pub measure_number_label_offset: f64,
    pub measure_number_label_x_offset: f64,
    pub tuplets_ratioed: bool,
    pub tuplets_ratioed_use_xml_value: bool,
    pub tuplets_bracketed: bool,
    pub triplets_bracketed: bool,
    pub tuplets_bracketed_use_xml_value: bool,
    pub tuplet_number_label_height: f64,
    pub tuplet_number_y_offset: f64,
    pub tuplet_number_limit_consecutive_repetitions: bool,
    pub tuplet_number_max_consecutive_repetitions: f64,
    pub tuplet_number_always_disable_after_first_max: bool,
    pub tuplet_number_use_show_none_xml_value: bool,
    pub label_margin_border_factor: f64,
    pub tuplet_vertical_line_length: f64,
    pub tuplet_numbers_in_tabs: bool,
    pub tab_tuplets_bracketed: bool,
    pub tab_tuplet_y_offset_bottom: f64,
    pub tab_tuplet_y_offset_top: f64,
    pub tab_tuplet_y_offset_effects: f64,
    pub tab_beams_rendered: bool,
    pub tab_key_signature_rendered: bool,
    pub tab_key_signature_spacing_added: bool,
    pub tab_time_signature_rendered: bool,
    pub tab_time_signature_spacing_added: bool,
    pub tab_fingerings_rendered: bool,
    pub tab_use_x_notehead_shape_for_tab_note: bool,
    pub tab_use_x_notehead_alternative_glyph: bool,
    pub tab_x_notehead_scale: f64,
    pub repetition_allow_first_measure_beginning_repeat_barline: bool,
    pub repetition_ending_label_height: f64,
    pub repetition_ending_label_x_offset: f64,
    pub repetition_ending_label_y_offset: f64,
    pub repetition_ending_line_y_lower_offset: f64,
    pub repetition_ending_line_y_upper_offset: f64,
    pub cursor_ignore_repetitions: bool,
    pub volta_offset: f64,
    pub label_x_offset_for_staffline_left_overflow_check: f64,
    pub tempo_expression_text_alignment: TextAlignmentEnum,
    pub unknown_expression_text_alignment: TextAlignmentEnum,
    pub lyrics_alignment_standard: TextAlignmentEnum,
    pub lyrics_height: f64,
    pub lyrics_y_offset_to_staff_height: f64,
    pub lyrics_y_margin_to_bottom_line: f64,
    pub lyrics_extra_x_shift_for_short_lyrics: f64,
    pub lyrics_extra_x_shift_for_short_lyrics_width_threshold: f64,
    pub lyrics_use_x_padding_for_long_lyrics: bool,
    pub lyrics_x_padding_factor_for_long_lyrics: f64,
    pub lyrics_x_padding_width_threshold: f64,
    pub lyrics_x_padding_reduction_for_long_notes: f64,
    pub lyrics_x_padding_reduction_for_last_note_in_measure: f64,
    pub lyrics_x_padding_for_last_note_in_measure: bool,
    pub vertical_between_lyrics_distance: f64,
    pub horizontal_between_lyrics_distance: f64,
    pub between_syllable_maximum_distance: f64,
    pub between_syllable_minimum_distance: f64,
    pub lyric_overlap_allowed_into_next_measure: f64,
    pub minimum_distance_between_dashes: f64,
    pub maximum_lyrics_elongation_factor: f64,
    pub slur_placement_from_xml: bool,
    pub slur_placement_at_stems: bool,
    pub slur_placement_use_sky_bottom_line: bool,
    pub bezier_curve_step_size: f64,
    pub t_power3: Vec<f64>,
    pub one_minus_t_power3: Vec<f64>,
    pub factor_one: Vec<f64>,
    pub factor_two: Vec<f64>,
    pub tie_ghost_object_width: f64,
    pub tie_y_position_offset_factor: f64,
    pub minimum_needed_xspace_for_tie_ghost_object: f64,
    pub tie_height_minimum: f64,
    pub tie_height_maximum: f64,
    pub tie_height_interpolation_k: f64,
    pub tie_height_interpolation_d: f64,
    pub slur_note_head_y_offset: f64,
    pub slur_end_articulation_y_offset: f64,
    pub slur_start_articulation_y_offset_of_articulation: f64,
    pub slur_stem_x_offset: f64,
    pub slur_slope_max_angle: f64,
    pub slur_tangent_min_angle: f64,
    pub slur_tangent_max_angle: f64,
    pub slur_height_factor: f64,
    pub slur_height_flatten_long_slurs_factor_by_width: f64,
    pub slur_height_flatten_long_slurs_factor_by_angle: f64,
    pub slur_height_flatten_long_slurs_cutoff_angle: f64,
    pub slur_height_flatten_long_slurs_cutoff_width: f64,
    pub slurs_starting_at_same_staff_entry_y_offset: f64,
    pub slur_maximum_y_control_point_distance: Option<f64>,
    pub glissando_note_offset: f64,
    pub glissando_staffline_start_minimum_width: f64,
    pub glissando_staffline_start_y_distance_to_note: f64,
    pub glissando_staffline_end_offset: f64,
    pub glissando_default_width: f64,
    pub tempo_y_spacing: f64,
    pub instantaneous_tempo_text_height: f64,
    pub continuous_dynamic_text_height: f64,
    pub use_end_offset_for_expressions: bool,
    pub mood_text_height: f64,
    pub unknown_text_height: f64,
    pub continuous_tempo_text_height: f64,
    pub vex_flow_default_notation_font_scale: f64,
    pub vex_flow_default_tab_font_scale: f64,
    pub tremolo_stroke_scale: f64,
    pub tremolo_y_spacing_scale: f64,
    pub tremolo_buzz_roll_thickness: f64,
    pub staff_line_width: f64,
    pub staff_line_color: Option<String>,
    pub ledger_line_width: f64,
    pub ledger_line_stroke_style: Option<String>,
    pub ledger_line_color_default: Option<String>,
    pub wedge_line_width: f64,
    pub tuplet_line_width: f64,
    pub lyric_underscore_line_width: f64,
    pub system_thin_line_width: f64,
    pub system_bold_line_width: f64,
    pub system_repetition_ending_line_width: f64,
    pub system_dot_width: f64,
    pub multiple_rest_measure_default_width: f64,
    pub multiple_rest_measure_add_key_signature: bool,
    pub fixed_measure_width: bool,
    pub fixed_measure_width_fixed_value: Option<f64>,
    pub fixed_measure_width_use_for_pickup_measures: bool,
    pub distance_between_vertical_system_lines: f64,
    pub distance_between_dot_and_line: f64,
    pub repeat_end_start_padding: f64,
    pub octave_shift_line_width: f64,
    pub octave_shift_vertical_line_length: f64,
    pub octave_shift_on_whole_measure_note_until_end_of_measure: bool,
    pub grace_line_width: f64,
    pub minimum_staff_line_distance: f64,
    pub min_sky_bottom_dist_between_staves: f64,
    pub minimum_crossed_beam_difference_margin: f64,
    pub sheet_maximum_width: f64,
    pub voice_spacing_multiplier_vexflow: f64,
    pub voice_spacing_addend_vexflow: f64,
    pub pickup_measure_width_multiplier: f64,
    pub pickup_measure_repetition_spacing: f64,
    pub pickup_measure_spacing_single_note_addend: f64,
    pub displaced_note_margin: f64,
    pub min_note_distance: f64,
    pub sub_measure_x_spacing_threshold: f64,
    pub measure_dynamics_max_scaling_factor: f64,
    pub whole_rest_x_shift_vexflow: f64,
    pub metronome_marks_drawn: bool,
    pub metronome_mark_x_shift: f64,
    pub metronome_mark_y_shift: f64,
    pub softmax_factor_vex_flow: f64,
    pub stagger_same_whole_notes: bool,
    pub max_instructions_const_value: f64,
    pub note_distances: Vec<f64>,
    pub note_distances_scaling_factors: Vec<f64>,
    pub duration_distance_dict: Vec<(f64, f64)>,
    pub duration_scaling_distance_dict: Vec<(f64, f64)>,
    pub align_rests: AlignRestOption,
    pub rest_collision_y_padding: f64,
    pub fill_empty_measures_with_whole_rest: FillEmptyMeasuresWithWholeRests,
    pub arpeggios_go_across_voices: bool,
    pub render_arpeggios: bool,
    pub render_slurs: bool,
    pub render_glissandi: bool,
    pub coloring_mode: ColoringModes,
    pub coloring_enabled: bool,
    pub color_stems_like_noteheads: bool,
    pub color_flags: bool,
    pub color_beams: bool,
    pub coloring_set_current: Option<IndexMap<i32, String>>,
    pub default_color_music: Option<String>,
    pub default_color_notehead: Option<String>,
    pub default_color_rest: Option<String>,
    pub default_color_stem: Option<String>,
    pub default_color_label: Option<String>,
    pub default_color_lyrics: Option<String>,
    pub default_color_chord_symbol: Option<String>,
    pub default_color_title: Option<String>,
    pub default_color_cursor: Option<String>,
    pub default_font_family: String,
    pub default_font_style: FontStyles,
    pub default_vex_flow_note_font: String,
    pub max_measure_to_draw_index: f64,
    pub max_measure_to_draw_number: f64,
    pub min_measure_to_draw_index: f64,
    pub min_measure_to_draw_number: f64,
    pub max_page_to_draw_number: f64,
    pub max_system_to_draw_number: f64,
    pub render_composer: bool,
    pub render_title: bool,
    pub render_subtitle: bool,
    pub render_lyricist: bool,
    pub render_copyright: bool,
    pub render_part_names: bool,
    pub render_part_abbreviations: bool,
    pub render_system_labels_after_first_page: bool,
    pub render_fingerings: bool,
    pub render_measure_numbers: bool,
    pub render_measure_numbers_only_at_system_start: bool,
    pub use_xml_measure_numbers: bool,
    pub render_lyrics: bool,
    pub render_chord_symbols: bool,
    pub render_multiple_rest_measures: bool,
    pub auto_generate_multiple_rest_measures_from_rest_measures: bool,
    pub render_rehearsal_marks: bool,
    pub render_clefs_at_beginning_of_staffline: bool,
    pub render_key_signatures: bool,
    pub render_time_signatures: bool,
    pub render_first_tempo_expression: bool,
    pub render_pedals: bool,
    pub dynamic_expression_max_distance: f64,
    pub dynamic_expression_spacer: f64,
    pub ignore_repeated_dynamics: bool,
    pub expressions_use_xml_color: bool,
    pub articulation_placement_from_xml: bool,
    pub breath_mark_distance: f64,
    pub fingering_position: PlacementEnum,
    pub fingering_position_from_xml: bool,
    pub fingering_position_grace: PlacementEnum,
    pub fingering_inside_stafflines: bool,
    pub fingering_label_font_height: f64,
    pub fingering_offset_x: f64,
    pub fingering_offset_y: f64,
    pub fingering_padding_y: f64,
    pub fingering_text_size: f64,
    pub render_string_numbers_classical: bool,
    pub string_number_offset_y: f64,
    pub new_system_at_xml_new_system_attribute: bool,
    pub new_system_at_xml_new_page_attribute: bool,
    pub new_page_at_xml_new_page_attribute: bool,
    pub render_x_measures_per_line_aka_system: f64,
    pub page_format: PageFormat,
    pub page_background_color: Option<String>,
    pub dark_mode_enabled: bool,
    pub use_page_background_color_for_tab_notes: bool,
    pub render_single_horizontal_staffline: bool,
    pub restore_cursor_after_rerender: bool,
    pub stretch_last_system_line: bool,
    pub ignore_brackets_words: bool,
    pub place_words_inside_staffline_from_xml: bool,
    pub place_words_inside_staffline_y_offset: f64,
    pub spacing_between_text_lines: f64,
    pub note_to_graphical_note_map: IndexMap<usize, usize>,
    pub note_to_graphical_note_map_object_count: usize,
    pub render_count: usize,
    pub preferred_sky_bottom_line_batch_calculator_backend: SkyBottomLineBatchCalculatorBackendType,
    pub disable_web_gl_in_firefox: bool,
    pub disable_web_gl_in_safari_and_ios: bool,
    pub sky_bottom_line_batch_min_measures: f64,
    pub sky_bottom_line_web_gl_min_measures: f64,
    pub always_set_preferred_sky_bottom_line_backend_automatically: bool,
    pub use_interpolated_tempo_for_accelerando_etc: bool,
}

impl Default for EngravingRules {
    fn default() -> Self {
        Self::new()
    }
}

impl EngravingRules {
    /// `EngravingRules.unit`: 1.0 is the distance between two staff lines (10 px in VexFlow).
    /// A mutable static in OSMD that nothing assigns.
    pub const UNIT: f64 = 1.0;

    /// Field initialisers plus `loadDefaultValues`.
    pub fn new() -> EngravingRules {
        let mut rules = EngravingRules {
            sampling_unit: Self::UNIT * 3.0,
            sheet_title_height: 4.0,
            sheet_subtitle_height: 2.0,
            sheet_minimum_distance_between_title_and_subtitle: 1.0,
            sheet_composer_height: 2.0,
            sheet_author_height: 2.0,
            sheet_copyright_height: 1.5,
            sheet_copyright_margin: 2.0,
            sheet_composer_subtitle_use_legacy_parsing: false,
            compact_mode: false,
            page_placement_enum: PagePlacementEnum::Down,
            page_height: 100001.0,
            page_top_margin: 5.0,
            page_top_margin_narrow: 0.0,
            page_bottom_margin: 5.0,
            page_left_margin: 5.0,
            page_right_margin: 5.0,
            title_top_distance: 5.0,
            title_bottom_distance: 1.0,
            staff_distance: 7.0,
            between_staff_distance: 5.0,
            minimum_staff_line_distance: 4.0,
            min_sky_bottom_dist_between_staves: 1.0,
            staff_height: 4.0,
            tab_staff_interline_height: 1.1111,
            tab_staff_interline_height_for_bboxes: 1.3,
            between_staff_lines_distance: Self::UNIT,
            system_left_margin: 0.0,
            system_right_margin: 0.0,
            system_labels_right_margin: 2.0,
            system_composer_distance: 2.0,
            system_lyricist_distance: 2.0,
            instrument_label_text_height: 2.0,
            minimum_distance_between_systems: 7.0,
            min_sky_bottom_dist_between_systems: 5.0,
            last_system_max_scaling_factor: 1.4,
            auto_beam_notes: false,
            auto_beam_options: AutoBeamOptions {
                beam_middle_rests_only: Some(false),
                beam_rests: Some(false),
                maintain_stem_directions: Some(false),
                groups: None,
            },
            auto_beam_tabs: false,
            beam_width: Self::UNIT / 2.0,
            beam_space_width: Self::UNIT / 3.0,
            beam_forward_length: 1.25 * Self::UNIT,
            flat_beams: false,
            flat_beam_offset: 20.0,
            flat_beam_offset_per_beam: 10.0,
            clef_left_margin: 0.5,
            clef_right_margin: 0.75,
            percussion_one_line_cutoff: 3.0,
            percussion_force_voices_one_line_cutoff: 1.0,
            percussion_use_xml_display_step: true,
            percussion_xml_display_step_note_value_shift: 0,
            percussion_one_line_xml_display_step_octave_offset: 0.0,
            percussion_use_cajon2_note_system: false,
            between_key_symbols_distance: 0.2,
            key_right_margin: 0.75,
            rhythm_right_margin: 1.25,
            show_rhythm_again_after_part_end_or_final_barline: true,
            new_part_and_system_after_final_barline: false,
            in_staff_clef_scaling_factor: 0.8,
            distance_between_natural_and_symbol_when_cancelling: 0.4,
            note_helper_lines_offset: 0.25,
            measure_left_margin: 0.7,
            measure_right_margin: 0.0,
            distance_between_last_instruction_and_repetition_barline: 1.0,
            arpeggio_distance: 0.6,
            staccato_shortening_factor: 2.0,
            ideal_stem_length: 3.0,
            stem_note_head_border_y_offset: 0.2,
            stem_margin: 0.2,
            stem_min_length: 2.5,
            stem_max_length: 4.5,
            beam_slope_max_angle: 10.0,
            stem_min_allowed_distance_between_note_head_and_beam_line: 1.0,
            set_wanted_stem_direction_by_xml: true,
            grace_note_scaling_factor: 0.6,
            grace_note_x_offset: 0.2,
            grace_note_group_x_margin: 0.0,
            wedge_opening_length: 1.2,
            wedge_measure_end_opening_length: 0.75,
            wedge_measure_begin_opening_length: 0.75,
            wedge_placement_above_y: -1.5,
            wedge_placement_below_y: 1.5,
            wedge_horizontal_margin: 0.6,
            wedge_vertical_margin: 0.5,
            distance_offset_between_two_horizontally_crossed_wedges: 0.3,
            wedge_min_length: 2.0,
            wedge_end_distance_between_timestamps_factor: 1.75,
            articulation_above_note_for_stem_up: false,
            soft_accent_wedge_padding: 0.4,
            soft_accent_size_factor: 0.6,
            distance_between_adjacent_dynamics: 0.75,
            tempo_change_measure_validity: 4.0,
            tempo_continous_factor: 0.7,
            staccato_scaling_factor: 0.8,
            between_dots_distance: 0.8,
            ornament_accidental_scaling_factor: 0.65,
            chord_symbol_text_height: 2.0,
            chord_symbol_text_alignment_top: TextAlignmentEnum::LeftBottom,
            chord_symbol_text_alignment_bottom: TextAlignmentEnum::LeftTop,
            chord_symbol_bottom_margin: 0.6,
            chord_symbol_relative_x_offset: -1.0,
            chord_symbol_extra_x_shift_for_short_chord_symbols: 0.3,
            chord_symbol_extra_x_shift_width_threshold: 2.0,
            chord_symbol_x_spacing: 1.0,
            chord_overlap_allowed_into_next_measure: 0.0,
            chord_symbol_y_offset: 0.1,
            chord_symbol_y_padding: 0.0,
            chord_symbol_y_alignment: true,
            chord_symbol_y_alignment_scope: "staffline".to_string(),
            chord_symbol_whole_measure_rest_x_offset: 0.0,
            chord_symbol_whole_measure_rest_x_offset_measure1: -2.0,
            chord_accidental_texts: IndexMap::new(),
            chord_symbol_label_texts: IndexMap::new(),
            custom_chords: Vec::new(),
            repetition_symbols_y_offset: 0.0,
            repetition_end_instruction_x_shift_as_percent_of_stave_width: 0.4,
            rehearsal_mark_x_offset_default: 10.0,
            rehearsal_mark_x_offset: 0.0,
            rehearsal_mark_x_offset_system_start_measure: -20.0,
            rehearsal_mark_y_offset_default: -15.0,
            rehearsal_mark_y_offset_added_for_rehearsal_marks: -12.0,
            rehearsal_mark_y_offset: 0.0,
            rehearsal_mark_font_size: 10.0,
            measure_number_label_height: 1.5 * Self::UNIT,
            measure_number_label_offset: 2.0,
            measure_number_label_x_offset: -0.5,
            tuplets_ratioed: false,
            tuplets_ratioed_use_xml_value: true,
            tuplets_bracketed: false,
            triplets_bracketed: false,
            tuplets_bracketed_use_xml_value: true,
            tuplet_number_label_height: 1.5 * Self::UNIT,
            tuplet_number_y_offset: 0.5,
            tuplet_number_limit_consecutive_repetitions: true,
            tuplet_number_max_consecutive_repetitions: 2.0,
            tuplet_number_always_disable_after_first_max: true,
            tuplet_number_use_show_none_xml_value: true,
            label_margin_border_factor: 0.1,
            tuplet_vertical_line_length: 0.5,
            tuplet_numbers_in_tabs: true,
            tab_tuplet_y_offset_bottom: 1.0,
            tab_tuplet_y_offset_top: -3.5,
            tab_tuplet_y_offset_effects: 1.5,
            tab_tuplets_bracketed: true,
            tab_beams_rendered: true,
            tab_key_signature_rendered: false,
            tab_key_signature_spacing_added: true,
            tab_time_signature_rendered: false,
            tab_time_signature_spacing_added: true,
            tab_fingerings_rendered: false,
            tab_use_x_notehead_shape_for_tab_note: true,
            tab_use_x_notehead_alternative_glyph: true,
            tab_x_notehead_scale: 0.9,
            slur_placement_from_xml: true,
            slur_placement_at_stems: false,
            slur_placement_use_sky_bottom_line: false,
            bezier_curve_step_size: 1000.0,
            tie_ghost_object_width: 0.75,
            tie_y_position_offset_factor: 0.3,
            minimum_needed_xspace_for_tie_ghost_object: 1.0,
            tie_height_minimum: 0.28,
            tie_height_maximum: 1.2,
            tie_height_interpolation_k: 0.0288,
            tie_height_interpolation_d: 0.136,
            slur_note_head_y_offset: 0.5,
            slur_end_articulation_y_offset: 0.8,
            slur_start_articulation_y_offset_of_articulation: 0.5,
            slur_stem_x_offset: 0.3,
            slur_slope_max_angle: 15.0,
            slur_tangent_min_angle: 30.0,
            slur_tangent_max_angle: 80.0,
            slur_height_factor: 1.0,
            slur_height_flatten_long_slurs_factor_by_width: 0.24,
            slur_height_flatten_long_slurs_factor_by_angle: 0.36,
            slur_height_flatten_long_slurs_cutoff_angle: 47.0,
            slur_height_flatten_long_slurs_cutoff_width: 16.0,
            slurs_starting_at_same_staff_entry_y_offset: 0.8,
            slur_maximum_y_control_point_distance: None,
            glissando_note_offset: 0.5,
            glissando_staffline_start_minimum_width: 1.0,
            glissando_staffline_start_y_distance_to_note: 0.8,
            glissando_staffline_end_offset: 1.0,
            glissando_default_width: 0.1,
            repetition_allow_first_measure_beginning_repeat_barline: true,
            repetition_ending_label_height: 2.0,
            repetition_ending_label_x_offset: 0.5,
            repetition_ending_label_y_offset: 0.3,
            repetition_ending_line_y_lower_offset: 0.5,
            repetition_ending_line_y_upper_offset: 0.3,
            cursor_ignore_repetitions: false,
            volta_offset: 2.5,
            label_x_offset_for_staffline_left_overflow_check: -1.2,
            tempo_expression_text_alignment: TextAlignmentEnum::CenterBottom,
            unknown_expression_text_alignment: TextAlignmentEnum::CenterBottom,
            lyrics_alignment_standard: TextAlignmentEnum::LeftBottom,
            lyrics_height: 2.0,
            lyrics_y_offset_to_staff_height: 0.0,
            lyrics_y_margin_to_bottom_line: 0.2,
            lyrics_extra_x_shift_for_short_lyrics: 0.5,
            lyrics_extra_x_shift_for_short_lyrics_width_threshold: 1.4,
            lyrics_use_x_padding_for_long_lyrics: true,
            lyrics_x_padding_factor_for_long_lyrics: 1.0,
            lyrics_x_padding_width_threshold: 1.7,
            lyrics_x_padding_reduction_for_long_notes: 0.7,
            lyrics_x_padding_reduction_for_last_note_in_measure: 1.2,
            lyrics_x_padding_for_last_note_in_measure: true,
            vertical_between_lyrics_distance: 0.5,
            horizontal_between_lyrics_distance: 0.2,
            between_syllable_maximum_distance: 10.0,
            between_syllable_minimum_distance: 0.5,
            lyric_overlap_allowed_into_next_measure: 3.4,
            minimum_distance_between_dashes: 10.0,
            maximum_lyrics_elongation_factor: 2.5,
            tempo_y_spacing: 0.5,
            instantaneous_tempo_text_height: 2.3,
            continuous_dynamic_text_height: 2.3,
            use_end_offset_for_expressions: true,
            mood_text_height: 2.3,
            unknown_text_height: 2.0,
            continuous_tempo_text_height: 2.3,
            dynamic_expression_max_distance: 2.0,
            dynamic_expression_spacer: 0.5,
            ignore_repeated_dynamics: false,
            expressions_use_xml_color: true,
            vex_flow_default_notation_font_scale: 39.0,
            vex_flow_default_tab_font_scale: 39.0,
            tremolo_stroke_scale: 1.0,
            tremolo_y_spacing_scale: 1.0,
            tremolo_buzz_roll_thickness: 0.25,
            stem_width: 0.15,
            staff_line_width: 0.10,
            staff_line_color: None,
            ledger_line_width: 1.0,
            ledger_line_stroke_style: None,
            ledger_line_color_default: Some("#000000".to_string()),
            wedge_line_width: 0.12,
            tuplet_line_width: 0.12,
            lyric_underscore_line_width: 0.12,
            system_thin_line_width: 0.12,
            system_bold_line_width: Self::UNIT / 2.0,
            system_repetition_ending_line_width: 0.12,
            system_dot_width: Self::UNIT / 2.0,
            distance_between_vertical_system_lines: 0.35,
            distance_between_dot_and_line: 0.7,
            repeat_end_start_padding: 2.0,
            octave_shift_line_width: 0.12,
            octave_shift_vertical_line_length: Self::UNIT,
            octave_shift_on_whole_measure_note_until_end_of_measure: false,
            grace_line_width: 0.0,
            multiple_rest_measure_default_width: 4.0,
            multiple_rest_measure_add_key_signature: true,
            fixed_measure_width: false,
            fixed_measure_width_fixed_value: None,
            fixed_measure_width_use_for_pickup_measures: false,
            minimum_crossed_beam_difference_margin: 0.0001,
            sheet_maximum_width: 32767.0,
            voice_spacing_multiplier_vexflow: 0.85,
            voice_spacing_addend_vexflow: 3.0,
            pickup_measure_width_multiplier: 1.0,
            pickup_measure_repetition_spacing: 0.8,
            pickup_measure_spacing_single_note_addend: 1.6,
            displaced_note_margin: 0.1,
            min_note_distance: 2.0,
            sub_measure_x_spacing_threshold: 35.0,
            measure_dynamics_max_scaling_factor: 2.5,
            whole_rest_x_shift_vexflow: -1.5,
            metronome_marks_drawn: true,
            metronome_mark_x_shift: -6.0,
            metronome_mark_y_shift: -1.0,
            softmax_factor_vex_flow: 15.0,
            stagger_same_whole_notes: true,
            align_rests: AlignRestOption::Never,
            rest_collision_y_padding: 0.0,
            fill_empty_measures_with_whole_rest: FillEmptyMeasuresWithWholeRests::No,
            arpeggios_go_across_voices: false,
            render_arpeggios: true,
            render_slurs: true,
            render_glissandi: true,
            coloring_mode: ColoringModes::Xml,
            coloring_enabled: true,
            color_stems_like_noteheads: false,
            color_beams: true,
            color_flags: true,
            default_color_cursor: Some("#33e02f".to_string()),
            default_font_family: "Times New Roman".to_string(),
            default_font_style: FontStyles::Regular,
            default_vex_flow_note_font: "gonville".to_string(),
            max_measure_to_draw_index: f64::MAX,
            max_measure_to_draw_number: f64::MAX,
            min_measure_to_draw_index: 0.0,
            min_measure_to_draw_number: 0.0,
            max_system_to_draw_number: f64::MAX,
            max_page_to_draw_number: f64::MAX,
            render_composer: true,
            render_title: true,
            render_subtitle: true,
            render_lyricist: true,
            render_copyright: false,
            render_part_names: true,
            render_part_abbreviations: true,
            render_system_labels_after_first_page: true,
            render_fingerings: true,
            render_measure_numbers: true,
            render_measure_numbers_only_at_system_start: false,
            use_xml_measure_numbers: true,
            render_lyrics: true,
            render_chord_symbols: true,
            render_multiple_rest_measures: true,
            auto_generate_multiple_rest_measures_from_rest_measures: true,
            render_rehearsal_marks: true,
            render_clefs_at_beginning_of_staffline: true,
            render_key_signatures: true,
            render_time_signatures: true,
            render_first_tempo_expression: true,
            render_pedals: true,
            articulation_placement_from_xml: true,
            breath_mark_distance: 0.8,
            fingering_position: PlacementEnum::AboveOrBelow,
            fingering_position_from_xml: true,
            fingering_position_grace: PlacementEnum::Left,
            fingering_inside_stafflines: false,
            fingering_label_font_height: 1.7,
            fingering_offset_x: 0.0,
            fingering_offset_y: 0.0,
            fingering_padding_y: -0.2,
            fingering_text_size: 1.5,
            render_string_numbers_classical: true,
            string_number_offset_y: 0.0,
            new_system_at_xml_new_system_attribute: false,
            new_page_at_xml_new_page_attribute: false,
            new_system_at_xml_new_page_attribute: false,
            render_x_measures_per_line_aka_system: 0.0,
            restore_cursor_after_rerender: true,
            stretch_last_system_line: false,
            ignore_brackets_words: true,
            place_words_inside_staffline_from_xml: false,
            place_words_inside_staffline_y_offset: 0.9,
            page_format: PageFormat::undefined_page_format(),
            page_background_color: None,
            dark_mode_enabled: false,
            use_page_background_color_for_tab_notes: true,
            render_single_horizontal_staffline: false,
            spacing_between_text_lines: 0.0,
            note_to_graphical_note_map: IndexMap::new(),
            note_to_graphical_note_map_object_count: 0,
            sky_bottom_line_batch_min_measures: 5.0,
            sky_bottom_line_web_gl_min_measures: 80.0,
            always_set_preferred_sky_bottom_line_backend_automatically: true,
            disable_web_gl_in_firefox: true,
            disable_web_gl_in_safari_and_ios: true,
            use_interpolated_tempo_for_accelerando_etc: false,
            max_instructions_const_value: 0.0,
            preferred_sky_bottom_line_batch_calculator_backend: SkyBottomLineBatchCalculatorBackendType::Plain,
            t_power3: Vec::new(),
            one_minus_t_power3: Vec::new(),
            factor_one: Vec::new(),
            factor_two: Vec::new(),
            default_color_music: None,
            default_color_notehead: None,
            default_color_rest: None,
            default_color_stem: None,
            default_color_label: None,
            default_color_lyrics: None,
            default_color_title: None,
            note_distances: vec![1.0, 1.0, 1.3, 1.6, 2.0, 2.5, 3.0, 4.0],
            note_distances_scaling_factors: vec![1.0, 2.0, 4.0, 8.0, 16.0, 32.0, 64.0, 128.0],
            duration_distance_dict: Vec::new(),
            duration_scaling_distance_dict: Vec::new(),
            coloring_set_current: None,
            default_color_chord_symbol: None,
            render_count: 0,
        };
        Self::reset_chord_accidental_texts(&mut rules.chord_accidental_texts, false);
        let mut chord_symbol_label_texts = std::mem::take(&mut rules.chord_symbol_label_texts);
        rules.reset_chord_symbol_label_texts(&mut chord_symbol_label_texts);
        rules.chord_symbol_label_texts = chord_symbol_label_texts;
        rules.reset_chord_names();
        rules.calculate_curve_parameters_arrays();
        rules.grace_line_width = rules.staff_line_width * rules.grace_note_scaling_factor;
        rules.apply_default_color_music("#000000");
        rules.set_preferred_sky_bottom_line_backend_automatically(-1.0);
        rules.max_instructions_const_value = rules.clef_left_margin
            + rules.clef_right_margin
            + rules.key_right_margin
            + rules.rhythm_right_margin
            + 11.0;
        rules
    }

    /// Resets every setting except those OSMD only initialises at construction.
    pub fn load_default_values(&mut self) {
        let note_distances = std::mem::take(&mut self.note_distances);
        let note_distances_scaling_factors = std::mem::take(&mut self.note_distances_scaling_factors);
        let duration_distance_dict = std::mem::take(&mut self.duration_distance_dict);
        let duration_scaling_distance_dict = std::mem::take(&mut self.duration_scaling_distance_dict);
        let coloring_set_current = self.coloring_set_current.take();
        let default_color_chord_symbol = self.default_color_chord_symbol.take();
        *self = EngravingRules {
            note_distances,
            note_distances_scaling_factors,
            duration_distance_dict,
            duration_scaling_distance_dict,
            coloring_set_current,
            default_color_chord_symbol,
            render_count: self.render_count,
            ..EngravingRules::new()
        };
    }

    /// `numberOfGraphicalMeasures` defaults to -1 in OSMD.
    pub fn set_preferred_sky_bottom_line_backend_automatically(&mut self, number_of_graphical_measures: f64) {
        let vendor = "";
        let user_agent = "";
        let always_use_plain = (self.disable_web_gl_in_safari_and_ios && vendor.to_lowercase().contains("apple"))
            || (self.disable_web_gl_in_firefox && user_agent.contains("Firefox"));
        self.preferred_sky_bottom_line_batch_calculator_backend = SkyBottomLineBatchCalculatorBackendType::Plain;
        if !always_use_plain && number_of_graphical_measures >= self.sky_bottom_line_web_gl_min_measures {
            self.preferred_sky_bottom_line_batch_calculator_backend = SkyBottomLineBatchCalculatorBackendType::WebGL;
        }
    }

    /// Colours all musical elements (including key/time signature) with `color` unless an
    /// element has its own colour.
    pub fn apply_default_color_music(&mut self, color: &str) {
        self.default_color_music = Some(color.to_string());
        self.default_color_notehead = Some(color.to_string());
        self.default_color_rest = Some(color.to_string());
        self.default_color_stem = Some(color.to_string());
        self.default_color_label = Some(color.to_string());
        self.default_color_lyrics = Some(color.to_string());
        self.default_color_title = Some(color.to_string());
        self.ledger_line_color_default = Some(color.to_string());
    }

    pub fn add_graphical_note_to_note_map(&mut self, note: &mut Note, graphical_note: usize) {
        note.note_to_graphical_note_object_id = Some(self.note_to_graphical_note_map_object_count);
        self.note_to_graphical_note_map.insert(self.note_to_graphical_note_map_object_count, graphical_note);
        self.note_to_graphical_note_map_object_count += 1;
    }

    /// `GNote(note)` (`GraphicalNote.FromNote`): the note's graphical-note handle.
    pub fn g_note(&self, note: &Note) -> Option<usize> {
        note.note_to_graphical_note_object_id.and_then(|id| self.note_to_graphical_note_map.get(&id).copied())
    }

    /// To be done before a new sheet is loaded, not on each re-render.
    pub fn clear_music_sheet_objects(&mut self) {
        self.note_to_graphical_note_map = IndexMap::new();
        self.note_to_graphical_note_map_object_count = 0;
    }

    /// An instance method in OSMD that does not use `this`.
    pub fn reset_chord_accidental_texts(
        chord_accidental_texts: &mut IndexMap<AccidentalEnum, String>,
        use_chord_accidentals_unicode: bool,
    ) {
        let pick = |unicode: &str, ascii: &str| if use_chord_accidentals_unicode { unicode } else { ascii }.to_string();
        chord_accidental_texts.insert(AccidentalEnum::Sharp, pick("♯", "#"));
        chord_accidental_texts.insert(AccidentalEnum::Flat, pick("♭", "b"));
        chord_accidental_texts.insert(AccidentalEnum::DoubleFlat, pick("𝄫", "bb"));
        chord_accidental_texts.insert(AccidentalEnum::DoubleSharp, pick("𝄪", "x"));
    }

    pub fn set_chord_symbol_label_text(&mut self, key: ChordSymbolEnum, value: String) {
        self.chord_symbol_label_texts.insert(key, value);
    }

    /// Fills `chordtexts` (OSMD also returns it); reads this object's `chord_accidental_texts`.
    pub fn reset_chord_symbol_label_texts(&self, chordtexts: &mut IndexMap<ChordSymbolEnum, String>) {
        let flat = self.chord_accidental_text(AccidentalEnum::Flat);
        let texts: [(ChordSymbolEnum, String); 25] = [
            (ChordSymbolEnum::Minor, "m".to_string()),
            (ChordSymbolEnum::Augmented, "aug".to_string()),
            (ChordSymbolEnum::Diminished, "dim".to_string()),
            (ChordSymbolEnum::Dominant, "7".to_string()),
            (ChordSymbolEnum::Majorseventh, "maj7".to_string()),
            (ChordSymbolEnum::Minorseventh, "m7".to_string()),
            (ChordSymbolEnum::Diminishedseventh, "dim7".to_string()),
            (ChordSymbolEnum::Augmentedseventh, "aug7".to_string()),
            (ChordSymbolEnum::Halfdiminished, format!("m7{flat}5")),
            (ChordSymbolEnum::Majorminor, "m(maj7)".to_string()),
            (ChordSymbolEnum::Majorsixth, "maj6".to_string()),
            (ChordSymbolEnum::Minorsixth, "m6".to_string()),
            (ChordSymbolEnum::Dominantninth, "9".to_string()),
            (ChordSymbolEnum::Majorninth, "maj9".to_string()),
            (ChordSymbolEnum::Minorninth, "m9".to_string()),
            (ChordSymbolEnum::Dominant11th, "11".to_string()),
            (ChordSymbolEnum::Major11th, "maj11".to_string()),
            (ChordSymbolEnum::Minor11th, "m11".to_string()),
            (ChordSymbolEnum::Dominant13th, "13".to_string()),
            (ChordSymbolEnum::Major13th, "maj13".to_string()),
            (ChordSymbolEnum::Minor13th, "m13".to_string()),
            (ChordSymbolEnum::Suspendedsecond, "sus2".to_string()),
            (ChordSymbolEnum::Suspendedfourth, "sus4".to_string()),
            (ChordSymbolEnum::Power, "5".to_string()),
            (ChordSymbolEnum::None, "N.C.".to_string()),
        ];
        for (key, value) in texts {
            chordtexts.insert(key, value);
        }
    }

    /// Adds a custom chord when `ChordSymbolEnum[chordKindText]` is defined in JS.
    pub fn add_chord_name(
        &mut self,
        alt_name: &str,
        chord_kind_text: &str,
        adds: Vec<String>,
        alts: Vec<String>,
        subs: Vec<String>,
    ) {
        if ChordSymbolEnum::js_lookup_is_defined(chord_kind_text) {
            let degrees = DegreesInfo { adds: Some(adds), alts: Some(alts), subs: Some(subs) };
            self.custom_chords.push(CustomChord::create_custom_chord(
                alt_name.to_string(),
                ChordSymbolEnum::from_name(chord_kind_text),
                degrees,
            ));
        }
    }

    pub fn rename_chord(&mut self, alt_name: &str, new_alt_name: &str) {
        CustomChord::rename_custom_chord(alt_name, new_alt_name, &mut self.custom_chords);
    }

    pub fn reset_chord_names(&mut self) {
        let sharp = self.chord_accidental_text(AccidentalEnum::Sharp);
        let flat = self.chord_accidental_text(AccidentalEnum::Flat);
        let v = |degrees: &[&str]| degrees.iter().map(|d| d.to_string()).collect::<Vec<String>>();
        let (s5, f9, s9, f5) = (format!("{sharp}5"), format!("{flat}9"), format!("{sharp}9"), format!("{flat}5"));
        let altered = [s5.as_str(), f9.as_str(), s9.as_str()];
        self.add_chord_name("alt", "major", v(&altered), v(&[&f5]), v(&[]));
        self.add_chord_name("7alt", "dominant", v(&altered), v(&[&f5]), v(&[]));
        self.add_chord_name("7sus4", "dominant", v(&["4"]), v(&[]), v(&["3"]));
        self.add_chord_name("7sus4", "suspendedfourth", v(&["7"]), v(&[]), v(&[]));
        self.add_chord_name("9sus4", "dominantninth", v(&["4"]), v(&[]), v(&["3"]));
        self.add_chord_name("9sus4", "suspendedfourth", v(&["9"]), v(&[]), v(&[]));
        self.add_chord_name("11sus4", "dominant11th", v(&["4"]), v(&[]), v(&["3"]));
        self.add_chord_name("11sus4", "suspendedfourth", v(&["11"]), v(&[]), v(&[]));
        self.add_chord_name("13sus4", "dominant13th", v(&["4"]), v(&[]), v(&["3"]));
        self.add_chord_name("13sus4", "suspendedfourth", v(&["13"]), v(&[]), v(&[]));
        self.add_chord_name("7sus2", "dominant", v(&["2"]), v(&[]), v(&["3"]));
        self.add_chord_name("7sus2", "suspendedsecond", v(&["7"]), v(&[]), v(&[]));
        self.add_chord_name(&format!("m7{flat}5"), "minorseventh", v(&[]), v(&[&f5]), v(&[]));
        self.add_chord_name("9sus2", "dominantninth", v(&["2"]), v(&[]), v(&["3"]));
        self.add_chord_name("9sus2", "suspendedsecond", v(&["9"]), v(&[]), v(&[]));
        self.add_chord_name("11sus2", "dominant11th", v(&["2"]), v(&[]), v(&["3"]));
        self.add_chord_name("11sus2", "suspendedsecond", v(&["11"]), v(&[]), v(&[]));
        self.add_chord_name("13sus2", "dominant13th", v(&["2"]), v(&[]), v(&["3"]));
        self.add_chord_name("13sus2", "suspendedsecond", v(&["13"]), v(&[]), v(&[]));
        self.add_chord_name("m(maj9)", "majorminor", v(&["9"]), v(&[]), v(&[]));
        self.add_chord_name("m(maj11)", "majorminor", v(&["11"]), v(&[]), v(&[]));
        self.add_chord_name("m(maj13)", "majorminor", v(&["13"]), v(&[]), v(&[]));
        self.add_chord_name("69", "majorsixth", v(&["9"]), v(&[]), v(&[]));
        self.add_chord_name("mi69", "minorsixth", v(&["9"]), v(&[]), v(&[]));
    }

    /// `ChordAccidentalTexts.getValue(accidental)` in a template literal: "undefined" when missing.
    fn chord_accidental_text(&self, accidental: AccidentalEnum) -> String {
        self.chord_accidental_texts.get(&accidental).cloned().unwrap_or_else(|| "undefined".to_string())
    }

    /// Curve-independent factors for the slur and tie curve points.
    fn calculate_curve_parameters_arrays(&mut self) {
        let n = self.bezier_curve_step_size as usize;
        self.t_power3 = vec![0.0; n];
        self.one_minus_t_power3 = vec![0.0; n];
        self.factor_one = vec![0.0; n];
        self.factor_two = vec![0.0; n];
        for i in 0..n {
            let t = i as f64 / self.bezier_curve_step_size;
            self.t_power3[i] = t.powf(3.0);
            self.one_minus_t_power3[i] = (1.0 - t).powf(3.0);
            self.factor_one[i] = 3.0 * (1.0 - t).powf(2.0) * t;
            self.factor_two[i] = 3.0 * (1.0 - t) * t.powf(2.0);
        }
    }
}

/// A page format; width or height 0 means an endless page.
#[derive(Clone, Debug)]
pub struct PageFormat {
    pub width: f64,
    pub height: f64,
    pub id_string: String,
}

impl PageFormat {
    /// `id_string` defaults to "noIdStringGiven" in OSMD.
    pub fn new(width: f64, height: f64, id_string: Option<&str>) -> PageFormat {
        PageFormat { width, height, id_string: id_string.unwrap_or("noIdStringGiven").to_string() }
    }

    /// 0 for an undefined (infinitely high) page.
    pub fn aspect_ratio(&self) -> f64 {
        if !self.is_undefined() { self.width / self.height } else { 0.0 }
    }

    /// OSMD also tests for `undefined` width or height, which `f64` cannot be.
    pub fn is_undefined(&self) -> bool {
        self.height == 0.0 || self.width == 0.0
    }

    pub fn undefined_page_format() -> PageFormat {
        PageFormat::new(0.0, 0.0, None)
    }

    pub fn equals(&self, other_page_format: Option<&PageFormat>) -> bool {
        match other_page_format {
            Some(other) => other.width == self.width && other.height == self.height,
            None => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::data_objects::Fraction;
    use crate::musical_score::ix::{SourceMeasureIx, VoiceEntryIx};

    #[test]
    fn computed_defaults() {
        let rules = EngravingRules::default();
        assert_eq!(rules.max_instructions_const_value, 14.25);
        assert_eq!(rules.grace_line_width, 0.10 * 0.6);
        assert_eq!(rules.sampling_unit, 3.0);
        assert_eq!(rules.default_color_notehead.as_deref(), Some("#000000"));
        assert_eq!(rules.default_color_chord_symbol, None);
        assert!(rules.page_format.is_undefined());
        assert_eq!(rules.max_measure_to_draw_index, f64::MAX);
    }

    #[test]
    fn chord_tables() {
        let rules = EngravingRules::new();
        assert_eq!(rules.chord_symbol_label_texts[&ChordSymbolEnum::Halfdiminished], "m7b5");
        assert_eq!(rules.chord_symbol_label_texts.len(), 25);
        assert_eq!(rules.chord_symbol_label_texts.get(&ChordSymbolEnum::Major), None);
        assert_eq!(rules.custom_chords.len(), 24);
        assert_eq!(rules.custom_chords[12].alternate_name, "m7b5");
        assert_eq!(rules.custom_chords[0].degrees.adds, Some(vec!["#5".into(), "b9".into(), "#9".into()]));
        let mut unicode = IndexMap::new();
        EngravingRules::reset_chord_accidental_texts(&mut unicode, true);
        assert_eq!(unicode[&AccidentalEnum::DoubleSharp], "𝄪");
    }

    #[test]
    fn add_and_rename_chord_names() {
        let mut rules = EngravingRules::new();
        rules.add_chord_name("x", "Power", vec![], vec![], vec![]);
        assert_eq!(rules.custom_chords.len(), 24);
        rules.add_chord_name("y", "29", vec![], vec![], vec![]);
        assert_eq!(rules.custom_chords.last().unwrap().chord_kind, None);
        rules.rename_chord("7sus4", "7sus");
        assert_eq!(rules.custom_chords.iter().filter(|c| c.alternate_name == "7sus").count(), 2);
    }

    #[test]
    fn curve_parameters() {
        let rules = EngravingRules::new();
        assert_eq!(rules.t_power3.len(), 1000);
        assert_eq!(rules.t_power3[500], 0.125);
        assert_eq!(rules.one_minus_t_power3[0], 1.0);
        assert_eq!(rules.factor_one[500], 0.375);
        assert_eq!(rules.factor_two[500], 0.375);
    }

    #[test]
    fn sky_bottom_line_backend() {
        let mut rules = EngravingRules::new();
        assert_eq!(
            rules.preferred_sky_bottom_line_batch_calculator_backend,
            SkyBottomLineBatchCalculatorBackendType::Plain
        );
        rules.set_preferred_sky_bottom_line_backend_automatically(80.0);
        assert_eq!(
            rules.preferred_sky_bottom_line_batch_calculator_backend,
            SkyBottomLineBatchCalculatorBackendType::WebGL
        );
        rules.set_preferred_sky_bottom_line_backend_automatically(79.0);
        assert_eq!(
            rules.preferred_sky_bottom_line_batch_calculator_backend,
            SkyBottomLineBatchCalculatorBackendType::Plain
        );
    }

    #[test]
    fn load_default_values_keeps_construction_only_fields() {
        let mut rules = EngravingRules::new();
        rules.render_count = 3;
        rules.note_distances.push(9.0);
        rules.default_color_chord_symbol = Some("#ff0000".into());
        rules.render_title = false;
        rules.load_default_values();
        assert_eq!(rules.render_count, 3);
        assert_eq!(rules.note_distances.len(), 9);
        assert_eq!(rules.default_color_chord_symbol.as_deref(), Some("#ff0000"));
        assert!(rules.render_title);
    }

    #[test]
    fn graphical_note_map() {
        let mut rules = EngravingRules::new();
        let mut note = Note::new(VoiceEntryIx::new(0), None, Fraction::default(), None, SourceMeasureIx::new(0), true);
        assert_eq!(rules.g_note(&note), None);
        rules.add_graphical_note_to_note_map(&mut note, 42);
        assert_eq!(note.note_to_graphical_note_object_id, Some(0));
        assert_eq!(rules.g_note(&note), Some(42));
        rules.clear_music_sheet_objects();
        assert_eq!(rules.g_note(&note), None);
        assert_eq!(rules.note_to_graphical_note_map_object_count, 0);
    }

    #[test]
    fn page_format() {
        let a4 = PageFormat::new(210.0, 297.0, Some("A4_P"));
        assert_eq!(a4.aspect_ratio(), 210.0 / 297.0);
        assert!(a4.equals(Some(&PageFormat::new(210.0, 297.0, None))));
        assert!(!a4.equals(None));
        assert_eq!(PageFormat::undefined_page_format().aspect_ratio(), 0.0);
        assert_eq!(PageFormat::undefined_page_format().id_string, "noIdStringGiven");
    }
}
