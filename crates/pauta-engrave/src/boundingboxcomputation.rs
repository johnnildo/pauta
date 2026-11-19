//! Port of `src/boundingboxcomputation.js` (VexFlow 1.2.93 + OSMD VexFlowPatch).
//!
//! JS passes `undefined` for missing coordinates; `addPoint` skips those (`x != null`), which
//! is `None` here. NaN coordinates are not skipped, as in JS.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoundingBoxComputation {
    pub x1: f64,
    pub y1: f64,
    pub x2: f64,
    pub y2: f64,
}

impl Default for BoundingBoxComputation {
    /// `new BoundingBoxComputation()`: no points yet.
    fn default() -> Self {
        BoundingBoxComputation::new(None, None, None, None)
    }
}

impl BoundingBoxComputation {
    pub fn new(x1: Option<f64>, y1: Option<f64>, x2: Option<f64>, y2: Option<f64>) -> Self {
        let mut b = BoundingBoxComputation { x1: f64::NAN, y1: f64::NAN, x2: f64::NAN, y2: f64::NAN };
        b.add_point(x1, y1);
        b.add_point(x2, y2);
        b
    }

    pub fn width(&self) -> f64 {
        self.x2 - self.x1
    }

    pub fn height(&self) -> f64 {
        self.y2 - self.y1
    }

    pub fn add_point(&mut self, x: Option<f64>, y: Option<f64>) {
        if let Some(x) = x {
            if self.x1.is_nan() || self.x2.is_nan() {
                self.x1 = x;
                self.x2 = x;
            }
            if x < self.x1 {
                self.x1 = x;
            }
            if x > self.x2 {
                self.x2 = x;
            }
        }

        if let Some(y) = y {
            if self.y1.is_nan() || self.y2.is_nan() {
                self.y1 = y;
                self.y2 = y;
            }
            if y < self.y1 {
                self.y1 = y;
            }
            if y > self.y2 {
                self.y2 = y;
            }
        }
    }

    pub fn add_x(&mut self, x: f64) {
        self.add_point(Some(x), None);
    }

    pub fn add_y(&mut self, y: f64) {
        self.add_point(None, Some(y));
    }

    #[allow(clippy::too_many_arguments)]
    pub fn add_quadratic_curve(&mut self, p0x: f64, p0y: f64, p1x: f64, p1y: f64, p2x: f64, p2y: f64) {
        let cp1x = p0x + 2.0 / 3.0 * (p1x - p0x);
        let cp1y = p0y + 2.0 / 3.0 * (p1y - p0y);
        let cp2x = cp1x + 1.0 / 3.0 * (p2x - p0x);
        let cp2y = cp1y + 1.0 / 3.0 * (p2y - p0y);
        self.add_bezier_curve(p0x, p0y, cp1x, cp1y, cp2x, cp2y, p2x, p2y);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn add_bezier_curve(&mut self, p0x: f64, p0y: f64, p1x: f64, p1y: f64, p2x: f64, p2y: f64, p3x: f64, p3y: f64) {
        let p0 = [p0x, p0y];
        let p1 = [p1x, p1y];
        let p2 = [p2x, p2y];
        let p3 = [p3x, p3y];

        self.add_point(Some(p0[0]), Some(p0[1]));
        self.add_point(Some(p3[0]), Some(p3[1]));

        let f = |t: f64, i: usize| {
            (1.0 - t).powf(3.0) * p0[i]
                + 3.0 * (1.0 - t).powf(2.0) * t * p1[i]
                + 3.0 * (1.0 - t) * t.powf(2.0) * p2[i]
                + t.powf(3.0) * p3[i]
        };

        for i in 0..=1 {
            let b = 6.0 * p0[i] - 12.0 * p1[i] + 6.0 * p2[i];
            let a = -3.0 * p0[i] + 9.0 * p1[i] - 9.0 * p2[i] + 3.0 * p3[i];
            let c = 3.0 * p1[i] - 3.0 * p0[i];

            if a == 0.0 {
                if b == 0.0 {
                    continue;
                }
                let t = -c / b;
                if 0.0 < t && t < 1.0 {
                    if i == 0 {
                        self.add_x(f(t, i));
                    }
                    if i == 1 {
                        self.add_y(f(t, i));
                    }
                }
                continue;
            }

            let b2ac = b.powf(2.0) - 4.0 * c * a;
            if b2ac < 0.0 {
                continue;
            }
            let t1 = (-b + b2ac.sqrt()) / (2.0 * a);
            if 0.0 < t1 && t1 < 1.0 {
                if i == 0 {
                    self.add_x(f(t1, i));
                }
                if i == 1 {
                    self.add_y(f(t1, i));
                }
            }
            let t2 = (-b - b2ac.sqrt()) / (2.0 * a);
            if 0.0 < t2 && t2 < 1.0 {
                if i == 0 {
                    self.add_x(f(t2, i));
                }
                if i == 1 {
                    self.add_y(f(t2, i));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bezier_extrema_are_included() {
        let mut b = BoundingBoxComputation::default();
        b.add_bezier_curve(0.0, 0.0, 0.0, 10.0, 10.0, 10.0, 10.0, 0.0);
        assert_eq!((b.x1, b.x2, b.y1), (0.0, 10.0, 0.0));
        assert!((b.y2 - 7.5).abs() < 1e-12);
    }
}
