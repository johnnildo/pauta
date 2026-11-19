//! Port of `src/fraction.js` (VexFlow 1.2.93 + OSMD VexFlowPatch).
//!
//! VexFlow's mutable fraction (not OSMD's `Fraction`). Methods mutate in place and return
//! `&mut Self` for chaining, as in JS; the type is `Copy`, so a JS `clone()` is a plain copy.
//! Components are `f64` like JS numbers; `toMixedString` keeps its JS bug (see there).

use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fraction {
    pub numerator: f64,
    pub denominator: f64,
}

impl Default for Fraction {
    /// `new Fraction()` is 1/1.
    fn default() -> Self {
        Fraction { numerator: 1.0, denominator: 1.0 }
    }
}

impl Fraction {
    /// `GCD`: Euclid on JS numbers (`%` on floats).
    #[allow(non_snake_case)]
    pub fn GCD(mut a: f64, mut b: f64) -> f64 {
        while b != 0.0 {
            let t = b;
            b = a % b;
            a = t;
        }
        a
    }

    #[allow(non_snake_case)]
    pub fn LCM(a: f64, b: f64) -> f64 {
        (a * b) / Fraction::GCD(a, b)
    }

    #[allow(non_snake_case)]
    pub fn LCMM(args: &[f64]) -> f64 {
        match args.len() {
            0 => 0.0,
            1 => args[0],
            2 => Fraction::LCM(args[0], args[1]),
            _ => Fraction::LCM(args[0], Fraction::LCMM(&args[1..])),
        }
    }

    pub fn new(numerator: f64, denominator: f64) -> Self {
        Fraction { numerator, denominator }
    }

    pub fn set(&mut self, numerator: f64, denominator: f64) -> &mut Self {
        self.numerator = numerator;
        self.denominator = denominator;
        self
    }

    pub fn value(&self) -> f64 {
        self.numerator / self.denominator
    }

    pub fn simplify(&mut self) -> &mut Self {
        let mut u = self.numerator;
        let mut d = self.denominator;
        let gcd = Fraction::GCD(u, d);
        u /= gcd;
        d /= gcd;
        if d < 0.0 {
            d = -d;
            u = -u;
        }
        self.set(u, d)
    }

    pub fn add(&mut self, other: Fraction) -> &mut Self {
        self.add_n(other.numerator, other.denominator)
    }

    /// `add(numerator, denominator)` with numbers.
    pub fn add_n(&mut self, other_numerator: f64, other_denominator: f64) -> &mut Self {
        let lcm = Fraction::LCM(self.denominator, other_denominator);
        let a = lcm / self.denominator;
        let b = lcm / other_denominator;
        let u = self.numerator * a + other_numerator * b;
        self.set(u, lcm)
    }

    pub fn subtract(&mut self, other: Fraction) -> &mut Self {
        self.subtract_n(other.numerator, other.denominator)
    }

    pub fn subtract_n(&mut self, other_numerator: f64, other_denominator: f64) -> &mut Self {
        let lcm = Fraction::LCM(self.denominator, other_denominator);
        let a = lcm / self.denominator;
        let b = lcm / other_denominator;
        let u = self.numerator * a - other_numerator * b;
        self.set(u, lcm)
    }

    pub fn multiply(&mut self, other: Fraction) -> &mut Self {
        self.multiply_n(other.numerator, other.denominator)
    }

    pub fn multiply_n(&mut self, other_numerator: f64, other_denominator: f64) -> &mut Self {
        self.set(self.numerator * other_numerator, self.denominator * other_denominator)
    }

    pub fn divide(&mut self, other: Fraction) -> &mut Self {
        self.divide_n(other.numerator, other.denominator)
    }

    pub fn divide_n(&mut self, other_numerator: f64, other_denominator: f64) -> &mut Self {
        self.set(self.numerator * other_denominator, self.denominator * other_numerator)
    }

    pub fn equals(&self, compare: Fraction) -> bool {
        let mut a = compare;
        a.simplify();
        let mut b = *self;
        b.simplify();
        a.numerator == b.numerator && a.denominator == b.denominator
    }

    pub fn greater_than(&self, compare: Fraction) -> bool {
        let mut a = *self;
        a.subtract(compare);
        a.numerator > 0.0
    }

    pub fn greater_than_equals(&self, compare: Fraction) -> bool {
        let mut a = *self;
        a.subtract(compare);
        a.numerator >= 0.0
    }

    pub fn less_than(&self, compare: Fraction) -> bool {
        !self.greater_than_equals(compare)
    }

    pub fn less_than_equals(&self, compare: Fraction) -> bool {
        !self.greater_than(compare)
    }

    pub fn clone_fraction(&self) -> Fraction {
        *self
    }

    pub fn copy(&mut self, copy: Fraction) -> &mut Self {
        self.set(copy.numerator, copy.denominator)
    }

    /// `copy(number)`: `NaN`/0 become 0.
    pub fn copy_n(&mut self, copy: f64) -> &mut Self {
        self.set(if copy.is_nan() { 0.0 } else { copy }, 1.0)
    }

    pub fn quotient(&self) -> f64 {
        (self.numerator / self.denominator).floor()
    }

    pub fn fraction(&self) -> f64 {
        self.numerator % self.denominator
    }

    pub fn abs(&mut self) -> &mut Self {
        self.denominator = self.denominator.abs();
        self.numerator = self.numerator.abs();
        self
    }

    pub fn to_simplified_string(&self) -> String {
        let mut tmp = *self;
        tmp.simplify();
        tmp.to_string()
    }

    /// `toMixedString`. The JS discards the result of `fraction()`, so the remainder is never
    /// taken: `5/2` prints as `2 5/2`. Kept.
    pub fn to_mixed_string(&self) -> String {
        let mut s = String::new();
        let q = self.quotient();
        let mut f = *self;
        if q < 0.0 {
            f.abs();
        }
        if q != 0.0 {
            s += &crate::vex::js_number_to_string(q);
            if f.numerator != 0.0 {
                s += " ";
                s += &f.to_simplified_string();
            }
        } else if f.numerator == 0.0 {
            s = "0".to_string();
        } else {
            s = f.to_simplified_string();
        }
        s
    }

    /// `parse("n/d")`.
    pub fn parse(&mut self, s: &str) -> &mut Self {
        let mut parts = s.split('/');
        let n = crate::vex::js_parse_int(parts.next().unwrap_or(""));
        let d = match parts.next() {
            Some(p) if !p.is_empty() => crate::vex::js_parse_int(p),
            _ => 1.0,
        };
        self.set(n, d)
    }
}

impl fmt::Display for Fraction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}/{}",
            crate::vex::js_number_to_string(self.numerator),
            crate::vex::js_number_to_string(self.denominator)
        )
    }
}

/// Ported from `tests/fraction_tests.js`. JS passes plain numbers to the comparison methods,
/// which read them as `n/1`.
#[cfg(test)]
mod tests {
    use super::*;

    fn n(v: f64) -> Fraction {
        Fraction::new(v, 1.0)
    }

    #[test]
    fn basic() {
        let mut f_1_2 = Fraction::new(1.0, 2.0);
        assert!(f_1_2.equals(n(0.5)), "Fraction: 1/2 equals 0.5");
        assert!(f_1_2.equals(Fraction::new(1.0, 2.0)), "Fraction: 1/2 equals 1/2");
        assert!(f_1_2.equals(Fraction::new(2.0, 4.0)), "Fraction: 1/2 equals 2/4");

        assert!(!f_1_2.greater_than(n(1.0)), "Fraction: ! 1/2 > 1");
        assert!(f_1_2.greater_than(n(0.2)), "Fraction: 1/2 > 0.2");

        assert!(f_1_2.greater_than_equals(n(0.2)), "Fraction: 1/2 >= 0.2");
        assert!(f_1_2.greater_than_equals(n(0.5)), "Fraction: 1/2 >= 0.5");
        assert!(!f_1_2.greater_than_equals(n(1.0)), "Fraction: ! 1/2 >= 1");

        assert!(!f_1_2.less_than(n(0.5)), "Fracion: ! 1/2 < 0.5");
        assert!(f_1_2.less_than(n(1.0)), "Fraction: 1/2 < 1");

        assert!(f_1_2.less_than_equals(n(0.6)), "Fraction: 1/2 <= 0.6");
        assert!(f_1_2.less_than_equals(n(0.5)), "Fraction: 1/2 <= 0.5");
        assert!(!f_1_2.less_than_equals(n(0.4)), "Fraction: ! 1/2 <= 0.4");

        let f_05 = *f_1_2.copy_n(0.5);
        assert_eq!(f_05, f_1_2, "Fraction: f_05 === f_1_2");
        assert_eq!(f_05.to_string(), "0.5/1");
        assert_eq!(f_05.to_simplified_string(), "1/2");

        let mut t_f_n = f_05.clone_fraction();
        assert_eq!(t_f_n, f_05, "tF_n deepEqual f_05");
        t_f_n.subtract_n(-0.5, 1.0);
        assert!(t_f_n.equals(n(1.0)), "Fraction: 0.5 -(-0.5) equals 1");
        t_f_n.add_n(1.0, 1.0);
        assert!(t_f_n.equals(n(2.0)), "Fraction: 1 + 1 equals 2");
        t_f_n.multiply_n(2.0, 1.0);
        assert!(t_f_n.equals(n(4.0)), "Fraction: 2 * 2 equals 4");
        t_f_n.divide_n(2.0, 1.0);
        assert!(t_f_n.equals(n(2.0)), "Fraction: 4 / 2 equals 2");
    }

    #[test]
    fn strings_and_parse() {
        let f = Fraction::new(10.0, 4.0);
        assert_eq!(f.to_string(), "10/4");
        assert_eq!(f.to_simplified_string(), "5/2");
        assert_eq!(f.to_mixed_string(), "2 5/2");
        assert_eq!(Fraction::new(0.0, 3.0).to_mixed_string(), "0");
        assert_eq!(Fraction::new(1.0, 3.0).to_mixed_string(), "1/3");
        let mut p = Fraction::default();
        p.parse("3/8");
        assert_eq!(p, Fraction::new(3.0, 8.0));
        p.parse("4");
        assert_eq!(p, Fraction::new(4.0, 1.0));
        assert_eq!(Fraction::LCMM(&[2.0, 3.0, 4.0]), 12.0);
    }
}
