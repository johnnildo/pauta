//! Port of `src/MusicalScore/Graphical/MusicSheetDrawer.ts` (OSMD 1.9.7).
//!
//! Port of `src/MusicalScore/Graphical/VexFlow/VexFlowMusicSheetDrawer.ts` too: OSMD's only
//! subclass of `MusicSheetDrawer`, here one type. It draws through one [`VexFlowBackend`] per
//! page (`backends`, created by `OpenSheetMusicDisplay`), each around a `RenderContext`.
//!
//! `SVGNode`/`SVGElement` assignments and the DOM side (`getStemSVG`, the CSS classes OSMD adds
//! to returned nodes) are left out; the drawer's `graphicalMusicSheet` and `rules` are the `g`
//! argument. DIVERGENCE: `drawSheet` sets VexFlow's globals (`STAVE_LINE_THICKNESS`,
//! `STEM_WIDTH`, `DEFAULT_NOTATION_FONT_SCALE`, `DEFAULT_TAB_FONT_SCALE`) from the rules;
//! pauta-engrave has them as constants, equal to the values the default rules give, so rules
//! that change `StaffLineWidth`, `StemWidth` or the VexFlow font scales have no effect.

use crate::common::data_objects::{PointF2D, RectangleF2D};
use crate::common::enums::FontStyles;
use crate::common::enums::TextAlignmentEnum;
use crate::common::js::{js_min, js_trim};
use crate::musical_score::graphical::abstract_graphical_expression::GraphicalExpression;
use crate::musical_score::graphical::abstract_graphical_expression::GraphicalExpressionKind;
use crate::musical_score::graphical::bounding_box::BoundingBox;
use crate::musical_score::graphical::drawing_enums::{GraphicalLayers, OutlineAndFillStyleEnum};
use crate::musical_score::graphical::drawing_mode::{MusicSymbolDrawingStyle, PhonicScoreModes};
use crate::musical_score::graphical::drawing_parameters::DrawingParameters;
use crate::musical_score::graphical::graphical_continuous_dynamic_expression::GraphicalContinuousDynamicExpression;
use crate::musical_score::graphical::graphical_glissando::GraphicalGlissando;
use crate::musical_score::graphical::graphical_label::GraphicalLabel;
use crate::musical_score::graphical::graphical_line::GraphicalLine;
use crate::musical_score::graphical::graphical_measure::GraphicalMeasure;
use crate::musical_score::graphical::graphical_measure::MeasureKind;
use crate::musical_score::graphical::graphical_music_sheet::GraphicalMusicSheet;
use crate::musical_score::graphical::graphical_note::GraphicalNote;
use crate::musical_score::graphical::graphical_object::GraphicalObjectRef;
use crate::musical_score::graphical::graphical_octave_shift::GraphicalOctaveShift;
use crate::musical_score::graphical::graphical_pedal::GraphicalPedal;
use crate::musical_score::graphical::ix::*;
use crate::musical_score::graphical::music_symbol::MusicSymbol;
use crate::musical_score::graphical::selection_end_symbol::SelectionEndSymbol;
use crate::musical_score::graphical::selection_start_symbol::SelectionStartSymbol;
use crate::musical_score::graphical::vex_flow::vex_flow_backend::VexFlowBackend;
use crate::musical_score::graphical::vex_flow::vex_flow_instrument_bracket::InstrumentBracket;
use crate::musical_score::label::Label;
use crate::musical_score::voice_data::expressions::PlacementEnum;

/// `unitInPixels` (VexFlowMusicSheetDrawer.ts): pixels per OSMD unit.
pub const UNIT_IN_PIXELS: f64 = 10.0;

#[derive(Debug)]
pub struct MusicSheetDrawer {
    pub drawing_parameters: DrawingParameters,
    pub split_screen_line_color: f64,
    pub midi_playback_available: bool,
    /// OSMD's default is the string "None": truthy, so the debug-box traversal always runs and
    /// matches no class.
    pub drawable_bounding_box_element: Option<String>,
    pub sky_line_visible: bool,
    pub bottom_line_visible: bool,
    phonic_score_mode: PhonicScoreModes,
    // VexFlowMusicSheetDrawer
    /// `Backends`: one per drawn page.
    pub backends: Vec<VexFlowBackend>,
    /// `backend`: the index of the backend being drawn into.
    backend: usize,
    zoom: f64,
    /// Counts the drawn pages (OSMD keeps it although `drawPage` uses `PageNumber`).
    page_idx: usize,
}

impl MusicSheetDrawer {
    /// `new VexFlowMusicSheetDrawer(drawingParameters)` (the text measurer is the sheet's).
    pub fn new(drawing_parameters: DrawingParameters) -> MusicSheetDrawer {
        MusicSheetDrawer {
            drawing_parameters,
            split_screen_line_color: -1.0,
            midi_playback_available: false,
            drawable_bounding_box_element: Some("None".to_string()),
            sky_line_visible: false,
            bottom_line_visible: false,
            phonic_score_mode: PhonicScoreModes::Manual,
            backends: Vec::new(),
            backend: 0,
            zoom: 1.0,
            page_idx: 0,
        }
    }

    /// `set Mode`
    pub fn set_mode(&mut self, value: PhonicScoreModes) {
        self.phonic_score_mode = value;
    }

    /// `this.backend`.
    pub fn current_backend(&mut self) -> &mut VexFlowBackend {
        let ix = self.backend;
        self.backends.get_mut(ix).expect("VexFlowMusicSheetDrawer: no backend for the page")
    }

    pub fn clear(&mut self, g: &GraphicalMusicSheet) {
        for backend in &mut self.backends {
            backend.clear(&g.sheet.rules);
        }
    }

    pub fn set_zoom(&mut self, zoom: f64) {
        self.zoom = zoom;
    }

    pub fn draw_sheet(&mut self, g: &mut GraphicalMusicSheet) {
        // VexFlowMusicSheetDrawer: the VexFlow globals are constants here (see the header)
        self.page_idx = 0;
        for page in g.music_pages.clone() {
            if g[page].page_number.unwrap_or(f64::NAN) > g.sheet.rules.max_page_to_draw_number {
                break;
            }
            let zoom = self.zoom;
            let backend = self.backends.get_mut(self.page_idx).expect("VexFlowMusicSheetDrawer.drawSheet: no backend");
            backend.graphical_music_page = Some(page);
            backend.scale(zoom);
            self.page_idx += 1;
        }
        self.page_idx = 0;
        self.backend = 0;
        self.draw_split_screen_line();
        if self.drawing_parameters.draw_cursors {
            for line in g.cursors.clone() {
                let mut psi = BoundingBox::new(None, false);
                psi.set_absolute_position(line.start);
                psi.set_border_bottom(line.end.y - line.start.y);
                psi.set_border_right(line.width / 2.0);
                psi.set_border_left(-line.width / 2.0);
                if self.is_visible(&psi) {
                    self.draw_line_as_vertical_rectangle(&line, GraphicalLayers::Cursor as i32);
                }
            }
        }
        if self.drawing_parameters.draw_scroll_indicator {
            self.draw_scroll_indicator();
        }
        let pages_to_draw = js_min(g.music_pages.len() as f64, g.sheet.rules.max_page_to_draw_number);
        let mut i = 0usize;
        while (i as f64) < pages_to_draw {
            let page = g.music_pages[i];
            self.draw_page(g, page);
            i += 1;
        }
    }

    pub fn draw_line_as_horizontal_rectangle(&mut self, line: &GraphicalLine, layer: i32) {
        let mut rectangle =
            RectangleF2D::new(line.start.x, line.end.y - line.width / 2.0, line.end.x - line.start.x, line.width);
        rectangle = self.apply_screen_transformation_for_rect(rectangle);
        self.render_rectangle(rectangle, layer, line.style_id as i32, line.color_hex.as_deref(), 1.0);
    }

    /// Note: unlike the horizontal variant, OSMD does not pass the line's colour.
    pub fn draw_line_as_vertical_rectangle(&mut self, line: &GraphicalLine, layer: i32) {
        let line_start = line.start;
        let line_width = line.width;
        let mut rectangle =
            RectangleF2D::new(line_start.x - line_width / 2.0, line_start.y, line_width, line.end.y - line_start.y);
        rectangle = self.apply_screen_transformation_for_rect(rectangle);
        self.render_rectangle(rectangle, layer, line.style_id as i32, None, 1.0);
    }

    pub fn draw_line_as_horizontal_rectangle_with_offset(
        &mut self,
        line: &GraphicalLine,
        offset: PointF2D,
        layer: i32,
    ) {
        let start = PointF2D::new(line.start.x + offset.x, line.start.y + offset.y);
        let end = PointF2D::new(line.end.x + offset.x, line.end.y + offset.y);
        let width = line.width;
        let mut rectangle = RectangleF2D::new(start.x, end.y - width / 2.0, end.x - start.x, width);
        rectangle = self.apply_screen_transformation_for_rect(rectangle);
        self.render_rectangle(rectangle, layer, line.style_id as i32, None, 1.0);
    }

    pub fn draw_line_as_vertical_rectangle_with_offset(&mut self, line: &GraphicalLine, offset: PointF2D, layer: i32) {
        let start = PointF2D::new(line.start.x + offset.x, line.start.y + offset.y);
        let end = PointF2D::new(line.end.x + offset.x, line.end.y + offset.y);
        let width = line.width;
        let mut rectangle = RectangleF2D::new(start.x, start.y, width, end.y - start.y);
        rectangle = self.apply_screen_transformation_for_rect(rectangle);
        self.render_rectangle(rectangle, layer, line.style_id as i32, None, 1.0);
    }

    pub fn draw_rectangle(&mut self, g: &GraphicalMusicSheet, rect: GraphicalRectangleIx, layer: i32) {
        let psi = &g.boxes[g[rect].position_and_shape];
        let mut rectangle = RectangleF2D::new(
            psi.absolute_position().x,
            psi.absolute_position().y,
            psi.border_right(),
            psi.border_bottom(),
        );
        rectangle = self.apply_screen_transformation_for_rect(rectangle);
        self.render_rectangle(rectangle, layer, g[rect].style as i32, None, 1.0);
    }

    /// Units to pixels (from `VexFlowMusicSheetDrawer`; the base class throws).
    pub fn calculate_pixel_distance(&self, unit_distance: f64) -> f64 {
        unit_distance * UNIT_IN_PIXELS
    }

    /// Converts the label's position to the top left of its bitmap and renders it.
    pub fn draw_label(&mut self, g: &GraphicalMusicSheet, graphical_label: GraphicalLabelIx, layer: i32) {
        let bb = &g.boxes[g[graphical_label].position_and_shape];
        if !self.is_visible(bb) {
            return;
        }
        let label = &g[graphical_label].label;
        if js_trim(&label.text).is_empty() {
            return;
        }
        let mut screen_position = self.apply_screen_transformation(bb.absolute_position());
        let font_height_in_pixel =
            self.calculate_pixel_distance(label.font_height.expect("GraphicalLabel without fontHeight"));
        let width_in_pixel = self.calculate_pixel_distance(bb.size().width);
        let bitmap_width = width_in_pixel.ceil();
        let text_lines = g[graphical_label]
            .text_lines
            .as_ref()
            .expect("MusicSheetDrawer.drawLabel: TextLines undefined (borders never set)")
            .len() as f64;
        let bitmap_height = (font_height_in_pixel * (0.2 + text_lines)).ceil();
        match label.text_alignment {
            TextAlignmentEnum::LeftTop => {}
            TextAlignmentEnum::LeftCenter => screen_position.y -= bitmap_height / 2.0,
            TextAlignmentEnum::LeftBottom => screen_position.y -= bitmap_height,
            TextAlignmentEnum::CenterTop => screen_position.x -= bitmap_width / 2.0,
            TextAlignmentEnum::CenterCenter => {
                screen_position.x -= bitmap_width / 2.0;
                screen_position.y -= bitmap_height / 2.0;
            }
            TextAlignmentEnum::CenterBottom => {
                screen_position.x -= bitmap_width / 2.0;
                screen_position.y -= bitmap_height;
            }
            TextAlignmentEnum::RightTop => screen_position.x -= bitmap_width,
            TextAlignmentEnum::RightCenter => {
                screen_position.x -= bitmap_width;
                screen_position.y -= bitmap_height / 2.0;
            }
            TextAlignmentEnum::RightBottom => {
                screen_position.x -= bitmap_width;
                screen_position.y -= bitmap_height;
            }
        }
        self.render_label(
            g,
            graphical_label,
            layer,
            bitmap_width,
            bitmap_height,
            font_height_in_pixel,
            screen_position,
        );
    }

    /// Units to pixels (from `VexFlowMusicSheetDrawer`).
    pub fn apply_screen_transformation(&self, point: PointF2D) -> PointF2D {
        PointF2D::new(point.x * UNIT_IN_PIXELS, point.y * UNIT_IN_PIXELS)
    }

    pub fn apply_screen_transformations(&self, points: &[PointF2D]) -> Vec<PointF2D> {
        points.iter().map(|&p| self.apply_screen_transformation(p)).collect()
    }

    /// Units to pixels (from `VexFlowMusicSheetDrawer`).
    pub fn apply_screen_transformation_for_rect(&self, rectangle: RectangleF2D) -> RectangleF2D {
        RectangleF2D::new(
            rectangle.x * UNIT_IN_PIXELS,
            rectangle.y * UNIT_IN_PIXELS,
            rectangle.width * UNIT_IN_PIXELS,
            rectangle.height * UNIT_IN_PIXELS,
        )
    }

    fn draw_split_screen_line(&mut self) {}

    /// `renderRectangle` (in pixels).
    pub fn render_rectangle(
        &mut self,
        rectangle: RectangleF2D,
        _layer: i32,
        style_id: i32,
        color_hex: Option<&str>,
        alpha: f64,
    ) {
        self.current_backend().render_rectangle(rectangle, style_id, color_hex, alpha);
    }

    fn draw_scroll_indicator(&mut self) {}

    fn draw_selection_start_symbol(&mut self, _symbol: &SelectionStartSymbol) {}

    fn draw_selection_end_symbol(&mut self, _symbol: &SelectionEndSymbol) {}

    /// `renderLabel`: each text line at the screen position, one line height further down.
    #[allow(clippy::too_many_arguments)]
    pub fn render_label(
        &mut self,
        g: &GraphicalMusicSheet,
        graphical_label: GraphicalLabelIx,
        _layer: i32,
        _bitmap_width: f64,
        _bitmap_height: f64,
        font_height_in_pixel: f64,
        mut screen_position: PointF2D,
    ) {
        let gl = &g[graphical_label];
        if !gl.label.print {
            return;
        }
        let rules = &g.sheet.rules;
        let height = gl.label.font_height.expect("GraphicalLabel without fontHeight") * UNIT_IN_PIXELS;
        let font = gl.label.font;
        let mut color: Option<String> = None;
        if rules.coloring_enabled {
            color = gl.label.color_default.clone();
            if let Some(c) = gl.color_xml.clone().filter(|c| !c.is_empty()) {
                color = Some(c);
            }
            if color.as_deref().is_none_or(str::is_empty) {
                color = rules.default_color_label.clone();
            }
        }
        // `!fontStyle` is also true for FontStyles.Regular (0)
        let font_style = match gl.label.font_style {
            Some(style) if style != FontStyles::Regular => style,
            _ => rules.default_font_style,
        };
        let Some(text_lines) = gl.text_lines.as_ref() else { return };
        let several = text_lines.len() > 1;
        for line in text_lines {
            let x_offset_in_pixel = self.calculate_pixel_distance(line.x_offset);
            let line_position = PointF2D::new(screen_position.x + x_offset_in_pixel, screen_position.y);
            // OSMD passes the label's own font family (undefined: the backend's default)
            self.current_backend().render_text(
                rules,
                height,
                font_style,
                font,
                &line.text,
                font_height_in_pixel,
                line_position,
                color.as_deref(),
                gl.label.font_family.as_deref(),
            );
            screen_position.y += font_height_in_pixel;
            if several {
                screen_position.y += rules.spacing_between_text_lines;
            }
        }
    }

    /// `drawMeasure`: the VexFlow measure at its absolute position, then its staff entries'
    /// fingerings, chord symbols, lyrics and buzz rolls.
    pub fn draw_measure(&mut self, g: &mut GraphicalMusicSheet, measure: GraphicalMeasureIx) {
        let abs = g.boxes[g[measure].position_and_shape].absolute_position();
        GraphicalMeasure::set_absolute_coordinates(g, measure, abs.x * UNIT_IN_PIXELS, abs.y * UNIT_IN_PIXELS);
        // VexFlow errors are logged and drawing goes on
        let _ = GraphicalMeasure::draw(g, measure, self.current_backend().get_context());
        let mut new_buzz_roll_id = 0;
        for staff_entry in g[measure].staff_entries.clone() {
            self.draw_staff_entry(g, staff_entry);
            new_buzz_roll_id = self.draw_buzz_rolls(g, staff_entry, new_buzz_roll_id);
        }
    }

    /// Draws a "z" across the stem of every note with an unmeasured tremolo.
    pub fn draw_buzz_rolls(
        &mut self,
        g: &GraphicalMusicSheet,
        staff_entry: GraphicalStaffEntryIx,
        mut new_buzz_roll_id: usize,
    ) -> usize {
        for &gve in &g[staff_entry].graphical_voice_entries {
            for &note in &g[gve].notes {
                let source = g.sheet.note(g[note].source_note);
                if source.tremolo_info.as_ref().and_then(|t| t.tremolo_unmeasured) != Some(true) {
                    continue;
                }
                let thickness = g.sheet.rules.tremolo_buzz_roll_thickness;
                let base_length = 0.9;
                let base_height = 0.5;
                // always set in OSMD once VexFlow notes exist
                let Some((vf_note, _)) = g[note].vf.vfnote else { continue };
                let vf_note = &g.vf[vf_note];
                let direction_sign = vf_note.get_stem_direction();
                // OSMD tests `stemElement.getBbox` (not `getBBox`), which never exists, so it always
                // takes the stem's own coordinates
                let stem_height = vf_note.get_stem_length() / 10.0;
                let stem = vf_note.get_stem().expect("buzz roll note without stem");
                let mut stem_tip = PointF2D::new(stem.x_begin / 10.0, stem.y_top / 10.0);
                if direction_sign == 1.0 {
                    stem_tip.y -= stem_height;
                }
                let mut start_height = stem_tip.y + stem_height / 3.0;
                if vf_note.get_beam_count() > 1.0 {
                    start_height = stem_tip.y + (stem_height / 2.0);
                    if direction_sign == -1.0 {
                        start_height -= base_height + 0.2;
                    }
                }
                let buzz_start_x = stem_tip.x - 0.5;
                let buzz_start_y = start_height;
                let movements = [
                    PointF2D::new(0.0, -thickness),
                    PointF2D::new(base_length - thickness, 0.0),
                    PointF2D::new(-base_length + thickness, -base_height),
                    PointF2D::new(0.0, -thickness),
                    PointF2D::new(base_length, 0.0),
                    PointF2D::new(0.0, thickness),
                    PointF2D::new(-base_length + thickness, 0.0),
                    PointF2D::new(base_length - thickness, base_height),
                    PointF2D::new(0.0, thickness),
                    PointF2D::new(-base_length, 0.0),
                ];
                let mut path_points = vec![PointF2D::new(buzz_start_x, buzz_start_y)];
                for movement in movements {
                    let current_point = *path_points.last().expect("not empty");
                    path_points.push(PointF2D::new(current_point.x + movement.x, current_point.y - movement.y));
                }
                let page = GraphicalNote::parent_music_page(g, note);
                self.draw_path(g, &path_points, page, true, Some(&format!("buzzRoll{new_buzz_roll_id}")));
                new_buzz_roll_id += 1;
            }
        }
        new_buzz_roll_id
    }

    /// `DrawOverlayLine`: a line on the given page's backend, after rendering.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_overlay_line(
        &mut self,
        g: &GraphicalMusicSheet,
        start: PointF2D,
        stop: PointF2D,
        music_page: GraphicalMusicPageIx,
        color: &str,
        line_width: f64,
        id: Option<&str>,
    ) {
        let page_number = g[music_page].page_number.unwrap_or(0.0);
        if page_number == 0.0 || page_number > self.backends.len() as f64 || page_number < 1.0 {
            return; // OSMD logs an invalid page number
        }
        let start = self.apply_screen_transformation(start);
        let stop = self.apply_screen_transformation(stop);
        let id = id.map(str::to_string).unwrap_or_else(|| {
            format!(
                "overlayLine {}/{}",
                crate::common::js::js_number_to_string(start.x),
                crate::common::js::js_number_to_string(start.y)
            )
        });
        self.backends[page_number as usize - 1].render_line(start, stop, color, line_width * UNIT_IN_PIXELS, Some(&id));
    }

    /// `DrawPath`: a path on the backend of `music_page`.
    pub fn draw_path(
        &mut self,
        g: &GraphicalMusicSheet,
        input_points: &[PointF2D],
        music_page: Option<GraphicalMusicPageIx>,
        fill: bool,
        id: Option<&str>,
    ) {
        let page_number = music_page.and_then(|p| g[p].page_number).expect("DrawPath: note without page");
        let transformed_points = self.apply_screen_transformations(input_points);
        let backend = self.backends.get_mut(page_number as usize - 1).expect("DrawPath: no backend for the page");
        backend.render_path(&transformed_points, fill, id);
    }

    fn draw_staff_entry(&mut self, g: &mut GraphicalMusicSheet, staff_entry: GraphicalStaffEntryIx) {
        for fingering_entry in g[staff_entry].fingering_entries.clone() {
            self.draw_label(g, fingering_entry, GraphicalLayers::Notes as i32);
        }
        for container in g[staff_entry].graphical_chord_containers.clone() {
            let label = g.chord_symbol_containers[container.ix()].graphical_label;
            self.draw_label(g, label, GraphicalLayers::Notes as i32);
        }
        if g.sheet.rules.render_lyrics && !g[staff_entry].lyrics_entries.is_empty() {
            let entries = g[staff_entry].lyrics_entries.clone();
            self.draw_lyrics(g, &entries, GraphicalLayers::Notes as i32);
        }
    }

    fn draw_lyrics(&mut self, g: &mut GraphicalMusicSheet, lyric_entries: &[GraphicalLyricEntryIx], layer: i32) {
        for &lyrics_entry in lyric_entries {
            let label = g[lyrics_entry].graphical_label;
            g[label].label.color_default = g.sheet.rules.default_color_lyrics.clone();
            self.draw_label(g, label, layer);
        }
    }

    /// From `VexFlowMusicSheetDrawer.drawSkyLine`.
    pub fn draw_sky_line(&mut self, g: &GraphicalMusicSheet, staff_line: StaffLineIx) {
        let bb = &g.boxes[g[staff_line].position_and_shape];
        let start_position = bb.absolute_position();
        let width = bb.size().width;
        let line = g[staff_line].sky_bottom_line.sky_line.clone().expect("StaffLine.SkyLine undefined");
        self.draw_sampled_line(g, &line, start_position, width, "#FF0000FF");
    }

    /// From `VexFlowMusicSheetDrawer.drawBottomLine`.
    pub fn draw_bottom_line(&mut self, g: &GraphicalMusicSheet, staff_line: StaffLineIx) {
        let bb = &g.boxes[g[staff_line].position_and_shape];
        let start_position = PointF2D::new(bb.absolute_position().x, bb.absolute_position().y);
        let width = bb.size().width;
        let line = g[staff_line].sky_bottom_line.bottom_line.clone().expect("StaffLine.BottomLine undefined");
        self.draw_sampled_line(g, &line, start_position, width, "#0000FFFF");
    }

    /// `VexFlowMusicSheetDrawer.drawSampledLine`: the step function of a sky or bottom line,
    /// one horizontal and one vertical segment per change of value. `drawLine` gets VexFlow's
    /// default width 0.2.
    fn draw_sampled_line(
        &mut self,
        g: &GraphicalMusicSheet,
        line: &[f64],
        start_position: PointF2D,
        width: f64,
        color: &str,
    ) {
        let mut indices: Vec<usize> = Vec::new();
        let mut current_value = 0.0;
        for (i, &v) in line.iter().enumerate() {
            if v != current_value {
                indices.push(i);
                current_value = v;
            }
        }
        let absolute = start_position;
        let w = 0.2;
        if !indices.is_empty() {
            let sampling_unit = g.sheet.rules.sampling_unit;
            let x = |i: usize| i as f64 / sampling_unit + absolute.x;
            let horizontal_start = PointF2D::new(absolute.x, absolute.y);
            let horizontal_end = PointF2D::new(x(indices[0]), absolute.y);
            self.draw_line(horizontal_start, horizontal_end, color, w);
            if line[0] >= 0.0 {
                let vertical_start = PointF2D::new(x(indices[0]), absolute.y);
                let vertical_end = PointF2D::new(x(indices[0]), absolute.y + line[indices[0]]);
                self.draw_line(vertical_start, vertical_end, color, w);
            }
            for i in 1..indices.len() {
                let horizontal_start = PointF2D::new(x(indices[i - 1]), absolute.y + line[indices[i - 1]]);
                let horizontal_end = PointF2D::new(x(indices[i]), absolute.y + line[indices[i - 1]]);
                self.draw_line(horizontal_start, horizontal_end, color, w);
                let vertical_start = PointF2D::new(x(indices[i]), absolute.y + line[indices[i - 1]]);
                let vertical_end = PointF2D::new(x(indices[i]), absolute.y + line[indices[i]]);
                self.draw_line(vertical_start, vertical_end, color, w);
            }
            let last = *indices.last().unwrap();
            // always true: an index is below the length
            if last < line.len() {
                let horizontal_start = PointF2D::new(x(last), absolute.y + line[last]);
                let horizontal_end = PointF2D::new(absolute.x + width, absolute.y + line[last]);
                self.draw_line(horizontal_start, horizontal_end, color, w);
            } else {
                let horizontal_start = PointF2D::new(x(last), absolute.y);
                let horizontal_end = PointF2D::new(absolute.x + width, absolute.y);
                self.draw_line(horizontal_start, horizontal_end, color, w);
            }
        } else {
            let start = PointF2D::new(absolute.x, absolute.y);
            let end = PointF2D::new(absolute.x + width, absolute.y);
            self.draw_line(start, end, color, w);
        }
    }

    pub fn draw_instrument_brace(
        &mut self,
        g: &mut GraphicalMusicSheet,
        brace: InstrumentBracketIx,
        _system: MusicSystemIx,
    ) {
        let ctx = self.current_backend().get_context();
        ctx.open_group(Some("brace"), None, None);
        InstrumentBracket::draw(g, brace, ctx);
        ctx.close_group();
    }

    pub fn draw_group_bracket(
        &mut self,
        g: &mut GraphicalMusicSheet,
        bracket: InstrumentBracketIx,
        _system: MusicSystemIx,
    ) {
        let ctx = self.current_backend().get_context();
        ctx.open_group(Some("bracket"), None, None);
        InstrumentBracket::draw(g, bracket, ctx);
        ctx.close_group();
    }

    pub fn is_visible(&self, _psi: &BoundingBox) -> bool {
        true
    }

    pub fn draw_music_system(&mut self, g: &mut GraphicalMusicSheet, system: MusicSystemIx) {
        let abs_bounding_rect_with_margin = self.get_system_abs_bounding_rect(g, system);
        let system_bounding_box_in_pixels = self.get_sytem_bounding_box_in_pixels(abs_bounding_rect_with_margin);
        self.draw_music_system_components(g, system, system_bounding_box_in_pixels, abs_bounding_rect_with_margin);
    }

    pub fn get_sytem_bounding_box_in_pixels(&self, abs_bounding_rect_with_margin: RectangleF2D) -> RectangleF2D {
        let mut system_bounding_box_in_pixels =
            self.apply_screen_transformation_for_rect(abs_bounding_rect_with_margin);
        system_bounding_box_in_pixels.x =
            crate::common::data_objects::fraction::js_round(system_bounding_box_in_pixels.x);
        system_bounding_box_in_pixels.y =
            crate::common::data_objects::fraction::js_round(system_bounding_box_in_pixels.y);
        system_bounding_box_in_pixels
    }

    pub fn get_system_abs_bounding_rect(&self, g: &GraphicalMusicSheet, system: MusicSystemIx) -> RectangleF2D {
        let bb = &g.boxes[g[system].position_and_shape];
        let rel_bounding_rect = bb.bounding_rectangle().expect("MusicSystem: BoundingRectangle undefined");
        RectangleF2D::new(
            bb.absolute_position().x + bb.border_left() - 1.0,
            bb.absolute_position().y + bb.border_top() - 1.0,
            rel_bounding_rect.width + 6.0,
            rel_bounding_rect.height + 2.0,
        )
    }

    pub fn draw_music_system_components(
        &mut self,
        g: &mut GraphicalMusicSheet,
        music_system: MusicSystemIx,
        _system_bounding_box_in_pixels: RectangleF2D,
        _abs_bounding_rect_with_margin: RectangleF2D,
    ) {
        if self.drawing_parameters.draw_selection_start_symbol
            && let Some(symbol) = g.selection_start_symbol.clone()
            && self.is_visible(&g.boxes[symbol.position_and_shape])
        {
            self.draw_selection_start_symbol(&symbol);
        }
        if self.drawing_parameters.draw_selection_end_symbol
            && let Some(symbol) = g.selection_end_symbol.clone()
            && self.is_visible(&g.boxes[symbol.position_and_shape])
        {
            self.draw_selection_end_symbol(&symbol);
        }
        let staff_lines = g[music_system].staff_lines.clone();
        for &staff_line in &staff_lines {
            self.draw_staff_line(g, staff_line);
            if g.sheet.rules.render_lyrics {
                if !g[staff_line].lyrics_dashes.is_empty() {
                    let dashes = g[staff_line].lyrics_dashes.clone();
                    self.draw_dashes(g, &dashes);
                }
                if !g[staff_line].lyric_lines.is_empty() {
                    self.draw_lyric_lines(g, staff_line);
                }
            }
        }
        for system_line in g[music_system].system_lines.clone() {
            self.draw_system_line_object(g, system_line);
        }
        let parent = g[music_system].parent;
        if g.sheet.rules.render_system_labels_after_first_page
            || (parent.is_some() && parent == g.music_pages.first().copied())
        {
            for label in g[music_system].labels.values().copied().collect::<Vec<_>>() {
                self.draw_label(g, label, GraphicalLayers::Notes as i32);
            }
        }
        let instruments_visible =
            (0..g.sheet.instruments.len()).filter(|&i| g.sheet.instruments[i].is_visible(&g.sheet)).count();
        for bracket in g[music_system].instrument_brackets.clone() {
            self.draw_instrument_brace(g, bracket, music_system);
        }
        if !g.sheet.instruments.is_empty() {
            if instruments_visible > 1 {
                for bracket in g[music_system].group_brackets.clone() {
                    self.draw_group_bracket(g, bracket, music_system);
                }
            } else {
                for bracket in g[music_system].group_brackets.clone() {
                    g[bracket].visible = false;
                }
            }
        }
        if !self.lead_sheet(g) {
            for label in g[music_system].measure_number_labels.clone() {
                self.draw_label(g, label, GraphicalLayers::Notes as i32);
            }
        }
        for &staff_line in &staff_lines {
            self.draw_staff_line_symbols(g, staff_line);
        }
        if self.drawing_parameters.draw_marked_areas {
            self.draw_marked_areas(g, music_system);
        }
        if self.drawing_parameters.draw_comments {
            self.draw_comment(g, music_system);
        }
    }

    pub fn activate_system_rendering(
        &mut self,
        _system_id: usize,
        _abs_bounding_rect: RectangleF2D,
        _system_bounding_box_in_pixels: RectangleF2D,
        _create_new_image: bool,
    ) -> bool {
        true
    }

    fn draw_system_line_object(&mut self, _g: &GraphicalMusicSheet, _system_line: SystemLineIx) {}

    /// Wrapped in a context group (OSMD gives the returned SVG node the class "staffline" and an
    /// id; the context call itself has no arguments).
    pub fn draw_staff_line(&mut self, g: &mut GraphicalMusicSheet, staff_line: StaffLineIx) {
        self.current_backend().get_context().open_group(None, None, None);
        for measure in g[staff_line].measures.clone() {
            self.draw_measure(g, measure);
        }
        if g.sheet.rules.render_lyrics && !g[staff_line].lyrics_dashes.is_empty() {
            let dashes = g[staff_line].lyrics_dashes.clone();
            self.draw_dashes(g, &dashes);
        }
        self.draw_octave_shifts(g, staff_line);
        self.draw_pedals(g, staff_line);
        self.draw_expressions(g, staff_line);
        if self.sky_line_visible {
            self.draw_sky_line(g, staff_line);
        }
        if self.bottom_line_visible {
            self.draw_bottom_line(g, staff_line);
        }
        let absolute_pos = g.boxes[g[staff_line].position_and_shape].absolute_position();
        if g.sheet.rules.render_slurs {
            self.draw_slurs(g, staff_line, absolute_pos);
        }
        if g.sheet.rules.render_glissandi {
            self.draw_glissandi(g, staff_line, absolute_pos);
        }
        self.current_backend().get_context().close_group();
    }

    fn draw_slurs(&mut self, g: &GraphicalMusicSheet, staff_line: StaffLineIx, absolute_pos: PointF2D) {
        for &graphical_slur in &g[staff_line].graphical_slurs {
            // crossed slurs are not drawn: their curve is not calculated
            if g.sheet.slur(g[graphical_slur].slur).is_crossed(&g.sheet) {
                continue;
            }
            self.draw_slur(g, graphical_slur, absolute_pos);
        }
    }

    fn draw_glissandi(&mut self, g: &mut GraphicalMusicSheet, staff_line: StaffLineIx, absolute_pos: PointF2D) {
        for glissando in g[staff_line].graphical_glissandi.clone() {
            self.draw_glissando(g, glissando, absolute_pos);
        }
    }

    fn draw_glissando(&mut self, g: &mut GraphicalMusicSheet, glissando: GraphicalGlissandoIx, abs: PointF2D) {
        let staff_line = g[glissando].staff_line.expect("GraphicalGlissando without StaffLine");
        if !g.sheet.staff(g[staff_line].parent_staff).is_tab {
            GraphicalGlissando::calculate_line(g, glissando);
        }
        if let Some(line) = g[glissando].line.clone() {
            // y stays: calculateLine works with absolute y positions
            let new_start = PointF2D::new(line.start.x + abs.x, line.start.y);
            let new_end = PointF2D::new(line.end.x + abs.x, line.end.y);
            let color = g[glissando].color.clone().unwrap_or_else(|| "#000000FF".to_string());
            let width = g[glissando].width.unwrap_or(0.2);
            self.draw_line(new_start, new_end, &color, width);
        } else {
            let ctx = self.current_backend().get_context();
            let vf = &mut g.vf;
            if let Some(tie) = g.glissandi[glissando.ix()].vf.vf_tie.as_mut() {
                let _ = tie.draw(vf, ctx);
            }
        }
    }

    fn draw_slur(&mut self, g: &GraphicalMusicSheet, graphical_slur: GraphicalSlurIx, abs: PointF2D) {
        let curve = &g[graphical_slur].curve;
        let mut p1 = PointF2D::new(curve.bezier_start_pt.x + abs.x, curve.bezier_start_pt.y + abs.y);
        let mut p2 = PointF2D::new(curve.bezier_start_control_pt.x + abs.x, curve.bezier_start_control_pt.y + abs.y);
        let mut p3 = PointF2D::new(curve.bezier_end_control_pt.x + abs.x, curve.bezier_end_control_pt.y + abs.y);
        let mut p4 = PointF2D::new(curve.bezier_end_pt.x + abs.x, curve.bezier_end_pt.y + abs.y);
        let mut curve_points_in_pixels = vec![
            self.apply_screen_transformation(p1),
            self.apply_screen_transformation(p2),
            self.apply_screen_transformation(p3),
            self.apply_screen_transformation(p4),
        ];
        // a second, outer curve gives the slur its thickness
        if g[graphical_slur].placement == Some(PlacementEnum::Above) {
            p1.y -= 0.05;
            p2.y -= 0.3;
            p3.y -= 0.3;
            p4.y -= 0.05;
        } else {
            p1.y += 0.05;
            p2.y += 0.3;
            p3.y += 0.3;
            p4.y += 0.05;
        }
        curve_points_in_pixels.push(self.apply_screen_transformation(p1));
        curve_points_in_pixels.push(self.apply_screen_transformation(p2));
        curve_points_in_pixels.push(self.apply_screen_transformation(p3));
        curve_points_in_pixels.push(self.apply_screen_transformation(p4));
        let start_note = g.sheet.slur(g[graphical_slur].slur).start_note.and_then(|n| GraphicalNote::from_note(g, n));
        let svg_id = start_note.and_then(|n| GraphicalNote::get_svg_id(g, n));
        self.current_backend().render_curve(&curve_points_in_pixels, svg_id.as_deref());
    }

    /// Moves the staff line's lyric lines to absolute coordinates (in place, as OSMD does) and
    /// draws them.
    pub fn draw_lyric_lines(&mut self, g: &mut GraphicalMusicSheet, staff_line: StaffLineIx) {
        let abs = g.boxes[g[staff_line].position_and_shape].absolute_position();
        let width = g.sheet.rules.lyric_underscore_line_width;
        for i in 0..g[staff_line].lyric_lines.len() {
            let lyric_line = &mut g[staff_line].lyric_lines[i];
            lyric_line.start.y += abs.y;
            lyric_line.end.y += abs.y;
            lyric_line.start.x += abs.x;
            lyric_line.end.x += abs.x;
            let lyric_line = lyric_line.clone();
            self.draw_graphical_line(&lyric_line, width, lyric_line.color_hex.as_deref().unwrap_or("black"));
        }
    }

    /// Instantaneous and continuous dynamics, tempo and unknown expressions.
    pub fn draw_expressions(&mut self, g: &mut GraphicalMusicSheet, staff_line: StaffLineIx) {
        for expression in g[staff_line].abstract_expressions.clone() {
            match &g[expression].kind {
                GraphicalExpressionKind::InstantaneousDynamic(_) => self.draw_instantaneous_dynamic(g, expression),
                GraphicalExpressionKind::InstantaneousTempo(_) => {
                    let parent_measure = GraphicalExpression::source_expression(g, expression).parent_measure;
                    // `undefined <= 1` is false
                    let first_measure =
                        parent_measure.is_some_and(|m| g.sheet.source_measures[m.ix()].measure_number <= 1);
                    if first_measure && !g.sheet.rules.render_first_tempo_expression {
                        continue;
                    }
                    let label = g[expression].label.expect("GraphicalInstantaneousTempoExpression without label");
                    self.draw_label(g, label, GraphicalLayers::Notes as i32);
                }
                GraphicalExpressionKind::ContinuousDynamic(_) => self.draw_continuous_dynamic(g, expression),
                GraphicalExpressionKind::Unknown(_) => {
                    let label = g[expression].label.expect("GraphicalUnknownExpression without label");
                    self.draw_label(g, label, GraphicalLayers::Notes as i32);
                }
            }
        }
    }

    pub fn draw_graphical_line(&mut self, graphical_line: &GraphicalLine, line_width: f64, color_or_style: &str) {
        self.draw_line(graphical_line.start, graphical_line.end, color_or_style, line_width);
    }

    /// `drawLine` (OSMD's defaults: colour "#000000FF", width 0.2 units).
    pub fn draw_line(&mut self, start: PointF2D, stop: PointF2D, color: &str, line_width: f64) {
        let start = self.apply_screen_transformation(start);
        let stop = self.apply_screen_transformation(stop);
        self.current_backend().render_line(start, stop, color, line_width * UNIT_IN_PIXELS, None);
    }

    pub fn draw_dashes(&mut self, g: &GraphicalMusicSheet, lyrics_dashes: &[GraphicalLabelIx]) {
        for &dash in lyrics_dashes {
            self.draw_label(g, dash, GraphicalLayers::Notes as i32);
        }
    }

    pub fn draw_octave_shifts(&mut self, g: &mut GraphicalMusicSheet, staff_line: StaffLineIx) {
        for octave_shift in g[staff_line].octave_shifts.clone() {
            let Some(mut text_bracket) = GraphicalOctaveShift::get_text_bracket(g, octave_shift) else {
                continue; // VexFlow throws without a start note; OSMD logs it
            };
            if let Some(color) = g.sheet.rules.default_color_music.clone().filter(|c| !c.is_empty()) {
                text_bracket.render_options.color = color;
            }
            let ctx = self.current_backend().get_context();
            // VexFlow errors are logged
            let _ = text_bracket.draw(&mut g.vf, ctx);
        }
    }

    pub fn draw_pedals(&mut self, g: &mut GraphicalMusicSheet, staff_line: StaffLineIx) {
        for pedal in g[staff_line].pedals.clone() {
            let mut pedal_marking = GraphicalPedal::get_pedal_marking(g, pedal);
            // OSMD assigns DefaultColorMusic even when it is undefined; the default rules set it
            if let Some(color) = g.sheet.rules.default_color_music.clone() {
                pedal_marking.render_options.color = color;
            }
            let ctx = self.current_backend().get_context();
            // VexFlow errors are not caught here in OSMD either; the port skips the marking
            let _ = pedal_marking.draw(&mut g.vf, ctx);
        }
    }

    /// Draws the five staff lines at the staff line's position (unused by OSMD).
    pub fn draw_staff_lines(&mut self, g: &GraphicalMusicSheet, staff_line: StaffLineIx) {
        let position = g.boxes[g[staff_line].position_and_shape].absolute_position();
        for line in g[staff_line].staff_lines.clone().into_iter().take(5) {
            let line = line.expect("StaffLine.StaffLines[i] undefined");
            self.draw_line_as_horizontal_rectangle_with_offset(&line, position, GraphicalLayers::Notes as i32);
        }
    }

    pub fn draw_instantaneous_dynamic(
        &mut self,
        g: &mut GraphicalMusicSheet,
        instantaneous_dynamic: GraphicalExpressionIx,
    ) {
        let label = g[instantaneous_dynamic].label.expect("VexFlowInstantaneousDynamicExpression without label");
        self.draw_label(g, label, GraphicalLayers::Notes as i32);
    }

    /// A verbal one as its label, a wedge as its lines.
    pub fn draw_continuous_dynamic(&mut self, g: &mut GraphicalMusicSheet, expression: GraphicalExpressionIx) {
        if GraphicalContinuousDynamicExpression::is_verbal(g, expression) {
            let label = g[expression].label.expect("verbal continuous dynamic without label");
            self.draw_label(g, label, GraphicalLayers::Notes as i32);
        } else {
            let GraphicalExpressionKind::ContinuousDynamic(cd) = &g[expression].kind else { return };
            let lines = cd.lines.clone();
            let abs = g.boxes[g[g[expression].parent_staff_line].position_and_shape].absolute_position();
            for line in lines {
                let start = PointF2D::new(abs.x + line.start.x, abs.y + line.start.y);
                let end = PointF2D::new(abs.x + line.end.x, abs.y + line.end.y);
                self.draw_line(start, end, line.color_hex.as_deref().unwrap_or("#000000"), line.width);
            }
        }
    }

    /// Empty in OSMD (no subclass draws symbols).
    pub fn draw_symbol(
        &mut self,
        _symbol: MusicSymbol,
        _symbol_style: MusicSymbolDrawingStyle,
        _position: PointF2D,
        _scaling_factor: f64,
        _layer: i32,
    ) {
    }

    fn lead_sheet(&self, g: &GraphicalMusicSheet) -> bool {
        g.lead_sheet
    }

    pub fn draw_page(&mut self, g: &mut GraphicalMusicSheet, page: GraphicalMusicPageIx) {
        // VexFlowMusicSheetDrawer: the page's backend
        self.backend = g[page].page_number.expect("drawPage: page without PageNumber") as usize - 1;
        self.draw_page_base(g, page);
        self.page_idx += 1;
    }

    fn draw_page_base(&mut self, g: &mut GraphicalMusicSheet, page: GraphicalMusicPageIx) {
        if !self.is_visible(&g.boxes[g[page].position_and_shape]) {
            return;
        }
        for system in g[page].music_systems.clone() {
            if self.is_visible(&g.boxes[g[system].position_and_shape]) {
                self.draw_music_system(g, system);
            }
        }
        if g.music_pages.first() == Some(&page) {
            for label in g[page].labels.clone() {
                self.draw_label(g, label, GraphicalLayers::Notes as i32);
            }
        }
        // Debug boxes last: only then are all calculations done. An empty string is falsy.
        if let Some(t) = self.drawable_bounding_box_element.clone()
            && !t.is_empty()
        {
            let bb = g[page].position_and_shape;
            self.draw_bounding_boxes(g, bb, 0, &t, false);
        }
    }

    /// Draws the boxes of all objects of class `type_` (or "all") under `start_box`.
    fn draw_bounding_boxes(
        &mut self,
        g: &mut GraphicalMusicSheet,
        start_box: BoundingBoxIx,
        mut layer: i32,
        type_: &str,
        draw_class_name: bool,
    ) {
        let data_object =
            g.boxes[start_box].data_object().expect("MusicSheetDrawer.drawBoundingBoxes: box without DataObject");
        let data_object_string = Self::class_name(g, data_object);
        let type_match = match type_ {
            "all" => true,
            "VexFlowStaffEntry" => matches!(data_object, GraphicalObjectRef::StaffEntry(_)),
            "VexFlowMeasure" => matches!(data_object, GraphicalObjectRef::Measure(_)),
            "VexFlowGraphicalNote" => matches!(data_object, GraphicalObjectRef::Note(_)),
            "VexFlowVoiceEntry" => matches!(data_object, GraphicalObjectRef::VoiceEntry(_)),
            "GraphicalLabel" => matches!(data_object, GraphicalObjectRef::Label(_)),
            "VexFlowStaffLine" => matches!(data_object, GraphicalObjectRef::StaffLine(_)),
            "SystemLine" => matches!(data_object, GraphicalObjectRef::SystemLine(_)),
            "StaffLineActivitySymbol" => matches!(data_object, GraphicalObjectRef::StaffLineActivitySymbol(_)),
            "VexFlowContinuousDynamicExpression" => data_object_string == "VexFlowContinuousDynamicExpression",
            _ => false,
        };
        if type_match || data_object_string == type_ {
            let label_text = draw_class_name.then_some(data_object_string);
            self.draw_bounding_box(g, start_box, None, true, label_text, layer);
        }
        layer += 1;
        for child in g.boxes[start_box].child_elements().to_vec() {
            self.draw_bounding_boxes(g, child, layer, type_, false);
        }
    }

    /// `DataObject.constructor.name`: the class OSMD instantiates for the object.
    pub fn class_name(g: &GraphicalMusicSheet, object: GraphicalObjectRef) -> &'static str {
        match object {
            GraphicalObjectRef::Page(_) => "GraphicalMusicPage",
            GraphicalObjectRef::MusicSystem(_) => "VexFlowMusicSystem",
            GraphicalObjectRef::StaffLine(_) => "VexFlowStaffLine",
            GraphicalObjectRef::Measure(m) => match g[m].kind {
                MeasureKind::Normal => "VexFlowMeasure",
                MeasureKind::MultiRest => "VexFlowMultiRestMeasure",
                MeasureKind::Tab => "VexFlowTabMeasure",
            },
            GraphicalObjectRef::StaffEntry(_) => "VexFlowStaffEntry",
            GraphicalObjectRef::VoiceEntry(_) => "VexFlowVoiceEntry",
            GraphicalObjectRef::Note(_) => "VexFlowGraphicalNote",
            GraphicalObjectRef::Label(_) => "GraphicalLabel",
            GraphicalObjectRef::Expression(e) => match g[e].kind {
                GraphicalExpressionKind::ContinuousDynamic(_) => "VexFlowContinuousDynamicExpression",
                GraphicalExpressionKind::InstantaneousDynamic(_) => "VexFlowInstantaneousDynamicExpression",
                GraphicalExpressionKind::InstantaneousTempo(_) => "GraphicalInstantaneousTempoExpression",
                GraphicalExpressionKind::Unknown(_) => "GraphicalUnknownExpression",
            },
            GraphicalObjectRef::ChordSymbolContainer(_) => "GraphicalChordSymbolContainer",
            GraphicalObjectRef::OctaveShift(_) => "VexFlowOctaveShift",
            GraphicalObjectRef::Pedal(_) => "VexFlowPedal",
            GraphicalObjectRef::Rectangle(_) => "GraphicalRectangle",
            GraphicalObjectRef::SystemLine(_) => "SystemLine",
            GraphicalObjectRef::InstrumentBracket(b) => {
                if g[b].is_brace {
                    "VexFlowInstrumentBrace"
                } else {
                    "VexFlowInstrumentBracket"
                }
            }
            GraphicalObjectRef::SelectionStartSymbol => "SelectionStartSymbol",
            GraphicalObjectRef::SelectionEndSymbol => "SelectionEndSymbol",
            GraphicalObjectRef::StaffLineActivitySymbol(_) => "StaffLineActivitySymbol",
        }
    }

    /// Draws a box's margin rectangle (translucent, in the background layer), optionally a
    /// cross at its origin and a label. OSMD passes `layer` as the style id.
    pub fn draw_bounding_box(
        &mut self,
        g: &mut GraphicalMusicSheet,
        bbox: BoundingBoxIx,
        color: Option<&str>,
        draw_cross: bool,
        label_text: Option<&str>,
        layer: i32,
    ) {
        let b = &g.boxes[bbox];
        let abs = b.absolute_position();
        let mut tmp_rect = RectangleF2D::new(
            abs.x + b.border_margin_left(),
            abs.y + b.border_margin_top(),
            b.border_margin_right() - b.border_margin_left(),
            b.border_margin_bottom() - b.border_margin_top(),
        );
        if draw_cross {
            self.draw_line_as_horizontal_rectangle(
                &GraphicalLine::new(
                    PointF2D::new(abs.x - 1.0, abs.y),
                    PointF2D::new(abs.x + 1.0, abs.y),
                    0.1,
                    OutlineAndFillStyleEnum::BaseWritingColor,
                    color.map(str::to_string),
                ),
                layer - 1,
            );
            self.draw_line_as_vertical_rectangle(
                &GraphicalLine::new(
                    PointF2D::new(abs.x, abs.y - 1.0),
                    PointF2D::new(abs.x, abs.y + 1.0),
                    0.1,
                    OutlineAndFillStyleEnum::BaseWritingColor,
                    color.map(str::to_string),
                ),
                layer - 1,
            );
        }
        tmp_rect = self.apply_screen_transformation_for_rect(tmp_rect);
        self.render_rectangle(tmp_rect, GraphicalLayers::Background as i32, layer, color, 0.5);
        if let Some(label_text) = label_text {
            // a throwaway label (it stays in the arena, unparented)
            let g_label =
                GraphicalLabel::create(g, Label::from_text(label_text), 0.8, TextAlignmentEnum::CenterCenter, None);
            GraphicalLabel::set_label_position_and_shape_borders(g, g_label);
            self.render_label(
                g,
                g_label,
                layer,
                tmp_rect.width,
                tmp_rect.height,
                tmp_rect.height,
                PointF2D::new(tmp_rect.x, tmp_rect.y + 12.0),
            );
        }
    }

    fn draw_marked_areas(&mut self, g: &GraphicalMusicSheet, system: MusicSystemIx) {
        for marked_area in g[system].graphical_marked_areas.clone() {
            self.draw_rectangle(g, marked_area.system_rectangle, GraphicalLayers::Background as i32);
            if let Some(settings) = marked_area.settings {
                self.draw_label(g, settings, GraphicalLayers::Comment as i32);
            }
            if let Some(label_rectangle) = marked_area.label_rectangle {
                self.draw_rectangle(g, label_rectangle, GraphicalLayers::Background as i32);
            }
            if let Some(label) = marked_area.label {
                self.draw_label(g, label, GraphicalLayers::Comment as i32);
            }
        }
    }

    fn draw_comment(&mut self, g: &GraphicalMusicSheet, system: MusicSystemIx) {
        for comment in g[system].graphical_comments.clone() {
            self.draw_label(g, comment.settings, GraphicalLayers::Comment as i32);
            self.draw_label(g, comment.label, GraphicalLayers::Comment as i32);
        }
    }

    /// Highlight underlay, activity symbol and error underlays of one staff line.
    fn draw_staff_line_symbols(&mut self, g: &GraphicalMusicSheet, staff_line: StaffLineIx) {
        let staff = g.sheet.staff(g[staff_line].parent_staff);
        let parent_inst = g.sheet.instrument(staff.parent_instrument);
        let bb = &g.boxes[g[staff_line].position_and_shape];
        let abs_x = bb.absolute_position().x;
        let abs_y = bb.absolute_position().y + 2.0;
        let border_right = bb.border_right();
        if parent_inst.highlight && self.drawing_parameters.draw_highlights {
            self.draw_line_as_horizontal_rectangle(
                &GraphicalLine::new(
                    PointF2D::new(abs_x, abs_y),
                    PointF2D::new(abs_x + border_right, abs_y),
                    4.0,
                    OutlineAndFillStyleEnum::Highlighted,
                    None,
                ),
                GraphicalLayers::Highlight as i32,
            );
        }
        let mut style = MusicSymbolDrawingStyle::Disabled;
        let symbol;
        let mut draw_symbols = self.drawing_parameters.draw_activity_symbols;
        match self.phonic_score_mode {
            PhonicScoreModes::Midi => {
                symbol = MusicSymbol::PLAY;
                if self.midi_playback_available && staff.audible {
                    style = MusicSymbolDrawingStyle::PlaybackSymbols;
                }
            }
            PhonicScoreModes::Following => {
                symbol = MusicSymbol::MIC;
                if staff.following {
                    style = MusicSymbolDrawingStyle::FollowSymbols;
                }
            }
            PhonicScoreModes::Manual => {
                symbol = MusicSymbol::PLAY;
                draw_symbols = false;
            }
        }
        if draw_symbols {
            let p = PointF2D::new(abs_x + border_right + 2.0, abs_y);
            self.draw_symbol(symbol, style, p, 1.0, GraphicalLayers::Notes as i32);
        }
        if self.drawing_parameters.draw_errors {
            for &measure in &g[staff_line].measures {
                let measure_psi = &g.boxes[g[measure].position_and_shape];
                let abs_x_psi = measure_psi.absolute_position().x;
                let abs_y_psi = measure_psi.absolute_position().y + 2.0;
                if g[measure].has_error && g.sheet.draw_erroneous_measures {
                    self.draw_line_as_horizontal_rectangle(
                        &GraphicalLine::new(
                            PointF2D::new(abs_x_psi, abs_y_psi),
                            PointF2D::new(abs_x_psi + measure_psi.border_right(), abs_y_psi),
                            4.0,
                            OutlineAndFillStyleEnum::ErrorUnderlay,
                            None,
                        ),
                        GraphicalLayers::MeasureError as i32,
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::enums::DrawingParametersEnum;
    use crate::musical_score::graphical::graphical_music_sheet::test_support::{HandBuilt, hand_built_sheet};
    use pauta_engrave::recording_context::{Arg, Call, RecordingContext};
    use pauta_engrave::stave::{Stave, StaveOptions};

    /// The hand-built sheet as page 1, its measures with VexFlow staves.
    fn sheet() -> HandBuilt {
        let mut hb = hand_built_sheet();
        let g = &mut hb.g;
        g[hb.page].page_number = Some(1.0);
        for m in hb.measures {
            let stave = g.vf.add_stave(Stave::new(0.0, 0.0, 50.0, StaveOptions::default()));
            g[m].vf.stave = Some(stave);
        }
        hb
    }

    fn recording_drawer(g: &mut GraphicalMusicSheet) -> MusicSheetDrawer {
        let mut drawer =
            MusicSheetDrawer::new(DrawingParameters::new(DrawingParametersEnum::Default, &mut g.sheet.rules));
        drawer.backends.push(VexFlowBackend::new_svg(Box::new(RecordingContext::new()), 1.0));
        drawer
    }

    fn calls(drawer: &MusicSheetDrawer) -> Vec<Call> {
        drawer.backends[0].context().as_any().downcast_ref::<RecordingContext>().expect("recording").calls.clone()
    }

    fn call(name: &str, args: Vec<Arg>) -> Call {
        Call { name: name.to_string(), args }
    }

    fn n(v: f64) -> Arg {
        Arg::Num(v)
    }

    fn st(v: &str) -> Arg {
        Arg::Str(v.to_string())
    }

    /// The calls from the first `name` call on.
    fn from<'a>(calls: &'a [Call], name: &str, first_arg: Option<Arg>) -> &'a [Call] {
        let i = calls
            .iter()
            .position(|c| c.name == name && first_arg.as_ref().is_none_or(|a| c.args.first() == Some(a)))
            .unwrap_or_else(|| panic!("no {name} call"));
        &calls[i..]
    }

    #[test]
    fn sheet_scale_staff_line_group_and_label() {
        let mut hb = sheet();
        let g = &mut hb.g;
        let page_bb = g[hb.page].position_and_shape;
        let label =
            GraphicalLabel::create(g, Label::from_text("Title"), 2.0, TextAlignmentEnum::CenterBottom, Some(page_bb));
        GraphicalLabel::set_label_position_and_shape_borders(g, label);
        let label_bb = g[label].position_and_shape;
        g.boxes[label_bb].set_relative_position(PointF2D::new(50.0, 5.0));
        g[hb.page].labels.push(label);
        g.transform_relative_to_absolute_position();

        let mut drawer = recording_drawer(g);
        drawer.draw_sheet(g);
        let calls = calls(&drawer);
        assert_eq!(calls[0], call("scale", vec![n(1.0), n(1.0)]));
        // the staff line is a group around its measures (stave drawn at the measure position)
        assert_eq!(calls[1], call("openGroup", vec![Arg::Null, Arg::Null, Arg::Null]));
        let staves = calls.iter().rposition(|c| c.name == "fillRect").unwrap();
        let text = calls.iter().position(|c| c.name == "fillText").unwrap();
        assert!(staves < text, "page labels come after the systems");
        // "Title": 50 x 24 px bitmap centred above (500, 50); the baseline one line lower
        assert_eq!(calls[text - 3], call("save", vec![]));
        assert_eq!(
            from(&calls, "openGroup", Some(st("text")))[..3].to_vec(),
            vec![
                call("openGroup", vec![st("text"), Arg::Null, Arg::Null]),
                call("setFont", vec![st("Times New Roman"), n(20.0), st("normal")]),
                call("fillText", vec![st("Title"), n(475.0), n(46.0)]),
            ]
        );
        assert_eq!(calls[text + 1..], [call("closeGroup", vec![]), call("restore", vec![])]);
        let rc = drawer.backends[0].context().as_any().downcast_ref::<RecordingContext>().unwrap();
        assert_eq!(rc.font.font.size, "10pt", "the px font size is undone by restore");
    }

    #[test]
    fn cursor_errors_and_page_limit() {
        let mut hb = sheet();
        let g = &mut hb.g;
        g.cursors.push(GraphicalLine::new(
            PointF2D::new(10.0, 0.0),
            PointF2D::new(10.0, 20.0),
            3.0,
            OutlineAndFillStyleEnum::PlaybackCursor,
            None,
        ));
        g[hb.measures[1]].has_error = true;
        g.sheet.draw_erroneous_measures = true;
        let mut drawer = recording_drawer(g);
        drawer.drawing_parameters.draw_errors = true;
        drawer.draw_sheet(g);
        let rects: Vec<Call> = calls(&drawer).into_iter().filter(|c| c.name == "fillRect").collect();
        assert_eq!(rects[0], call("fillRect", vec![n(85.0), n(0.0), n(30.0), n(200.0)]));
        // second measure at (10, 12), border right 5: an underlay 4 high centred on y 14
        assert_eq!(*rects.last().unwrap(), call("fillRect", vec![n(100.0), n(120.0), n(50.0), n(40.0)]));
        let mut drawer = recording_drawer(g);
        g.sheet.rules.max_page_to_draw_number = 0.0;
        drawer.draw_sheet(g);
        let rects: Vec<Call> = calls(&drawer).into_iter().filter(|c| c.name == "fillRect").collect();
        assert_eq!(rects.len(), 1, "only the cursor: {rects:?}");
    }

    #[test]
    fn sky_line_is_drawn_as_steps() {
        let mut hb = sheet();
        let g = &mut hb.g;
        let sl = hb.staff_line;
        g[sl].sky_bottom_line.sky_line = Some(vec![0.0, 0.0, -1.0, -1.0, 0.0]);
        let mut drawer = recording_drawer(g);
        drawer.draw_sky_line(g, sl);
        let calls = calls(&drawer);
        // staff line at (5, 12), width 10, sampling unit 3; lines in px
        let lines: Vec<(f64, f64, f64, f64)> = calls
            .windows(2)
            .filter(|w| w[0].name == "moveTo")
            .map(|w| match (&w[0].args[..], &w[1].args[..]) {
                ([Arg::Num(a), Arg::Num(b)], [Arg::Num(c), Arg::Num(d)]) => (*a, *b, *c, *d),
                other => panic!("{other:?}"),
            })
            .collect();
        let x2 = (2.0 / 3.0 + 5.0) * 10.0;
        let x4 = (4.0 / 3.0 + 5.0) * 10.0;
        assert_eq!(
            lines,
            vec![
                (50.0, 120.0, x2, 120.0),
                (x2, 120.0, x2, 110.0),
                (x2, 110.0, x4, 110.0),
                (x4, 110.0, x4, 120.0),
                (x4, 120.0, 150.0, 120.0),
            ]
        );
        assert_eq!(
            from(&calls, "save", None)[..5].to_vec(),
            vec![
                call("save", vec![]),
                call("openGroup", vec![st("line"), Arg::Null, Arg::Null]),
                call("beginPath", vec![]),
                call("moveTo", vec![n(50.0), n(120.0)]),
                call("lineTo", vec![n(x2), n(120.0)]),
            ]
        );
        assert!(calls.contains(&call("=lineWidth", vec![n(2.0)])));
    }

    #[test]
    fn debug_boxes_of_one_class() {
        let mut hb = sheet();
        let g = &mut hb.g;
        let mut drawer = recording_drawer(g);
        drawer.drawable_bounding_box_element = Some("VexFlowMeasure".to_string());
        drawer.draw_sheet(g);
        let rects: Vec<Call> = calls(&drawer).into_iter().filter(|c| c.name == "fillRect").collect();
        // the staves' lines, then per measure two cross lines and the translucent box
        let boxes = &rects[rects.len() - 6..];
        // first measure at (5, 12); margins never set, so the margin box spans the borders
        assert_eq!(boxes[2], call("fillRect", vec![n(50.0), n(120.0), n(50.0), n(40.0)]));
        assert_eq!(MusicSheetDrawer::class_name(g, GraphicalObjectRef::Measure(hb.measures[0])), "VexFlowMeasure");
    }

    #[test]
    fn slur_curve_with_thickness() {
        let (mut g, slur, _) = crate::musical_score::graphical::graphical_slur::tests::fixture(PlacementEnum::Above);
        let mut drawer = recording_drawer(&mut g);
        g[slur].curve.bezier_start_pt = PointF2D::new(1.0, 0.0);
        g[slur].curve.bezier_start_control_pt = PointF2D::new(2.0, -1.0);
        g[slur].curve.bezier_end_control_pt = PointF2D::new(3.0, -1.0);
        g[slur].curve.bezier_end_pt = PointF2D::new(4.0, 0.0);
        g[slur].placement = Some(PlacementEnum::Above);
        drawer.draw_slur(&g, slur, PointF2D::new(10.0, 20.0));
        let calls = calls(&drawer);
        assert_eq!(calls[0].name, "openGroup");
        assert_eq!(calls[0].args[0], st("curve"));
        assert_eq!(calls[2], call("moveTo", vec![n(110.0), n(200.0)]));
        // the outer curve is 0.3 units higher at the control points, drawn backwards
        let y = |v: f64| v * 10.0;
        assert_eq!(calls[4], call("lineTo", vec![n(140.0), n(y(20.0 - 0.05))]));
        assert_eq!(
            calls[5],
            call(
                "bezierCurveTo",
                vec![n(130.0), n(y(19.0 - 0.3)), n(120.0), n(y(19.0 - 0.3)), n(110.0), n(y(20.0 - 0.05))]
            )
        );
        assert_eq!(calls[7].name, "closePath");
        assert_eq!(calls[8].name, "fill");
    }
}
