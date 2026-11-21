//! Port of Skia's `src/core/SkEdgeBuilder.cpp` (chrome/m158), the analytic edge builder, with
//! `SkPathEdgeIter` (`SkPathPriv.h`): every contour is closed by a line back to its move. A path
//! that is not inside the clip has its segments clipped first.

use super::analytic_edge::{AnalyticEdge, EdgeType};
use super::edge_clipper::{Clipped, EdgeClipper, clip_line};
use super::geometry::{chop_cubic_at_y_extrema, chop_quad_at_y_extrema, conic_to_quads};
use super::path::{LINE_SEGMENT_MASK, Path, Verb};
use super::{IRect, Point, Rect};

enum Combine {
    No,
    Partial,
    Total,
}

#[derive(Clone, Copy)]
enum Edge {
    Line([Point; 2]),
    Quad([Point; 3]),
    Conic([Point; 3], f32),
    Cubic([Point; 4]),
}

/// `SkPathEdgeIter`.
fn path_edges(path: &Path) -> Vec<Edge> {
    let pts = &path.points;
    let mut out = Vec::new();
    let mut pi = 0;
    let mut wi = 0;
    let mut move_to = 0;
    let mut needs_close_line = false;
    let close_line = |out: &mut Vec<Edge>, last: Point, move_pt: Point| out.push(Edge::Line([last, move_pt]));
    for &verb in &path.verbs {
        match verb {
            Verb::Move => {
                if needs_close_line {
                    close_line(&mut out, pts[pi - 1], pts[move_to]);
                    needs_close_line = false;
                }
                move_to = pi;
                pi += 1;
            }
            Verb::Close => {
                if needs_close_line {
                    close_line(&mut out, pts[pi - 1], pts[move_to]);
                    needs_close_line = false;
                }
            }
            Verb::Line => {
                out.push(Edge::Line([pts[pi - 1], pts[pi]]));
                pi += 1;
                needs_close_line = true;
            }
            Verb::Quad => {
                out.push(Edge::Quad([pts[pi - 1], pts[pi], pts[pi + 1]]));
                pi += 2;
                needs_close_line = true;
            }
            Verb::Conic => {
                out.push(Edge::Conic([pts[pi - 1], pts[pi], pts[pi + 1]], path.conic_weights[wi]));
                pi += 2;
                wi += 1;
                needs_close_line = true;
            }
            Verb::Cubic => {
                out.push(Edge::Cubic([pts[pi - 1], pts[pi], pts[pi + 1], pts[pi + 2]]));
                pi += 3;
                needs_close_line = true;
            }
        }
    }
    if needs_close_line {
        close_line(&mut out, pts[pi - 1], pts[move_to]);
    }
    out
}

/// `SkAnalyticEdgeBuilder`.
pub struct EdgeBuilder {
    pub list: Vec<AnalyticEdge>,
    can_cull_to_the_right: bool,
}

fn is_vertical(edge: &AnalyticEdge) -> bool {
    // only edges that were lines (crbug.com/1154864)
    edge.dx == 0 && edge.edge_type == EdgeType::Line
}

impl EdgeBuilder {
    fn combine_vertical(&self, edge: &AnalyticEdge, last: &mut AnalyticEdge) -> Combine {
        let approximately_equal = |a: i32, b: i32| a.wrapping_sub(b).wrapping_abs() < 0x100;
        if last.edge_type != EdgeType::Line || last.dx != 0 || edge.x != last.x {
            return Combine::No;
        }
        if edge.winding == last.winding {
            if edge.lower_y == last.upper_y {
                last.upper_y = edge.upper_y;
                last.y = last.upper_y;
                return Combine::Partial;
            }
            if approximately_equal(edge.upper_y, last.lower_y) {
                last.lower_y = edge.lower_y;
                return Combine::Partial;
            }
            return Combine::No;
        }
        if !self.can_cull_to_the_right {
            return Combine::No;
        }
        if approximately_equal(edge.upper_y, last.upper_y) {
            if approximately_equal(edge.lower_y, last.lower_y) {
                return Combine::Total;
            }
            if edge.lower_y < last.lower_y {
                last.upper_y = edge.lower_y;
                last.y = last.upper_y;
                return Combine::Partial;
            }
            last.upper_y = last.lower_y;
            last.y = last.upper_y;
            last.lower_y = edge.lower_y;
            last.winding = edge.winding;
            return Combine::Partial;
        }
        if approximately_equal(edge.lower_y, last.lower_y) {
            if edge.upper_y > last.upper_y {
                last.lower_y = edge.upper_y;
                return Combine::Partial;
            }
            last.lower_y = last.upper_y;
            last.upper_y = edge.upper_y;
            last.y = last.upper_y;
            last.winding = edge.winding;
            return Combine::Partial;
        }
        Combine::No
    }

    fn add_line(&mut self, pts: &[Point]) {
        let mut edge = AnalyticEdge::default();
        if edge.set_line(pts[0], pts[1]) {
            let combine = if is_vertical(&edge) && !self.list.is_empty() {
                let mut last = *self.list.last().unwrap();
                let c = self.combine_vertical(&edge, &mut last);
                *self.list.last_mut().unwrap() = last;
                c
            } else {
                Combine::No
            };
            match combine {
                Combine::Total => {
                    self.list.pop();
                }
                Combine::Partial => {}
                Combine::No => self.list.push(edge),
            }
        }
    }

    fn add_quad(&mut self, pts: &[Point]) {
        let mut edge = AnalyticEdge::default();
        if edge.set_quadratic(pts) {
            self.list.push(edge);
        }
    }

    fn add_cubic(&mut self, pts: &[Point]) {
        let mut edge = AnalyticEdge::default();
        if edge.set_cubic(pts) {
            self.list.push(edge);
        }
    }

    fn handle_quad(&mut self, pts: &[Point; 3]) {
        let (n, mono) = chop_quad_at_y_extrema(pts);
        for i in 0..=n {
            self.add_quad(&mono[i * 2..i * 2 + 3]);
        }
    }

    /// `buildEdges(path, shiftedClip)`: the edges in path order.
    pub fn build_edges(path: &Path, clip: Option<&IRect>) -> Vec<AnalyticEdge> {
        // a convex path needs both edges, even when the right one is past the clip
        let can_cull_to_the_right = !path.convexity.is_convex();
        let mut b = EdgeBuilder { list: Vec::new(), can_cull_to_the_right };
        if let Some(clip) = clip {
            let clip = Rect {
                left: clip.left as f32,
                top: clip.top as f32,
                right: clip.right as f32,
                bottom: clip.bottom as f32,
            };
            if path.segment_mask == LINE_SEGMENT_MASK {
                // buildPoly
                for e in path_edges(path) {
                    if let Edge::Line(p) = e {
                        let lines = clip_line(&p, &clip, can_cull_to_the_right);
                        for w in lines.windows(2) {
                            b.add_line(w);
                        }
                    }
                }
                return b.list;
            }
            let mut clipper = EdgeClipper::new(can_cull_to_the_right);
            let consume = |b: &mut EdgeBuilder, clipper: &EdgeClipper| -> bool {
                for c in &clipper.out {
                    let pts: &[Point] = match c {
                        Clipped::Line(p) => p,
                        Clipped::Quad(p) => p,
                        Clipped::Cubic(p) => p,
                    };
                    if !pts.iter().all(|p| p.x.is_finite() && p.y.is_finite()) {
                        return false;
                    }
                    match c {
                        Clipped::Line(p) => b.add_line(p),
                        Clipped::Quad(p) => b.add_quad(p),
                        Clipped::Cubic(p) => b.add_cubic(p),
                    }
                }
                true
            };
            for e in path_edges(path) {
                match e {
                    Edge::Line(p) => clipper.clip_line(p[0], p[1], &clip),
                    Edge::Quad(p) => clipper.clip_quad(&p, &clip),
                    Edge::Conic(p, w) => {
                        let quads = conic_to_quads(&p, w, 0.25);
                        let mut i = 0;
                        while i + 2 < quads.len() {
                            clipper.clip_quad(&[quads[i], quads[i + 1], quads[i + 2]], &clip);
                            if !consume(&mut b, &clipper) {
                                return Vec::new();
                            }
                            i += 2;
                        }
                        continue;
                    }
                    Edge::Cubic(p) => clipper.clip_cubic(&p, &clip),
                }
                if !consume(&mut b, &clipper) {
                    return Vec::new();
                }
            }
            return b.list;
        }
        for e in path_edges(path) {
            match e {
                Edge::Line(p) => b.add_line(&p),
                Edge::Quad(p) => b.handle_quad(&p),
                Edge::Conic(p, w) => {
                    let quads = conic_to_quads(&p, w, 0.25);
                    let mut i = 0;
                    while i + 2 < quads.len() {
                        b.handle_quad(&[quads[i], quads[i + 1], quads[i + 2]]);
                        i += 2;
                    }
                }
                Edge::Cubic(p) => {
                    let (n, mono) = chop_cubic_at_y_extrema(&p);
                    for i in 0..=n {
                        b.add_cubic(&mono[i * 3..i * 3 + 4]);
                    }
                }
            }
        }
        b.list
    }
}
