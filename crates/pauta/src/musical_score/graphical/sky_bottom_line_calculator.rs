//! Port of `src/MusicalScore/Graphical/SkyBottomLineCalculator.ts` (OSMD 1.9.7).
//!
//! Owned by its [`StaffLine`](super::staff_line::StaffLine); methods that read the staff line
//! take the graphical sheet and the staff line's index.

use crate::musical_score::graphical::ix::StaffLineIx;

#[derive(Clone, Debug)]
pub struct SkyBottomLineCalculator {
    pub staff_line_parent: StaffLineIx,
    /// Undefined until calculated.
    pub sky_line: Option<Vec<f64>>,
    pub bottom_line: Option<Vec<f64>>,
}

impl SkyBottomLineCalculator {
    pub fn new(staff_line_parent: StaffLineIx) -> Self {
        SkyBottomLineCalculator { staff_line_parent, sky_line: None, bottom_line: None }
    }

    // TODO(fork B): the rest of SkyBottomLineCalculator.ts.
}

// Ported by fork C for GraphicalSlur (the owner, fork B, may replace these).
impl SkyBottomLineCalculator {
    /// `SamplingUnit`: `rules.SamplingUnit`.
    pub fn sampling_unit(g: &crate::musical_score::graphical::graphical_music_sheet::GraphicalMusicSheet) -> f64 {
        g.sheet.rules.sampling_unit
    }

    /// The index at or left of `x`, clamped to `[0, length - 1]` (-1 for an empty line).
    pub fn get_left_index_for_point_x(
        g: &crate::musical_score::graphical::graphical_music_sheet::GraphicalMusicSheet,
        _this: StaffLineIx,
        x: f64,
        length: usize,
    ) -> f64 {
        let index = (x * Self::sampling_unit(g)).floor();
        if index < 0.0 {
            return 0.0;
        }
        if index >= length as f64 {
            return length as f64 - 1.0;
        }
        index
    }

    /// The index at or right of `x`, clamped to `[0, length - 1]` (-1 for an empty line).
    pub fn get_right_index_for_point_x(
        g: &crate::musical_score::graphical::graphical_music_sheet::GraphicalMusicSheet,
        _this: StaffLineIx,
        x: f64,
        length: usize,
    ) -> f64 {
        let index = (x * Self::sampling_unit(g)).ceil();
        if index < 0.0 {
            return 0.0;
        }
        if index >= length as f64 {
            return length as f64 - 1.0;
        }
        index
    }

    /// The skyline minimum between the x positions `start_index` and `end_index` (OSMD's names;
    /// scaled by the sampling unit). NaN where OSMD returns `undefined`.
    pub fn get_sky_line_min_in_range(
        g: &crate::musical_score::graphical::graphical_music_sheet::GraphicalMusicSheet,
        this: StaffLineIx,
        start_index: f64,
        end_index: f64,
    ) -> f64 {
        let line = g[this].sky_bottom_line.sky_line.as_deref();
        Self::get_min_in_range(g, line, start_index, end_index)
    }

    /// The bottom line maximum between two x positions; NaN where OSMD returns `undefined`.
    pub fn get_bottom_line_max_in_range(
        g: &crate::musical_score::graphical::graphical_music_sheet::GraphicalMusicSheet,
        this: StaffLineIx,
        start_index: f64,
        end_index: f64,
    ) -> f64 {
        let line = g[this].sky_bottom_line.bottom_line.as_deref();
        Self::get_max_in_range(g, line, start_index, end_index)
    }

    fn clamp_range(
        g: &crate::musical_score::graphical::graphical_music_sheet::GraphicalMusicSheet,
        len: usize,
        start_index: f64,
        end_index: f64,
    ) -> Option<(usize, usize)> {
        let su = Self::sampling_unit(g);
        let mut start_index = (start_index * su).floor();
        let mut end_index = (end_index * su).ceil();
        let len = len as f64;
        if start_index < 0.0 {
            start_index = 0.0;
        }
        if start_index >= len {
            start_index = len - 1.0;
        }
        if end_index < 0.0 {
            end_index = 0.0;
        }
        if end_index >= len {
            end_index = len;
        }
        if start_index >= 0.0 && end_index <= len {
            // `slice(start, end + 1)`
            let end = (end_index + 1.0).min(len);
            return Some((start_index as usize, (end as usize).max(start_index as usize)));
        }
        None
    }

    fn get_min_in_range(
        g: &crate::musical_score::graphical::graphical_music_sheet::GraphicalMusicSheet,
        line: Option<&[f64]>,
        start_index: f64,
        end_index: f64,
    ) -> f64 {
        let Some(line) = line else { return f64::MAX };
        match Self::clamp_range(g, line.len(), start_index, end_index) {
            // `Math.min(...[])` is Infinity
            Some((s, e)) => line[s..e].iter().fold(f64::INFINITY, |a, &b| crate::common::js::js_min(a, b)),
            None => f64::NAN,
        }
    }

    fn get_max_in_range(
        g: &crate::musical_score::graphical::graphical_music_sheet::GraphicalMusicSheet,
        line: Option<&[f64]>,
        start_index: f64,
        end_index: f64,
    ) -> f64 {
        let Some(line) = line else { return crate::common::js::NUMBER_MIN_VALUE };
        match Self::clamp_range(g, line.len(), start_index, end_index) {
            Some((s, e)) => line[s..e].iter().fold(f64::NEG_INFINITY, |a, &b| crate::common::js::js_max(a, b)),
            None => f64::NAN,
        }
    }
}
