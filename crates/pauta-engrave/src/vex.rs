//! Port of `src/vex.js` (VexFlow 1.2.93 + OSMD VexFlowPatch).
//!
//! Left out: logging (`L`, `W`, `BM`, `StackTrace`), `getCanvasContext` (DOM),
//! `MakeException`, and `Merge`/`Min`/`Max`/`forEach`/`Contains`, which are language features
//! here.

use std::fmt;

use crate::render_context::RenderContext;

/// `Vex.RuntimeError` (`Vex.RERR`).
#[derive(Clone, Debug, PartialEq)]
pub struct RuntimeError {
    pub code: String,
    pub message: String,
}

impl RuntimeError {
    pub fn new(code: &str, message: impl Into<String>) -> Self {
        RuntimeError { code: code.to_string(), message: message.into() }
    }
}

impl fmt::Display for RuntimeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[RuntimeError] {}:{}", self.code, self.message)
    }
}

impl std::error::Error for RuntimeError {}

pub type Result<T> = std::result::Result<T, RuntimeError>;

/// `parseInt(x, 10)` on a number: JS formats the number and parses the leading integer, which
/// for every finite value VexFlow passes (no exponent notation) is truncation toward zero.
pub fn parse_int_number(x: f64) -> f64 {
    x.trunc()
}

/// `Vex.RoundN`: rounds `x` to the nearest multiple of `n` (halves away from zero for positives).
pub fn round_n(x: f64, n: f64) -> f64 {
    if x % n >= n / 2.0 {
        parse_int_number(x / n) * n + n
    } else {
        parse_int_number(x / n) * n
    }
}

/// `Vex.MidLine`: the line between `a` and `b`, snapped to half lines.
pub fn mid_line(a: f64, b: f64) -> f64 {
    let mut mid_line = b + (a - b) / 2.0;
    if mid_line % 2.0 > 0.0 {
        mid_line = round_n(mid_line * 10.0, 5.0) / 10.0;
    }
    mid_line
}

/// `Vex.SortAndUnique`. `cmp` sorts stably like `Array.prototype.sort`.
pub fn sort_and_unique<T: Clone>(
    arr: &mut [T],
    cmp: impl FnMut(&T, &T) -> std::cmp::Ordering,
    eq: impl Fn(&T, &T) -> bool,
) -> Vec<T> {
    if arr.len() > 1 {
        arr.sort_by(cmp);
        let mut new_arr: Vec<T> = Vec::new();
        let mut last: Option<T> = None;
        for (i, item) in arr.iter().enumerate() {
            if i == 0 || !eq(item, last.as_ref().expect("set after the first item")) {
                new_arr.push(item.clone());
            }
            last = Some(item.clone());
        }
        new_arr
    } else {
        arr.to_vec()
    }
}

/// `Vex.Prefix`: the prefix SVG class names and ids get.
pub fn prefix(text: &str) -> String {
    format!("vf-{text}")
}

/// `Vex.drawDot`.
pub fn draw_dot(ctx: &mut dyn RenderContext, x: f64, y: f64, color: &str) {
    ctx.save();
    ctx.set_fill_style(color);
    ctx.begin_path();
    ctx.arc(x, y, 3.0, 0.0, std::f64::consts::PI * 2.0, true);
    ctx.close_path();
    ctx.fill();
    ctx.restore();
}

/// Formats a number the way JS `String(n)` does, for the places VexFlow concatenates numbers
/// into strings that end up drawn or compared.
pub fn js_number_to_string(n: f64) -> String {
    if n.is_nan() {
        return "NaN".to_string();
    }
    if n.is_infinite() {
        return if n > 0.0 { "Infinity" } else { "-Infinity" }.to_string();
    }
    if n == 0.0 {
        return "0".to_string();
    }
    if n.fract() == 0.0 && n.abs() < 1e21 {
        return format!("{n:.0}");
    }
    // Rust's shortest round-trip formatting matches JS for the magnitudes VexFlow produces.
    let s = format!("{n}");
    if s.contains('e') { format!("{n:e}") } else { s }
}

/// JS `Number(str)` for the strings VexFlow coerces: trimmed decimal literal, `""` is 0,
/// anything else NaN.
pub fn js_number(s: &str) -> f64 {
    let t = s.trim();
    if t.is_empty() {
        return 0.0;
    }
    if t.starts_with("0x") || t.starts_with("0X") {
        return i64::from_str_radix(&t[2..], 16).map(|v| v as f64).unwrap_or(f64::NAN);
    }
    match t {
        "Infinity" | "+Infinity" => return f64::INFINITY,
        "-Infinity" => return f64::NEG_INFINITY,
        _ => {}
    }
    if t.chars().any(|c| c.is_alphabetic() && c != 'e' && c != 'E') || t.contains("inf") {
        return f64::NAN;
    }
    t.parse::<f64>().unwrap_or(f64::NAN)
}

/// JS `parseInt(str, 10)`: optional sign and leading digits after whitespace; NaN without digits.
pub fn js_parse_int(s: &str) -> f64 {
    let t = s.trim_start();
    let (sign, rest) = match t.as_bytes().first() {
        Some(b'-') => (-1.0, &t[1..]),
        Some(b'+') => (1.0, &t[1..]),
        _ => (1.0, t),
    };
    let digits: &str = &rest[..rest.bytes().take_while(u8::is_ascii_digit).count()];
    if digits.is_empty() {
        return f64::NAN;
    }
    sign * digits.parse::<f64>().unwrap_or(f64::NAN)
}

/// JS `Math.round`: halves round up (towards +infinity).
pub fn js_round(x: f64) -> f64 {
    if !x.is_finite() {
        return x;
    }
    let f = x.floor();
    if x - f >= 0.5 { f + 1.0 } else { f }
}

/// JS truthiness of a number.
pub fn truthy(x: f64) -> bool {
    x != 0.0 && !x.is_nan()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mid_line_snaps_to_half_lines() {
        assert_eq!(mid_line(4.0, 2.0), 3.0);
        assert_eq!(mid_line(5.0, 2.0), 3.5);
        assert_eq!(mid_line(4.5, 2.0), 3.5);
    }

    #[test]
    fn js_round_halves_go_up() {
        assert_eq!(js_round(2.5), 3.0);
        assert_eq!(js_round(-2.5), -2.0);
        assert_eq!(js_round(-2.6), -3.0);
        assert_eq!(js_round(0.49999999999999994), 0.0);
    }

    #[test]
    fn number_formatting_matches_js() {
        assert_eq!(js_number_to_string(10.0), "10");
        assert_eq!(js_number_to_string(10.0 / 1.4), "7.142857142857143");
        assert_eq!(js_number_to_string(-0.5), "-0.5");
        assert_eq!(js_parse_int("12abc"), 12.0);
        assert!(js_parse_int("x").is_nan());
        assert_eq!(js_number(""), 0.0);
        assert!(js_number("m").is_nan());
    }
}
