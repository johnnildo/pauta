//! Port of `src/MusicalScore/Graphical/MusicSheetDrawer.ts` (OSMD 1.9.7).
//!
//! OSMD's only subclass is `VexFlowMusicSheetDrawer`; here they are one type. The traversal
//! (sheet, pages, systems, staff lines, labels, debug boxes, error and highlight underlays) is
//! ported; the methods the VexFlow drawer implements with its backend are hooks marked
//! `PHASE B`. Taken over from `VexFlowMusicSheetDrawer` already, since they need no VexFlow:
//! the unit/pixel conversions (`unitInPixels` = 10) and the skyline/bottomline debug drawing.
//!
//! Until phase B, a hook only appends a [`DrawHook`] to `hook_log` (when it is `Some`), so the
//! traversal can be tested. `SVGNode` assignments are left out (no DOM); the drawer's
//! `graphicalMusicSheet` and `rules` are the `g` argument.

use crate::common::data_objects::{PointF2D, RectangleF2D};
use crate::common::enums::TextAlignmentEnum;
use crate::common::js::{js_min, js_trim};
use crate::musical_score::graphical::abstract_graphical_expression::GraphicalExpressionKind;
use crate::musical_score::graphical::bounding_box::BoundingBox;
use crate::musical_score::graphical::drawing_enums::{GraphicalLayers, OutlineAndFillStyleEnum};
use crate::musical_score::graphical::drawing_mode::{MusicSymbolDrawingStyle, PhonicScoreModes};
use crate::musical_score::graphical::drawing_parameters::DrawingParameters;
use crate::musical_score::graphical::graphical_label::GraphicalLabel;
use crate::musical_score::graphical::graphical_line::GraphicalLine;
use crate::musical_score::graphical::graphical_measure::MeasureKind;
use crate::musical_score::graphical::graphical_music_sheet::GraphicalMusicSheet;
use crate::musical_score::graphical::graphical_object::GraphicalObjectRef;
use crate::musical_score::graphical::ix::*;
use crate::musical_score::graphical::music_symbol::MusicSymbol;
use crate::musical_score::graphical::selection_end_symbol::SelectionEndSymbol;
use crate::musical_score::graphical::selection_start_symbol::SelectionStartSymbol;
use crate::musical_score::label::Label;

/// `unitInPixels` (VexFlowMusicSheetDrawer.ts): pixels per OSMD unit.
pub const UNIT_IN_PIXELS: f64 = 10.0;

/// A hook call recorded while the hooks are phase A stubs.
#[derive(Clone, Debug, PartialEq)]
pub enum DrawHook {
    RenderRectangle {
        rectangle: RectangleF2D,
        layer: i32,
        style_id: i32,
        color_hex: Option<String>,
        alpha: f64,
    },
    RenderLabel {
        label: GraphicalLabelIx,
        layer: i32,
        bitmap_width: f64,
        bitmap_height: f64,
        height_in_pixel: f64,
        screen_position: PointF2D,
    },
    DrawMeasure(GraphicalMeasureIx),
    DrawLine {
        start: PointF2D,
        stop: PointF2D,
        color: String,
        line_width: f64,
    },
    DrawInstrumentBrace(InstrumentBracketIx, MusicSystemIx),
    DrawGroupBracket(InstrumentBracketIx, MusicSystemIx),
    DrawOctaveShifts(StaffLineIx),
    DrawPedals(StaffLineIx),
    DrawExpressions(StaffLineIx),
    DrawInstantaneousDynamic(GraphicalExpressionIx),
    DrawContinuousDynamic(GraphicalExpressionIx),
    /// What `VexFlowMusicSheetDrawer.drawStaffLine` adds after the base traversal.
    DrawSlursAndGlissandi(StaffLineIx),
}

#[derive(Clone, Debug)]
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
    /// Phase A only: where the hook stubs record their calls.
    pub hook_log: Option<Vec<DrawHook>>,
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
            hook_log: None,
        }
    }

    /// `set Mode`
    pub fn set_mode(&mut self, value: PhonicScoreModes) {
        self.phonic_score_mode = value;
    }

    fn record(&mut self, call: DrawHook) {
        if let Some(log) = self.hook_log.as_mut() {
            log.push(call);
        }
    }

    pub fn draw_sheet(&mut self, g: &mut GraphicalMusicSheet) {
        // PHASE B: VexFlowMusicSheetDrawer.drawSheet first sets the VexFlow defaults (font stack,
        // STAVE_LINE_THICKNESS, STEM_WIDTH, notation font scales) and assigns and scales one
        // backend per page up to MaxPageToDrawNumber.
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

    /// PHASE B: VexFlowMusicSheetDrawer.renderRectangle (`backend.renderRectangle`).
    pub fn render_rectangle(
        &mut self,
        rectangle: RectangleF2D,
        layer: i32,
        style_id: i32,
        color_hex: Option<&str>,
        alpha: f64,
    ) {
        self.record(DrawHook::RenderRectangle {
            rectangle,
            layer,
            style_id,
            color_hex: color_hex.map(str::to_string),
            alpha,
        });
    }

    fn draw_scroll_indicator(&mut self) {}

    fn draw_selection_start_symbol(&mut self, _symbol: &SelectionStartSymbol) {}

    fn draw_selection_end_symbol(&mut self, _symbol: &SelectionEndSymbol) {}

    /// PHASE B: VexFlowMusicSheetDrawer.renderLabel (`backend.renderText`, font from the label).
    #[allow(clippy::too_many_arguments)]
    pub fn render_label(
        &mut self,
        _g: &GraphicalMusicSheet,
        graphical_label: GraphicalLabelIx,
        layer: i32,
        bitmap_width: f64,
        bitmap_height: f64,
        height_in_pixel: f64,
        screen_position: PointF2D,
    ) {
        self.record(DrawHook::RenderLabel {
            label: graphical_label,
            layer,
            bitmap_width,
            bitmap_height,
            height_in_pixel,
            screen_position,
        });
    }

    /// PHASE B: VexFlowMusicSheetDrawer.drawMeasure (stave, staff entries, lyrics, buzz rolls,
    /// fingerings; the base class throws).
    pub fn draw_measure(&mut self, _g: &GraphicalMusicSheet, measure: GraphicalMeasureIx) {
        self.record(DrawHook::DrawMeasure(measure));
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

    /// PHASE B: VexFlowMusicSheetDrawer.drawInstrumentBrace (`VexFlowInstrumentBrace.draw`).
    pub fn draw_instrument_brace(
        &mut self,
        _g: &mut GraphicalMusicSheet,
        brace: InstrumentBracketIx,
        system: MusicSystemIx,
    ) {
        self.record(DrawHook::DrawInstrumentBrace(brace, system));
    }

    /// PHASE B: VexFlowMusicSheetDrawer.drawGroupBracket (`VexFlowInstrumentBracket.draw`).
    pub fn draw_group_bracket(
        &mut self,
        _g: &mut GraphicalMusicSheet,
        bracket: InstrumentBracketIx,
        system: MusicSystemIx,
    ) {
        self.record(DrawHook::DrawGroupBracket(bracket, system));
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

    pub fn draw_staff_line(&mut self, g: &mut GraphicalMusicSheet, staff_line: StaffLineIx) {
        // PHASE B: VexFlowMusicSheetDrawer.drawStaffLine wraps this in a context group
        // ("staffline", id from instrument name/id and staff id).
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
        // PHASE B: VexFlowMusicSheetDrawer.drawStaffLine then draws the slurs (RenderSlurs) and
        // glissandi (RenderGlissandi) at the staff line's absolute position.
        self.record(DrawHook::DrawSlursAndGlissandi(staff_line));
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

    /// PHASE B: VexFlowMusicSheetDrawer.drawExpressions (instantaneous and continuous dynamics,
    /// tempo, unknown expressions; the base class does nothing).
    pub fn draw_expressions(&mut self, _g: &mut GraphicalMusicSheet, staff_line: StaffLineIx) {
        self.record(DrawHook::DrawExpressions(staff_line));
    }

    pub fn draw_graphical_line(&mut self, graphical_line: &GraphicalLine, line_width: f64, color_or_style: &str) {
        self.draw_line(graphical_line.start, graphical_line.end, color_or_style, line_width);
    }

    /// PHASE B: VexFlowMusicSheetDrawer.drawLine (`backend.renderLine` in pixels; VexFlow's
    /// defaults are colour "#000000FF" and width 0.2).
    pub fn draw_line(&mut self, start: PointF2D, stop: PointF2D, color: &str, line_width: f64) {
        self.record(DrawHook::DrawLine { start, stop, color: color.to_string(), line_width });
    }

    pub fn draw_dashes(&mut self, g: &GraphicalMusicSheet, lyrics_dashes: &[GraphicalLabelIx]) {
        for &dash in lyrics_dashes {
            self.draw_label(g, dash, GraphicalLayers::Notes as i32);
        }
    }

    /// PHASE B: VexFlowMusicSheetDrawer.drawOctaveShifts (the base class does nothing).
    pub fn draw_octave_shifts(&mut self, _g: &mut GraphicalMusicSheet, staff_line: StaffLineIx) {
        self.record(DrawHook::DrawOctaveShifts(staff_line));
    }

    /// PHASE B: VexFlowMusicSheetDrawer.drawPedals (abstract in the base class).
    pub fn draw_pedals(&mut self, _g: &mut GraphicalMusicSheet, staff_line: StaffLineIx) {
        self.record(DrawHook::DrawPedals(staff_line));
    }

    /// Draws the five staff lines at the staff line's position (unused by OSMD).
    pub fn draw_staff_lines(&mut self, g: &GraphicalMusicSheet, staff_line: StaffLineIx) {
        let position = g.boxes[g[staff_line].position_and_shape].absolute_position();
        for line in g[staff_line].staff_lines.clone().into_iter().take(5) {
            let line = line.expect("StaffLine.StaffLines[i] undefined");
            self.draw_line_as_horizontal_rectangle_with_offset(&line, position, GraphicalLayers::Notes as i32);
        }
    }

    /// PHASE B: VexFlowMusicSheetDrawer.drawInstantaneousDynamic (the base class throws).
    pub fn draw_instantaneous_dynamic(
        &mut self,
        g: &GraphicalMusicSheet,
        instantaneous_dynamic: GraphicalExpressionIx,
    ) {
        debug_assert!(matches!(g[instantaneous_dynamic].kind, GraphicalExpressionKind::InstantaneousDynamic(_)));
        self.record(DrawHook::DrawInstantaneousDynamic(instantaneous_dynamic));
    }

    /// PHASE B: VexFlowMusicSheetDrawer.drawContinuousDynamic (the base class throws).
    pub fn draw_continuous_dynamic(&mut self, g: &GraphicalMusicSheet, expression: GraphicalExpressionIx) {
        debug_assert!(matches!(g[expression].kind, GraphicalExpressionKind::ContinuousDynamic(_)));
        self.record(DrawHook::DrawContinuousDynamic(expression));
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
        // PHASE B: VexFlowMusicSheetDrawer.drawPage selects backends[PageNumber - 1] first and
        // advances pageIdx afterwards.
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
    use crate::musical_score::graphical::graphical_music_sheet::test_support::hand_built_sheet;

    fn recording_drawer(g: &mut GraphicalMusicSheet) -> MusicSheetDrawer {
        let mut drawer =
            MusicSheetDrawer::new(DrawingParameters::new(DrawingParametersEnum::Default, &mut g.sheet.rules));
        drawer.hook_log = Some(Vec::new());
        drawer
    }

    #[test]
    fn traversal_order_and_label_position() {
        let mut hb = hand_built_sheet();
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
        let sl = hb.staff_line;
        assert_eq!(
            drawer.hook_log.unwrap(),
            vec![
                DrawHook::DrawMeasure(hb.measures[0]),
                DrawHook::DrawMeasure(hb.measures[1]),
                DrawHook::DrawOctaveShifts(sl),
                DrawHook::DrawPedals(sl),
                DrawHook::DrawExpressions(sl),
                DrawHook::DrawSlursAndGlissandi(sl),
                // "Title": width 5, height 2 -> 50 x ceil(20 * 1.2) px, centered above (500, 50)
                DrawHook::RenderLabel {
                    label,
                    layer: GraphicalLayers::Notes as i32,
                    bitmap_width: 50.0,
                    bitmap_height: 24.0,
                    height_in_pixel: 20.0,
                    screen_position: PointF2D::new(475.0, 26.0),
                },
            ]
        );
    }

    #[test]
    fn cursor_errors_and_page_limit() {
        let mut hb = hand_built_sheet();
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
        let log = drawer.hook_log.take().unwrap();
        assert_eq!(
            log[0],
            DrawHook::RenderRectangle {
                rectangle: RectangleF2D::new(85.0, 0.0, 30.0, 200.0),
                layer: GraphicalLayers::Cursor as i32,
                style_id: OutlineAndFillStyleEnum::PlaybackCursor as i32,
                color_hex: None,
                alpha: 1.0,
            }
        );
        // second measure at (10, 12), border right 5: an underlay 4 high centred on y 14
        assert_eq!(
            *log.last().unwrap(),
            DrawHook::RenderRectangle {
                rectangle: RectangleF2D::new(100.0, 120.0, 50.0, 40.0),
                layer: GraphicalLayers::MeasureError as i32,
                style_id: OutlineAndFillStyleEnum::ErrorUnderlay as i32,
                color_hex: None,
                alpha: 1.0,
            }
        );
        g.sheet.rules.max_page_to_draw_number = 0.0;
        drawer.hook_log = Some(Vec::new());
        drawer.draw_sheet(g);
        assert_eq!(drawer.hook_log.unwrap().len(), 1, "only the cursor");
    }

    #[test]
    fn sky_line_is_drawn_as_steps() {
        let mut hb = hand_built_sheet();
        let g = &mut hb.g;
        let sl = hb.staff_line;
        g[sl].sky_bottom_line.sky_line = Some(vec![0.0, 0.0, -1.0, -1.0, 0.0]);
        let mut drawer = recording_drawer(g);
        drawer.draw_sky_line(g, sl);
        // staff line at (5, 12), width 10, sampling unit 3
        let p = PointF2D::new;
        let lines: Vec<(PointF2D, PointF2D)> = drawer
            .hook_log
            .unwrap()
            .into_iter()
            .map(|h| match h {
                DrawHook::DrawLine { start, stop, color, line_width } => {
                    assert_eq!((color.as_str(), line_width), ("#FF0000FF", 0.2));
                    (start, stop)
                }
                other => panic!("{other:?}"),
            })
            .collect();
        let x2 = 2.0 / 3.0 + 5.0;
        let x4 = 4.0 / 3.0 + 5.0;
        assert_eq!(
            lines,
            vec![
                (p(5.0, 12.0), p(x2, 12.0)),
                (p(x2, 12.0), p(x2, 11.0)),
                (p(x2, 11.0), p(x4, 11.0)),
                (p(x4, 11.0), p(x4, 12.0)),
                (p(x4, 12.0), p(15.0, 12.0)),
            ]
        );
    }

    #[test]
    fn debug_boxes_of_one_class() {
        let mut hb = hand_built_sheet();
        let g = &mut hb.g;
        let mut drawer = recording_drawer(g);
        drawer.drawable_bounding_box_element = Some("VexFlowMeasure".to_string());
        drawer.draw_sheet(g);
        let rects: Vec<DrawHook> =
            drawer.hook_log.unwrap().into_iter().filter(|h| matches!(h, DrawHook::RenderRectangle { .. })).collect();
        // per measure: two cross lines (layer - 1) and the translucent box (layer as style id)
        assert_eq!(rects.len(), 6);
        // first measure at (5, 12); margins never set, so the margin box spans the borders
        assert_eq!(
            rects[2],
            DrawHook::RenderRectangle {
                rectangle: RectangleF2D::new(50.0, 120.0, 50.0, 40.0),
                layer: GraphicalLayers::Background as i32,
                style_id: 3,
                color_hex: None,
                alpha: 0.5,
            }
        );
        assert!(matches!(rects[0], DrawHook::RenderRectangle { layer: 2, .. }));
        assert_eq!(MusicSheetDrawer::class_name(g, GraphicalObjectRef::Measure(hb.measures[0])), "VexFlowMeasure");
    }
}
