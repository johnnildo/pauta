//! Port of `src/OpenSheetMusicDisplay/OpenSheetMusicDisplay.ts` (OSMD 1.9.7).
//!
//! `load()` reads the model; `update_graphic()` creates the [`GraphicalMusicSheet`], which owns
//! the [`MusicSheet`] from then on (OSMD's `sheet` and `graphic.ParentMusicSheet` are one
//! object), and `render()` lays it out and runs the drawer.
//!
//! ALIAS: OSMD shares one `EngravingRules` object between itself, the sheet, the calculator and
//! the drawing parameters. The reader here takes a copy, so while a sheet is loaded its
//! `rules` are the live ones; [`OpenSheetMusicDisplay::engraving_rules`] returns them and
//! `setOptions` writes them. `reset()` takes them back into [`OpenSheetMusicDisplay::rules`],
//! so changes outlive the sheet as in OSMD. The drawer gets a copy of the drawing parameters,
//! refreshed whenever OSMD would change the shared object.
//!
//! Left out: the DOM container (its `offsetWidth` is [`OpenSheetMusicDisplay::container_width`]),
//! URL/AJAX loading, auto-resize and scrolling, the backend choice (always SVG), `exportSVG`,
//! log levels. The render backends are phase B: `render()` computes the size of each page's
//! backend ([`OpenSheetMusicDisplay::page_backend_sizes`]) and leaves creating them to phase B.
//! `MusicSheet.resetAllNoteStates` (`Note.state`) is not ported: OSMD never calls it and nothing
//! reads `Note.state`.
//!
//! M1 divergence kept: one cursor exists from the start (OSMD creates its cursors in the first
//! `render()`), so the model-level cursor works without rendering.

use crate::common::data_objects::NoteEnum;
use crate::common::enums::{ColoringModes, DrawingParametersEnum};
use crate::common::file_io::IXmlElement;
use crate::common::file_io::mxl::mxl_to_xml_string;
use crate::musical_score::graphical::drawing_enums::AutoColorSet;
use crate::musical_score::graphical::drawing_parameters::DrawingParameters;
use crate::musical_score::graphical::engraving_rules::{EngravingRules, PageFormat};
use crate::musical_score::graphical::graphical_music_sheet::GraphicalMusicSheet;
use crate::musical_score::graphical::music_sheet_calculator::MusicSheetCalculator;
use crate::musical_score::graphical::music_sheet_drawer::MusicSheetDrawer;
use crate::musical_score::graphical::vex_flow::vex_flow_backend::{PageContext, VexFlowBackend};
use crate::musical_score::graphical::vex_flow::vex_flow_text_measurer::VexFlowTextMeasurer;
use crate::musical_score::interfaces::ITextMeasurer;
use crate::musical_score::music_sheet::MusicSheet;
use crate::musical_score::score_io::music_sheet_reader::MusicSheetReader;
use crate::musical_score::score_io::music_symbol_modules::tempos_calculator::TemposCalculator;
use crate::musical_score::voice_data::expressions::AbstractExpression;
use crate::open_sheet_music_display::cursor::Cursor;
use crate::open_sheet_music_display::osmd_options::{CursorOptions, CursorType, IOSMDOptions, OSMDOptions};

/// What `load` accepts: a string, or raw file bytes (OSMD's `Blob`).
#[derive(Clone, Copy, Debug)]
pub enum LoadContent<'a> {
    Str(&'a str),
    Bytes(&'a [u8]),
}

/// The size in px of the backend OSMD creates for a page in `createOrRefreshRenderBackend`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PageBackendSize {
    pub width: f64,
    pub height: f64,
}

pub struct OpenSheetMusicDisplay {
    version: &'static str,
    /// The rules while no sheet is loaded; see the module header.
    pub rules: EngravingRules,
    graphic: Option<GraphicalMusicSheet>,
    /// `graphic.GetCalculator`.
    calculator: Option<MusicSheetCalculator>,
    drawer: Option<MusicSheetDrawer>,
    drawing_parameters: DrawingParameters,
    /// The measurer for the next graphical sheet (the current one holds it otherwise).
    text_measurer: Option<Box<dyn ITextMeasurer>>,
    /// Options from which `enableOrDisableCursors` creates the cursors.
    pub cursors_options: Vec<CursorOptions>,
    pub cursors: Vec<Cursor>,
    pub zoom: f64,
    zoom_updated: bool,
    need_backend_update: bool,
    draw_bounding_box: Option<String>,
    draw_sky_line: bool,
    draw_bottom_line: bool,
    auto_resize_enabled: bool,
    follow_cursor: bool,
    /// `OnXMLRead`: applied to the XML text before it is parsed.
    pub on_xml_read: fn(&str) -> String,
    /// The container's `offsetWidth` in px.
    pub container_width: f64,
    /// The page backends' sizes from the last `render()`.
    pub page_backend_sizes: Vec<PageBackendSize>,
    /// Creates the render context of each page's backend (OSMD's `VF.Renderer` on a new SVG
    /// element), given the page number. Default: a `RecordingContext`.
    pub page_context_factory: Box<dyn Fn(f64) -> Box<dyn PageContext>>,
}

fn recording_page_context(_page_number: f64) -> Box<dyn PageContext> {
    Box::new(pauta_engrave::recording_context::RecordingContext::new())
}

impl Default for OpenSheetMusicDisplay {
    fn default() -> Self {
        OpenSheetMusicDisplay::new()
    }
}

fn identity_xml(xml: &str) -> String {
    xml.to_string()
}

impl OpenSheetMusicDisplay {
    /// `new OpenSheetMusicDisplay(container)` with the standard options.
    pub fn new() -> Self {
        Self::with_text_measurer(Box::new(VexFlowTextMeasurer::new(&EngravingRules::default())))
    }

    pub fn with_text_measurer(text_measurer: Box<dyn ITextMeasurer>) -> Self {
        Self::with_options(text_measurer, &OSMDOptions::osmd_options_standard())
    }

    /// `new OpenSheetMusicDisplay(container, options)`.
    pub fn with_options(text_measurer: Box<dyn ITextMeasurer>, options: &IOSMDOptions) -> Self {
        let mut rules = EngravingRules::default();
        // `setOptions` creates the drawing parameters on its first call
        let enum_value = match &options.drawing_parameters {
            // `DrawingParametersEnum[name]`; an unknown name ends in the default branch
            Some(name) => drawing_parameters_enum_from(name).unwrap_or(DrawingParametersEnum::Default),
            None => DrawingParametersEnum::Default,
        };
        let drawing_parameters = DrawingParameters::new(enum_value, &mut rules);
        let mut osmd = OpenSheetMusicDisplay {
            version: "1.9.7-release",
            rules,
            graphic: None,
            calculator: None,
            drawer: None,
            drawing_parameters,
            text_measurer: Some(text_measurer),
            cursors_options: Vec::new(),
            cursors: vec![Cursor::new()],
            zoom: 1.0,
            zoom_updated: false,
            page_context_factory: Box::new(recording_page_context),
            need_backend_update: false,
            draw_bounding_box: None,
            draw_sky_line: false,
            draw_bottom_line: false,
            auto_resize_enabled: false,
            follow_cursor: false,
            on_xml_read: identity_xml,
            container_width: 0.0,
            page_backend_sizes: Vec::new(),
        };
        osmd.set_options_impl(options, true);
        osmd
    }

    pub fn version(&self) -> &'static str {
        self.version
    }

    /// `Sheet`.
    pub fn sheet(&self) -> Option<&MusicSheet> {
        self.graphic.as_ref().map(|g| &g.sheet)
    }

    pub fn sheet_mut(&mut self) -> Option<&mut MusicSheet> {
        self.graphic.as_mut().map(|g| &mut g.sheet)
    }

    /// `GraphicSheet`.
    pub fn graphic_sheet(&self) -> Option<&GraphicalMusicSheet> {
        self.graphic.as_ref()
    }

    pub fn graphic_sheet_mut(&mut self) -> Option<&mut GraphicalMusicSheet> {
        self.graphic.as_mut()
    }

    /// `Drawer`.
    pub fn drawer(&self) -> Option<&MusicSheetDrawer> {
        self.drawer.as_ref()
    }

    pub fn drawer_mut(&mut self) -> Option<&mut MusicSheetDrawer> {
        self.drawer.as_mut()
    }

    /// `graphic.GetCalculator`.
    pub fn calculator(&self) -> Option<&MusicSheetCalculator> {
        self.calculator.as_ref()
    }

    /// `DrawingParameters`.
    pub fn drawing_parameters(&self) -> &DrawingParameters {
        &self.drawing_parameters
    }

    /// `EngravingRules`: the loaded sheet's rules, or [`Self::rules`] without a sheet.
    pub fn engraving_rules(&self) -> &EngravingRules {
        match &self.graphic {
            Some(g) => &g.sheet.rules,
            None => &self.rules,
        }
    }

    pub fn engraving_rules_mut(&mut self) -> &mut EngravingRules {
        match &mut self.graphic {
            Some(g) => &mut g.sheet.rules,
            None => &mut self.rules,
        }
    }

    /// Sets the text measurer for the next graphical sheet and the current one.
    pub fn set_text_measurer(&mut self, text_measurer: Box<dyn ITextMeasurer>) {
        match &mut self.graphic {
            Some(g) => g.text_measurer = text_measurer,
            None => self.text_measurer = Some(text_measurer),
        }
    }

    /// The first cursor, with the sheet it walks.
    pub fn cursor(&mut self) -> Option<(&mut Cursor, &mut MusicSheet)> {
        let g = self.graphic.as_mut()?;
        Some((self.cursors.first_mut()?, &mut g.sheet))
    }

    /// The first cursor, with the graphical sheet it is drawn on (for `show`, `update`, ...).
    pub fn cursor_and_graphic(&mut self) -> Option<(&mut Cursor, &mut GraphicalMusicSheet)> {
        let g = self.graphic.as_mut()?;
        Some((self.cursors.first_mut()?, g))
    }

    /// Loads a MusicXML document (or .mxl archive) into the sheet; `temp_title` is the
    /// title when the score has none (OSMD's default: "Untitled Score").
    pub fn load(&mut self, content: LoadContent, temp_title: &str) -> Result<(), String> {
        self.reset();
        match content {
            LoadContent::Bytes(bytes) => match mxl_to_xml_string(bytes) {
                Ok(xml) => self.load(LoadContent::Str(&xml), temp_title),
                // not a zip: read the blob as text
                Err(_) => self.load(LoadContent::Str(&String::from_utf8_lossy(bytes)), temp_title),
            },
            LoadContent::Str(s) => {
                if s.starts_with("PK\u{3}\u{4}") {
                    // a zip in a string: OSMD reads each char as a byte
                    let bytes: Vec<u8> = s.chars().map(|c| c as u32 as u8).collect();
                    let xml =
                        mxl_to_xml_string(&bytes).map_err(|_| "OpenSheetMusicDisplay: Invalid MXL file".to_string())?;
                    return self.load(LoadContent::Str(&xml), temp_title);
                }
                if let Some(rest) = s.strip_prefix("\u{f7ef}\u{f7bb}\u{f7bf}") {
                    return self.load(LoadContent::Str(rest), temp_title);
                }
                // JS `\s` and trim() both include the BOM
                let trimmed = crate::common::js::js_trim(s);
                if !trimmed.starts_with("<?xml") {
                    return Err(if trimmed.len() < 2083 {
                        "OpenSheetMusicDisplay: loading from a URL is not supported".to_string()
                    } else {
                        "[OSMD] osmd.load(string): Could not process string. Did not find <?xml at beginning."
                            .to_string()
                    });
                }
                let modified_xml = (self.on_xml_read)(trimmed);
                let root = IXmlElement::parse_document(&modified_xml)
                    .map_err(|_| "OpenSheetMusicDisplay: Document is not a valid 'partwise' MusicXML".to_string())?;
                if root.name != "score-partwise" {
                    return Err("OpenSheetMusicDisplay: Document is not a valid 'partwise' MusicXML".to_string());
                }
                let mut reader = MusicSheetReader::new(vec![Box::new(TemposCalculator)], self.rules.clone());
                let sheet = reader
                    .create_music_sheet(&root, temp_title)
                    .ok_or_else(|| "given music sheet was incomplete or could not be loaded.".to_string())?;
                self.need_backend_update = true;
                self.update_graphic_with(sheet);
                Ok(())
            }
        }
    }

    /// (Re-)creates the graphical sheet from the music sheet.
    pub fn update_graphic(&mut self) {
        if let Some(g) = self.graphic.take() {
            self.text_measurer = Some(g.text_measurer);
            self.update_graphic_with(g.sheet);
        }
    }

    fn update_graphic_with(&mut self, sheet: MusicSheet) {
        // `new VexFlowMusicSheetCalculator(rules)` sets `MusicSheetCalculator.TextMeasurer` to a
        // new VexFlowTextMeasurer; a measurer the caller set is kept instead
        let text_measurer: Box<dyn ITextMeasurer> =
            self.text_measurer.take().unwrap_or_else(|| Box::new(VexFlowTextMeasurer::new(&sheet.rules)));
        let mut calculator = MusicSheetCalculator::default();
        let mut g = GraphicalMusicSheet::new(sheet, text_measurer);
        calculator.initialize(&mut g);
        if self.drawing_parameters.draw_cursors {
            for cursor in &mut self.cursors {
                cursor.init_with_graphic(&mut g, self.zoom);
            }
        }
        if self.drawing_parameters.drawing_parameters_enum() == DrawingParametersEnum::Leadsheet {
            g.lead_sheet = true;
        }
        self.calculator = Some(calculator);
        self.graphic = Some(g);
    }

    /// Lays out the loaded sheet and draws it.
    pub fn render(&mut self) -> Result<(), String> {
        let Some(g) = self.graphic.as_mut() else {
            return Err("OSMD: load() needs to be called before render()".to_string());
        };
        if let Some(drawer) = self.drawer.as_mut() {
            drawer.clear(g);
        }
        let rules = &mut g.sheet.rules;
        if g.sheet.source_measures[0].implicit_measure {
            if rules.min_measure_to_draw_number > 1.0 {
                rules.min_measure_to_draw_index = rules.min_measure_to_draw_number; // -1 for index, +1 for pickup
            }
            if rules.max_measure_to_draw_number > 0.0 {
                rules.max_measure_to_draw_index = rules.max_measure_to_draw_number;
            }
        }
        let mut width = self.container_width;
        if rules.render_single_horizontal_staffline {
            width = rules.sheet_maximum_width;
        }
        g.sheet.page_width = width / self.zoom / 10.0;
        let rules = &mut g.sheet.rules;
        if !rules.page_format.is_undefined() {
            rules.page_height = g.sheet.page_width / rules.page_format.aspect_ratio();
        } else {
            rules.page_height = 100001.0; // endless page
        }
        let calculator = self.calculator.as_mut().expect("the calculator is created with the graphic");
        g.re_calculate(calculator);
        if self.drawing_parameters.draw_cursors {
            g.cursors.clear();
        }
        self.create_or_refresh_render_backend();
        self.need_backend_update = false;
        let g = self.graphic.as_mut().expect("checked above");
        let drawer = self.drawer.as_mut().expect("created above");
        drawer.set_zoom(self.zoom);
        drawer.draw_sheet(g);
        self.enable_or_disable_cursors(self.drawing_parameters.draw_cursors);
        if self.drawing_parameters.draw_cursors {
            let g = self.graphic.as_mut().expect("checked above");
            for cursor in &mut self.cursors {
                cursor.update(g, self.zoom);
            }
        }
        self.zoom_updated = false;
        self.engraving_rules_mut().render_count += 1;
        Ok(())
    }

    /// Creates the drawer and works out the size of each page's backend.
    fn create_or_refresh_render_backend(&mut self) {
        // the old backends go with the old drawer (OSMD frees them and empties the container)
        let mut drawer = MusicSheetDrawer::new(self.drawing_parameters.clone());
        drawer.drawable_bounding_box_element = self.draw_bounding_box.clone();
        drawer.bottom_line_visible = self.draw_bottom_line;
        drawer.sky_line_visible = self.draw_sky_line;
        let g = self.graphic.as_ref().expect("render() checked the graphic");
        let rules = &g.sheet.rules;
        let mut width = self.container_width;
        if rules.render_single_horizontal_staffline {
            let page = g.music_pages[0];
            width =
                (rules.page_left_margin + g.boxes[g[page].position_and_shape].size().width + rules.page_right_margin)
                    * 10.0
                    * self.zoom;
        }
        self.page_backend_sizes.clear();
        for &page in &g.music_pages {
            let page_number = g[page].page_number.unwrap_or(f64::NAN);
            if page_number > rules.max_page_to_draw_number {
                break;
            }
            // `createBackend(backendType, page)`: an SVG backend
            let mut backend = VexFlowBackend::new_svg((self.page_context_factory)(page_number), self.zoom);
            backend.graphical_music_page = Some(page);
            let height = if !rules.page_format.is_undefined() {
                width / rules.page_format.aspect_ratio()
            } else {
                let bb = &g.boxes[g[page].position_and_shape];
                let mut height = bb.size().height;
                height += rules.page_bottom_margin;
                height += bb.border_top();
                if rules.render_title {
                    height += rules.title_top_distance;
                }
                height * self.zoom * 10.0
            };
            backend.resize(width, height);
            backend.clear(rules);
            // OSMD passes DefaultColorMusic even when it is undefined; the default rules set it
            if let Some(color) = rules.default_color_music.as_deref() {
                backend.get_context().set_fill_style(color);
                backend.get_context().set_stroke_style(color);
            }
            drawer.backends.push(backend);
            self.page_backend_sizes.push(PageBackendSize { width, height });
        }
        self.drawer = Some(drawer);
    }

    /// Whether `render()` can be called.
    pub fn is_ready_to_render(&self) -> bool {
        self.graphic.is_some()
    }

    /// Clears what was drawn and unloads the sheet.
    pub fn clear(&mut self) {
        if let (Some(drawer), Some(g)) = (self.drawer.as_mut(), self.graphic.as_ref()) {
            drawer.clear(g);
        }
        self.reset();
    }

    /// `setOptions`: applies the options that are given.
    pub fn set_options(&mut self, options: &IOSMDOptions) -> Result<(), String> {
        self.set_options_checked(options, false)
    }

    fn set_options_impl(&mut self, options: &IOSMDOptions, constructing: bool) {
        self.set_options_checked(options, constructing).expect("the standard options are valid");
    }

    fn set_options_checked(&mut self, options: &IOSMDOptions, constructing: bool) -> Result<(), String> {
        let rules: &mut EngravingRules = match &mut self.graphic {
            Some(g) => &mut g.sheet.rules,
            None => &mut self.rules,
        };
        // while constructing, `with_options` has created the drawing parameters
        if let Some(name) = &options.drawing_parameters
            && !constructing
        {
            let value = drawing_parameters_enum_from(&name.to_lowercase()).unwrap_or(DrawingParametersEnum::Default);
            self.drawing_parameters.set_drawing_parameters_enum(value, rules);
        }
        self.on_xml_read = options.on_xml_read.unwrap_or(identity_xml);
        let backend_not_initialized = self.drawer.is_none() || self.page_backend_sizes.is_empty();
        self.need_backend_update = backend_not_initialized;
        if let Some(auto_beam) = options.auto_beam {
            rules.auto_beam_notes = auto_beam;
        }
        if let Some(auto_beam_options) = &options.auto_beam_options {
            let mut auto_beam_options = auto_beam_options.clone();
            if auto_beam_options.maintain_stem_directions.is_none() {
                auto_beam_options.maintain_stem_directions = Some(false);
            }
            rules.auto_beam_options = auto_beam_options.clone();
            if let Some(groups) = &auto_beam_options.groups {
                for fraction in groups {
                    if fraction.len() != 2 {
                        return Err("Each fraction in autoBeamOptions.groups must be of length 2, e.g. [3,4] for beaming three fourths".to_string());
                    }
                }
            }
        }
        if let Some(v) = options.percussion_one_line_cutoff {
            rules.percussion_one_line_cutoff = v;
        }
        if rules.percussion_one_line_cutoff != 0.0
            && let Some(v) = options.percussion_force_voices_one_line_cutoff
        {
            rules.percussion_force_voices_one_line_cutoff = v;
        }
        if let Some(v) = options.align_rests {
            rules.align_rests = v;
        }
        if options.coloring_mode.is_some() {
            Self::set_coloring_mode_on(rules, options)?;
        }
        if let Some(v) = options.coloring_enabled {
            rules.coloring_enabled = v;
        }
        if let Some(v) = options.color_stems_like_noteheads {
            rules.color_stems_like_noteheads = v;
        }
        let dp = &mut self.drawing_parameters;
        if options.disable_cursor == Some(true) {
            dp.draw_cursors = false;
        }
        if options.draw_hidden_notes == Some(true) {
            dp.draw_hidden_notes = true;
        }
        if let Some(v) = options.draw_credits {
            dp.set_draw_credits(v, rules);
        }
        if let Some(v) = options.draw_composer {
            dp.set_draw_composer(v, rules);
        }
        if let Some(v) = options.draw_title {
            dp.set_draw_title(v, rules);
        }
        if let Some(v) = options.draw_subtitle {
            dp.set_draw_subtitle(v, rules);
        }
        if let Some(v) = options.draw_lyricist {
            dp.set_draw_lyricist(v, rules);
        }
        if let Some(v) = options.draw_metronome_marks {
            rules.metronome_marks_drawn = v;
        }
        if let Some(v) = options.draw_part_names {
            dp.set_draw_part_names(v, rules);
            if options.draw_part_abbreviations != Some(true) {
                rules.render_part_abbreviations = v;
            }
        }
        if let Some(v) = options.draw_part_abbreviations {
            rules.render_part_abbreviations = v;
        }
        if options.draw_fingerings == Some(false) {
            rules.render_fingerings = false;
        }
        if let Some(v) = options.draw_measure_numbers {
            rules.render_measure_numbers = v;
        }
        if options.draw_measure_numbers_only_at_system_start == Some(true) {
            rules.render_measure_numbers_only_at_system_start = true;
        }
        if let Some(v) = options.draw_lyrics {
            rules.render_lyrics = v;
        }
        if let Some(v) = options.draw_time_signatures {
            rules.render_time_signatures = v;
        }
        if let Some(v) = options.draw_slurs {
            rules.render_slurs = v;
        }
        if let Some(v) = options.measure_number_interval {
            rules.measure_number_label_offset = v;
        }
        if let Some(v) = options.use_xml_measure_numbers {
            rules.use_xml_measure_numbers = v;
        }
        if let Some(v) = &options.fingering_position {
            rules.fingering_position = AbstractExpression::placement_enum_from_string(v);
        }
        if let Some(v) = options.fingering_inside_stafflines {
            rules.fingering_inside_stafflines = v;
        }
        if let Some(v) = options.new_system_from_xml {
            rules.new_system_at_xml_new_system_attribute = v;
        }
        if let Some(v) = options.new_system_from_new_page_in_xml {
            rules.new_system_at_xml_new_page_attribute = v;
        }
        if let Some(v) = options.new_page_from_xml {
            rules.new_page_at_xml_new_page_attribute = v;
        }
        if let Some(v) = options.fill_empty_measures_with_whole_rest {
            rules.fill_empty_measures_with_whole_rest = v;
        }
        if let Some(v) = options.follow_cursor {
            self.follow_cursor = v;
        }
        if let Some(v) = options.set_wanted_stem_direction_by_xml {
            rules.set_wanted_stem_direction_by_xml = v;
        }
        match options.dark_mode {
            Some(true) => {
                rules.apply_default_color_music("#FFFFFF");
                rules.page_background_color = Some("#000000".to_string());
                rules.dark_mode_enabled = true;
            }
            Some(false) => {
                rules.apply_default_color_music("#000000");
                rules.page_background_color = None;
                rules.dark_mode_enabled = false;
            }
            None => {}
        }
        if let Some(v) = non_empty(&options.default_color_music) {
            rules.apply_default_color_music(v);
        }
        if let Some(v) = non_empty(&options.default_color_notehead) {
            rules.default_color_notehead = Some(v.to_string());
        }
        if let Some(v) = non_empty(&options.default_color_rest) {
            rules.default_color_rest = Some(v.to_string());
        }
        if let Some(v) = non_empty(&options.default_color_stem) {
            rules.default_color_stem = Some(v.to_string());
        }
        if let Some(v) = non_empty(&options.default_color_label) {
            rules.default_color_label = Some(v.to_string());
        }
        if let Some(v) = non_empty(&options.default_color_title) {
            rules.default_color_title = Some(v.to_string());
        }
        if let Some(v) = non_empty(&options.default_font_family) {
            rules.default_font_family = v.to_string();
        }
        // `if (options.defaultFontStyle)`: FontStyles.Regular (0) is falsy
        if let Some(v) = options.default_font_style
            && v as i32 != 0
        {
            rules.default_font_style = v;
        }
        if let Some(v) = options.draw_up_to_measure_number
            && v >= 0.0
        {
            rules.max_measure_to_draw_index = (v - 1.0).max(0.0);
            rules.max_measure_to_draw_number = v;
        }
        if let Some(v) = options.draw_from_measure_number
            && v >= 0.0
        {
            rules.min_measure_to_draw_index = (v - 1.0).max(0.0);
            rules.min_measure_to_draw_number = v;
        }
        if let Some(v) = options.draw_up_to_page_number
            && truthy(v)
        {
            rules.max_page_to_draw_number = v;
        }
        if let Some(v) = options.draw_up_to_system_number
            && truthy(v)
        {
            rules.max_system_to_draw_number = v;
        }
        if options.tuplets_ratioed == Some(true) {
            rules.tuplets_ratioed = true;
        }
        if options.tuplets_bracketed == Some(true) {
            rules.tuplets_bracketed = true;
        }
        if options.triplets_bracketed == Some(true) {
            rules.triplets_bracketed = true;
        }
        if let Some(v) = &options.page_format {
            let new_page_format = Self::string_to_page_format(v);
            self.need_backend_update = !new_page_format.equals(Some(&rules.page_format));
            rules.page_format = new_page_format;
        }
        if let Some(v) = &options.page_background_color {
            rules.page_background_color = Some(v.clone());
        }
        if let Some(v) = options.render_single_horizontal_staffline {
            rules.render_single_horizontal_staffline = v;
        }
        if let Some(v) = options.spacing_factor_softmax {
            rules.softmax_factor_vex_flow = v;
        }
        if let Some(v) = options.spacing_between_text_lines {
            rules.spacing_between_text_lines = v;
        }
        if let Some(v) = options.stretch_last_system_line {
            rules.stretch_last_system_line = v;
        }
        if let Some(v) = options.auto_generate_multiple_rest_measures_from_rest_measures {
            rules.auto_generate_multiple_rest_measures_from_rest_measures = v;
        }
        self.cursors_options = match &options.cursors_options {
            Some(v) => v.clone(),
            None => vec![CursorOptions {
                r#type: CursorType::Standard,
                color: rules.default_color_cursor.clone().unwrap_or_default(),
                alpha: 0.5,
                follow: true,
            }],
        };
        if let Some(v) = options.preferred_sky_bottom_line_batch_calculator_backend {
            rules.preferred_sky_bottom_line_batch_calculator_backend = v;
        }
        if let Some(v) = options.sky_bottom_line_batch_min_measures {
            rules.sky_bottom_line_batch_min_measures = v;
        }
        self.sync_drawer_drawing_parameters();
        Ok(())
    }

    /// `setColoringMode`.
    pub fn set_coloring_mode(&mut self, options: &IOSMDOptions) -> Result<(), String> {
        let rules = self.engraving_rules_mut();
        Self::set_coloring_mode_on(rules, options)
    }

    fn set_coloring_mode_on(rules: &mut EngravingRules, options: &IOSMDOptions) -> Result<(), String> {
        if options.coloring_mode == Some(ColoringModes::Xml) {
            rules.coloring_mode = ColoringModes::Xml;
            return Ok(());
        }
        let note_indices = [NoteEnum::C, NoteEnum::D, NoteEnum::E, NoteEnum::F, NoteEnum::G, NoteEnum::A, NoteEnum::B];
        let color_set_string: Vec<String> = match options.coloring_mode {
            Some(ColoringModes::CustomColorSet) => {
                let custom = match &options.coloring_set_custom {
                    Some(c) if c.len() == 8 => c,
                    _ => {
                        return Err("Invalid amount of colors: With coloringModes.customColorSet, you have to provide a coloringSetCustom parameter (array) with 8 strings (C to B, rest note).".to_string());
                    }
                };
                for color_string in custom {
                    let valid = color_string.len() == 7
                        && color_string.starts_with('#')
                        && color_string[1..].chars().all(|c| c.is_ascii_hexdigit());
                    if !valid {
                        return Err(format!(
                            "One of the color strings in options.coloringSetCustom was not a valid HTML Hex color:\n{color_string}"
                        ));
                    }
                }
                custom.clone()
            }
            Some(ColoringModes::AutoColoring) => AutoColorSet::VALUES.iter().map(|c| c.as_str().to_string()).collect(),
            _ => unreachable!("only called with a coloring mode"),
        };
        let mut coloring_set_current = indexmap::IndexMap::new();
        for (i, note) in note_indices.iter().enumerate() {
            coloring_set_current.insert(*note as i32, color_set_string[i].clone());
        }
        coloring_set_current.insert(-1, color_set_string.last().expect("8 colors").clone());
        rules.coloring_set_current = Some(coloring_set_current);
        rules.coloring_mode = options.coloring_mode.expect("checked by the caller");
        Ok(())
    }

    /// Hides the cursors, unloads the sheet (keeping its rules), resets zoom and render count.
    fn reset(&mut self) {
        if self.drawing_parameters.draw_cursors {
            for cursor in &mut self.cursors {
                cursor.hide();
            }
        }
        if let Some(g) = self.graphic.take() {
            self.rules = g.sheet.rules;
            self.text_measurer = Some(g.text_measurer);
        }
        self.calculator = None;
        self.zoom = 1.0;
        self.rules.render_count = 0;
    }

    /// `enableOrDisableCursors`: (re)creates the cursors from `cursors_options`, keeping their
    /// position and visibility when `RestoreCursorAfterRerender` is set.
    pub fn enable_or_disable_cursors(&mut self, enable: bool) {
        self.drawing_parameters.draw_cursors = enable;
        self.sync_drawer_drawing_parameters();
        if enable {
            for i in 0..self.cursors_options.len() {
                let hidden = self.cursors.get(i).is_none_or(|c| c.hidden);
                let previous_iterator = self.cursors.get(i).filter(|c| c.has_iterator()).map(|c| c.iterator().clone());
                if let Some(c) = self.cursors.get_mut(i) {
                    c.hide();
                }
                // OSMD attaches the cursor element to its page's backend container (DOM); here the
                // cursor keeps its page number (`update_current_page`), all a renderer needs
                let cursor = Cursor::with_options(self.cursors_options[i].clone());
                if i < self.cursors.len() {
                    self.cursors[i] = cursor;
                } else {
                    self.cursors.push(cursor);
                }
                let restore = self.engraving_rules().restore_cursor_after_rerender;
                if let Some(g) = self.graphic.as_mut() {
                    self.cursors[i].init_with_graphic(g, self.zoom);
                }
                if restore {
                    self.cursors[i].hidden = hidden;
                    if previous_iterator.is_some() {
                        self.cursors[i].set_iterator(previous_iterator);
                        if let Some(g) = self.graphic.as_mut() {
                            self.cursors[i].update(g, self.zoom);
                        }
                    }
                }
            }
        } else {
            for cursor in &mut self.cursors {
                cursor.hide();
            }
        }
    }

    fn sync_drawer_drawing_parameters(&mut self) {
        // ALIAS: OSMD's drawer holds the same DrawingParameters object
        if let Some(drawer) = self.drawer.as_mut() {
            drawer.drawing_parameters = self.drawing_parameters.clone();
        }
    }

    /// `PageFormatStandards[name]`.
    pub fn page_format_standard(name: &str) -> Option<PageFormat> {
        let (w, h) = match name {
            "A3_L" => (420.0, 297.0),
            "A3_P" => (297.0, 420.0),
            "A4_L" => (297.0, 210.0),
            "A4_P" => (210.0, 297.0),
            "A5_L" => (210.0, 148.0),
            "A5_P" => (148.0, 210.0),
            "A6_L" => (148.0, 105.0),
            "A6_P" => (105.0, 148.0),
            "Endless" => return Some(PageFormat::undefined_page_format()),
            "Letter_L" => (279.4, 215.9),
            "Letter_P" => (215.9, 279.4),
            _ => return None,
        };
        Some(PageFormat::new(w, h, Some(name)))
    }

    /// `StringToPageFormat`: `"<w>x<h>"`, a standard name (spaces and `Landscape`/`Portrait`
    /// allowed once each), or the endless page.
    pub fn string_to_page_format(page_format_string: &str) -> PageFormat {
        let mut page_format = PageFormat::undefined_page_format();
        if let Some((w, h)) = page_format_string.split_once('x')
            && !w.is_empty()
            && !h.is_empty()
            && w.chars().all(|c| c.is_ascii_digit())
            && h.chars().all(|c| c.is_ascii_digit())
        {
            let width = crate::common::js::js_parse_int(w);
            let height = crate::common::js::js_parse_int(h);
            if width > 0.0 && width < 32768.0 && height > 0.0 && height < 32768.0 {
                page_format = PageFormat::new(width, height, Some(&format!("customPageFormat{page_format_string}")));
            }
        }
        // JS `replace` with a string pattern replaces the first occurrence only
        let s = page_format_string.replacen(' ', "_", 1).replacen("Landscape", "L", 1).replacen("Portrait", "P", 1);
        if let Some(standard) = Self::page_format_standard(&s) {
            return standard;
        }
        page_format
    }

    /// `setPageFormat`.
    pub fn set_page_format(&mut self, format_id: &str) {
        let new_page_format = Self::string_to_page_format(format_id);
        self.need_backend_update = !new_page_format.equals(Some(&self.engraving_rules().page_format));
        self.engraving_rules_mut().page_format = new_page_format;
    }

    pub fn set_custom_page_format(&mut self, width: f64, height: f64) {
        if width > 0.0 && height > 0.0 {
            self.engraving_rules_mut().page_format = PageFormat::new(width, height, None);
        }
    }

    pub fn set_draw_sky_line(&mut self, value: bool) {
        self.draw_sky_line = value;
        if let Some(drawer) = self.drawer.as_mut() {
            drawer.sky_line_visible = value;
        }
    }

    /// `DrawSkyLine` (OSMD reads the drawer's flag and crashes without a drawer).
    pub fn draw_sky_line(&self) -> bool {
        self.drawer.as_ref().expect("DrawSkyLine before render()").sky_line_visible
    }

    pub fn set_draw_bottom_line(&mut self, value: bool) {
        self.draw_bottom_line = value;
        if let Some(drawer) = self.drawer.as_mut() {
            drawer.bottom_line_visible = value;
        }
    }

    pub fn draw_bottom_line(&self) -> bool {
        self.drawer.as_ref().expect("DrawBottomLine before render()").bottom_line_visible
    }

    pub fn draw_bounding_box(&self) -> Option<&str> {
        self.draw_bounding_box.as_deref()
    }

    /// `setDrawBoundingBox(value, render)`; the `DrawBoundingBox` setter renders.
    pub fn set_draw_bounding_box(&mut self, value: Option<String>, render: bool) -> Result<(), String> {
        self.draw_bounding_box = value.clone();
        if let Some(drawer) = self.drawer.as_mut() {
            drawer.drawable_bounding_box_element = value;
        }
        if render {
            self.render()?;
        }
        Ok(())
    }

    pub fn auto_resize_enabled(&self) -> bool {
        self.auto_resize_enabled
    }

    pub fn set_auto_resize_enabled(&mut self, value: bool) {
        self.auto_resize_enabled = value;
    }

    pub fn set_zoom(&mut self, value: f64) {
        self.zoom = value;
        self.zoom_updated = true;
        if let Some(calculator) = self.calculator.as_mut() {
            calculator.beams_need_update = self.zoom_updated;
        }
    }

    pub fn follow_cursor(&self) -> bool {
        self.follow_cursor
    }

    pub fn set_follow_cursor(&mut self, value: bool) {
        self.follow_cursor = value;
    }

    pub fn need_backend_update(&self) -> bool {
        self.need_backend_update
    }
}

/// `DrawingParametersEnum[name]`.
fn drawing_parameters_enum_from(name: &str) -> Option<DrawingParametersEnum> {
    [
        DrawingParametersEnum::Allon,
        DrawingParametersEnum::Compact,
        DrawingParametersEnum::Compacttight,
        DrawingParametersEnum::Default,
        DrawingParametersEnum::Leadsheet,
        DrawingParametersEnum::Preview,
        DrawingParametersEnum::Thumbnail,
    ]
    .into_iter()
    .find(|e| e.as_str() == name)
}

/// A string option that is truthy.
fn non_empty(v: &Option<String>) -> Option<&str> {
    v.as_deref().filter(|s| !s.is_empty())
}

fn truthy(v: f64) -> bool {
    v != 0.0 && !v.is_nan()
}

#[cfg(test)]
mod tests {
    use super::*;

    const ONE_NOTE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<score-partwise version="3.1"><part-list><score-part id="P1"><part-name>P</part-name></score-part></part-list>
<part id="P1"><measure number="1"><attributes><divisions>1</divisions></attributes>
<note><pitch><step>C</step><octave>4</octave></pitch><duration>4</duration><type>whole</type></note></measure></part>
</score-partwise>"#;

    #[test]
    fn page_formats_from_strings() {
        let f = OpenSheetMusicDisplay::string_to_page_format("A4 Portrait");
        assert_eq!((f.width, f.height, f.id_string.as_str()), (210.0, 297.0, "A4_P"));
        let f = OpenSheetMusicDisplay::string_to_page_format("640x480");
        assert_eq!((f.width, f.height, f.id_string.as_str()), (640.0, 480.0, "customPageFormat640x480"));
        assert!(OpenSheetMusicDisplay::string_to_page_format("Endless").is_undefined());
        assert!(OpenSheetMusicDisplay::string_to_page_format("40000x10").is_undefined());
        assert!(OpenSheetMusicDisplay::string_to_page_format("bogus").is_undefined());
    }

    #[test]
    fn options_write_the_live_rules_and_survive_reloading() {
        let mut osmd = OpenSheetMusicDisplay::new();
        assert_eq!(osmd.cursors_options.len(), 1);
        assert_eq!(osmd.cursors_options[0].color, "#33e02f");
        osmd.set_options(&IOSMDOptions { draw_from_measure_number: Some(3.0), ..Default::default() }).unwrap();
        assert_eq!(osmd.engraving_rules().min_measure_to_draw_index, 2.0);
        osmd.load(LoadContent::Str(ONE_NOTE), "t").unwrap();
        // the reader took the rules along
        assert_eq!(osmd.sheet().unwrap().rules.min_measure_to_draw_number, 3.0);
        let options = IOSMDOptions { page_format: Some("A4_L".into()), dark_mode: Some(true), ..Default::default() };
        osmd.set_options(&options).unwrap();
        assert_eq!(osmd.engraving_rules().page_format.id_string, "A4_L");
        assert_eq!(osmd.engraving_rules().page_background_color.as_deref(), Some("#000000"));
        osmd.load(LoadContent::Str(ONE_NOTE), "t").unwrap();
        assert_eq!(osmd.engraving_rules().page_format.id_string, "A4_L");
    }

    #[test]
    fn coloring_modes() {
        let mut osmd = OpenSheetMusicDisplay::new();
        let auto = IOSMDOptions { coloring_mode: Some(ColoringModes::AutoColoring), ..Default::default() };
        osmd.set_options(&auto).unwrap();
        let set = osmd.engraving_rules().coloring_set_current.clone().unwrap();
        assert_eq!(set.keys().copied().collect::<Vec<_>>(), vec![0, 2, 4, 5, 7, 9, 11, -1]);
        assert_eq!(set[&-1], "#000000");
        let bad = IOSMDOptions {
            coloring_mode: Some(ColoringModes::CustomColorSet),
            coloring_set_custom: Some(vec!["#000000".into(); 7]),
            ..Default::default()
        };
        assert!(osmd.set_options(&bad).is_err());
        let bad_color = IOSMDOptions {
            coloring_mode: Some(ColoringModes::CustomColorSet),
            coloring_set_custom: Some(vec!["#00000g".into(); 8]),
            ..Default::default()
        };
        assert!(osmd.set_options(&bad_color).is_err());
    }

    #[test]
    fn render_needs_a_sheet_and_counts_renders() {
        let mut osmd = OpenSheetMusicDisplay::new();
        assert!(osmd.render().is_err());
        osmd.load(LoadContent::Str(ONE_NOTE), "t").unwrap();
        osmd.container_width = 1200.0;
        osmd.render().unwrap();
        assert_eq!(osmd.engraving_rules().render_count, 1);
        assert_eq!(osmd.sheet().unwrap().page_width, 120.0);
        assert_eq!(osmd.engraving_rules().page_height, 100001.0);
        assert!(osmd.drawer().is_some());
        assert_eq!(osmd.cursors.len(), 1);
        osmd.load(LoadContent::Str(ONE_NOTE), "t").unwrap();
        assert_eq!(osmd.engraving_rules().render_count, 0);
    }
}
