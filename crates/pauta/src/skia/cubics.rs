//! Port of Skia's double-precision root finding (chrome/m158): `src/core/SkCubics.cpp`,
//! `SkQuads.cpp`, `SkBezierCurves.cpp` (the parts used), `sk_double_nearly_zero` and
//! `sk_doubles_nearly_equal_ulps` (`SkFloatingPoint.cpp`), and `SkChopMonoCubicAtX/Y`
//! (`SkGeometry.cpp`), which the edge clipper uses.

use std::f64::consts::PI;

use super::Point;

fn nearly_zero(a: f64) -> bool {
    a == 0.0 || a.abs() < f64::from(f32::EPSILON)
}

/// 2^e for 1.b x 2^e, 0 for subnormals, infinity for nan and infinity.
fn magnitude(a: f64) -> f64 {
    f64::from_bits(a.to_bits() & 0x7FF0_0000_0000_0000)
}

fn nearly_equal_ulps(a: f64, b: f64) -> bool {
    const MAX_ULPS_DIFF: f64 = 16.0;
    let max_magnitude = magnitude(a).max(f64::MIN_POSITIVE).max(magnitude(b));
    let tolerance = max_magnitude * (f64::EPSILON * (MAX_ULPS_DIFF + 1.0));
    a == b || (b - a).abs() < tolerance
}

fn solve_linear(m: f64, b: f64) -> Vec<f64> {
    if nearly_zero(m) {
        return if nearly_zero(b) { vec![0.0] } else { Vec::new() };
    }
    let s = -b / m;
    if s.is_finite() { vec![s] } else { Vec::new() }
}

fn close_to_linear(a: f64, b: f64) -> bool {
    if a != 0.0 { (b / a).abs() >= 1.0e16 } else { true }
}

fn discriminant(a: f64, b: f64, c: f64) -> f64 {
    let b2 = b * b;
    let ac = a * c;
    let rough = b2 - ac;
    // at most 2 bits of rounding error: usable as is
    if 3.0 * rough.abs() >= b2 + ac {
        return rough;
    }
    let b2_rounding_error = b.mul_add(b, -b2);
    let ac_rounding_error = a.mul_add(c, -ac);
    (b2 - ac) + (b2_rounding_error - ac_rounding_error)
}

/// `SkQuads::Roots` of `A x^2 - 2 B x + C`.
fn quad_roots(a: f64, b: f64, c: f64) -> (f64, f64, f64) {
    let d = discriminant(a, b, c);
    if a == 0.0 {
        let root = if b == 0.0 { if c == 0.0 { f64::INFINITY } else { f64::NAN } } else { c / (2.0 * b) };
        return (d, root, root);
    }
    if d == 0.0 {
        return (d, b / a, b / a);
    }
    if d > 0.0 {
        let dd = d.sqrt();
        let r = if b > 0.0 { b + dd } else { b - dd };
        return (d, r / a, c / r);
    }
    (d, f64::NAN, f64::NAN)
}

/// `SkQuads::RootsReal`: the real roots of `A x^2 + B x + C`.
fn quad_roots_real(a: f64, b: f64, c: f64) -> Vec<f64> {
    if close_to_linear(a, b) {
        return solve_linear(b, c);
    }
    let (d, root0, root1) = quad_roots(a, -0.5 * b, c);
    if !d.is_finite() || d < 0.0 {
        return Vec::new();
    }
    let zero_if_tiny = |x: f64| if nearly_zero(x) { 0.0 } else { x };
    let mut roots = Vec::with_capacity(2);
    for r in [zero_if_tiny(root0), zero_if_tiny(root1)] {
        if r.is_finite() {
            roots.push(r);
        }
    }
    if roots.len() == 2 && nearly_equal_ulps(roots[0], roots[1]) {
        roots.pop();
    }
    roots
}

fn nearly_equal(x: f64, y: f64) -> bool {
    if nearly_zero(x) { nearly_zero(y) } else { nearly_equal_ulps(x, y) }
}

fn close_to_a_quadratic(a: f64, b: f64) -> bool {
    if nearly_zero(b) { nearly_zero(a) } else { (a / b).abs() < 1.0e-7 }
}

/// `SkCubics::RootsReal`.
fn cubic_roots_real(a: f64, b: f64, c: f64, d: f64) -> Vec<f64> {
    if close_to_a_quadratic(a, b) {
        return quad_roots_real(b, c, d);
    }
    if nearly_zero(d) {
        // 0 is a root
        let mut s = quad_roots_real(a, b, c);
        if s.iter().any(|&r| nearly_zero(r)) {
            return s;
        }
        s.push(0.0);
        return s;
    }
    if nearly_zero(a + b + c + d) {
        // 1 is a root
        let mut s = quad_roots_real(a, a + b, -d);
        if s.iter().any(|&r| nearly_equal_ulps(r, 1.0)) {
            return s;
        }
        s.push(1.0);
        return s;
    }
    let inv_a = 1.0 / a;
    let (a, b, c) = (b * inv_a, c * inv_a, d * inv_a);
    let a2 = a * a;
    let q = (a2 - b * 3.0) / 9.0;
    let r = (2.0 * a2 * a - 9.0 * a * b + 27.0 * c) / 54.0;
    let r2 = r * r;
    let q3 = q * q * q;
    let r2_minus_q3 = r2 - q3;
    if !r2_minus_q3.is_finite() {
        return Vec::new();
    }
    let adiv3 = a / 3.0;
    let mut roots = Vec::with_capacity(3);
    if r2_minus_q3 < 0.0 {
        // three real roots
        let theta = (r / q3.sqrt()).clamp(-1.0, 1.0).acos();
        let neg2_root_q = -2.0 * q.sqrt();
        roots.push(neg2_root_q * (theta / 3.0).cos() - adiv3);
        let x = neg2_root_q * ((theta + 2.0 * PI) / 3.0).cos() - adiv3;
        if !nearly_equal(roots[0], x) {
            roots.push(x);
        }
        let x = neg2_root_q * ((theta - 2.0 * PI) / 3.0).cos() - adiv3;
        if !nearly_equal(roots[0], x) && (roots.len() == 1 || !nearly_equal(roots[1], x)) {
            roots.push(x);
        }
    } else {
        // one real root
        let sqrt_r2_minus_q3 = r2_minus_q3.sqrt();
        let mut aa = (r.abs() + sqrt_r2_minus_q3).cbrt();
        if r > 0.0 {
            aa = -aa;
        }
        if !nearly_zero(aa) {
            aa += q / aa;
        }
        roots.push(aa - adiv3);
        if !nearly_zero(r2) && nearly_equal_ulps(r2, q3) {
            let x = -aa / 2.0 - adiv3;
            if !nearly_equal(roots[0], x) {
                roots.push(x);
            }
        }
    }
    roots
}

/// `SkCubics::RootsValidT`: the roots in [0, 1], snapping near 0 and 1.
fn cubic_roots_valid_t(a: f64, b: f64, c: f64, d: f64) -> Vec<f64> {
    let mut solution: Vec<f64> = Vec::with_capacity(3);
    for t in cubic_roots_real(a, b, c, d) {
        if t <= 1.00005 && (t >= 1.0 || nearly_equal_ulps(t, 1.0)) {
            if (solution.is_empty() || !nearly_equal_ulps(solution[0], 1.0))
                && (solution.len() < 2 || !nearly_equal_ulps(solution[1], 1.0))
            {
                solution.push(1.0);
            }
        } else if t >= -0.00005 && (t <= 0.0 || nearly_zero(t)) {
            if (solution.is_empty() || !nearly_zero(solution[0])) && (solution.len() < 2 || !nearly_zero(solution[1])) {
                solution.push(0.0);
            }
        } else if t > 0.0 && t < 1.0 {
            solution.push(t);
        }
    }
    solution
}

/// `SkCubics::EvalAt`.
fn cubic_eval_at(a: f64, b: f64, c: f64, d: f64, t: f64) -> f64 {
    t.mul_add(t.mul_add(t.mul_add(a, b), c), d)
}

fn approximately_zero(x: f64) -> bool {
    x.abs() < 0.00000001
}

fn find_extrema_valid_t(a: f64, b: f64, c: f64) -> Vec<f64> {
    quad_roots_real(3.0 * a, 2.0 * b, c).into_iter().filter(|&t| (0.0..=1.0).contains(&t)).collect()
}

fn binary_search(a: f64, b: f64, c: f64, d: f64, mut start: f64, mut stop: f64) -> f64 {
    let left = cubic_eval_at(a, b, c, d, start);
    if approximately_zero(left) {
        return start;
    }
    let right = cubic_eval_at(a, b, c, d, stop);
    if !(left.is_finite() && right.is_finite()) {
        return -1.0;
    }
    if (left > 0.0 && right > 0.0) || (left < 0.0 && right < 0.0) {
        return -1.0;
    }
    for _ in 0..1000 {
        let step = (start + stop) / 2.0;
        let curr = cubic_eval_at(a, b, c, d, step);
        if approximately_zero(curr) {
            return step;
        }
        if (curr < 0.0 && left < 0.0) || (curr > 0.0 && left > 0.0) {
            start = step;
        } else {
            stop = step;
        }
    }
    -1.0
}

/// `SkCubics::BinarySearchRootsValidT`.
fn binary_search_roots_valid_t(a: f64, b: f64, c: f64, d: f64) -> Vec<f64> {
    if ![a, b, c, d].iter().all(|v| v.is_finite()) {
        return Vec::new();
    }
    let mut regions = [0.0, 0.0, 0.0, 1.0];
    let min_max = find_extrema_valid_t(a, b, c);
    let mut start_index = 2 - min_max.len();
    if min_max.len() == 1 {
        regions[start_index + 1] = min_max[0];
    }
    if min_max.len() == 2 {
        regions[start_index + 1] = min_max[0].min(min_max[1]);
        regions[start_index + 2] = min_max[0].max(min_max[1]);
    }
    let mut solution: Vec<f64> = Vec::with_capacity(3);
    while start_index < 3 {
        let root = binary_search(a, b, c, d, regions[start_index], regions[start_index + 1]);
        if root >= 0.0
            && (solution.is_empty() || !approximately_zero(solution[0] - root))
            && (solution.len() < 2 || !approximately_zero(solution[1] - root))
        {
            solution.push(root);
        }
        start_index += 1;
    }
    solution
}

/// `SkBezierCubic::ConvertToPolynomial` of one coordinate.
fn convert_to_polynomial(p: [f64; 4]) -> [f64; 4] {
    [-p[0] + 3.0 * p[1] - 3.0 * p[2] + p[3], 3.0 * p[0] - 6.0 * p[1] + 3.0 * p[2], -3.0 * p[0] + 3.0 * p[1], p[0]]
}

fn first_axis_intersection(p: [f64; 4], axis_intercept: f64) -> Option<f64> {
    let [a, b, c, mut d] = convert_to_polynomial(p);
    d -= axis_intercept;
    let close_enough_to_zero = |x: f64| x.abs() < 0.00001;
    let roots = cubic_roots_valid_t(a, b, c, d);
    if roots.is_empty() {
        return None;
    }
    if let Some(&r) = roots.iter().find(|&&r| close_enough_to_zero(cubic_eval_at(a, b, c, d, r))) {
        return Some(r);
    }
    // the normal solver was not accurate enough
    binary_search_roots_valid_t(a, b, c, d).into_iter().find(|&r| close_enough_to_zero(cubic_eval_at(a, b, c, d, r)))
}

fn interpolate(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

/// `SkBezierCubic::Subdivide` (De Casteljau) to seven points.
fn subdivide(curve: [[f64; 2]; 4], t: f64) -> [Point; 7] {
    let mut out = [[0.0f64; 2]; 7];
    for k in 0..2 {
        let p = |n: usize| curve[n][k];
        let p01 = interpolate(p(0), p(1), t);
        let p12 = interpolate(p(1), p(2), t);
        let p23 = interpolate(p(2), p(3), t);
        let a2 = interpolate(p01, p12, t);
        let b1 = interpolate(p12, p23, t);
        out[0][k] = p(0);
        out[1][k] = p01;
        out[2][k] = a2;
        out[3][k] = interpolate(a2, b1, t);
        out[4][k] = b1;
        out[5][k] = p23;
        out[6][k] = p(3);
    }
    out.map(|[x, y]| Point::new(x as f32, y as f32))
}

/// `SkChopMonoCubicAtY` (`y_direction`) / `SkChopMonoCubicAtX`.
pub fn chop_mono_cubic_at(src: &[Point], value: f32, y_direction: bool) -> Option<[Point; 7]> {
    let curve = [0, 1, 2, 3].map(|i| [f64::from(src[i].x), f64::from(src[i].y)]);
    let p = curve.map(|c| if y_direction { c[1] } else { c[0] });
    let t = first_axis_intersection(p, f64::from(value))?;
    Some(subdivide(curve, t))
}
