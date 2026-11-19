//! Port of `src/Common/DataObjects/PointF2D.ts` (OSMD 1.9.7).

use std::fmt;

use crate::common::js::js_number_to_string;

/// A point on a plane.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PointF2D {
    pub x: f64,
    pub y: f64,
}

impl PointF2D {
    pub fn new(x: f64, y: f64) -> PointF2D {
        PointF2D { x, y }
    }

    pub fn empty() -> PointF2D {
        PointF2D::default()
    }

    pub fn points_are_equal(p1: &PointF2D, p2: &PointF2D) -> bool {
        p1.x == p2.x && p1.y == p2.y
    }
}

/// `ToString()`: `[x, y]` with JS number formatting.
impl fmt::Display for PointF2D {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}, {}]", js_number_to_string(self.x), js_number_to_string(self.y))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn to_string_uses_js_number_format() {
        assert_eq!(PointF2D::new(1.0, -0.5).to_string(), "[1, -0.5]");
        assert_eq!(PointF2D::empty().to_string(), "[0, 0]");
    }

    #[test]
    fn js_number_to_string_cases() {
        assert_eq!(js_number_to_string(-0.0), "0");
        assert_eq!(js_number_to_string(9.0), "9");
        assert_eq!(js_number_to_string(0.1 + 0.2), "0.30000000000000004");
        assert_eq!(js_number_to_string(123.456), "123.456");
        assert_eq!(js_number_to_string(1e21), "1e+21");
        assert_eq!(js_number_to_string(1.5e-7), "1.5e-7");
        assert_eq!(js_number_to_string(0.000001), "0.000001");
        assert_eq!(js_number_to_string(1e20), "100000000000000000000");
        assert_eq!(js_number_to_string(f64::NAN), "NaN");
        assert_eq!(js_number_to_string(f64::NEG_INFINITY), "-Infinity");
    }
}
