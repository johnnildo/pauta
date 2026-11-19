//! Port of `src/MusicalScore/Graphical/VexFlow/VexFlowBackend.ts` (OSMD 1.9.7).
//!
//! OSMD's two backends (`SvgVexFlowBackend`, `CanvasVexFlowBackend`) are one type here with a
//! [`BackendType`]; each kind's methods are in its own module. A backend owns the render
//! context of one page (OSMD: the `VF.Renderer`'s context). The DOM side (container, inner and
//! canvas elements, `removeFromContainer`, `getRenderElement`, `export`) is left out.

use std::any::Any;

use pauta_engrave::render_context::RenderContext;

use crate::common::data_objects::{PointF2D, RectangleF2D};
use crate::common::enums::{FontStyles, Fonts};
use crate::musical_score::graphical::engraving_rules::EngravingRules;
use crate::musical_score::graphical::ix::{GraphicalMusicPageIx, GraphicalNoteIx};
use crate::musical_score::graphical::vex_flow::{canvas_vex_flow_backend, svg_vex_flow_backend};

/// OSMD's `BackendType` (OSMDOptions.ts).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BackendType {
    SVG = 0,
    Canvas = 1,
}

/// A render context that can be downcast again (to read a `RecordingContext` back, or save a
/// raster).
pub trait PageContext: RenderContext + Any {
    fn as_any(&self) -> &dyn Any;
    fn as_any_mut(&mut self) -> &mut dyn Any;
    fn as_render_context(&mut self) -> &mut dyn RenderContext;
}

impl<T: RenderContext + Any> PageContext for T {
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
    fn as_render_context(&mut self) -> &mut dyn RenderContext {
        self
    }
}

pub struct VexFlowBackend {
    pub kind: BackendType,
    /// The page this backend draws; coordinates are relative to it.
    pub graphical_music_page: Option<GraphicalMusicPageIx>,
    /// Read-only in OSMD; set by `resize`.
    pub width: f64,
    pub height: f64,
    /// `zoom` (set by `initialize`; the SVG backend does not use it).
    pub zoom: f64,
    ctx: Box<dyn PageContext>,
}

impl std::fmt::Debug for VexFlowBackend {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VexFlowBackend")
            .field("kind", &self.kind)
            .field("graphical_music_page", &self.graphical_music_page)
            .field("width", &self.width)
            .field("height", &self.height)
            .finish_non_exhaustive()
    }
}

impl VexFlowBackend {
    /// `new SvgVexFlowBackend(rules)` + `initialize(container, zoom)`, drawing into `ctx`.
    pub fn new_svg(ctx: Box<dyn PageContext>, zoom: f64) -> VexFlowBackend {
        VexFlowBackend { kind: BackendType::SVG, graphical_music_page: None, width: 0.0, height: 0.0, zoom, ctx }
    }

    /// `new CanvasVexFlowBackend(rules)` + `initialize(container, zoom)`, drawing into `ctx`.
    pub fn new_canvas(ctx: Box<dyn PageContext>, zoom: f64) -> VexFlowBackend {
        VexFlowBackend { kind: BackendType::Canvas, graphical_music_page: None, width: 0.0, height: 0.0, zoom, ctx }
    }

    /// `getContext()`.
    pub fn get_context(&mut self) -> &mut dyn RenderContext {
        self.ctx.as_render_context()
    }

    /// The context, for downcasting (`context().as_any().downcast_ref::<RecordingContext>()`).
    pub fn context(&self) -> &dyn PageContext {
        self.ctx.as_ref()
    }

    pub fn context_mut(&mut self) -> &mut dyn PageContext {
        self.ctx.as_mut()
    }

    pub fn into_context(self) -> Box<dyn PageContext> {
        self.ctx
    }

    /// `getVexflowBackendType()`: VexFlow's `Renderer.Backends` value (CANVAS 1, SVG 3).
    pub fn get_vexflow_backend_type(&self) -> f64 {
        match self.kind {
            BackendType::Canvas => 1.0,
            BackendType::SVG => 3.0,
        }
    }

    pub fn get_osmd_backend_type(&self) -> BackendType {
        self.kind
    }

    /// `resize(width, height)`: `renderer.resize`, which resizes the context.
    pub fn resize(&mut self, width: f64, height: f64) {
        self.ctx.resize(width, height);
        self.width = width;
        self.height = height;
    }

    pub fn scale(&mut self, k: f64) {
        self.ctx.scale(k, k);
    }

    /// `clear()`: the SVG backend empties the SVG element (and sets its background colour) without
    /// a context call; the canvas backend clears and fills the background.
    pub fn clear(&mut self, rules: &EngravingRules) {
        match self.kind {
            BackendType::SVG => {}
            BackendType::Canvas => canvas_vex_flow_backend::clear(self, rules),
        }
    }

    /// `translate(x, y)`: not implemented by the SVG backend.
    pub fn translate(&mut self, x: f64, y: f64) {
        match self.kind {
            BackendType::SVG => {}
            BackendType::Canvas => canvas_vex_flow_backend::translate(self, x, y),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn render_text(
        &mut self,
        rules: &EngravingRules,
        font_height: f64,
        font_style: FontStyles,
        font: Option<Fonts>,
        text: &str,
        height_in_pixel: f64,
        screen_position: PointF2D,
        color: Option<&str>,
        font_family: Option<&str>,
    ) {
        match self.kind {
            BackendType::SVG => svg_vex_flow_backend::render_text(
                self,
                rules,
                font_height,
                font_style,
                text,
                height_in_pixel,
                screen_position,
                color,
                font_family,
            ),
            BackendType::Canvas => canvas_vex_flow_backend::render_text(
                self,
                rules,
                font_height,
                font_style,
                font,
                text,
                height_in_pixel,
                screen_position,
                color,
                font_family,
            ),
        }
    }

    pub fn render_rectangle(&mut self, rectangle: RectangleF2D, style_id: i32, color_hex: Option<&str>, alpha: f64) {
        match self.kind {
            BackendType::SVG => svg_vex_flow_backend::render_rectangle(self, rectangle, style_id, color_hex, alpha),
            BackendType::Canvas => {
                canvas_vex_flow_backend::render_rectangle(self, rectangle, style_id, color_hex, alpha)
            }
        }
    }

    pub fn render_line(&mut self, start: PointF2D, stop: PointF2D, color: &str, line_width: f64, id: Option<&str>) {
        match self.kind {
            BackendType::SVG => svg_vex_flow_backend::render_line(self, start, stop, color, line_width, id),
            BackendType::Canvas => canvas_vex_flow_backend::render_line(self, start, stop, color),
        }
    }

    /// `renderCurve(points, isSlur, startNote)`; `start_note_svg_id` is
    /// `startNote.getSVGId()` when it is a slur with a start note.
    pub fn render_curve(&mut self, points: &[PointF2D], start_note_svg_id: Option<&str>) {
        match self.kind {
            BackendType::SVG => svg_vex_flow_backend::render_curve(self, points, start_note_svg_id),
            BackendType::Canvas => canvas_vex_flow_backend::render_curve(self, points),
        }
    }

    pub fn render_path(&mut self, points: &[PointF2D], fill: bool, id: Option<&str>) {
        match self.kind {
            BackendType::SVG => svg_vex_flow_backend::render_path(self, points, fill, id),
            BackendType::Canvas => canvas_vex_flow_backend::render_path(self, points, fill),
        }
    }
}

/// `VexFlowConverter.style(styleId)` for a style id given as a number:
/// `OUTLINE_AND_FILL_STYLE_DICT.getValue(id)`, `undefined` for an id outside the enum (the
/// debug boxes pass their layer).
pub fn style_for_id(style_id: i32) -> Option<&'static str> {
    crate::musical_score::graphical::drawing_enums::OUTLINE_AND_FILL_STYLE_DICT
        .iter()
        .find(|(style, _)| *style as i32 == style_id)
        .map(|(_, name)| *name)
}

/// `startNote.getSVGId()` for `renderCurve`: the id of the note's VexFlow stave note.
pub fn graphical_note_svg_id(
    g: &crate::musical_score::graphical::graphical_music_sheet::GraphicalMusicSheet,
    note: GraphicalNoteIx,
) -> Option<String> {
    crate::musical_score::graphical::graphical_note::GraphicalNote::get_svg_id(g, note)
}
