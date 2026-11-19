//! Port of `src/MusicalScore/Graphical/SkyBottomLineCalculator.ts` (OSMD 1.9.7).
//!
//! Owned by its [`StaffLine`](super::staff_line::StaffLine). The public methods are
//! associated functions taking the graphical sheet and the staff line's index, because they
//! read `rules.SamplingUnit` (and some the staff line). OSMD's arrays can hold `undefined`
//! (holes, out-of-range reads); here those are `NaN`, which behaves the same in the
//! arithmetic and comparisons OSMD does with them. Methods returning `undefined` return `NaN`.
//! Writes at negative indices (a property on a JS array) are dropped; writes past the end
//! grow the array with holes, as in JS.
//!
//! Drawing a measure to a canvas and reading its pixels (`calculateLines`) goes through
//! [`SkyBottomLineCanvas`], which phase B implements on `CanvasVexFlowBackend` and
//! `VexFlowMeasure`. Left out: `drawPixel` and the `debugTmpCanvas` branches (debug output).

use crate::common::data_objects::PointF2D;
use crate::common::js::{NUMBER_MIN_VALUE, js_max, js_min};
use crate::musical_score::graphical::bounding_box::BoundingBox;
use crate::musical_score::graphical::graphical_music_sheet::GraphicalMusicSheet;
use crate::musical_score::graphical::ix::{GraphicalMeasureIx, StaffLineIx};
use crate::musical_score::graphical::sky_bottom_line_calculation_result::SkyBottomLineCalculationResult;

/// `unitInPixels` of `VexFlow/VexFlowMusicSheetDrawer.ts`: pixels per OSMD unit.
pub const UNIT_IN_PIXELS: f64 = 10.0;

/// The pixels of a canvas, as `CanvasRenderingContext2D.getImageData` returns them (RGBA,
/// row by row).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CanvasImageData {
    pub width: usize,
    pub height: usize,
    pub data: Vec<u8>,
}

impl CanvasImageData {
    /// A transparent image.
    pub fn new(width: usize, height: usize) -> Self {
        CanvasImageData { width, height, data: vec![0; width * height * 4] }
    }

    /// `imageData.data[i]`; `undefined` (here 0) outside the buffer.
    pub fn byte(&self, index: f64) -> u8 {
        if index >= 0.0 && index < self.data.len() as f64 { self.data[index as usize] } else { 0 }
    }
}

/// The VexFlow side of the sky/bottom line calculation: a `CanvasVexFlowBackend` to draw
/// measures into and the `VexFlowMeasure` calls used on the way.
// PHASE B: implement on CanvasVexFlowBackend + VexFlowMeasure (getVFStave, format, draw).
pub trait SkyBottomLineCanvas {
    /// `measure.getVFStave().getWidth()`.
    fn stave_width(&self, g: &GraphicalMusicSheet, measure: GraphicalMeasureIx) -> f64;
    /// `initializeHeadless(width, height)`: a new, transparent canvas.
    fn initialize_headless(&mut self, width: f64, height: f64);
    /// `getCanvas().width` and `.height`.
    fn canvas_size(&self) -> (usize, usize);
    /// `getContext().clear()`.
    fn clear(&mut self);
    /// On the measure's stave: `setX(0)` if `set_x_to_zero`, `setY(y + 100)` (never undone,
    /// as in OSMD), `setWidth(format_width)`, `measure.format()`, then the old width again.
    fn prepare_measure(
        &mut self,
        g: &mut GraphicalMusicSheet,
        measure: GraphicalMeasureIx,
        set_x_to_zero: bool,
        format_width: f64,
    );
    /// `context.translate(dx, dy)`.
    fn translate(&mut self, dx: f64, dy: f64);
    /// `measure.draw(ctx)`; `Err` when VexFlow throws.
    fn draw_measure(&mut self, g: &mut GraphicalMusicSheet, measure: GraphicalMeasureIx) -> Result<(), String>;
    /// `getImageData(0, 0, canvas.width, canvas.height)`.
    fn image_data(&self) -> CanvasImageData;
}

#[derive(Clone, Debug)]
pub struct SkyBottomLineCalculator {
    pub staff_line_parent: StaffLineIx,
    /// `mSkyLine`: undefined until calculated.
    pub sky_line: Option<Vec<f64>>,
    pub bottom_line: Option<Vec<f64>>,
}

impl SkyBottomLineCalculator {
    pub fn new(staff_line_parent: StaffLineIx) -> Self {
        SkyBottomLineCalculator { staff_line_parent, sky_line: None, bottom_line: None }
    }

    /// `SamplingUnit`: `rules.SamplingUnit`.
    pub fn sampling_unit(g: &GraphicalMusicSheet) -> f64 {
        g.sheet.rules.sampling_unit
    }

    fn calc(g: &GraphicalMusicSheet, this: StaffLineIx) -> &SkyBottomLineCalculator {
        &g.staff_lines[this.ix()].sky_bottom_line
    }

    fn calc_mut(g: &mut GraphicalMusicSheet, this: StaffLineIx) -> &mut SkyBottomLineCalculator {
        &mut g.staff_lines[this.ix()].sky_bottom_line
    }

    /// `SkyLine`; crashes in OSMD where it is used before the lines were calculated.
    pub fn sky_line(&self) -> &Vec<f64> {
        self.sky_line.as_ref().expect("SkyBottomLineCalculator: SkyLine is undefined")
    }

    pub fn bottom_line(&self) -> &Vec<f64> {
        self.bottom_line.as_ref().expect("SkyBottomLineCalculator: BottomLine is undefined")
    }

    fn sky_line_mut(&mut self) -> &mut Vec<f64> {
        self.sky_line.as_mut().expect("SkyBottomLineCalculator: SkyLine is undefined")
    }

    fn bottom_line_mut(&mut self) -> &mut Vec<f64> {
        self.bottom_line.as_mut().expect("SkyBottomLineCalculator: BottomLine is undefined")
    }

    /// Sets the staff line's lines from the per-measure results of the batch calculator:
    /// concatenates them, subsamples to the staff line width and remaps pixels to units.
    pub fn update_lines(
        g: &mut GraphicalMusicSheet,
        this: StaffLineIx,
        mut calculation_results: Vec<SkyBottomLineCalculationResult>,
    ) {
        let num_measures = g[this].measures.len();
        if calculation_results.len() != num_measures {
            if calculation_results.len() < num_measures {
                while calculation_results.len() < num_measures {
                    calculation_results.push(SkyBottomLineCalculationResult::new(Vec::new(), Vec::new()));
                }
            } else {
                calculation_results.truncate(num_measures);
            }
        }
        let sampling_unit = Self::sampling_unit(g);
        let width = g.boxes[g[this].position_and_shape].size().width;
        let array_length = js_max((width * sampling_unit).ceil(), 1.0);
        let mut sky_line: Vec<f64> = Vec::new();
        let mut bottom_line: Vec<f64> = Vec::new();
        for result in &calculation_results {
            sky_line.extend_from_slice(&result.sky_line);
            bottom_line.extend_from_slice(&result.bottom_line);
        }

        // subsampling: each chunk of pixels becomes its extreme value
        let sky_length = sky_line.len() as f64;
        let array_chunk_size = sky_length / array_length;
        let mut sub_sampled_sky_line: Vec<f64> = Vec::new();
        let mut sub_sampled_bottom_line: Vec<f64> = Vec::new();
        let mut chunk_index = 0.0;
        while chunk_index < sky_length {
            if sub_sampled_sky_line.len() as f64 == array_length {
                break;
            }
            let end_index = js_min(sky_length, chunk_index + array_chunk_size);
            sub_sampled_sky_line.push(math_min(js_slice(&sky_line, chunk_index, end_index + 1.0)));
            sub_sampled_bottom_line.push(math_max(js_slice(&bottom_line, chunk_index, end_index + 1.0)));
            chunk_index += array_chunk_size;
        }

        let top_line_offset = g[this].top_line_offset;
        let bottom_line_offset = g[this].bottom_line_offset;
        let lowest_sky_line = math_max(&sub_sampled_sky_line);
        let sky_line: Vec<f64> =
            sub_sampled_sky_line.iter().map(|v| (v - lowest_sky_line) / UNIT_IN_PIXELS + top_line_offset).collect();
        let highest_bottom_line = math_min(&sub_sampled_bottom_line);
        let bottom_line: Vec<f64> = sub_sampled_bottom_line
            .iter()
            .map(|v| (v - highest_bottom_line) / UNIT_IN_PIXELS + bottom_line_offset)
            .collect();
        let calc = Self::calc_mut(g, this);
        calc.sky_line = Some(sky_line);
        calc.bottom_line = Some(bottom_line);
    }

    /// Draws each measure of the staff line on its own canvas and reads the lines from the
    /// pixels (the path OSMD takes for fewer than `SkyBottomLineBatchMinMeasures` measures).
    pub fn calculate_lines(g: &mut GraphicalMusicSheet, this: StaffLineIx, canvas: &mut dyn SkyBottomLineCanvas) {
        let sampling_unit = Self::sampling_unit(g);
        let mut results = Vec::new();
        let measures = g[this].measures.clone();
        for measure in measures {
            let bb = g[measure].position_and_shape;
            g.boxes.calculate_absolute_positions_recursive(bb, 0.0, 0.0);
            let mut width = canvas.stave_width(g, measure);
            if not_positive(width) && !g[measure].is_extra_graphical_measure {
                width = 50.0;
            }
            canvas.initialize_headless(width, 300.0);
            let (canvas_width, _) = canvas.canvas_size();
            canvas.prepare_measure(g, measure, false, canvas_width as f64);
            // VexFlow errors are logged and ignored
            let _ = canvas.draw_measure(g, measure);
            let image = canvas.image_data();
            let measure_array_length = js_max((g.boxes[bb].size().width * sampling_unit).ceil(), 1.0);
            results.push(Self::scan_measure_canvas(&image, measure_array_length));
            canvas.clear();
        }
        Self::update_lines(g, this, results);
    }

    /// The pixel scan of `calculateLines`: per column the first and last row with
    /// `alpha > 0`, then holes filled from their neighbours. Columns past
    /// `measure_array_length` extend the arrays (JS arrays grow on write).
    pub fn scan_measure_canvas(image: &CanvasImageData, measure_array_length: f64) -> SkyBottomLineCalculationResult {
        let width = image.width;
        let height = image.height;
        let rgba_length = 4.0;
        let mut tmp_sky_line = vec![f64::NAN; measure_array_length as usize];
        let mut tmp_bottom_line = vec![f64::NAN; measure_array_length as usize];
        for x in 0..width {
            for y in 0..height {
                let buf_index = (y * width) as f64 * rgba_length + x as f64 * rgba_length;
                if image.byte(buf_index + 3.0) > 0 {
                    js_set(&mut tmp_sky_line, x as f64, y as f64);
                    break;
                }
            }
            // starts one row below the image (reads undefined) and never reaches row 0
            for y in (1..=height).rev() {
                let buf_index = (y * width) as f64 * rgba_length + x as f64 * rgba_length;
                if image.byte(buf_index + 3.0) > 0 {
                    js_set(&mut tmp_bottom_line, x as f64, y as f64);
                    break;
                }
            }
        }
        fill_undefined(&mut tmp_sky_line);
        fill_undefined(&mut tmp_bottom_line);
        SkyBottomLineCalculationResult::new(tmp_sky_line, tmp_bottom_line)
    }

    pub fn update_sky_line_with_line(
        g: &mut GraphicalMusicSheet,
        this: StaffLineIx,
        start: PointF2D,
        end: PointF2D,
        value: f64,
    ) {
        let sampling_unit = Self::sampling_unit(g);
        let start_index = (start.x * sampling_unit).floor();
        let end_index = (end.x * sampling_unit).ceil();
        let sky = Self::calc_mut(g, this).sky_line_mut();
        let mut i = start_index + 1.0;
        while i < js_min(end_index, sky.len() as f64) {
            js_set(sky, i, value);
            i += 1.0;
        }
    }

    /// Updates the skyline for a wedge from `start` (where both lines meet) to `end` (the end of
    /// the upper line).
    pub fn update_sky_line_with_wedge(g: &mut GraphicalMusicSheet, this: StaffLineIx, start: PointF2D, end: PointF2D) {
        let sampling_unit = Self::sampling_unit(g);
        let calc = Self::calc_mut(g, this);
        let bottom_length = calc.bottom_line().len() as f64;
        let (start_index, end_index, slope) = wedge_indices(start, end, sampling_unit, bottom_length);
        let sky = calc.sky_line_mut();
        js_set(sky, start_index, start.y);
        let mut i = start_index + 1.0;
        while i < js_min(end_index, sky.len() as f64) {
            let v = js_get(sky, i - 1.0) + slope / sampling_unit;
            js_set(sky, i, v);
            i += 1.0;
        }
    }

    pub fn update_bottom_line_with_wedge(
        g: &mut GraphicalMusicSheet,
        this: StaffLineIx,
        start: PointF2D,
        end: PointF2D,
    ) {
        let sampling_unit = Self::sampling_unit(g);
        let calc = Self::calc_mut(g, this);
        let bottom = calc.bottom_line_mut();
        let (start_index, end_index, slope) = wedge_indices(start, end, sampling_unit, bottom.len() as f64);
        js_set(bottom, start_index, start.y);
        let mut i = start_index + 1.0;
        while i < end_index {
            let v = js_get(bottom, i - 1.0) + slope / sampling_unit;
            js_set(bottom, i, v);
            i += 1.0;
        }
    }

    /// Raises the skyline in `[start, end)` (units) to `value` where `value` is further from 0.
    pub fn update_sky_line_in_range(
        g: &mut GraphicalMusicSheet,
        this: StaffLineIx,
        start_index: f64,
        end_index: f64,
        value: f64,
    ) -> Result<(), String> {
        let sampling_unit = Self::sampling_unit(g);
        update_in_range(Self::calc_mut(g, this).sky_line_mut(), sampling_unit, start_index, end_index, value)
    }

    pub fn update_bottom_line_in_range(
        g: &mut GraphicalMusicSheet,
        this: StaffLineIx,
        start_index: f64,
        end_index: f64,
        value: f64,
    ) -> Result<(), String> {
        let sampling_unit = Self::sampling_unit(g);
        update_in_range(Self::calc_mut(g, this).bottom_line_mut(), sampling_unit, start_index, end_index, value)
    }

    /// Meant to reset the range; OSMD calls `updateInRange` with the default value 0, which
    /// never wins against an existing value, so this changes nothing.
    pub fn reset_sky_line_in_range(
        g: &mut GraphicalMusicSheet,
        this: StaffLineIx,
        start_index: f64,
        end_index: f64,
    ) -> Result<(), String> {
        let sampling_unit = Self::sampling_unit(g);
        update_in_range(Self::calc_mut(g, this).sky_line_mut(), sampling_unit, start_index, end_index, 0.0)
    }

    /// Sets the bottom line in the range to 0.
    pub fn reset_bottom_line_in_range(
        g: &mut GraphicalMusicSheet,
        this: StaffLineIx,
        start_index: f64,
        end_index: f64,
    ) -> Result<(), String> {
        let sampling_unit = Self::sampling_unit(g);
        set_in_range(Self::calc_mut(g, this).bottom_line_mut(), sampling_unit, start_index, end_index, 0.0)
    }

    /// OSMD assigns to the `forEach` callback's parameter: the skyline is not changed.
    pub fn set_sky_line_with_value(&self, _value: f64) {
        let _ = self.sky_line();
    }

    /// No effect, see [`Self::set_sky_line_with_value`].
    pub fn set_bottom_line_with_value(&self, _value: f64) {
        let _ = self.bottom_line();
    }

    pub fn get_left_index_for_point_x(g: &GraphicalMusicSheet, _this: StaffLineIx, x: f64, length: usize) -> f64 {
        let length = length as f64;
        let index = (x * Self::sampling_unit(g)).floor();
        if index < 0.0 {
            return 0.0;
        }
        if index >= length {
            return length - 1.0;
        }
        index
    }

    pub fn get_right_index_for_point_x(g: &GraphicalMusicSheet, _this: StaffLineIx, x: f64, length: usize) -> f64 {
        let length = length as f64;
        let index = (x * Self::sampling_unit(g)).ceil();
        if index < 0.0 {
            return 0.0;
        }
        if index >= length {
            return length - 1.0;
        }
        index
    }

    /// Sets the staff line's top and bottom borders from the lines' extremes.
    pub fn update_staff_line_borders(g: &mut GraphicalMusicSheet, this: StaffLineIx) {
        let sky_min = Self::calc(g, this).get_sky_line_min();
        let bottom_max = Self::calc(g, this).get_bottom_line_max();
        let bb = g[this].position_and_shape;
        let b = &mut g.boxes[bb];
        b.set_border_top(sky_min);
        b.set_border_margin_top(sky_min);
        b.set_border_bottom(bottom_max);
        b.set_border_margin_bottom(bottom_max);
    }

    /// The skyline's minimum, ignoring holes (`Infinity` when empty).
    pub fn get_sky_line_min(&self) -> f64 {
        math_min(self.sky_line().iter().copied().filter(|s| !s.is_nan()).collect::<Vec<_>>().as_slice())
    }

    pub fn get_sky_line_min_at_point(g: &GraphicalMusicSheet, this: StaffLineIx, point: f64) -> f64 {
        let index = crate::common::data_objects::fraction::js_round(point * Self::sampling_unit(g));
        js_get(Self::calc(g, this).sky_line(), index)
    }

    /// Minimum of the skyline from `start_index` to `end_index` (units, end included).
    pub fn get_sky_line_min_in_range(
        g: &GraphicalMusicSheet,
        this: StaffLineIx,
        start_index: f64,
        end_index: f64,
    ) -> f64 {
        get_min_in_range(Self::calc(g, this).sky_line.as_deref(), Self::sampling_unit(g), start_index, end_index)
    }

    /// The bottom line's maximum, ignoring holes (`-Infinity` when empty).
    pub fn get_bottom_line_max(&self) -> f64 {
        math_max(self.bottom_line().iter().copied().filter(|s| !s.is_nan()).collect::<Vec<_>>().as_slice())
    }

    pub fn get_bottom_line_max_at_point(g: &GraphicalMusicSheet, this: StaffLineIx, point: f64) -> f64 {
        let index = crate::common::data_objects::fraction::js_round(point * Self::sampling_unit(g));
        js_get(Self::calc(g, this).bottom_line(), index)
    }

    pub fn get_bottom_line_max_in_range(
        g: &GraphicalMusicSheet,
        this: StaffLineIx,
        start_index: f64,
        end_index: f64,
    ) -> f64 {
        get_max_in_range(Self::calc(g, this).bottom_line.as_deref(), Self::sampling_unit(g), start_index, end_index)
    }

    /// The bottom line's maximum below the box's x extent (borders, not margins).
    pub fn get_bottom_line_max_in_bounding_box(
        g: &GraphicalMusicSheet,
        this: StaffLineIx,
        bounding_box: &BoundingBox,
    ) -> f64 {
        let start_point = (bounding_box.absolute_position().x + bounding_box.border_left()).floor();
        let end_point = (bounding_box.absolute_position().x + bounding_box.border_right()).ceil();
        get_max_in_range(Self::calc(g, this).bottom_line.as_deref(), Self::sampling_unit(g), start_point, end_point)
    }

    /// Adds a leaf box to the lines. OSMD recurses into the same box when it has children,
    /// which never ends (a `RangeError` in the browser).
    pub fn update_with_bounding_box_recursively(
        g: &mut GraphicalMusicSheet,
        this: StaffLineIx,
        bounding_box: &BoundingBox,
    ) -> Result<(), String> {
        if !bounding_box.child_elements().is_empty() {
            panic!("SkyBottomLineCalculator.updateWithBoundingBoxRecursively: infinite recursion in OSMD");
        }
        let current_top_border = bounding_box.border_top() + bounding_box.absolute_position().y;
        let current_bottom_border = bounding_box.border_bottom() + bounding_box.absolute_position().y;
        let start_point = (bounding_box.absolute_position().x + bounding_box.border_left()).floor();
        let end_point = (bounding_box.absolute_position().x + bounding_box.border_right()).ceil();
        let sampling_unit = Self::sampling_unit(g);
        let staff_height = g[this].staff_height;
        if current_top_border < 0.0 {
            update_in_range(
                Self::calc_mut(g, this).sky_line_mut(),
                sampling_unit,
                start_point,
                end_point,
                current_top_border,
            )
        } else if current_bottom_border > staff_height {
            update_in_range(
                Self::calc_mut(g, this).bottom_line_mut(),
                sampling_unit,
                start_point,
                end_point,
                current_bottom_border,
            )
        } else {
            Ok(())
        }
    }
}

fn wedge_indices(start: PointF2D, end: PointF2D, sampling_unit: f64, bottom_length: f64) -> (f64, f64, f64) {
    let mut start_index = (start.x * sampling_unit).floor();
    let mut end_index = (end.x * sampling_unit).ceil();
    let mut slope = (end.y - start.y) / (end.x - start.x);
    if end_index - start_index <= 1.0 {
        end_index += 1.0;
        slope = 0.0;
    }
    // both wedge updates clamp with the bottom line's length
    if start_index < 0.0 {
        start_index = 0.0;
    }
    if start_index >= bottom_length {
        start_index = bottom_length - 1.0;
    }
    if end_index < 0.0 {
        end_index = 0.0;
    }
    if end_index >= bottom_length {
        end_index = bottom_length;
    }
    (start_index, end_index, slope)
}

/// `updateInRange`: sets each entry in the range to `value` if `|value|` is larger.
fn update_in_range(array: &mut Vec<f64>, sampling_unit: f64, start: f64, end: f64, value: f64) -> Result<(), String> {
    let (start, end) = clamp_range(array, sampling_unit, start, end, "than")?;
    let mut i = start;
    while i < end {
        let old = js_get(array, i);
        js_set(array, i, if value.abs() > old.abs() { value } else { old });
        i += 1.0;
    }
    Ok(())
}

/// `setInRange`: sets each entry in the range to `value`.
fn set_in_range(array: &mut Vec<f64>, sampling_unit: f64, start: f64, end: f64, value: f64) -> Result<(), String> {
    let (start, end) = clamp_range(array, sampling_unit, start, end, "then")?;
    let mut i = start;
    while i < end {
        js_set(array, i, value);
        i += 1.0;
    }
    Ok(())
}

fn clamp_range(array: &[f64], sampling_unit: f64, start: f64, end: f64, typo: &str) -> Result<(f64, f64), String> {
    let mut start = (start * sampling_unit).floor();
    let mut end = (end * sampling_unit).ceil();
    if end < start {
        return Err(format!("start index of line is greater {typo} the end index"));
    }
    if start < 0.0 {
        start = 0.0;
    }
    if end > array.len() as f64 {
        end = array.len() as f64;
    }
    Ok((start, end))
}

/// `getMinInRange` (end included); `Number.MAX_VALUE` without a line, `undefined` (NaN) when the
/// clamped range is invalid.
fn get_min_in_range(array: Option<&[f64]>, sampling_unit: f64, start: f64, end: f64) -> f64 {
    let Some(array) = array else {
        return f64::MAX;
    };
    match clamp_get_range(array, sampling_unit, start, end) {
        Some((start, end)) => math_min(js_slice(array, start, end + 1.0)),
        None => f64::NAN,
    }
}

/// `getMaxInRange` (end included); `Number.MIN_VALUE` without a line.
fn get_max_in_range(array: Option<&[f64]>, sampling_unit: f64, start: f64, end: f64) -> f64 {
    let Some(array) = array else {
        return NUMBER_MIN_VALUE;
    };
    match clamp_get_range(array, sampling_unit, start, end) {
        Some((start, end)) => math_max(js_slice(array, start, end + 1.0)),
        None => f64::NAN,
    }
}

fn clamp_get_range(array: &[f64], sampling_unit: f64, start: f64, end: f64) -> Option<(f64, f64)> {
    let len = array.len() as f64;
    let mut start = (start * sampling_unit).floor();
    let mut end = (end * sampling_unit).ceil();
    if start < 0.0 {
        start = 0.0;
    }
    if start >= len {
        start = len - 1.0;
    }
    if end < 0.0 {
        end = 0.0;
    }
    if end >= len {
        end = len;
    }
    if start >= 0.0 && end <= len { Some((start, end)) } else { None }
}

/// Fills holes with the larger of the nearest valid values before and after them (0 if none);
/// earlier fills count as valid for later holes.
fn fill_undefined(line: &mut [f64]) {
    for idx in 0..line.len() {
        if line[idx].is_nan() {
            line[idx] = js_max(find_previous_valid_number(idx, line), find_next_valid_number(idx, line));
        }
    }
}

fn find_previous_valid_number(start: usize, t_sky_line: &[f64]) -> f64 {
    for idx in (0..=start).rev() {
        if !t_sky_line[idx].is_nan() {
            return t_sky_line[idx];
        }
    }
    0.0
}

fn find_next_valid_number(start: usize, t_sky_line: &[f64]) -> f64 {
    if start >= t_sky_line.len() {
        return t_sky_line[start - 1];
    }
    for &v in &t_sky_line[start..] {
        if !v.is_nan() {
            return v;
        }
    }
    0.0
}

/// `array[i]` for a numeric index: `undefined` (NaN) unless a valid element index.
pub(crate) fn js_get(array: &[f64], i: f64) -> f64 {
    if i >= 0.0 && i.fract() == 0.0 && i < array.len() as f64 { array[i as usize] } else { f64::NAN }
}

/// `array[i] = v`: grows the array with holes past the end; other keys are properties and
/// don't touch the elements.
pub(crate) fn js_set(array: &mut Vec<f64>, i: f64, v: f64) {
    if !(i >= 0.0 && i.fract() == 0.0 && i < 4_294_967_295.0) {
        return;
    }
    let i = i as usize;
    if i >= array.len() {
        array.resize(i + 1, f64::NAN);
    }
    array[i] = v;
}

/// `array.slice(start, end)` with JS index conversion (truncation, negative from the end).
pub(crate) fn js_slice(array: &[f64], start: f64, end: f64) -> &[f64] {
    let len = array.len() as f64;
    let rel = |x: f64| {
        let x = if x.is_nan() { 0.0 } else { x.trunc() };
        if x < 0.0 { js_max(len + x, 0.0) } else { js_min(x, len) }
    };
    let (s, e) = (rel(start), rel(end));
    if e <= s { &[] } else { &array[s as usize..e as usize] }
}

/// `!(x > 0)`: also true for NaN.
pub(crate) fn not_positive(x: f64) -> bool {
    x.is_nan() || x <= 0.0
}

/// `Math.min(...values)`.
pub(crate) fn math_min(values: &[f64]) -> f64 {
    values.iter().fold(f64::INFINITY, |a, &b| js_min(a, b))
}

/// `Math.max(...values)`.
pub(crate) fn math_max(values: &[f64]) -> f64 {
    values.iter().fold(f64::NEG_INFINITY, |a, &b| js_max(a, b))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::musical_score::graphical::graphical_measure::{GraphicalMeasure, MeasureKind};
    use crate::musical_score::graphical::graphical_music_sheet::test_support::empty_graphical_sheet;
    use crate::musical_score::graphical::music_system::MusicSystem;
    use crate::musical_score::graphical::staff_line::StaffLine;
    use crate::musical_score::ix::InstrumentIx;
    use crate::musical_score::voice_data::Staff;

    /// A sheet with one system and one staff line (sampling unit 3 by default).
    pub(crate) fn sheet_with_staff_line() -> (GraphicalMusicSheet, StaffLineIx) {
        let mut g = empty_graphical_sheet();
        let staff = g.sheet.push_staff(Staff::new(InstrumentIx(0), 1));
        let system = MusicSystem::create(&mut g, 0);
        let sl = StaffLine::create(&mut g, system, staff);
        (g, sl)
    }

    fn with_lines(sky: Vec<f64>, bottom: Vec<f64>) -> (GraphicalMusicSheet, StaffLineIx) {
        let (mut g, sl) = sheet_with_staff_line();
        g.sheet.rules.sampling_unit = 1.0;
        g[sl].sky_bottom_line.sky_line = Some(sky);
        g[sl].sky_bottom_line.bottom_line = Some(bottom);
        (g, sl)
    }

    #[test]
    fn update_in_range_keeps_the_value_further_from_zero() {
        let (mut g, sl) = with_lines(vec![-1.0; 6], vec![5.0; 6]);
        SkyBottomLineCalculator::update_sky_line_in_range(&mut g, sl, 1.2, 3.1, -2.0).unwrap();
        // floor(1.2) = 1 to ceil(3.1) = 4, end excluded
        assert_eq!(g[sl].sky_bottom_line.sky_line(), &vec![-1.0, -2.0, -2.0, -2.0, -1.0, -1.0]);
        SkyBottomLineCalculator::update_sky_line_in_range(&mut g, sl, 0.0, 2.0, -0.5).unwrap();
        assert_eq!(g[sl].sky_bottom_line.sky_line()[0], -1.0);
        SkyBottomLineCalculator::update_bottom_line_in_range(&mut g, sl, -3.0, 100.0, 6.0).unwrap();
        assert_eq!(g[sl].sky_bottom_line.bottom_line(), &vec![6.0; 6]);
        assert_eq!(
            SkyBottomLineCalculator::update_bottom_line_in_range(&mut g, sl, 3.0, 1.0, 9.0),
            Err("start index of line is greater than the end index".to_string())
        );
        // the "reset" never changes the skyline, the bottom line reset sets 0
        SkyBottomLineCalculator::reset_sky_line_in_range(&mut g, sl, 0.0, 6.0).unwrap();
        assert_eq!(g[sl].sky_bottom_line.sky_line()[1], -2.0);
        SkyBottomLineCalculator::reset_bottom_line_in_range(&mut g, sl, 4.0, 6.0).unwrap();
        assert_eq!(g[sl].sky_bottom_line.bottom_line(), &vec![6.0, 6.0, 6.0, 6.0, 0.0, 0.0]);
        g[sl].sky_bottom_line.set_sky_line_with_value(-9.0);
        assert_eq!(g[sl].sky_bottom_line.sky_line()[0], -1.0);
    }

    #[test]
    fn range_queries_scale_clamp_and_include_the_end() {
        let (mut g, sl) = sheet_with_staff_line();
        g[sl].sky_bottom_line.sky_line = Some(vec![0.0, -1.0, -3.0, -2.0, -0.5, 0.0, -4.0]);
        g[sl].sky_bottom_line.bottom_line = Some(vec![4.0, 5.0, 4.0, 6.0, 4.0, 4.5, 7.0]);
        // sampling unit 3: [0.4, 1.0] -> indices 1..=3
        assert_eq!(SkyBottomLineCalculator::get_sky_line_min_in_range(&g, sl, 0.4, 1.0), -3.0);
        assert_eq!(SkyBottomLineCalculator::get_bottom_line_max_in_range(&g, sl, 0.4, 1.0), 6.0);
        // past the end: clamped to the length, the last index included
        assert_eq!(SkyBottomLineCalculator::get_sky_line_min_in_range(&g, sl, 1.5, 50.0), -4.0);
        // start past the end becomes the last index, end before it: empty slice
        assert_eq!(SkyBottomLineCalculator::get_sky_line_min_in_range(&g, sl, 10.0, 0.0), f64::INFINITY);
        assert_eq!(SkyBottomLineCalculator::get_bottom_line_max_in_range(&g, sl, -5.0, -1.0), 4.0);
        assert_eq!(g[sl].sky_bottom_line.get_sky_line_min(), -4.0);
        assert_eq!(g[sl].sky_bottom_line.get_bottom_line_max(), 7.0);
        // Math.round(0.5 * 3) = 2; out of range is undefined
        assert_eq!(SkyBottomLineCalculator::get_sky_line_min_at_point(&g, sl, 0.5), -3.0);
        assert!(SkyBottomLineCalculator::get_sky_line_min_at_point(&g, sl, 9.0).is_nan());
        assert!(SkyBottomLineCalculator::get_bottom_line_max_at_point(&g, sl, -1.0).is_nan());

        g[sl].sky_bottom_line.sky_line = Some(Vec::new());
        assert!(SkyBottomLineCalculator::get_sky_line_min_in_range(&g, sl, 0.0, 1.0).is_nan());
        g[sl].sky_bottom_line.sky_line = None;
        assert_eq!(SkyBottomLineCalculator::get_sky_line_min_in_range(&g, sl, 0.0, 1.0), f64::MAX);
        g[sl].sky_bottom_line.bottom_line = None;
        assert_eq!(SkyBottomLineCalculator::get_bottom_line_max_in_range(&g, sl, 0.0, 1.0), NUMBER_MIN_VALUE);
    }

    #[test]
    fn min_and_max_skip_holes() {
        let (g, sl) = with_lines(vec![f64::NAN, -1.0, -2.0], vec![f64::NAN]);
        assert_eq!(g[sl].sky_bottom_line.get_sky_line_min(), -2.0);
        assert_eq!(g[sl].sky_bottom_line.get_bottom_line_max(), f64::NEG_INFINITY);
        assert!(SkyBottomLineCalculator::get_sky_line_min_in_range(&g, sl, 0.0, 2.0).is_nan());
    }

    #[test]
    fn index_for_point_x() {
        let (g, sl) = sheet_with_staff_line();
        assert_eq!(SkyBottomLineCalculator::get_left_index_for_point_x(&g, sl, 1.5, 10), 4.0);
        assert_eq!(SkyBottomLineCalculator::get_right_index_for_point_x(&g, sl, 1.5, 10), 5.0);
        assert_eq!(SkyBottomLineCalculator::get_left_index_for_point_x(&g, sl, -1.0, 10), 0.0);
        assert_eq!(SkyBottomLineCalculator::get_right_index_for_point_x(&g, sl, 9.0, 10), 9.0);
        assert_eq!(SkyBottomLineCalculator::get_left_index_for_point_x(&g, sl, 9.0, 0), -1.0);
    }

    #[test]
    fn update_sky_line_with_line_skips_the_start_index() {
        let (mut g, sl) = with_lines(vec![0.0; 5], vec![0.0; 5]);
        SkyBottomLineCalculator::update_sky_line_with_line(
            &mut g,
            sl,
            PointF2D::new(0.5, 0.0),
            PointF2D::new(3.2, 0.0),
            -3.0,
        );
        assert_eq!(g[sl].sky_bottom_line.sky_line(), &vec![0.0, -3.0, -3.0, -3.0, 0.0]);
        // negative start: writes at negative indices are lost
        SkyBottomLineCalculator::update_sky_line_with_line(
            &mut g,
            sl,
            PointF2D::new(-4.0, 0.0),
            PointF2D::new(10.0, 0.0),
            -7.0,
        );
        assert_eq!(g[sl].sky_bottom_line.sky_line(), &vec![-7.0; 5]);
    }

    #[test]
    fn wedges_interpolate_and_clamp() {
        let (mut g, sl) = with_lines(vec![0.0; 6], vec![4.0; 6]);
        SkyBottomLineCalculator::update_sky_line_with_wedge(
            &mut g,
            sl,
            PointF2D::new(1.0, -1.0),
            PointF2D::new(4.0, -2.5),
        );
        assert_eq!(g[sl].sky_bottom_line.sky_line(), &vec![0.0, -1.0, -1.5, -2.0, 0.0, 0.0]);
        SkyBottomLineCalculator::update_bottom_line_with_wedge(
            &mut g,
            sl,
            PointF2D::new(3.0, 5.0),
            PointF2D::new(9.0, 8.0),
        );
        assert_eq!(g[sl].sky_bottom_line.bottom_line(), &vec![4.0, 4.0, 4.0, 5.0, 5.5, 6.0]);
        // a wedge narrower than two samples is flat and one sample longer
        SkyBottomLineCalculator::update_bottom_line_with_wedge(
            &mut g,
            sl,
            PointF2D::new(0.2, 9.0),
            PointF2D::new(0.9, 1.0),
        );
        assert_eq!(&g[sl].sky_bottom_line.bottom_line()[..3], &[9.0, 9.0, 4.0]);
    }

    #[test]
    fn wedge_clamps_the_skyline_with_the_bottom_lines_length() {
        // a longer bottom line lets the skyline grow (JS arrays grow on write)
        let (mut g, sl) = with_lines(vec![0.0; 2], vec![4.0; 5]);
        SkyBottomLineCalculator::update_sky_line_with_wedge(
            &mut g,
            sl,
            PointF2D::new(3.0, -1.0),
            PointF2D::new(4.0, -2.0),
        );
        let sky = g[sl].sky_bottom_line.sky_line();
        assert_eq!(sky.len(), 4);
        assert!(sky[2].is_nan());
        assert_eq!(sky[3], -1.0);
    }

    #[test]
    fn staff_line_borders_and_bounding_box_updates() {
        let (mut g, sl) = with_lines(vec![0.0, -2.0, 0.0, 0.0], vec![4.0, 4.0, 6.0, 4.0]);
        SkyBottomLineCalculator::update_staff_line_borders(&mut g, sl);
        let bb = &g.boxes[g[sl].position_and_shape];
        assert_eq!(
            (bb.border_top(), bb.border_margin_top(), bb.border_bottom(), bb.border_margin_bottom()),
            (-2.0, -2.0, 6.0, 6.0)
        );

        let mut leaf = BoundingBox::new(None, false);
        leaf.set_absolute_position(PointF2D::new(2.0, -3.0));
        leaf.set_border_right(1.5);
        leaf.set_border_bottom(1.0);
        SkyBottomLineCalculator::update_with_bounding_box_recursively(&mut g, sl, &leaf).unwrap();
        assert_eq!(g[sl].sky_bottom_line.sky_line(), &vec![0.0, -2.0, -3.0, -3.0]);
        leaf.set_absolute_position(PointF2D::new(0.0, 5.0));
        assert_eq!(SkyBottomLineCalculator::get_bottom_line_max_in_bounding_box(&g, sl, &leaf), 6.0);
        SkyBottomLineCalculator::update_with_bounding_box_recursively(&mut g, sl, &leaf).unwrap();
        assert_eq!(g[sl].sky_bottom_line.bottom_line(), &vec![6.0, 6.0, 6.0, 4.0]);
    }

    #[test]
    fn update_lines_subsamples_and_remaps() {
        let (mut g, sl) = sheet_with_staff_line();
        g.sheet.rules.sampling_unit = 1.0;
        let m1 = GraphicalMeasure::create(&mut g, MeasureKind::Normal, None, None, Some(sl));
        let m2 = GraphicalMeasure::create(&mut g, MeasureKind::Normal, None, None, Some(sl));
        g[sl].measures = vec![m1, m2];
        let bb = g[sl].position_and_shape;
        g.boxes[bb].set_border_right(3.0);
        // 8 pixels for 3 samples: chunk size 8/3, slices [0, 3), [2, 6), [5, 8)
        let results = vec![
            SkyBottomLineCalculationResult::new(vec![100.0, 90.0, 95.0, 100.0], vec![130.0, 140.0, 130.0, 130.0]),
            SkyBottomLineCalculationResult::new(vec![100.0, 80.0, 100.0, 100.0], vec![130.0, 130.0, 150.0, 130.0]),
        ];
        SkyBottomLineCalculator::update_lines(&mut g, sl, results);
        let c = &g[sl].sky_bottom_line;
        assert_eq!(c.sky_line(), &vec![0.0, -1.0, -1.0]);
        assert_eq!(c.bottom_line(), &vec![5.0, 4.0, 6.0]);
    }

    #[test]
    fn update_lines_pads_missing_measures_and_handles_empty_input() {
        let (mut g, sl) = sheet_with_staff_line();
        let m1 = GraphicalMeasure::create(&mut g, MeasureKind::Normal, None, None, Some(sl));
        g[sl].measures = vec![m1];
        SkyBottomLineCalculator::update_lines(&mut g, sl, Vec::new());
        assert!(g[sl].sky_bottom_line.sky_line().is_empty());
        assert!(g[sl].sky_bottom_line.bottom_line().is_empty());
    }

    fn image_with(width: usize, height: usize, opaque: &[(usize, usize)]) -> CanvasImageData {
        let mut image = CanvasImageData::new(width, height);
        for &(x, y) in opaque {
            image.data[(y * width + x) * 4 + 3] = 255;
        }
        image
    }

    #[test]
    fn scan_measure_canvas_finds_first_and_last_rows_and_fills_holes() {
        // column 0: rows 2..4, column 1 empty, column 2: rows 0 and 1 (row 0 is never read
        // from below), column 3 past the measure length
        let image = image_with(4, 5, &[(0, 2), (0, 4), (2, 0), (2, 1), (3, 3)]);
        let r = SkyBottomLineCalculator::scan_measure_canvas(&image, 3.0);
        assert_eq!(r.sky_line, vec![2.0, 2.0, 0.0, 3.0]);
        assert_eq!(r.bottom_line, vec![4.0, 4.0, 1.0, 3.0]);
        let empty = SkyBottomLineCalculator::scan_measure_canvas(&CanvasImageData::new(1, 3), 2.0);
        assert_eq!(empty.sky_line, vec![0.0, 0.0]);
    }

    #[test]
    fn js_helpers() {
        let a = [1.0, 2.0, 3.0, 4.0];
        assert_eq!(js_slice(&a, 1.7, 3.9), &[2.0, 3.0]);
        assert_eq!(js_slice(&a, -1.0, 10.0), &[4.0]);
        assert_eq!(math_min(&[]), f64::INFINITY);
        assert!(math_max(&[1.0, f64::NAN]).is_nan());
        let mut v = vec![1.0];
        js_set(&mut v, 3.0, 5.0);
        js_set(&mut v, -1.0, 9.0);
        js_set(&mut v, 0.5, 9.0);
        assert_eq!(v.len(), 4);
        assert!(v[1].is_nan() && js_get(&v, 7.0).is_nan());
    }
}
