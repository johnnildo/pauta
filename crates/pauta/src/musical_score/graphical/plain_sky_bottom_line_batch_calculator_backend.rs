//! Port of `src/MusicalScore/Graphical/PlainSkyBottomLineBatchCalculatorBackend.ts` (OSMD 1.9.7).
//!
//! The subclass hooks of the batch backend, which is
//! [`SkyBottomLineBatchCalculatorBackend`](super::sky_bottom_line_batch_calculator_backend):
//! the Plain backend scans the canvas pixels column by column. The measure data the scan reads
//! from VexFlow (the stave width) is passed in as [`MeasureGeometry`].

use crate::common::js::js_max;
use crate::musical_score::graphical::sky_bottom_line_batch_calculator_backend::{
    PartialTableConfiguration, TableConfiguration,
};
use crate::musical_score::graphical::sky_bottom_line_calculation_result::SkyBottomLineCalculationResult;
use crate::musical_score::graphical::sky_bottom_line_calculator::{CanvasImageData, math_max, math_min};

/// What `calculateFromCanvas` reads from a measure.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MeasureGeometry {
    /// `measure.getVFStave().getWidth()` (pixels).
    pub stave_width: f64,
    /// `measure.PositionAndShape.Size.width` (units).
    pub size_width: f64,
}

/// A 6 x 6 table of cells as wide as the widest measure.
pub fn get_preferred_rendering_configuration(max_width: f64, _element_height: f64) -> PartialTableConfiguration {
    PartialTableConfiguration { element_width: max_width.ceil(), num_columns: 6.0, num_rows: 6.0 }
}

/// Does nothing.
pub fn on_initialize(_table_configuration: &TableConfiguration) {}

/// Per measure (in table order), the first row with `alpha > 0` from the top (skyline) and from
/// the bottom (bottom line) of each pixel column of its cell, relative to the cell. Columns
/// without ink take the lowest skyline / highest bottom line value; the arrays are at least
/// `ceil(width * samplingUnit)` long and padded with 0.
pub fn calculate_from_canvas(
    image: &CanvasImageData,
    measures: &[MeasureGeometry],
    sampling_unit: f64,
    table_configuration: &TableConfiguration,
) -> Vec<SkyBottomLineCalculationResult> {
    let canvas_width = image.width as f64;
    let rgba_length = 4.0;
    let TableConfiguration { element_width, element_height, num_columns, .. } = *table_configuration;

    let mut result = Vec::new();
    for (i, measure) in measures.iter().enumerate() {
        let i = i as f64;
        let measure_width = measure.stave_width.floor();
        let measure_array_length = js_max((measure.size_width * sampling_unit).ceil(), 1.0);
        let u = i % num_columns;
        let v = (i / num_columns).floor();

        let x_start = u * element_width;
        let x_end = x_start + measure_width;
        let y_start = v * element_height;
        let y_end = y_start + element_height;

        // `new Array(Math.max(measureArrayLength, measureWidth))`: a NaN length throws
        let length = js_max(measure_array_length, measure_width);
        assert!(length >= 0.0 && length.fract() == 0.0, "RangeError: Invalid array length");
        let mut sky_line = vec![0.0; length as usize];
        let mut bottom_line = vec![0.0; length as usize];

        let mut x = x_start;
        while x < x_end {
            let col = (x - x_start) as usize;
            sky_line[col] = 0.0;
            let mut y = y_start;
            while y < y_end {
                let buf_index = y * canvas_width * rgba_length + x * rgba_length;
                if image.byte(buf_index + 3.0) > 0 {
                    sky_line[col] = y - y_start;
                    break;
                }
                y += 1.0;
            }
            bottom_line[col] = element_height;
            let mut y = y_end - 1.0;
            while y >= y_start {
                let buf_index = y * canvas_width * rgba_length + x * rgba_length;
                if image.byte(buf_index + 3.0) > 0 {
                    bottom_line[col] = y - y_start;
                    break;
                }
                y -= 1.0;
            }
            x += 1.0;
        }

        // the 0 padding past the measure width takes part in both extremes
        let lowest_sky_line = math_max(&sky_line);
        let highest_bottom_line = math_min(&bottom_line);
        let mut x = 0.0;
        while x < measure_width {
            let col = x as usize;
            if sky_line[col] == 0.0 {
                sky_line[col] = lowest_sky_line;
            }
            if bottom_line[col] == element_height {
                bottom_line[col] = highest_bottom_line;
            }
            x += 1.0;
        }
        result.push(SkyBottomLineCalculationResult::new(sky_line, bottom_line));
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(element_width: f64, element_height: f64) -> TableConfiguration {
        TableConfiguration { element_width, num_columns: 2.0, num_rows: 2.0, element_height }
    }

    fn ink(image: &mut CanvasImageData, x: usize, y: usize) {
        let i = (y * image.width + x) * 4 + 3;
        image.data[i] = 1;
    }

    #[test]
    fn preferred_configuration_is_six_by_six() {
        let c = get_preferred_rendering_configuration(120.2, 300.0);
        assert_eq!(c, PartialTableConfiguration { element_width: 121.0, num_columns: 6.0, num_rows: 6.0 });
    }

    #[test]
    fn scans_cells_in_table_order() {
        // 2 x 2 cells of 4 x 5 pixels
        let mut image = CanvasImageData::new(8, 10);
        // measure 0 (cell 0, 0): column 1 rows 1..3
        ink(&mut image, 1, 1);
        ink(&mut image, 1, 3);
        // measure 1 (cell 1, 0): column 0 row 2
        ink(&mut image, 4, 2);
        // measure 2 (cell 0, 1): column 2 rows 0..4 (row 0 counts as no ink for the skyline)
        ink(&mut image, 2, 5);
        ink(&mut image, 2, 9);
        // measure 3 (cell 1, 1) is outside its 3-pixel stave width
        ink(&mut image, 7, 6);
        let geometry = |stave_width| MeasureGeometry { stave_width, size_width: 1.0 };
        let r = calculate_from_canvas(
            &image,
            &[geometry(3.5), geometry(3.0), geometry(3.0), geometry(3.0)],
            1.0,
            &table(4.0, 5.0),
        );
        assert_eq!(r.len(), 4);
        assert_eq!(r[0].sky_line, vec![1.0, 1.0, 1.0]);
        assert_eq!(r[0].bottom_line, vec![3.0, 3.0, 3.0]);
        assert_eq!(r[1].sky_line, vec![2.0, 2.0, 2.0]);
        assert_eq!(r[1].bottom_line, vec![2.0, 2.0, 2.0]);
        assert_eq!(r[2].sky_line, vec![0.0, 0.0, 0.0]);
        assert_eq!(r[2].bottom_line, vec![4.0, 4.0, 4.0]);
        // nothing drawn: skyline 0, bottom line the cell height everywhere
        assert_eq!(r[3].sky_line, vec![0.0, 0.0, 0.0]);
        assert_eq!(r[3].bottom_line, vec![5.0, 5.0, 5.0]);
    }

    #[test]
    fn padding_past_the_stave_width_takes_part_in_the_extremes() {
        let mut image = CanvasImageData::new(4, 5);
        ink(&mut image, 0, 2);
        // 2 pixels wide, 4 samples long: two padding zeros
        let r = calculate_from_canvas(
            &image,
            &[MeasureGeometry { stave_width: 2.0, size_width: 4.0 }],
            1.0,
            &table(4.0, 5.0),
        );
        assert_eq!(r[0].sky_line, vec![2.0, 2.0, 0.0, 0.0]);
        // the padding's 0 is the highest bottom line value
        assert_eq!(r[0].bottom_line, vec![2.0, 0.0, 0.0, 0.0]);
    }
}
