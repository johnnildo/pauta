//! Port of `src/MusicalScore/Graphical/SkyBottomLineBatchCalculatorBackend.ts` (OSMD 1.9.7).
//!
//! The abstract backend renders many measures into one canvas, laid out as a table, and has
//! the subclass read the lines from the pixels. The two subclasses,
//! [`super::plain_sky_bottom_line_batch_calculator_backend`] and
//! [`super::web_gl_sky_bottom_line_batch_calculator_backend`], are a flag whose hooks are called
//! directly. Rendering goes through [`SkyBottomLineCanvas`]. Left out: the `debugTmpCanvas`
//! branches.

use crate::common::js::{js_max, js_min};
use crate::musical_score::graphical::graphical_music_sheet::GraphicalMusicSheet;
use crate::musical_score::graphical::ix::GraphicalMeasureIx;
use crate::musical_score::graphical::plain_sky_bottom_line_batch_calculator_backend as plain;
use crate::musical_score::graphical::sky_bottom_line_calculation_result::SkyBottomLineCalculationResult;
use crate::musical_score::graphical::sky_bottom_line_calculator::{SkyBottomLineCanvas, not_positive};
use crate::musical_score::graphical::web_gl_sky_bottom_line_batch_calculator_backend as web_gl;

/// `ISkyBottomLineBatchCalculatorBackendPartialTableConfiguration`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PartialTableConfiguration {
    /// The width of each cell.
    pub element_width: f64,
    pub num_columns: f64,
    pub num_rows: f64,
}

/// `ISkyBottomLineBatchCalculatorBackendTableConfiguration`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TableConfiguration {
    pub element_width: f64,
    pub num_columns: f64,
    pub num_rows: f64,
    /// The height of each cell.
    pub element_height: f64,
}

pub struct SkyBottomLineBatchCalculatorBackend {
    canvas: Box<dyn SkyBottomLineCanvas>,
    measures: Vec<GraphicalMeasureIx>,
    /// The width of the widest measure.
    max_width: f64,
    sampling_unit: f64,
    /// `CanvasVexFlowBackend.initializeHeadless`'s default height, used for every cell.
    element_height: f64,
    /// Set by `initialize`.
    table_configuration: Option<TableConfiguration>,
    /// `WebGLSkyBottomLineBatchCalculatorBackend` rather than the Plain one.
    web_gl: bool,
}

impl SkyBottomLineBatchCalculatorBackend {
    /// `new PlainSkyBottomLineBatchCalculatorBackend(rules, measures)` (or the WebGL one);
    /// `canvas` is the `CanvasVexFlowBackend` the constructor creates.
    pub fn new(
        g: &GraphicalMusicSheet,
        measures: Vec<GraphicalMeasureIx>,
        canvas: Box<dyn SkyBottomLineCanvas>,
        web_gl: bool,
    ) -> SkyBottomLineBatchCalculatorBackend {
        let max_width = measures
            .iter()
            .map(|&measure| {
                let mut width = canvas.stave_width(g, measure);
                if not_positive(width) && !g[measure].is_extra_graphical_measure {
                    width = 50.0;
                }
                width
            })
            .fold(f64::NEG_INFINITY, js_max);
        SkyBottomLineBatchCalculatorBackend {
            canvas,
            measures,
            max_width,
            sampling_unit: g.sheet.rules.sampling_unit,
            element_height: 300.0,
            table_configuration: None,
            web_gl,
        }
    }

    pub fn table_configuration(&self) -> Option<TableConfiguration> {
        self.table_configuration
    }

    pub fn max_width(&self) -> f64 {
        self.max_width
    }

    /// Sets up the table and the canvas. OSMD throws (uncaught) for an empty table.
    pub fn initialize(&mut self) -> &mut Self {
        if let Err(e) = self.try_initialize() {
            panic!("{e}");
        }
        self
    }

    /// `initialize()`, with its exception as an error.
    pub fn try_initialize(&mut self) -> Result<(), String> {
        let partial = if self.web_gl {
            web_gl::get_preferred_rendering_configuration(self.max_width, self.element_height)
        } else {
            plain::get_preferred_rendering_configuration(self.max_width, self.element_height)
        };
        let table = TableConfiguration {
            element_width: partial.element_width,
            num_columns: partial.num_columns,
            num_rows: partial.num_rows,
            element_height: self.element_height,
        };
        self.table_configuration = Some(table);
        if table.num_rows < 1.0 || table.num_columns < 1.0 {
            return Err("numRows or numColumns in tableConfiguration is 0".to_string());
        }
        let width = table.element_width * table.num_columns;
        let height = self.element_height * table.num_rows;
        self.canvas.initialize_headless(width, height);
        // onInitialize: nothing for Plain; WebGL's GL canvas and shader have no CPU counterpart
        plain::on_initialize(&table);
        Ok(())
    }

    /// Renders the measures table by table and reads one result per measure.
    pub fn calculate_lines(&mut self, g: &mut GraphicalMusicSheet) -> Vec<SkyBottomLineCalculationResult> {
        let table = self.table_configuration.expect("SkyBottomLineBatchCalculatorBackend: not initialized");
        let (num_columns, num_rows, element_width) = (table.num_columns, table.num_rows, table.element_width);
        let element_height = self.element_height;
        let num_elements_per_table = num_columns * num_rows;

        let mut results = Vec::new();
        let mut i = 0.0;
        while i < self.measures.len() as f64 {
            self.canvas.clear();
            let measures = js_slice_measures(&self.measures, i, i + num_elements_per_table);
            for (j, &measure) in measures.iter().enumerate() {
                let j = j as f64;
                // (u, v): the measure's cell in the table
                let u = j % num_columns;
                let v = (j / num_columns).floor();
                let mut current_width = self.canvas.stave_width(g, measure);
                if not_positive(current_width) && !g[measure].is_extra_graphical_measure {
                    current_width = 50.0;
                }
                current_width = current_width.floor();
                let bb = g[measure].position_and_shape;
                g.boxes.calculate_absolute_positions_recursive(bb, 0.0, 0.0);
                self.canvas.prepare_measure(g, measure, true, current_width);
                // a VexFlow error skips the translation back (the next measures are offset)
                self.canvas.translate(u * element_width, v * element_height);
                if self.canvas.draw_measure(g, measure).is_ok() {
                    self.canvas.translate(-u * element_width, -v * element_height);
                }
            }
            let image = self.canvas.image_data();
            let geometry: Vec<plain::MeasureGeometry> = measures
                .iter()
                .map(|&m| plain::MeasureGeometry {
                    stave_width: self.canvas.stave_width(g, m),
                    size_width: g.boxes[g[m].position_and_shape].size().width,
                })
                .collect();
            results.extend(if self.web_gl {
                web_gl::calculate_from_canvas(&image, &geometry, self.sampling_unit, &table)
            } else {
                plain::calculate_from_canvas(&image, &geometry, self.sampling_unit, &table)
            });
            i += num_elements_per_table;
        }
        results
    }
}

/// `measures.slice(start, end)` for non-negative bounds.
fn js_slice_measures(measures: &[GraphicalMeasureIx], start: f64, end: f64) -> Vec<GraphicalMeasureIx> {
    let len = measures.len() as f64;
    let s = js_min(start.trunc(), len);
    let e = js_min(if end.is_nan() { 0.0 } else { end.trunc() }, len);
    if e <= s { Vec::new() } else { measures[s as usize..e as usize].to_vec() }
}
