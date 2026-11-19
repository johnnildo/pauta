//! JavaScript built-ins OSMD's behaviour depends on (not an OSMD file): `parseInt`,
//! `parseFloat`, `String.prototype.trim`, `Math.max`/`min` and number formatting.

use std::cmp::Ordering;

/// JS whitespace, as `trim` and the `parse*` functions skip it.
fn is_js_whitespace(c: char) -> bool {
    (c.is_whitespace() && c != '\u{85}') || c == '\u{feff}'
}

/// `String.prototype.trim`.
pub fn js_trim(s: &str) -> &str {
    s.trim_matches(is_js_whitespace)
}

/// `parseInt(s, 10)`: leading whitespace, optional sign, then as many digits as there are;
/// NaN without digits.
pub fn js_parse_int(s: &str) -> f64 {
    let s = s.trim_start_matches(is_js_whitespace);
    let (negative, rest) = match s.as_bytes().first() {
        Some(b'-') => (true, &s[1..]),
        Some(b'+') => (false, &s[1..]),
        _ => (false, s),
    };
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    if digits == 0 {
        return f64::NAN;
    }
    let value: f64 = rest[..digits].parse().expect("ascii digits");
    if negative { -value } else { value }
}

/// `parseFloat(s)`: the longest leading decimal literal (or `Infinity`); NaN if none.
pub fn js_parse_float(s: &str) -> f64 {
    let s = s.trim_start_matches(is_js_whitespace);
    let b = s.as_bytes();
    let mut i = 0;
    if matches!(b.first(), Some(b'+' | b'-')) {
        i = 1;
    }
    if s[i..].starts_with("Infinity") {
        return if b.first() == Some(&b'-') { f64::NEG_INFINITY } else { f64::INFINITY };
    }
    let int_digits = b[i..].iter().take_while(|c| c.is_ascii_digit()).count();
    let mut end = i + int_digits;
    let mut frac_digits = 0;
    if b.get(end) == Some(&b'.') {
        frac_digits = b[end + 1..].iter().take_while(|c| c.is_ascii_digit()).count();
        if int_digits > 0 || frac_digits > 0 {
            end += 1 + frac_digits;
        }
    }
    if int_digits == 0 && frac_digits == 0 {
        return f64::NAN;
    }
    if matches!(b.get(end), Some(b'e' | b'E')) {
        let mut j = end + 1;
        if matches!(b.get(j), Some(b'+' | b'-')) {
            j += 1;
        }
        let exp_digits = b[j..].iter().take_while(|c| c.is_ascii_digit()).count();
        if exp_digits > 0 {
            end = j + exp_digits;
        }
    }
    s[..end].parse().unwrap_or(f64::NAN)
}

/// `Number.prototype.toString()` (radix 10), as used by string concatenation.
pub fn js_number_to_string(x: f64) -> String {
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

/// `Number.MIN_VALUE`: the smallest positive number, not the most negative one.
pub const NUMBER_MIN_VALUE: f64 = 5e-324;

/// `Math.max` for two numbers: NaN wins, and +0 beats -0.
pub fn js_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        return f64::NAN;
    }
    match a.partial_cmp(&b) {
        Some(Ordering::Less) => b,
        Some(Ordering::Equal) if a.is_sign_negative() => b,
        _ => a,
    }
}

/// `Math.min` for two numbers: NaN wins, and -0 beats +0.
pub fn js_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        return f64::NAN;
    }
    match a.partial_cmp(&b) {
        Some(Ordering::Greater) => b,
        Some(Ordering::Equal) if a.is_sign_positive() => b,
        _ => a,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ContinuousTempoType {
    Accelerando = 0,
    Stretto = 1,
    Stringendo = 2,
    Mosso = 3,
    PiuMosso = 4,
    Allargando = 5,
    Calando = 6,
    MenoMosso = 7,
    Rallentando = 8,
    Ritardando = 9,
    Ritard = 10,
    Rit = 11,
    Ritenuto = 12,
    Rubato = 13,
    Precipitando = 14,
}

/// `Number.isInteger(x)`.
pub fn js_is_integer(x: f64) -> bool {
    x.is_finite() && x.fract() == 0.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn js_min_max_propagate_nan() {
        assert!(js_max(0.0, js_min(250.0, f64::NAN)).is_nan());
        assert_eq!(js_max(0.0, js_min(250.0, 300.0)), 250.0);
        assert!(js_max(-0.0, 0.0).is_sign_positive());
        assert!(js_min(0.0, -0.0).is_sign_negative());
    }

    #[test]
    fn parse_int_is_lenient() {
        assert_eq!(js_parse_int(" 12abc"), 12.0);
        assert_eq!(js_parse_int("-3"), -3.0);
        assert!(js_parse_int("abc").is_nan());
        assert!(js_parse_int("").is_nan());
        assert_eq!(js_parse_int("4.9"), 4.0);
    }

    #[test]
    fn parse_float_is_lenient() {
        assert_eq!(js_parse_float("1.5em"), 1.5);
        assert_eq!(js_parse_float(".5"), 0.5);
        assert_eq!(js_parse_float("-2e3x"), -2000.0);
        assert_eq!(js_parse_float("3."), 3.0);
        assert!(js_parse_float(".").is_nan());
        assert!(js_parse_float("x1").is_nan());
    }

    #[test]
    fn trim_includes_bom() {
        assert_eq!(js_trim("\u{feff} a \n"), "a");
    }
}
