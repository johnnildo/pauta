//! Port of what the scan converter needs of Skia's path classes (chrome/m158): building
//! (`SkPathBuilder`: `moveTo` replaces a trailing move, segments after `close` start at the last
//! move), the device-space path with its trimmed bounds, segment mask and convexity
//! (`SkPathData`, `SkPathRaw`, `SkPathPriv::ComputeConvexity`) and the rectangle test
//! (`SkPathPriv::IsRectContour`).

use super::{Point, Rect};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verb {
    Move,
    Line,
    Quad,
    Conic,
    Cubic,
    Close,
}

impl Verb {
    /// `SkPathPriv::PtsInVerb`.
    fn points(self) -> usize {
        match self {
            Verb::Move | Verb::Line => 1,
            Verb::Quad | Verb::Conic => 2,
            Verb::Cubic => 3,
            Verb::Close => 0,
        }
    }
}

pub const LINE_SEGMENT_MASK: u8 = 1;
pub const QUAD_SEGMENT_MASK: u8 = 2;
pub const CONIC_SEGMENT_MASK: u8 = 4;
pub const CUBIC_SEGMENT_MASK: u8 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FillType {
    Winding,
    EvenOdd,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Convexity {
    Unknown,
    Concave,
    ConvexCw,
    ConvexCcw,
    ConvexDegenerate,
}

impl Convexity {
    pub fn is_convex(self) -> bool {
        matches!(self, Convexity::ConvexCw | Convexity::ConvexCcw | Convexity::ConvexDegenerate)
    }
}

/// `SkPathBuilder` (the verbs the canvas uses).
#[derive(Clone, Debug, Default)]
pub struct PathBuilder {
    pub points: Vec<Point>,
    pub verbs: Vec<Verb>,
    pub conic_weights: Vec<f32>,
    last_move_index: usize,
    /// A convexity known by construction (ovals).
    pub convexity: Option<Convexity>,
}

impl PathBuilder {
    pub fn new() -> PathBuilder {
        PathBuilder::default()
    }

    pub fn is_empty(&self) -> bool {
        self.verbs.is_empty()
    }

    pub fn current_point(&self) -> Option<Point> {
        self.points.last().copied()
    }

    pub fn move_to(&mut self, p: Point) {
        if self.verbs.last() == Some(&Verb::Move) {
            *self.points.last_mut().unwrap() = p;
        } else {
            self.last_move_index = self.points.len();
            self.points.push(p);
            self.verbs.push(Verb::Move);
            self.convexity = None;
        }
    }

    fn ensure_move(&mut self) {
        match self.verbs.last() {
            None => self.move_to(Point::new(0.0, 0.0)),
            Some(Verb::Close) => self.move_to(self.points[self.last_move_index]),
            _ => {}
        }
    }

    pub fn line_to(&mut self, p: Point) {
        self.ensure_move();
        self.points.push(p);
        self.verbs.push(Verb::Line);
    }

    pub fn quad_to(&mut self, p1: Point, p2: Point) {
        self.ensure_move();
        self.points.extend([p1, p2]);
        self.verbs.push(Verb::Quad);
    }

    pub fn conic_to(&mut self, p1: Point, p2: Point, w: f32) {
        self.ensure_move();
        if w <= 0.0 {
            self.line_to(p2);
            return;
        }
        self.points.extend([p1, p2]);
        if w == 1.0 {
            self.verbs.push(Verb::Quad);
        } else {
            self.verbs.push(Verb::Conic);
            self.conic_weights.push(w);
        }
    }

    pub fn cubic_to(&mut self, p1: Point, p2: Point, p3: Point) {
        self.ensure_move();
        self.points.extend([p1, p2, p3]);
        self.verbs.push(Verb::Cubic);
    }

    pub fn close(&mut self) {
        // a second close is ignored
        if self.verbs.last().is_some_and(|&v| v != Verb::Close) {
            self.ensure_move();
            self.verbs.push(Verb::Close);
        }
    }

    /// `addOval(oval)` (clockwise from 3 o'clock, `SkPathRawShapes::Oval`): four quarter conics.
    pub fn add_oval(&mut self, oval: Rect) {
        let was_empty = self.verbs.iter().all(|&v| v == Verb::Move);
        let midpoint = |a: f32, b: f32| (0.5 * (f64::from(a) + f64::from(b))) as f32;
        let (cx, cy) = (midpoint(oval.left, oval.right), midpoint(oval.top, oval.bottom));
        let (l, t, r, b) = (oval.left, oval.top, oval.right, oval.bottom);
        self.move_to(Point::new(r, cy));
        let w = std::f32::consts::FRAC_1_SQRT_2;
        self.conic_to(Point::new(r, b), Point::new(cx, b), w);
        self.conic_to(Point::new(l, b), Point::new(l, cy), w);
        self.conic_to(Point::new(l, t), Point::new(cx, t), w);
        self.conic_to(Point::new(r, t), Point::new(r, cy), w);
        self.close();
        if was_empty {
            self.convexity = Some(Convexity::ConvexCw);
        }
    }

    /// The device-space path for a scale+translate matrix (`SkPathData::MakeTransform`; the
    /// matrix maps each point as `x * sx + tx`, or `x + tx` when it only translates).
    pub fn transformed(&self, sx: f32, sy: f32, tx: f32, ty: f32, fill_type: FillType) -> Path {
        let translate_only = sx == 1.0 && sy == 1.0;
        let points: Vec<Point> =
            self.points
                .iter()
                .map(|p| {
                    if translate_only {
                        Point::new(p.x + tx, p.y + ty)
                    } else {
                        Point::new(p.x * sx + tx, p.y * sy + ty)
                    }
                })
                .collect();
        Path::new(points, self.verbs.clone(), self.conic_weights.clone(), fill_type, self.convexity)
    }
}

/// A device-space path (`SkPathRaw` with resolved convexity).
#[derive(Clone, Debug)]
pub struct Path {
    pub points: Vec<Point>,
    pub verbs: Vec<Verb>,
    pub conic_weights: Vec<f32>,
    pub fill_type: FillType,
    pub bounds: Rect,
    pub segment_mask: u8,
    pub convexity: Convexity,
}

impl Path {
    pub fn new(
        points: Vec<Point>,
        verbs: Vec<Verb>,
        conic_weights: Vec<f32>,
        fill_type: FillType,
        convexity: Option<Convexity>,
    ) -> Path {
        let segment_mask = verbs.iter().fold(0, |m, v| {
            m | match v {
                Verb::Line => LINE_SEGMENT_MASK,
                Verb::Quad => QUAD_SEGMENT_MASK,
                Verb::Conic => CONIC_SEGMENT_MASK,
                Verb::Cubic => CUBIC_SEGMENT_MASK,
                Verb::Move | Verb::Close => 0,
            }
        });
        // a trailing move counts for the bounds only when it is the only verb
        let bounded = if verbs.len() > 1 && verbs.last() == Some(&Verb::Move) {
            &points[..points.len() - 1]
        } else {
            &points[..]
        };
        let bounds = bounds_of(bounded);
        let convexity = convexity.unwrap_or_else(|| compute_convexity(&points, &verbs));
        Path { points, verbs, conic_weights, fill_type, bounds, segment_mask, convexity }
    }

    /// `SkPathRaw::isRect()`.
    pub fn is_rect(&self) -> Option<Rect> {
        is_rect_contour(&self.points, &self.verbs, self.segment_mask)
    }
}

fn bounds_of(points: &[Point]) -> Rect {
    let Some(first) = points.first() else { return Rect::default() };
    let mut r = Rect { left: first.x, top: first.y, right: first.x, bottom: first.y };
    for p in &points[1..] {
        r.left = r.left.min(p.x);
        r.top = r.top.min(p.y);
        r.right = r.right.max(p.x);
        r.bottom = r.bottom.max(p.y);
    }
    r
}

/// `SkPathIter`: each verb with its points (the previous point first for segments).
fn for_each_segment(points: &[Point], verbs: &[Verb], mut f: impl FnMut(Verb, &[Point]) -> bool) {
    let mut pi = 0;
    for &v in verbs {
        match v {
            Verb::Move => {
                if !f(v, &points[pi..pi + 1]) {
                    return;
                }
                pi += 1;
            }
            Verb::Close => {
                if !f(v, &[]) {
                    return;
                }
            }
            _ => {
                let n = v.points();
                if !f(v, &points[pi - 1..pi + n]) {
                    return;
                }
                pi += n;
            }
        }
    }
}

fn cross(a: Point, b: Point) -> f32 {
    a.x * b.y - a.y * b.x
}

fn sub(a: Point, b: Point) -> Point {
    Point::new(a.x - b.x, a.y - b.y)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DirChange {
    Unknown,
    Left,
    Right,
    Straight,
    Backwards,
    Invalid,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FirstDirection {
    Cw,
    Ccw,
    Unknown,
}

/// `Convexicator` (one contour).
struct Convexicator {
    first_pt: Point,
    first_vec: Point,
    last_pt: Point,
    last_vec: Point,
    expected_dir: DirChange,
    first_direction: FirstDirection,
    reversals: i32,
    is_finite: bool,
}

impl Convexicator {
    fn new() -> Convexicator {
        Convexicator {
            first_pt: Point::default(),
            first_vec: Point::default(),
            last_pt: Point::default(),
            last_vec: Point::default(),
            expected_dir: DirChange::Invalid,
            first_direction: FirstDirection::Unknown,
            reversals: 0,
            is_finite: true,
        }
    }

    fn set_move_pt(&mut self, pt: Point) {
        self.first_pt = pt;
        self.last_pt = pt;
        self.expected_dir = DirChange::Invalid;
    }

    fn add_pt(&mut self, pt: Point) -> bool {
        if self.last_pt == pt {
            return true;
        }
        // the first non-zero vector after set_move_pt (the path may double back at the start)
        if self.first_pt == self.last_pt
            && self.expected_dir == DirChange::Invalid
            && self.last_vec.x == 0.0
            && self.last_vec.y == 0.0
        {
            self.last_vec = sub(pt, self.last_pt);
            self.first_vec = self.last_vec;
        } else if !self.add_vec(sub(pt, self.last_pt)) {
            return false;
        }
        self.last_pt = pt;
        true
    }

    fn is_concave_by_sign(points: &[Point]) -> bool {
        if points.len() <= 3 {
            // point, line, or triangle are always convex
            return false;
        }
        let sign = |x: f32| i32::from(x < 0.0);
        let mut idx = 0;
        let mut curr_pt = points[idx];
        idx += 1;
        let first_pt = curr_pt;
        let (mut dxes, mut dyes) = (0, 0);
        let (mut last_sx, mut last_sy) = (2, 2);
        for outer_loop in 0..2 {
            loop {
                let next = if outer_loop == 0 {
                    if idx == points.len() {
                        break;
                    }
                    points[idx]
                } else {
                    first_pt
                };
                let vec = sub(next, curr_pt);
                if !(vec.x == 0.0 && vec.y == 0.0) {
                    if !(vec.x.is_finite() && vec.y.is_finite()) {
                        return true;
                    }
                    let (sx, sy) = (sign(vec.x), sign(vec.y));
                    dxes += i32::from(sx != last_sx);
                    dyes += i32::from(sy != last_sy);
                    if dxes > 3 || dyes > 3 {
                        return true;
                    }
                    last_sx = sx;
                    last_sy = sy;
                }
                curr_pt = next;
                idx += 1;
                if outer_loop == 1 {
                    break;
                }
            }
        }
        false
    }

    fn close(&mut self) -> bool {
        // an explicit close already added a line to first_pt; either way the direction change
        // along the first vector is checked
        self.add_pt(self.first_pt) && self.add_vec(self.first_vec)
    }

    fn direction_change(&self, cur_vec: Point) -> DirChange {
        let c = cross(self.last_vec, cur_vec);
        if !c.is_finite() {
            return DirChange::Unknown;
        }
        if c == 0.0 {
            let dot = self.last_vec.x * cur_vec.x + self.last_vec.y * cur_vec.y;
            return if dot < 0.0 { DirChange::Backwards } else { DirChange::Straight };
        }
        if c > 0.0 { DirChange::Right } else { DirChange::Left }
    }

    fn add_vec(&mut self, cur_vec: Point) -> bool {
        let dir = self.direction_change(cur_vec);
        match dir {
            DirChange::Left | DirChange::Right => {
                if self.expected_dir == DirChange::Invalid {
                    self.expected_dir = dir;
                    self.first_direction =
                        if dir == DirChange::Right { FirstDirection::Cw } else { FirstDirection::Ccw };
                } else if dir != self.expected_dir {
                    self.first_direction = FirstDirection::Unknown;
                    return false;
                }
                self.last_vec = cur_vec;
            }
            DirChange::Straight => {}
            DirChange::Backwards => {
                // the path may reverse direction twice
                self.last_vec = cur_vec;
                self.reversals += 1;
                return self.reversals < 3;
            }
            DirChange::Unknown => {
                self.is_finite = false;
                return false;
            }
            DirChange::Invalid => unreachable!("use of invalid direction change flag"),
        }
        true
    }
}

/// `SkPathPriv::ComputeConvexity`.
pub fn compute_convexity(points: &[Point], verbs: &[Verb]) -> Convexity {
    // trailing moves don't count
    let mut nv = verbs.len();
    let mut np = points.len();
    while nv > 0 && verbs[nv - 1] == Verb::Move {
        nv -= 1;
        np -= 1;
    }
    let (points, verbs) = (&points[..np], &verbs[..nv]);
    if verbs.is_empty() {
        return Convexity::ConvexDegenerate;
    }
    // more than three changes of direction: concave
    if Convexicator::is_concave_by_sign(points) {
        return Convexity::Concave;
    }

    let mut contour_count = 0;
    let mut needs_close = false;
    let mut state = Convexicator::new();
    let mut result: Option<Convexity> = None;
    for_each_segment(points, verbs, |verb, pts| {
        // the last move before the segments start
        if contour_count == 0 {
            if verb == Verb::Move {
                state.set_move_pt(pts[0]);
            } else {
                contour_count += 1;
                needs_close = true;
            }
        }
        if contour_count == 1 {
            if verb == Verb::Close || verb == Verb::Move {
                if !state.close() {
                    result = Some(Convexity::Concave);
                    return false;
                }
                needs_close = false;
                contour_count += 1;
            } else {
                for &p in &pts[1..=verb.points()] {
                    if !state.add_pt(p) {
                        result = Some(Convexity::Concave);
                        return false;
                    }
                }
            }
        } else if verb != Verb::Move {
            // more than one contour
            result = Some(Convexity::Concave);
            return false;
        }
        true
    });
    if let Some(r) = result {
        return r;
    }
    if needs_close && !state.close() {
        return Convexity::Concave;
    }
    let first_dir = state.first_direction;
    if first_dir == FirstDirection::Unknown && state.reversals >= 3 {
        return Convexity::Concave;
    }
    match first_dir {
        FirstDirection::Cw => Convexity::ConvexCw,
        FirstDirection::Ccw => Convexity::ConvexCcw,
        FirstDirection::Unknown => Convexity::ConvexDegenerate,
    }
}

/// `rect_make_dir`: bit 0 set for horizontal, bit 1 for right or down.
fn rect_make_dir(dx: f32, dy: f32) -> i32 {
    i32::from(dx != 0.0) | (i32::from(dx > 0.0 || dy > 0.0) << 1)
}

fn trivial_rect(pts: &[Point], vbs: &[Verb]) -> Option<Option<Rect>> {
    const TRIVIAL: [Verb; 5] = [Verb::Move, Verb::Line, Verb::Line, Verb::Line, Verb::Close];
    if pts.len() != 4 || vbs != TRIVIAL {
        return None;
    }
    let v0 = sub(pts[1], pts[0]);
    let v1 = sub(pts[2], pts[1]);
    let v2 = sub(pts[3], pts[2]);
    let v3 = sub(pts[0], pts[3]);
    let axis_aligned_orthogonal = |a: Point, b: Point| ((a.x == 0.0) ^ (b.x == 0.0)) & ((a.y == 0.0) ^ (b.y == 0.0));
    if !(((v0.x == 0.0) ^ (v0.y == 0.0))
        & axis_aligned_orthogonal(v0, v1)
        & axis_aligned_orthogonal(v1, v2)
        & axis_aligned_orthogonal(v2, v3))
    {
        return None;
    }
    let (l, r) = (pts[0].x.min(pts[2].x), pts[0].x.max(pts[2].x));
    let (t, b) = (pts[0].y.min(pts[2].y), pts[0].y.max(pts[2].y));
    Some(Some(Rect { left: l, top: t, right: r, bottom: b }))
}

/// `SkPathPriv::IsRectContour(pts, verbs, mask, allowPartial = false)`: the rectangle.
pub fn is_rect_contour(pts: &[Point], vbs: &[Verb], segment_mask: u8) -> Option<Rect> {
    if segment_mask != LINE_SEGMENT_MASK || pts.len() < 4 || vbs.len() < 4 {
        return None;
    }
    if let Some(r) = trivial_rect(pts, vbs) {
        return r;
    }

    let mut corners = 0;
    let mut close_xy: Point;
    let mut line_start = Point::new(0.0, 0.0);
    let mut first_pt: Option<usize> = None;
    let mut last_pt: Option<usize> = None;
    let mut first_corner = Point::default();
    let mut third_corner = Point::default();
    let mut pi = 0;
    let mut directions = [-1i32; 5];
    let mut closed_or_moved = false;
    let mut auto_close = false;
    for &verb in vbs {
        match verb {
            Verb::Close | Verb::Line => {
                if verb == Verb::Close {
                    auto_close = true;
                } else {
                    last_pt = Some(pi);
                }
                let line_end = if verb == Verb::Close {
                    pts[first_pt?]
                } else {
                    pi += 1;
                    pts[pi - 1]
                };
                let line_delta = sub(line_end, line_start);
                if line_delta.x != 0.0 && line_delta.y != 0.0 {
                    return None; // diagonal
                }
                if !(line_delta.x.is_finite() && line_delta.y.is_finite()) {
                    return None;
                }
                if line_start == line_end {
                    continue; // single point on side OK
                }
                let next_direction = rect_make_dir(line_delta.x, line_delta.y);
                if corners == 0 {
                    directions[0] = next_direction;
                    corners = 1;
                    closed_or_moved = false;
                    line_start = line_end;
                    continue;
                }
                if closed_or_moved {
                    return None; // closed followed by a line
                }
                if auto_close && next_direction == directions[0] {
                    continue; // colinear with first
                }
                closed_or_moved = auto_close;
                if directions[corners - 1] == next_direction {
                    if corners == 3 && verb == Verb::Line {
                        third_corner = line_end;
                    }
                    line_start = line_end;
                    continue; // colinear segment
                }
                directions[corners] = next_direction;
                corners += 1;
                // opposite lines must point in opposite directions
                match corners {
                    2 => first_corner = line_start,
                    3 => {
                        if (directions[0] ^ directions[2]) != 2 {
                            return None;
                        }
                        third_corner = line_end;
                    }
                    4 => {
                        if (directions[1] ^ directions[3]) != 2 {
                            return None;
                        }
                    }
                    _ => return None, // too many direction changes
                }
                line_start = line_end;
            }
            Verb::Quad | Verb::Conic | Verb::Cubic => return None,
            Verb::Move => {
                if corners == 0 {
                    first_pt = Some(pi);
                } else {
                    close_xy = sub(pts[first_pt?], pts[last_pt?]);
                    if close_xy.x != 0.0 && close_xy.y != 0.0 {
                        return None; // diagonal
                    }
                }
                line_start = pts[pi];
                pi += 1;
                closed_or_moved = true;
            }
        }
    }
    // 4 corners and the first point equals the last
    if !(3..=4).contains(&corners) {
        return None;
    }
    close_xy = sub(pts[first_pt?], pts[last_pt?]);
    if close_xy.x != 0.0 && close_xy.y != 0.0 {
        return None;
    }
    let (a, b) = (first_corner, third_corner);
    Some(Rect { left: a.x.min(b.x), top: a.y.min(b.y), right: a.x.max(b.x), bottom: a.y.max(b.y) })
}
