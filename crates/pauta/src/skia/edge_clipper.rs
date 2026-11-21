//! Port of Skia's `src/core/SkEdgeClipper.cpp` and `SkLineClipper.cpp` (chrome/m158): a path's
//! segments clipped to the canvas for the edge builder. Parts left or right of the clip become
//! vertical lines on it (right ones are dropped when the path may be culled to the right).

use super::cubics::chop_mono_cubic_at;
use super::geometry::{
    chop_cubic_at, chop_cubic_at_x_extrema, chop_cubic_at_y_extrema, chop_quad_at, chop_quad_at_x_extrema,
    chop_quad_at_y_extrema, find_unit_quad_roots,
};
use super::{Point, Rect};

#[derive(Clone, Copy, Debug)]
pub enum Clipped {
    Line([Point; 2]),
    Quad([Point; 3]),
    Cubic([Point; 4]),
}

fn nearly_zero(x: f32) -> bool {
    x.abs() <= 1.0 / 4096.0
}

fn midpoint(a: f32, b: f32) -> f32 {
    (0.5 * (f64::from(a) + f64::from(b))) as f32
}

fn pin_unsorted(value: f64, mut limit0: f64, mut limit1: f64) -> f64 {
    if limit1 < limit0 {
        std::mem::swap(&mut limit0, &mut limit1);
    }
    if value < limit0 {
        limit0
    } else if value > limit1 {
        limit1
    } else {
        value
    }
}

/// The x where the line crosses y = `y`.
fn sect_with_horizontal(src: &[Point; 2], y: f32) -> f32 {
    let dy = src[1].y - src[0].y;
    if nearly_zero(dy) {
        return midpoint(src[0].x, src[1].x);
    }
    // doubles, so the result does not exceed the original limits
    let (x0, y0, x1, y1) = (f64::from(src[0].x), f64::from(src[0].y), f64::from(src[1].x), f64::from(src[1].y));
    let result = x0 + (f64::from(y) - y0) * (x1 - x0) / (y1 - y0);
    pin_unsorted(result, x0, x1) as f32
}

/// The y where the line crosses x = `x`.
fn sect_with_vertical(src: &[Point; 2], x: f32) -> f32 {
    let dx = src[1].x - src[0].x;
    if nearly_zero(dx) {
        return midpoint(src[0].y, src[1].y);
    }
    let (x0, y0, x1, y1) = (f64::from(src[0].x), f64::from(src[0].y), f64::from(src[1].x), f64::from(src[1].y));
    (y0 + (f64::from(x) - x0) * (y1 - y0) / (x1 - x0)) as f32
}

fn sect_clamp_with_vertical(src: &[Point; 2], x: f32) -> f32 {
    let y = sect_with_vertical(src, x);
    // may land slightly outside src's y range (skbug.com/40038736)
    pin_unsorted(f64::from(y), f64::from(src[0].y), f64::from(src[1].y)) as f32
}

/// `SkLineClipper::ClipLine`: 0 to 3 lines, as their points (`lines[i]..lines[i + 1]`).
pub fn clip_line(pts: &[Point; 2], clip: &Rect, can_cull_to_the_right: bool) -> Vec<Point> {
    let (index0, index1) = if pts[0].y < pts[1].y { (0, 1) } else { (1, 0) };

    // wholly above or below
    if pts[index1].y <= clip.top || pts[index0].y >= clip.bottom {
        return Vec::new();
    }

    // chop in y to one segment
    let mut tmp = *pts;
    if pts[index0].y < clip.top {
        tmp[index0] = Point::new(sect_with_horizontal(pts, clip.top), clip.top);
    }
    if tmp[index1].y > clip.bottom {
        tmp[index1] = Point::new(sect_with_horizontal(pts, clip.bottom), clip.bottom);
    }

    // chop into 1..3 segments wholly within the clip in x
    let (index0, index1, mut reverse) = if pts[0].x < pts[1].x { (0, 1, false) } else { (1, 0, true) };
    let result: Vec<Point>;
    if tmp[index1].x <= clip.left {
        // wholly to the left
        tmp[0].x = clip.left;
        tmp[1].x = clip.left;
        result = tmp.to_vec();
        reverse = false;
    } else if tmp[index0].x >= clip.right {
        // wholly to the right
        if can_cull_to_the_right {
            return Vec::new();
        }
        tmp[0].x = clip.right;
        tmp[1].x = clip.right;
        result = tmp.to_vec();
        reverse = false;
    } else {
        let mut r = Vec::with_capacity(4);
        if tmp[index0].x < clip.left {
            r.push(Point::new(clip.left, tmp[index0].y));
            r.push(Point::new(clip.left, sect_clamp_with_vertical(&tmp, clip.left)));
        } else {
            r.push(tmp[index0]);
        }
        if tmp[index1].x > clip.right {
            r.push(Point::new(clip.right, sect_clamp_with_vertical(&tmp, clip.right)));
            r.push(Point::new(clip.right, tmp[index1].y));
        } else {
            r.push(tmp[index1]);
        }
        result = r;
    }
    if reverse {
        // keep the winding order
        result.into_iter().rev().collect()
    } else {
        result
    }
}

/// `SkEdgeClipper`: the clipped segments of one path segment.
pub struct EdgeClipper {
    pub out: Vec<Clipped>,
    can_cull_to_the_right: bool,
}

/// Copies `src` (monotonic in y) increasing in y; true if reversed.
fn sort_increasing_y<const N: usize>(src: &[Point]) -> ([Point; N], bool) {
    let mut dst = [Point::default(); N];
    if src[0].y > src[N - 1].y {
        for i in 0..N {
            dst[i] = src[N - i - 1];
        }
        (dst, true)
    } else {
        dst.copy_from_slice(&src[..N]);
        (dst, false)
    }
}

fn chop_mono_quad_at(c0: f32, c1: f32, c2: f32, target: f32) -> Option<f32> {
    let a = c0 - c1 - c1 + c2;
    let b = 2.0 * (c1 - c0);
    let c = c0 - target;
    find_unit_quad_roots(a, b, c).first().copied()
}

/// Clips `pts` in y to the clip, in place.
fn chop_quad_in_y(pts: &mut [Point; 3], clip: &Rect) {
    if pts[0].y < clip.top {
        if let Some(t) = chop_mono_quad_at(pts[0].y, pts[1].y, pts[2].y, clip.top) {
            // the second quad
            let mut tmp = chop_quad_at(pts, t);
            // clean up imprecise numerics in the chop
            tmp[2].y = clip.top;
            tmp[3].y = tmp[3].y.max(clip.top);
            pts[0] = tmp[2];
            pts[1] = tmp[3];
        } else {
            // inexact numerics: clamp to the top
            for p in pts.iter_mut() {
                if p.y < clip.top {
                    p.y = clip.top;
                }
            }
        }
    }
    if pts[2].y > clip.bottom {
        if let Some(t) = chop_mono_quad_at(pts[0].y, pts[1].y, pts[2].y, clip.bottom) {
            let mut tmp = chop_quad_at(pts, t);
            tmp[1].y = tmp[1].y.min(clip.bottom);
            tmp[2].y = clip.bottom;
            pts[1] = tmp[1];
            pts[2] = tmp[2];
        } else {
            for p in pts.iter_mut() {
                if p.y > clip.bottom {
                    p.y = clip.bottom;
                }
            }
        }
    }
}

/// `mono_cubic_closestT`: t where the monotonic cubic coordinate `src` is closest to `x`.
fn mono_cubic_closest_t(src: [f32; 4], x: f32) -> f32 {
    let mut t = 0.5f32;
    let mut last_t;
    let mut best_t = 0.0;
    let mut step = 0.25f32;
    let d = src[0];
    let a = src[3] + 3.0 * (src[1] - src[2]) - d;
    let b = 3.0 * (src[2] - src[1] - src[1] + d);
    let c = 3.0 * (src[1] - d);
    let x = x - d;
    let mut closest = f32::MAX;
    loop {
        let loc = ((a * t + b) * t + c) * t;
        let dist = (loc - x).abs();
        if closest > dist {
            closest = dist;
            best_t = t;
        }
        last_t = t;
        t += if loc < x { step } else { -step };
        step *= 0.5;
        if !(closest > 0.25 && last_t != t) {
            break;
        }
    }
    best_t
}

fn chop_mono_cubic_at_axis(src: &[Point; 4], value: f32, y_direction: bool) -> [Point; 7] {
    if let Some(dst) = chop_mono_cubic_at(src, value, y_direction) {
        return dst;
    }
    let coords = src.map(|p| if y_direction { p.y } else { p.x });
    let mut dst = [Point::default(); 7];
    chop_cubic_at(src, &mut dst, mono_cubic_closest_t(coords, value));
    dst
}

fn chop_cubic_in_y(pts: &mut [Point; 4], clip: &Rect) {
    if pts[0].y < clip.top {
        let mut tmp = chop_mono_cubic_at_axis(pts, clip.top, true);
        // a poor chop may leave the lower cubic partly above: chop its first three points again
        if tmp[3].y < clip.top && tmp[4].y < clip.top && tmp[5].y < clip.top {
            let tmp2 = [tmp[3], tmp[4], tmp[5], tmp[6]];
            tmp = chop_mono_cubic_at_axis(&tmp2, clip.top, true);
        }
        tmp[3].y = clip.top;
        tmp[4].y = tmp[4].y.max(clip.top);
        pts[0] = tmp[3];
        pts[1] = tmp[4];
        pts[2] = tmp[5];
    }
    if pts[3].y > clip.bottom {
        let mut tmp = chop_mono_cubic_at_axis(pts, clip.bottom, true);
        tmp[3].y = clip.bottom;
        tmp[2].y = tmp[2].y.min(clip.bottom);
        pts[1] = tmp[1];
        pts[2] = tmp[2];
        pts[3] = tmp[3];
    }
}

fn too_big_for_reliable_float_math(pts: &[Point]) -> bool {
    let limit = (1 << 22) as f32;
    pts.iter().any(|p| p.x < -limit || p.y < -limit || p.x > limit || p.y > limit)
}

impl EdgeClipper {
    pub fn new(can_cull_to_the_right: bool) -> EdgeClipper {
        EdgeClipper { out: Vec::new(), can_cull_to_the_right }
    }

    fn append_vline(&mut self, x: f32, mut y0: f32, mut y1: f32, reverse: bool) {
        if reverse {
            std::mem::swap(&mut y0, &mut y1);
        }
        self.out.push(Clipped::Line([Point::new(x, y0), Point::new(x, y1)]));
    }

    fn append_quad(&mut self, pts: &[Point], reverse: bool) {
        let q = if reverse { [pts[2], pts[1], pts[0]] } else { [pts[0], pts[1], pts[2]] };
        self.out.push(Clipped::Quad(q));
    }

    fn append_cubic(&mut self, pts: &[Point], reverse: bool) {
        let c = if reverse { [pts[3], pts[2], pts[1], pts[0]] } else { [pts[0], pts[1], pts[2], pts[3]] };
        self.out.push(Clipped::Cubic(c));
    }

    pub fn clip_line(&mut self, p0: Point, p1: Point, clip: &Rect) {
        self.out.clear();
        let lines = clip_line(&[p0, p1], clip, self.can_cull_to_the_right);
        for w in lines.windows(2) {
            self.out.push(Clipped::Line([w[0], w[1]]));
        }
    }

    /// `src` must be monotonic in x and y.
    fn clip_mono_quad(&mut self, src: &[Point], clip: &Rect) {
        let (mut pts, mut reverse) = sort_increasing_y::<3>(src);
        // wholly above or below
        if pts[2].y <= clip.top || pts[0].y >= clip.bottom {
            return;
        }
        chop_quad_in_y(&mut pts, clip);
        if pts[0].x > pts[2].x {
            pts.swap(0, 2);
            reverse = !reverse;
        }
        if pts[2].x <= clip.left {
            // wholly to the left
            self.append_vline(clip.left, pts[0].y, pts[2].y, reverse);
            return;
        }
        if pts[0].x >= clip.right {
            // wholly to the right
            if !self.can_cull_to_the_right {
                self.append_vline(clip.right, pts[0].y, pts[2].y, reverse);
            }
            return;
        }
        if pts[0].x < clip.left {
            if let Some(t) = chop_mono_quad_at(pts[0].x, pts[1].x, pts[2].x, clip.left) {
                let mut tmp = chop_quad_at(&pts, t);
                self.append_vline(clip.left, tmp[0].y, tmp[2].y, reverse);
                tmp[2].x = clip.left;
                tmp[3].x = tmp[3].x.max(clip.left);
                pts[0] = tmp[2];
                pts[1] = tmp[3];
            } else {
                // inexact numerics: clamp to the left
                self.append_vline(clip.left, pts[0].y, pts[2].y, reverse);
                return;
            }
        }
        if pts[2].x > clip.right {
            if let Some(t) = chop_mono_quad_at(pts[0].x, pts[1].x, pts[2].x, clip.right) {
                let mut tmp = chop_quad_at(&pts, t);
                tmp[1].x = tmp[1].x.min(clip.right);
                tmp[2].x = clip.right;
                self.append_quad(&tmp[..3], reverse);
                self.append_vline(clip.right, tmp[2].y, tmp[4].y, reverse);
            } else {
                pts[1].x = pts[1].x.min(clip.right);
                pts[2].x = pts[2].x.min(clip.right);
                self.append_quad(&pts, reverse);
            }
        } else {
            self.append_quad(&pts, reverse);
        }
    }

    pub fn clip_quad(&mut self, src: &[Point; 3], clip: &Rect) {
        self.out.clear();
        let top = src.iter().fold(f32::INFINITY, |m, p| m.min(p.y));
        let bottom = src.iter().fold(f32::NEG_INFINITY, |m, p| m.max(p.y));
        if top >= clip.bottom || bottom <= clip.top {
            return;
        }
        let (count_y, mono_y) = chop_quad_at_y_extrema(src);
        for y in 0..=count_y {
            let q = [mono_y[y * 2], mono_y[y * 2 + 1], mono_y[y * 2 + 2]];
            let (count_x, mono_x) = chop_quad_at_x_extrema(&q);
            for x in 0..=count_x {
                self.clip_mono_quad(&mono_x[x * 2..x * 2 + 3], clip);
            }
        }
    }

    /// `src` must be monotonic in x and y.
    fn clip_mono_cubic(&mut self, src: &[Point], clip: &Rect) {
        let (mut pts, mut reverse) = sort_increasing_y::<4>(src);
        if pts[3].y <= clip.top || pts[0].y >= clip.bottom {
            return;
        }
        chop_cubic_in_y(&mut pts, clip);
        if pts[0].x > pts[3].x {
            pts.swap(0, 3);
            pts.swap(1, 2);
            reverse = !reverse;
        }
        if pts[3].x <= clip.left {
            self.append_vline(clip.left, pts[0].y, pts[3].y, reverse);
            return;
        }
        if pts[0].x >= clip.right {
            if !self.can_cull_to_the_right {
                self.append_vline(clip.right, pts[0].y, pts[3].y, reverse);
            }
            return;
        }
        if pts[0].x < clip.left {
            let mut tmp = chop_mono_cubic_at_axis(&pts, clip.left, false);
            self.append_vline(clip.left, tmp[0].y, tmp[3].y, reverse);
            tmp[3].x = clip.left;
            tmp[4].x = tmp[4].x.max(clip.left);
            pts[0] = tmp[3];
            pts[1] = tmp[4];
            pts[2] = tmp[5];
        }
        if pts[3].x > clip.right {
            let mut tmp = chop_mono_cubic_at_axis(&pts, clip.right, false);
            tmp[3].x = clip.right;
            tmp[2].x = tmp[2].x.min(clip.right);
            self.append_cubic(&tmp[..4], reverse);
            self.append_vline(clip.right, tmp[3].y, tmp[6].y, reverse);
        } else {
            self.append_cubic(&pts, reverse);
        }
    }

    pub fn clip_cubic(&mut self, src: &[Point; 4], clip: &Rect) {
        self.out.clear();
        let top = src.iter().fold(f32::INFINITY, |m, p| m.min(p.y));
        let bottom = src.iter().fold(f32::NEG_INFINITY, |m, p| m.max(p.y));
        if bottom > clip.top && top < clip.bottom {
            if too_big_for_reliable_float_math(src) {
                // a line is safe to clip
                self.clip_line(src[0], src[3], clip);
                return;
            }
            let (count_y, mono_y) = chop_cubic_at_y_extrema(src);
            for y in 0..=count_y {
                let c = [mono_y[y * 3], mono_y[y * 3 + 1], mono_y[y * 3 + 2], mono_y[y * 3 + 3]];
                let (count_x, mono_x) = chop_cubic_at_x_extrema(&c);
                for x in 0..=count_x {
                    self.clip_mono_cubic(&mono_x[x * 3..x * 3 + 4], clip);
                }
            }
        }
    }
}
