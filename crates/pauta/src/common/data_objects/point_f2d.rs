//! Port of `src/Common/DataObjects/PointF2D.ts` (OSMD 1.9.7).
//!
//! Also holds [`js_number_to_string`], which `ToString` needs and other ports reuse.

use std::fmt;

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

/// `Number.prototype.toString()` (radix 10), as used by string concatenation.
pub(crate) fn js_number_to_string(x: f64) -> String {
    if x.is_nan() {
        return "NaN".to_string();
    }
    if x.is_infinite() {
        return if x > 0.0 { "Infinity" } else { "-Infinity" }.to_string();
    }
    if x == 0.0 {
        return "0".to_string();
    }
    let sign = if x < 0.0 { "-" } else { "" };
    // `{:e}` yields the shortest round-trip digits, as ECMAScript requires.
    let exp_form = format!("{:e}", x.abs());
    let (mantissa, exponent) = exp_form.split_once('e').expect("{:e} always has an exponent");
    let digits: String = mantissa.chars().filter(|c| *c != '.').collect();
    let k = digits.len() as i32;
    let n = exponent.parse::<i32>().expect("{:e} exponent is an integer") + 1;
    let body = if k <= n && n <= 21 {
        format!("{digits}{}", "0".repeat((n - k) as usize))
    } else if 0 < n && n <= 21 {
        format!("{}.{}", &digits[..n as usize], &digits[n as usize..])
    } else if -6 < n && n <= 0 {
        format!("0.{}{digits}", "0".repeat((-n) as usize))
    } else {
        let e = n - 1;
        let e_sign = if e >= 0 { "+" } else { "-" };
        if k == 1 {
            format!("{digits}e{e_sign}{}", e.abs())
        } else {
            format!("{}.{}e{e_sign}{}", &digits[..1], &digits[1..], e.abs())
        }
    };
    format!("{sign}{body}")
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
