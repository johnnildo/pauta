//! Port of `src/Common/DataObjects/Fraction.ts` (OSMD 1.9.7).
//!
//! Components are `f64`, not integers: OSMD's arithmetic runs on JS numbers and
//! occasionally sees non-integer numerators (osmd #1478), so layout parity depends on
//! reproducing the float behaviour.
//!
//! OSMD mutates `Fraction`s in place while other objects still reference them (see the
//! warning on `Add`). Here `Fraction` is `Copy`; a caller that relied on that aliasing
//! has to be ported to share the value explicitly.

use std::cmp::Ordering;
use std::fmt;

use crate::common::js::js_number_to_string;

/// sqrt(i32::MAX): keeps numerator and denominator inside a 4-byte signed int.
const MAXIMUM_ALLOWED_NUMBER: f64 = 46340.0;

#[derive(Clone, Copy, Debug)]
pub struct Fraction {
    numerator: f64,
    denominator: f64,
    whole_value: f64,
    real_value: f64,
}

impl Default for Fraction {
    fn default() -> Self {
        Self::new(0.0, 1.0, 0.0, true)
    }
}

impl Fraction {
    /// Inaccuracy allowed when comparing real values.
    pub const FLOAT_INACCURACY_TOLERANCE: f64 = 0.0001;

    /// `new Fraction(numerator, denominator, wholeValue, simplify)`.
    pub fn new(numerator: f64, denominator: f64, whole_value: f64, simplify: bool) -> Self {
        let mut f = Fraction { numerator, denominator, whole_value, real_value: 0.0 };
        if simplify {
            f.simplify();
        }
        f.set_real_value();
        f
    }

    /// `new Fraction(numerator, denominator)`: simplified, no whole value.
    pub fn of(numerator: f64, denominator: f64) -> Self {
        Self::new(numerator, denominator, 0.0, true)
    }

    /// `clone()` / `Fraction.createFromFraction`: unlike a `Copy`, recomputes the real value,
    /// which [`Fraction::expand`] leaves stale.
    pub fn create_from_fraction(fraction: &Fraction) -> Fraction {
        Self::new(fraction.numerator, fraction.denominator, fraction.whole_value, false)
    }

    /// Returns the larger of two fractions (`f2` when equal).
    pub fn max(f1: Fraction, f2: Fraction) -> Fraction {
        if f1.real_value > f2.real_value { f1 } else { f2 }
    }

    /// `Fraction.Equal`: component-wise equality.
    pub fn equal(f1: &Fraction, f2: &Fraction) -> bool {
        f1.whole_value == f2.whole_value
            && f1.denominator == f2.denominator
            && f1.numerator == f2.numerator
    }

    pub fn plus(f1: Fraction, f2: Fraction) -> Fraction {
        let mut sum = f1;
        sum.add(&f2);
        sum
    }

    pub fn minus(f1: Fraction, f2: Fraction) -> Fraction {
        let mut diff = f1;
        diff.sub(&f2);
        diff
    }

    pub fn multiply(f1: Fraction, f2: Fraction) -> Fraction {
        Fraction::of(
            (f1.whole_value * f1.denominator + f1.numerator)
                * (f2.whole_value * f2.denominator + f2.numerator),
            f1.denominator * f2.denominator,
        )
    }

    fn greatest_common_denominator(mut a: f64, mut b: f64) -> f64 {
        if a == 0.0 {
            return b;
        }
        if b == 1.0 {
            return 1.0;
        }
        // Subtraction rather than modulo so float inputs (osmd #1478) terminate.
        while b.abs() >= 1.0 && a.abs() >= 1.0 {
            if a > b {
                a -= b;
            } else {
                b -= a;
            }
        }
        // Never 0: a zero GCD produces NaNs downstream (osmd #1511).
        js_round(a).max(1.0)
    }

    pub fn numerator(&self) -> f64 {
        self.numerator
    }

    pub fn set_numerator(&mut self, value: f64) {
        if self.numerator != value {
            self.numerator = value;
            self.simplify();
            self.set_real_value();
        }
    }

    pub fn denominator(&self) -> f64 {
        self.denominator
    }

    pub fn set_denominator(&mut self, value: f64) {
        if self.denominator != value {
            self.denominator = value;
            // A grace note keeps its unsimplified denominator to pick the right symbol.
            if self.numerator != 0.0 {
                self.simplify();
            }
            self.set_real_value();
        }
    }

    pub fn whole_value(&self) -> f64 {
        self.whole_value
    }

    pub fn set_whole_value(&mut self, value: f64) {
        if self.whole_value != value {
            self.whole_value = value;
            self.set_real_value();
        }
    }

    /// Numerator with the whole value folded in.
    pub fn get_expanded_numerator(&self) -> f64 {
        self.whole_value * self.denominator + self.numerator
    }

    pub fn calculate_number_of_needed_dots(&self) -> u32 {
        let mut num: i32 = 1;
        let mut product: f64 = 2.0;
        let expanded_numerator = self.get_expanded_numerator();
        while product < expanded_numerator {
            num += 1;
            product = 2f64.powi(num);
        }
        (num - 1).min(3) as u32
    }

    pub fn is_negative(&self) -> bool {
        self.real_value < 0.0
    }

    pub fn real_value(&self) -> f64 {
        self.real_value
    }

    /// Like OSMD, this does not recompute the real value.
    pub fn expand(&mut self, expansion_value: f64) {
        self.numerator *= expansion_value;
        self.denominator *= expansion_value;
        if self.whole_value != 0.0 {
            self.numerator += self.whole_value * self.denominator;
            self.whole_value = 0.0;
        }
    }

    /// `Add`: adds in place and returns `self` for chaining.
    pub fn add(&mut self, fraction: &Fraction) -> &mut Self {
        self.numerator = (self.whole_value * self.denominator + self.numerator) * fraction.denominator
            + (fraction.whole_value * fraction.denominator + fraction.numerator) * self.denominator;
        self.denominator *= fraction.denominator;
        self.whole_value = 0.0;
        self.simplify();
        self.set_real_value();
        self
    }

    /// `Sub`: subtracts in place and returns `self` for chaining.
    pub fn sub(&mut self, fraction: &Fraction) -> &mut Self {
        self.numerator = (self.whole_value * self.denominator + self.numerator) * fraction.denominator
            - (fraction.whole_value * fraction.denominator + fraction.numerator) * self.denominator;
        self.denominator *= fraction.denominator;
        self.whole_value = 0.0;
        self.simplify();
        self.set_real_value();
        self
    }

    /// Brute-force quantization: steps the numerator until the denominator fits.
    pub fn quantize(&self, max_allowed_denominator: f64) -> Fraction {
        if self.denominator <= max_allowed_denominator {
            return *self;
        }
        let mut up = Fraction::new(self.numerator + 1.0, self.denominator, self.whole_value, true);
        while up.denominator > max_allowed_denominator {
            up.set_numerator(up.numerator + 1.0);
        }
        if self.numerator > self.denominator {
            let mut down =
                Fraction::new(self.numerator - 1.0, self.denominator, self.whole_value, true);
            while down.denominator > max_allowed_denominator {
                down.set_numerator(down.numerator - 1.0);
            }
            if down.denominator < up.denominator {
                return down;
            }
        }
        up
    }

    /// `Equals`: equality of real values (unlike [`Fraction::equal`]).
    pub fn equals(&self, other: &Fraction) -> bool {
        self.real_value == other.real_value
    }

    pub fn compare_to(&self, other: &Fraction) -> Ordering {
        let diff = self.real_value - other.real_value;
        if diff == 0.0 || diff.is_nan() {
            Ordering::Equal
        } else if diff < 0.0 {
            Ordering::Less
        } else {
            Ordering::Greater
        }
    }

    pub fn lt(&self, other: &Fraction) -> bool {
        self.real_value < other.real_value
    }

    pub fn lte(&self, other: &Fraction) -> bool {
        self.real_value <= other.real_value
    }

    pub fn gt(&self, other: &Fraction) -> bool {
        !self.lte(other)
    }

    pub fn gte(&self, other: &Fraction) -> bool {
        !self.lt(other)
    }

    /// `timeSignature` is the source measure's active time signature.
    pub fn is_on_beat(&self, time_signature: &Fraction) -> bool {
        self.distance_from_beat(time_signature).abs() < Self::FLOAT_INACCURACY_TOLERANCE
    }

    pub fn distance_from_beat(&self, time_signature: &Fraction) -> f64 {
        let beat_step = Fraction::of(1.0, time_signature.denominator);
        // f64 `%` truncates like JS `%`.
        self.real_value % beat_step.real_value
    }

    fn set_real_value(&mut self) {
        self.real_value = self.whole_value + self.numerator / self.denominator;
    }

    fn simplify(&mut self) {
        if self.numerator == 0.0 {
            self.denominator = 1.0;
            return;
        }
        let i = Self::greatest_common_denominator(self.numerator.abs(), self.denominator.abs());
        self.numerator /= i;
        self.denominator /= i;

        let whole = (self.numerator / self.denominator).floor();
        if whole != 0.0 {
            self.whole_value += whole;
            self.numerator -= whole * self.denominator;
            if self.numerator == 0.0 {
                self.denominator = 1.0;
            }
        }
        if self.denominator > MAXIMUM_ALLOWED_NUMBER {
            let factor = self.denominator / MAXIMUM_ALLOWED_NUMBER;
            self.numerator = js_round(self.numerator / factor);
            self.denominator = js_round(self.denominator / factor);
        }
        if self.numerator > MAXIMUM_ALLOWED_NUMBER {
            let factor = self.numerator / MAXIMUM_ALLOWED_NUMBER;
            self.numerator = js_round(self.numerator / factor);
            self.denominator = js_round(self.denominator / factor);
        }
    }
}

impl fmt::Display for Fraction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // JS number formatting (e.g. `-0` prints as `0`)
        if self.whole_value != 0.0 {
            write!(f, "{} ", js_number_to_string(self.whole_value))?;
        }
        write!(f, "{}/{}", js_number_to_string(self.numerator), js_number_to_string(self.denominator))
    }
}

/// JS `Math.round`: halves round towards +infinity (Rust's `round` goes away from zero).
pub(crate) fn js_round(x: f64) -> f64 {
    (x + 0.5).floor()
}

#[cfg(test)]
mod tests {
    use super::*;

    // From OSMD test/Common/DataObjects/Fraction_Test.ts
    #[test]
    fn construct_simplifies() {
        let f1 = Fraction::of(2.0, 6.0);
        assert_eq!(f1.numerator(), 1.0);
        assert_eq!(f1.denominator(), 3.0);
        assert_eq!(f1.real_value(), 1.0 / 3.0);
    }

    #[test]
    fn lt_matches_real_value() {
        // Deterministic sweep instead of OSMD's Math.random() pairs.
        for a in (1..500).step_by(37) {
            for b in (1..500).step_by(41) {
                let f1 = Fraction::of(a as f64, b as f64);
                let f2 = Fraction::of(b as f64, a as f64 + 3.0);
                assert_eq!(f1.lt(&f2), f1.real_value() < f2.real_value());
            }
        }
    }

    #[test]
    fn whole_value_and_display() {
        let f = Fraction::of(7.0, 4.0);
        assert_eq!((f.whole_value(), f.numerator(), f.denominator()), (1.0, 3.0, 4.0));
        assert_eq!(f.to_string(), "1 3/4");
        assert_eq!(Fraction::of(1.0, 2.0).to_string(), "1/2");
    }

    #[test]
    fn add_sub_in_place() {
        let mut f = Fraction::of(1.0, 4.0);
        f.add(&Fraction::of(1.0, 4.0)).add(&Fraction::of(3.0, 4.0));
        assert_eq!(f.to_string(), "1 1/4");
        f.sub(&Fraction::of(5.0, 4.0));
        assert_eq!((f.numerator(), f.denominator(), f.real_value()), (0.0, 1.0, 0.0));
    }

    #[test]
    fn zero_numerator_resets_denominator() {
        let f = Fraction::of(0.0, 8.0);
        assert_eq!(f.denominator(), 1.0);
    }

    #[test]
    fn grace_denominator_kept_when_numerator_zero() {
        let mut f = Fraction::new(0.0, 1.0, 0.0, false);
        f.set_denominator(8.0);
        assert_eq!(f.denominator(), 8.0);
    }

    #[test]
    fn dots() {
        assert_eq!(Fraction::of(3.0, 8.0).calculate_number_of_needed_dots(), 1);
        assert_eq!(Fraction::of(7.0, 16.0).calculate_number_of_needed_dots(), 2);
        assert_eq!(Fraction::of(1.0, 4.0).calculate_number_of_needed_dots(), 0);
    }

    #[test]
    fn beats() {
        let four_four = Fraction::of(4.0, 4.0); // simplifies to 1 0/1: denominator 1
        let three_eight = Fraction::of(3.0, 8.0);
        assert!(Fraction::of(3.0, 8.0).is_on_beat(&three_eight));
        assert!(!Fraction::of(1.0, 16.0).is_on_beat(&three_eight));
        assert_eq!(four_four.denominator(), 1.0);
    }

    #[test]
    fn quantize() {
        let f = Fraction::of(5.0, 17.0);
        let q = f.quantize(8.0);
        assert!(q.denominator() <= 8.0);
        assert_eq!(Fraction::of(1.0, 4.0).quantize(8.0).to_string(), "1/4");
    }

    #[test]
    fn js_round_halves() {
        assert_eq!(js_round(2.5), 3.0);
        assert_eq!(js_round(-2.5), -2.0);
    }

    #[test]
    fn non_integer_gcd_terminates() {
        // osmd #1478
        assert!(Fraction::greatest_common_denominator(2.666666666666667, 4.0) >= 1.0);
    }
}
