//! Port of `src/MusicalScore/Graphical/GraphicalCurve.ts` (OSMD 1.9.7).
//!
//! OSMD fills the static factor tables in every constructor (always with the same values);
//! here they are computed once, on first use.

use std::sync::OnceLock;

use crate::common::data_objects::PointF2D;
use crate::common::data_objects::fraction::js_round;

const BEZIER_CURVE_STEP_SIZE: usize = 1000;

struct BezierFactors {
    t_pow3: Vec<f64>,
    one_minus_t_pow3: Vec<f64>,
    bezier_factor_one: Vec<f64>,
    bezier_factor_two: Vec<f64>,
}

fn factors() -> &'static BezierFactors {
    static FACTORS: OnceLock<BezierFactors> = OnceLock::new();
    FACTORS.get_or_init(|| {
        let n = BEZIER_CURVE_STEP_SIZE;
        let mut f = BezierFactors {
            t_pow3: Vec::with_capacity(n),
            one_minus_t_pow3: Vec::with_capacity(n),
            bezier_factor_one: Vec::with_capacity(n),
            bezier_factor_two: Vec::with_capacity(n),
        };
        for i in 0..n {
            let t = i as f64 / n as f64;
            f.t_pow3.push(t.powf(3.0));
            f.one_minus_t_pow3.push((1.0 - t).powf(3.0));
            f.bezier_factor_one.push(3.0 * (1.0 - t).powf(2.0) * t);
            f.bezier_factor_two.push(3.0 * (1.0 - t) * t.powf(2.0));
        }
        f
    })
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct GraphicalCurve {
    pub bezier_start_pt: PointF2D,
    pub bezier_start_control_pt: PointF2D,
    pub bezier_end_control_pt: PointF2D,
    pub bezier_end_pt: PointF2D,
}

impl GraphicalCurve {
    /// The curve point at `relative_position` (0..1) along the curve, from the tables; the
    /// origin outside `[0, 1)`.
    pub fn calculate_curve_point_at_index(&self, relative_position: f64) -> PointF2D {
        let index = js_round(relative_position * BEZIER_CURVE_STEP_SIZE as f64);
        if !(index >= 0.0 && index < BEZIER_CURVE_STEP_SIZE as f64) {
            // NaN reads `undefined` from the tables in OSMD: NaN coordinates
            if index.is_nan() {
                return PointF2D::new(f64::NAN, f64::NAN);
            }
            return PointF2D::default();
        }
        let i = index as usize;
        let f = factors();
        PointF2D::new(
            f.one_minus_t_pow3[i] * self.bezier_start_pt.x
                + f.bezier_factor_one[i] * self.bezier_start_control_pt.x
                + f.bezier_factor_two[i] * self.bezier_end_control_pt.x
                + f.t_pow3[i] * self.bezier_end_pt.x,
            f.one_minus_t_pow3[i] * self.bezier_start_pt.y
                + f.bezier_factor_one[i] * self.bezier_start_control_pt.y
                + f.bezier_factor_two[i] * self.bezier_end_control_pt.y
                + f.t_pow3[i] * self.bezier_end_pt.y,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn curve() -> GraphicalCurve {
        GraphicalCurve {
            bezier_start_pt: PointF2D::new(0.0, 0.0),
            bezier_start_control_pt: PointF2D::new(1.0, -2.0),
            bezier_end_control_pt: PointF2D::new(3.0, -2.0),
            bezier_end_pt: PointF2D::new(4.0, 0.0),
        }
    }

    #[test]
    fn factor_tables_match_bernstein_polynomials() {
        let f = factors();
        assert_eq!(f.t_pow3.len(), 1000);
        for i in [0usize, 1, 250, 500, 999] {
            let t = i as f64 / 1000.0;
            let sum = f.t_pow3[i] + f.one_minus_t_pow3[i] + f.bezier_factor_one[i] + f.bezier_factor_two[i];
            assert!((sum - 1.0).abs() < 1e-12);
            assert!((f.bezier_factor_one[i] - 3.0 * t * (1.0 - t) * (1.0 - t)).abs() < 1e-15);
        }
        assert_eq!(f.one_minus_t_pow3[0], 1.0);
        assert_eq!(f.t_pow3[500], 0.125);
    }

    #[test]
    fn curve_points() {
        let c = curve();
        assert_eq!(c.calculate_curve_point_at_index(0.0), PointF2D::new(0.0, 0.0));
        let mid = c.calculate_curve_point_at_index(0.5);
        assert!((mid.x - 2.0).abs() < 1e-12 && (mid.y - -1.5).abs() < 1e-12);
        // index 1000 is outside the table: the origin, not the end point
        assert_eq!(c.calculate_curve_point_at_index(1.0), PointF2D::default());
        assert_eq!(c.calculate_curve_point_at_index(-0.01), PointF2D::default());
        // Math.round: 0.0005 * 1000 = 0.5 rounds up to index 1
        let p = c.calculate_curve_point_at_index(0.0005);
        assert!(p.x > 0.0);
        assert!(c.calculate_curve_point_at_index(f64::NAN).x.is_nan());
    }
}
