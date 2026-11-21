//! Port of `src/MusicalScore/Graphical/WebGLSkyBottomLineBatchCalculatorBackend.ts` (OSMD 1.9.7)
//! with its fragment shader (`Shaders/FragmentShader.glsl`).
//!
//! OSMD prefers this backend in Chrome from `SkyBottomLineWebGLMinMeasures` graphical measures on
//! (`EngravingRules.setPreferredSkyBottomLineBackendAutomatically`). It uploads the measures
//! table as a texture and lets the shader find, for each pixel column of each cell, the first and
//! the last row with alpha > 0, packed into the colour channels of a one-row-per-table-row
//! output. The shader runs on the CPU here: with nearest filtering it samples the texel centres
//! of its cell column, i.e. the pixels the Plain backend reads (checked against the output of
//! Chrome's SwiftShader). What differs from Plain is the table (at most 5 x 5 cells, at most 4096
//! pixels wide) and the 8-bit channel packing, which turns a row index of exactly 256 into 511.

use crate::common::js::{js_max, js_min};
use crate::musical_score::graphical::plain_sky_bottom_line_batch_calculator_backend::MeasureGeometry;
use crate::musical_score::graphical::sky_bottom_line_batch_calculator_backend::{
    PartialTableConfiguration, TableConfiguration,
};
use crate::musical_score::graphical::sky_bottom_line_calculation_result::SkyBottomLineCalculationResult;
use crate::musical_score::graphical::sky_bottom_line_calculator::{CanvasImageData, math_max, math_min};

/// `gl.getParameter(gl.MAX_TEXTURE_SIZE)` in headless Chrome (SwiftShader).
const MAX_TEXTURE_SIZE: f64 = 8192.0;

/// At most 5 x 5 cells as wide as the widest measure, within the texture size.
pub fn get_preferred_rendering_configuration(max_width: f64, element_height: f64) -> PartialTableConfiguration {
    let max_texture_size = js_min(4096.0, MAX_TEXTURE_SIZE);
    let element_width = max_width.ceil();
    let num_columns = js_min(5.0, (max_texture_size / element_width).floor());
    let num_rows = js_min(5.0, (max_texture_size / element_height).floor());
    PartialTableConfiguration { element_width, num_columns, num_rows }
}

/// The fragment shader for column `x` of table row `row`: the first and the last row of the cell
/// with alpha > 0 (0 and `ELEMENT_HEIGHT` without any), as `calculateFromCanvas` decodes them
/// from the red, green and blue channels.
fn shader(image: &CanvasImageData, x: f64, row: f64, element_height: f64) -> (f64, f64) {
    let alpha = |i: f64| image.byte(((row * element_height + i) * image.width as f64 + x) * 4.0 + 3.0);
    let mut sky_line = 0;
    for i in 0..element_height as i32 {
        if alpha(f64::from(i)) > 0 {
            sky_line = i;
            break;
        }
    }
    let mut bottom_line = element_height as i32;
    for i in (0..element_height as i32).rev() {
        if alpha(f64::from(i)) > 0 {
            bottom_line = i;
            break;
        }
    }
    let r = if sky_line > 256 { sky_line - 256 } else { sky_line };
    let g = if bottom_line > 256 { bottom_line - 256 } else { bottom_line };
    let b = (sky_line / 256 * 16) + (bottom_line / 256);
    // gl_FragColor channels are clamped to [0, 1] and stored as bytes
    let (r, g, b) = (r.min(255), g.min(255), b.min(255));
    (f64::from(r + (b / 16) * 256), f64::from(g + (b % 16) * 256))
}

/// `calculateFromCanvas`: per measure (in table order) its cell's columns from the shader
/// output, with the Plain backend's array shape and filling of empty columns.
pub fn calculate_from_canvas(
    image: &CanvasImageData,
    measures: &[MeasureGeometry],
    sampling_unit: f64,
    table_configuration: &TableConfiguration,
) -> Vec<SkyBottomLineCalculationResult> {
    let TableConfiguration { element_width, element_height, num_columns, .. } = *table_configuration;
    let mut result = Vec::new();
    for (i, measure) in measures.iter().enumerate() {
        let i = i as f64;
        let measure_width = measure.stave_width.floor();
        let measure_array_length = js_max((measure.size_width * sampling_unit).ceil(), 1.0);
        let u = i % num_columns;
        let v = (i / num_columns).floor();
        let x_offset = u * element_width;

        let length = js_max(measure_array_length, measure_width);
        assert!(length >= 0.0 && length.fract() == 0.0, "RangeError: Invalid array length");
        let mut sky_line = vec![0.0; length as usize];
        let mut bottom_line = vec![0.0; length as usize];

        let mut x = 0.0;
        while x < measure_width {
            let (sky, bottom) = shader(image, x_offset + x, v, element_height);
            sky_line[x as usize] = sky;
            bottom_line[x as usize] = bottom;
            x += 1.0;
        }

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

    fn table(element_width: f64, element_height: f64, num_columns: f64) -> TableConfiguration {
        TableConfiguration { element_width, num_columns, num_rows: 5.0, element_height }
    }

    #[test]
    fn preferred_configuration_is_at_most_five_by_five() {
        assert_eq!(
            get_preferred_rendering_configuration(558.2, 300.0),
            PartialTableConfiguration { element_width: 559.0, num_columns: 5.0, num_rows: 5.0 }
        );
        assert_eq!(get_preferred_rendering_configuration(1500.0, 300.0).num_columns, 2.0);
        assert_eq!(get_preferred_rendering_configuration(5000.0, 300.0).num_columns, 0.0);
    }

    #[test]
    fn rows_pack_into_channels() {
        let (w, h) = (4usize, 600usize);
        let mut image = CanvasImageData::new(w, h);
        let mut ink = |x: usize, y: usize| image.data[(y * w + x) * 4 + 3] = 1;
        // cell (0, 1): column 0 from row 256 down, column 1 at rows 10 and 270
        for y in 300 + 256..600 {
            ink(0, y);
        }
        ink(1, 310);
        ink(1, 570);
        let geometry = MeasureGeometry { stave_width: 2.0, size_width: 0.2 };
        let r = calculate_from_canvas(&image, &[geometry; 2], 10.0, &table(2.0, 300.0, 1.0));
        // a first row of 256 decodes as 511
        assert_eq!(r[1].sky_line, vec![511.0, 10.0]);
        assert_eq!(r[1].bottom_line, vec![299.0, 270.0]);
        // an empty cell: skyline 0 and bottom line 300 become the extremes
        assert_eq!(r[0].sky_line, vec![0.0, 0.0]);
        assert_eq!(r[0].bottom_line, vec![300.0, 300.0]);
    }
}
