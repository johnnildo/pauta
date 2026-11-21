//! Port of `src/MusicalScore/Graphical/SkyBottomLineBatchCalculator.ts` (OSMD 1.9.7).
//!
//! OSMD groups the staff lines by their `EngravingRules` object; all staff lines of one
//! graphical sheet share `g.sheet.rules`, so there is at most one batch. WebGL is taken as
//! available, as in Chrome.

use crate::musical_score::graphical::graphical_music_sheet::GraphicalMusicSheet;
use crate::musical_score::graphical::ix::{GraphicalMeasureIx, StaffLineIx};
use crate::musical_score::graphical::sky_bottom_line_batch_calculator_backend::SkyBottomLineBatchCalculatorBackend;
use crate::musical_score::graphical::sky_bottom_line_calculator::{SkyBottomLineCalculator, SkyBottomLineCanvas};
use crate::open_sheet_music_display::osmd_options::SkyBottomLineBatchCalculatorBackendType;

/// `IBatchEntry`: a staff line (its calculator) and its measures.
#[derive(Clone, Debug)]
pub struct BatchEntry {
    pub staff_line: StaffLineIx,
    pub measures: Vec<GraphicalMeasureIx>,
}

/// `IBatch`.
pub struct Batch {
    pub backend: SkyBottomLineBatchCalculatorBackend,
    pub entries: Vec<BatchEntry>,
}

pub struct SkyBottomLineBatchCalculator {
    batches: Vec<Batch>,
}

impl SkyBottomLineBatchCalculator {
    /// `new_canvas` creates the `CanvasVexFlowBackend` each backend draws into.
    pub fn new(
        g: &GraphicalMusicSheet,
        staff_lines: &[StaffLineIx],
        preferred_backend: SkyBottomLineBatchCalculatorBackendType,
        new_canvas: &mut dyn FnMut() -> Box<dyn SkyBottomLineCanvas>,
    ) -> SkyBottomLineBatchCalculator {
        let entries: Vec<BatchEntry> = staff_lines
            .iter()
            .map(|&staff_line| BatchEntry { staff_line, measures: g[staff_line].measures.clone() })
            .collect();
        let mut batches = Vec::new();
        if !entries.is_empty() {
            let measures: Vec<GraphicalMeasureIx> = entries.iter().flat_map(|e| e.measures.iter().copied()).collect();
            let mut backend = if preferred_backend == SkyBottomLineBatchCalculatorBackendType::Plain {
                let mut backend = SkyBottomLineBatchCalculatorBackend::new(g, measures, new_canvas(), false);
                backend.initialize();
                backend
            } else {
                let mut backend = SkyBottomLineBatchCalculatorBackend::new(g, measures.clone(), new_canvas(), true);
                // "Couldn't create WebGLBackend for Skyline. Using fallback."
                if backend.try_initialize().is_err() {
                    backend = SkyBottomLineBatchCalculatorBackend::new(g, measures, new_canvas(), false);
                    backend.initialize();
                }
                backend
            };
            // OSMD initializes the backend a second time
            backend.initialize();
            batches.push(Batch { backend, entries });
        }
        SkyBottomLineBatchCalculator { batches }
    }

    pub fn batches(&self) -> &[Batch] {
        &self.batches
    }

    /// Calculates the lines of every staff line passed to the constructor.
    pub fn calculate_lines(&mut self, g: &mut GraphicalMusicSheet) {
        for Batch { backend, entries } in &mut self.batches {
            let results = backend.calculate_lines(g);
            let mut start = 0;
            for entry in entries.iter() {
                let end = start + entry.measures.len();
                let slice = results.get(start.min(results.len())..end.min(results.len())).unwrap_or(&[]).to_vec();
                SkyBottomLineCalculator::update_lines(g, entry.staff_line, slice);
                start = end;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::data_objects::PointF2D;
    use crate::musical_score::graphical::graphical_measure::{GraphicalMeasure, MeasureKind};
    use crate::musical_score::graphical::sky_bottom_line_calculator::CanvasImageData;
    use crate::musical_score::graphical::sky_bottom_line_calculator::tests::sheet_with_staff_line;
    use crate::musical_score::graphical::staff_line::StaffLine;
    use std::cell::RefCell;
    use std::rc::Rc;

    /// Draws each measure as a filled box from y 100 + `top` to 100 + `bottom` (pixels),
    /// `width` pixels wide, at the current translation; records the calls.
    struct FakeCanvas {
        shapes: Vec<(GraphicalMeasureIx, f64, f64, f64)>,
        width: usize,
        height: usize,
        translation: (f64, f64),
        image: CanvasImageData,
        log: Rc<RefCell<Vec<String>>>,
    }

    impl FakeCanvas {
        fn shape(&self, m: GraphicalMeasureIx) -> (f64, f64, f64) {
            let s = self.shapes.iter().find(|s| s.0 == m).unwrap();
            (s.1, s.2, s.3)
        }
    }

    impl SkyBottomLineCanvas for FakeCanvas {
        fn stave_width(&self, _g: &GraphicalMusicSheet, measure: GraphicalMeasureIx) -> f64 {
            self.shape(measure).0
        }
        fn initialize_headless(&mut self, width: f64, height: f64) {
            self.log.borrow_mut().push(format!("init {width}x{height}"));
            self.width = width as usize;
            self.height = height as usize;
            self.image = CanvasImageData::new(self.width, self.height);
            self.translation = (0.0, 0.0);
        }
        fn canvas_size(&self) -> (usize, usize) {
            (self.width, self.height)
        }
        fn clear(&mut self) {
            self.image = CanvasImageData::new(self.width, self.height);
        }
        fn prepare_measure(&mut self, _g: &mut GraphicalMusicSheet, m: GraphicalMeasureIx, x0: bool, w: f64) {
            self.log.borrow_mut().push(format!("prepare {} {x0} {w}", m.0));
        }
        fn translate(&mut self, dx: f64, dy: f64) {
            self.translation.0 += dx;
            self.translation.1 += dy;
        }
        fn draw_measure(&mut self, _g: &mut GraphicalMusicSheet, m: GraphicalMeasureIx) -> Result<(), String> {
            let (w, top, bottom) = self.shape(m);
            let (tx, ty) = (self.translation.0 as usize, self.translation.1 as usize);
            for x in 0..w as usize {
                for y in (100.0 + top) as usize..=(100.0 + bottom) as usize {
                    let i = ((ty + y) * self.width + tx + x) * 4 + 3;
                    self.image.data[i] = 255;
                }
            }
            Ok(())
        }
        fn image_data(&self) -> CanvasImageData {
            self.image.clone()
        }
    }

    #[test]
    fn batch_splits_results_per_staff_line() {
        let (mut g, sl1) = sheet_with_staff_line();
        g.sheet.rules.sampling_unit = 1.0;
        let system = g[sl1].parent_music_system;
        let staff = g[sl1].parent_staff;
        let sl2 = StaffLine::create(&mut g, system, staff);
        let mut shapes = Vec::new();
        for (sl, specs) in [(sl1, vec![(20.0, 0.0, 40.0), (20.0, -10.0, 40.0)]), (sl2, vec![(30.0, 10.0, 50.0)])] {
            let mut measures = Vec::new();
            for (w, top, bottom) in specs {
                let m = GraphicalMeasure::create(&mut g, MeasureKind::Normal, None, None, Some(sl));
                // two units wide
                let mb = g[m].position_and_shape;
                g.boxes[mb].set_border_right(2.0);
                shapes.push((m, w, top, bottom));
                measures.push(m);
            }
            g[sl].measures = measures;
            let bb = g[sl].position_and_shape;
            let width = 2.0 * g[sl].measures.len() as f64;
            g.boxes[bb].set_border_right(width);
            g.boxes[bb].set_relative_position(PointF2D::new(0.0, 0.0));
        }
        let log = Rc::new(RefCell::new(Vec::new()));
        let shapes2 = shapes.clone();
        let log2 = log.clone();
        let mut new_canvas = move || -> Box<dyn SkyBottomLineCanvas> {
            Box::new(FakeCanvas {
                shapes: shapes2.clone(),
                width: 0,
                height: 0,
                translation: (0.0, 0.0),
                image: CanvasImageData::default(),
                log: log2.clone(),
            })
        };
        let mut calc = SkyBottomLineBatchCalculator::new(
            &g,
            &[sl1, sl2],
            SkyBottomLineBatchCalculatorBackendType::Plain,
            &mut new_canvas,
        );
        let table = calc.batches()[0].backend.table_configuration().unwrap();
        assert_eq!((table.element_width, table.num_columns, table.element_height), (30.0, 6.0, 300.0));
        calc.calculate_lines(&mut g);
        assert_eq!(log.borrow()[0], "init 180x1800");
        assert_eq!(log.borrow()[2], "prepare 0 true 20");
        // staff line 1: 40 pixels -> 4 samples; each chunk includes the next chunk's first
        // pixel, so the second measure's higher skyline already shows in the second sample
        let c1 = &g[sl1].sky_bottom_line;
        assert_eq!(c1.sky_line(), &vec![0.0, -1.0, -1.0, -1.0]);
        assert_eq!(c1.bottom_line(), &vec![4.0; 4]);
        let c2 = &g[sl2].sky_bottom_line;
        assert_eq!(c2.sky_line().len(), 2);
        assert_eq!(c2.sky_line(), &vec![0.0, 0.0]);
    }
}
