//! Port of the parts of Skia's `src/core/SkGeometry.cpp` (chrome/m158) the edge builder uses:
//! chopping quads and cubics at their y extrema.

use super::Point;

fn is_not_monotonic(a: f32, b: f32, c: f32) -> bool {
    let ab = a - b;
    let mut bc = b - c;
    if ab < 0.0 {
        bc = -bc;
    }
    ab == 0.0 || bc < 0.0
}

fn valid_unit_divide(mut numer: f32, mut denom: f32) -> Option<f32> {
    if numer < 0.0 {
        numer = -numer;
        denom = -denom;
    }
    if denom == 0.0 || numer == 0.0 || numer >= denom {
        return None;
    }
    let r = numer / denom;
    if r.is_nan() || r == 0.0 {
        return None;
    }
    Some(r)
}

/// `SkFindUnitQuadRoots`: the roots of `At^2 + Bt + C` in (0, 1), ascending.
pub fn find_unit_quad_roots(a: f32, b: f32, c: f32) -> Vec<f32> {
    if a == 0.0 {
        return valid_unit_divide(-c, b).into_iter().collect();
    }
    // doubles against overflow while computing R
    let dr = f64::from(b) * f64::from(b) - 4.0 * f64::from(a) * f64::from(c);
    if dr < 0.0 {
        return Vec::new();
    }
    let r = dr.sqrt() as f32;
    if !r.is_finite() {
        return Vec::new();
    }
    let q = if b < 0.0 { -(b - r) / 2.0 } else { -(b + r) / 2.0 };
    let mut roots: Vec<f32> = Vec::with_capacity(2);
    roots.extend(valid_unit_divide(q, a));
    roots.extend(valid_unit_divide(c, q));
    if roots.len() == 2 {
        if roots[0] > roots[1] {
            roots.swap(0, 1);
        } else if roots[0] == roots[1] {
            // skip the double root
            roots.pop();
        }
    }
    roots
}

fn interp(a: Point, b: Point, t: f32) -> Point {
    Point::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t)
}

pub fn chop_quad_at(src: &[Point; 3], t: f32) -> [Point; 5] {
    let p01 = interp(src[0], src[1], t);
    let p12 = interp(src[1], src[2], t);
    [src[0], p01, interp(p01, p12, t), p12, src[2]]
}

/// `SkChopQuadAtYExtrema`: one or two quads monotonic in y (`dst[0..3]`, `dst[2..5]`).
pub fn chop_quad_at_y_extrema(src: &[Point; 3]) -> (usize, [Point; 5]) {
    let a = src[0].y;
    let mut b = src[1].y;
    let c = src[2].y;
    if is_not_monotonic(a, b, c) {
        if let Some(t) = valid_unit_divide(a - b, a - b - b + c) {
            let mut dst = chop_quad_at(src, t);
            // flatten the double extremum
            dst[1].y = dst[2].y;
            dst[3].y = dst[2].y;
            return (1, dst);
        }
        // force monotonic though no unit divide could be computed (probably underflow)
        b = if (a - b).abs() < (b - c).abs() { a } else { c };
    }
    let mut dst = [Point::default(); 5];
    dst[0] = Point::new(src[0].x, a);
    dst[1] = Point::new(src[1].x, b);
    dst[2] = Point::new(src[2].x, c);
    (0, dst)
}

/// `SkChopQuadAtXExtrema`.
pub fn chop_quad_at_x_extrema(src: &[Point; 3]) -> (usize, [Point; 5]) {
    let a = src[0].x;
    let mut b = src[1].x;
    let c = src[2].x;
    if is_not_monotonic(a, b, c) {
        if let Some(t) = valid_unit_divide(a - b, a - b - b + c) {
            let mut dst = chop_quad_at(src, t);
            dst[1].x = dst[2].x;
            dst[3].x = dst[2].x;
            return (1, dst);
        }
        b = if (a - b).abs() < (b - c).abs() { a } else { c };
    }
    let mut dst = [Point::default(); 5];
    dst[0] = Point::new(a, src[0].y);
    dst[1] = Point::new(b, src[1].y);
    dst[2] = Point::new(c, src[2].y);
    (0, dst)
}

/// `(b - a) * t + a`.
fn unchecked_mix(a: Point, b: Point, t: f32) -> Point {
    Point::new((b.x - a.x) * t + a.x, (b.y - a.y) * t + a.y)
}

pub fn chop_cubic_at(src: &[Point], dst: &mut [Point], t: f32) {
    if t == 1.0 {
        dst[..4].copy_from_slice(&src[..4]);
        dst[4] = src[3];
        dst[5] = src[3];
        dst[6] = src[3];
        return;
    }
    let ab = unchecked_mix(src[0], src[1], t);
    let bc = unchecked_mix(src[1], src[2], t);
    let cd = unchecked_mix(src[2], src[3], t);
    let abc = unchecked_mix(ab, bc, t);
    let bcd = unchecked_mix(bc, cd, t);
    let abcd = unchecked_mix(abc, bcd, t);
    let p3 = src[3];
    dst[0] = src[0];
    dst[1] = ab;
    dst[2] = abc;
    dst[3] = abcd;
    dst[4] = bcd;
    dst[5] = cd;
    dst[6] = p3;
}

/// Both chops of `SkChopCubicAt(src, dst, t0, t1)` (Skia does them in SIMD lanes; the middle
/// points mix each chop's `abc`/`bcd` with the other t).
fn chop_cubic_at2(src: &[Point], dst: &mut [Point], t0: f32, t1: f32) {
    if t1 == 1.0 {
        chop_cubic_at(src, dst, t0);
        dst[7] = src[3];
        dst[8] = src[3];
        dst[9] = src[3];
        return;
    }
    let (p0, p1, p2, p3) = (src[0], src[1], src[2], src[3]);
    let ab0 = unchecked_mix(p0, p1, t0);
    let bc0 = unchecked_mix(p1, p2, t0);
    let cd0 = unchecked_mix(p2, p3, t0);
    let abc0 = unchecked_mix(ab0, bc0, t0);
    let bcd0 = unchecked_mix(bc0, cd0, t0);
    let abcd0 = unchecked_mix(abc0, bcd0, t0);
    let ab1 = unchecked_mix(p0, p1, t1);
    let bc1 = unchecked_mix(p1, p2, t1);
    let cd1 = unchecked_mix(p2, p3, t1);
    let abc1 = unchecked_mix(ab1, bc1, t1);
    let bcd1 = unchecked_mix(bc1, cd1, t1);
    let abcd1 = unchecked_mix(abc1, bcd1, t1);
    dst[0] = p0;
    dst[1] = ab0;
    dst[2] = abc0;
    dst[3] = abcd0;
    dst[4] = unchecked_mix(abc0, bcd0, t1);
    dst[5] = unchecked_mix(abc1, bcd1, t0);
    dst[6] = abcd1;
    dst[7] = bcd1;
    dst[8] = cd1;
    dst[9] = p3;
}

fn chop_cubic_at_many(src: &[Point; 4], dst: &mut [Point; 10], t_values: &[f32]) {
    if t_values.is_empty() {
        dst[..4].copy_from_slice(src);
        return;
    }
    let mut src_buf = [Point::default(); 4];
    src_buf.copy_from_slice(src);
    let mut offset = 0;
    let mut i = 0;
    while i + 1 < t_values.len() {
        let (mut t0, mut t1) = (t_values[i], t_values[i + 1]);
        if i != 0 {
            let last_t = t_values[i - 1];
            t0 = ((t0 - last_t) / (1.0 - last_t)).clamp(0.0, 1.0);
            t1 = ((t1 - last_t) / (1.0 - last_t)).clamp(0.0, 1.0);
        }
        chop_cubic_at2(&src_buf, &mut dst[offset..], t0, t1);
        offset += 6;
        src_buf.copy_from_slice(&dst[offset..offset + 4]);
        i += 2;
    }
    if i < t_values.len() {
        let mut t = t_values[i];
        if i != 0 {
            let last_t = t_values[i - 1];
            t = ((t - last_t) / (1.0 - last_t)).clamp(0.0, 1.0);
        }
        chop_cubic_at(&src_buf, &mut dst[offset..], t);
    }
}

/// `SkFindCubicExtrema`.
fn find_cubic_extrema(a: f32, b: f32, c: f32, d: f32) -> Vec<f32> {
    // A, B, C divided by 3
    let qa = d - a + 3.0 * (b - c);
    let qb = 2.0 * (a - b - b + c);
    let qc = b - a;
    find_unit_quad_roots(qa, qb, qc)
}

/// `SkChopCubicAtYExtrema`: 1, 2 or 3 cubics monotonic in y (`dst[0..4]`, `dst[3..7]`,
/// `dst[6..10]`); returns the number of chops.
pub fn chop_cubic_at_y_extrema(src: &[Point; 4]) -> (usize, [Point; 10]) {
    let t_values = find_cubic_extrema(src[0].y, src[1].y, src[2].y, src[3].y);
    let mut dst = [Point::default(); 10];
    chop_cubic_at_many(src, &mut dst, &t_values);
    let roots = t_values.len();
    if roots > 0 {
        // flatten the y extrema
        dst[2].y = dst[3].y;
        dst[4].y = dst[3].y;
        if roots == 2 {
            dst[5].y = dst[6].y;
            dst[7].y = dst[6].y;
        }
    }
    (roots, dst)
}

/// `SkChopCubicAtXExtrema`.
pub fn chop_cubic_at_x_extrema(src: &[Point; 4]) -> (usize, [Point; 10]) {
    let t_values = find_cubic_extrema(src[0].x, src[1].x, src[2].x, src[3].x);
    let mut dst = [Point::default(); 10];
    chop_cubic_at_many(src, &mut dst, &t_values);
    let roots = t_values.len();
    if roots > 0 {
        dst[2].x = dst[3].x;
        dst[4].x = dst[3].x;
        if roots == 2 {
            dst[5].x = dst[6].x;
            dst[7].x = dst[6].x;
        }
    }
    (roots, dst)
}

#[derive(Clone, Copy)]
struct Conic {
    pts: [Point; 3],
    w: f32,
}

fn bad_conic_w(w: f32) -> bool {
    w < 0.0 || !w.is_finite()
}

fn all_finite(pts: &[Point]) -> bool {
    pts.iter().all(|p| p.x.is_finite() && p.y.is_finite())
}

impl Conic {
    const MAX_CONIC_TO_QUAD_POW2: i32 = 5;

    fn compute_quad_pow2(&self, tol: f32) -> i32 {
        if tol < 0.0 || !tol.is_finite() || !all_finite(&self.pts) || bad_conic_w(self.w) {
            return 0;
        }
        let p = &self.pts;
        let a = self.w - 1.0;
        let k = a / (4.0 * (2.0 + a));
        let x = k * (p[0].x - 2.0 * p[1].x + p[2].x);
        let y = k * (p[0].y - 2.0 * p[1].y + p[2].y);
        let mut error = (x * x + y * y).sqrt();
        let mut pow2 = 0;
        while pow2 < Conic::MAX_CONIC_TO_QUAD_POW2 {
            if error <= tol {
                break;
            }
            error *= 0.25;
            pow2 += 1;
        }
        pow2
    }

    /// `SkConic::chop` as Chrome builds it (`SK_SUPPORT_LEGACY_CONIC_CHOP`).
    fn chop(&self) -> [Conic; 2] {
        let scale = 1.0 / (1.0 + self.w);
        let new_w = (0.5 + self.w * 0.5).sqrt();
        let [p0, p1, p2] = self.pts;
        let wp1 = Point::new(self.w * p1.x, self.w * p1.y);
        let mut m =
            Point::new((p0.x + (wp1.x + wp1.x) + p2.x) * scale * 0.5, (p0.y + (wp1.y + wp1.y) + p2.y) * scale * 0.5);
        if !(m.x.is_finite() && m.y.is_finite()) {
            let w_d = f64::from(self.w);
            let w_2 = w_d * 2.0;
            let scale_half = 1.0 / (1.0 + w_d) * 0.5;
            m.x = ((f64::from(p0.x) + w_2 * f64::from(p1.x) + f64::from(p2.x)) * scale_half) as f32;
            m.y = ((f64::from(p0.y) + w_2 * f64::from(p1.y) + f64::from(p2.y)) * scale_half) as f32;
        }
        let a1 = Point::new((p0.x + wp1.x) * scale, (p0.y + wp1.y) * scale);
        let b1 = Point::new((wp1.x + p2.x) * scale, (wp1.y + p2.y) * scale);
        [Conic { pts: [p0, a1, m], w: new_w }, Conic { pts: [m, b1, p2], w: new_w }]
    }
}

/// `(a <= b <= c) || (a >= b >= c)`.
fn between(a: f32, b: f32, c: f32) -> bool {
    (a - b) * (c - b) <= 0.0
}

fn subdivide(src: &Conic, pts: &mut Vec<Point>, level: i32) {
    if level == 0 {
        pts.push(src.pts[1]);
        pts.push(src.pts[2]);
        return;
    }
    let mut dst = src.chop();
    let start_y = src.pts[0].y;
    let end_y = src.pts[2].y;
    if between(start_y, src.pts[1].y, end_y) {
        // a monotonic input must give monotonic output, or the scan converter hangs
        let mid_y = dst[0].pts[2].y;
        if !between(start_y, mid_y, end_y) {
            let closer_y = if (mid_y - start_y).abs() < (mid_y - end_y).abs() { start_y } else { end_y };
            dst[0].pts[2].y = closer_y;
            dst[1].pts[0].y = closer_y;
        }
        if !between(start_y, dst[0].pts[1].y, dst[0].pts[2].y) {
            dst[0].pts[1].y = start_y;
        }
        if !between(dst[1].pts[0].y, dst[1].pts[1].y, end_y) {
            dst[1].pts[1].y = end_y;
        }
    }
    subdivide(&dst[0], pts, level - 1);
    subdivide(&dst[1], pts, level - 1);
}

/// `SkAutoConicToQuads::computeQuads`: the quads share end points (`pts[0..3]`, `pts[2..5]`, ...).
pub fn conic_to_quads(src: &[Point; 3], w: f32, tol: f32) -> Vec<Point> {
    if w <= 0.0 {
        let mid = Point::new((src[0].x + src[2].x) * 0.5, (src[0].y + src[2].y) * 0.5);
        return vec![src[0], mid, src[2]];
    }
    let conic = Conic { pts: *src, w };
    let mut pow2 = conic.compute_quad_pow2(tol);
    if bad_conic_w(w) {
        pow2 = 0;
    }
    let mut pts = vec![src[0]];
    let mut done = false;
    if pow2 == Conic::MAX_CONIC_TO_QUAD_POW2 {
        let dst = conic.chop();
        let equal = |a: Point, b: Point| {
            let (dx, dy) = (a.x - b.x, a.y - b.y);
            !(dx.is_finite() && dy.is_finite() && (dx != 0.0 || dy != 0.0))
        };
        // the first chop gives a pair of lines
        if equal(dst[0].pts[1], dst[0].pts[2]) && equal(dst[1].pts[0], dst[1].pts[1]) {
            pts.extend([dst[0].pts[1], dst[0].pts[1], dst[0].pts[1], dst[1].pts[2]]);
            pow2 = 1;
            done = true;
        }
    }
    if !done {
        subdivide(&conic, &mut pts, pow2);
    }
    if !all_finite(&pts) {
        // pin to the middle of the hull
        let n = pts.len();
        for p in &mut pts[1..n - 1] {
            *p = src[1];
        }
    }
    pts
}
