//! The parts of Skia (Chrome 158, branch `chrome/m158`) behind Chrome's software 2D canvas that
//! decide which pixels a drawing covers: analytic anti-aliasing (`SkScan_AAAPath.cpp`) with its
//! edges, edge builder and clipper, the path geometry they need, anti-aliased rects and glyph
//! masks. OSMD's sky/bottom-line sampling reads the alpha of canvas pixels (`> 0`), so the
//! headless canvas the port draws measures into has to cover the same pixels as Chrome's;
//! tiny-skia's supersampling covers slightly different ones.
//!
//! Each module names the Skia files it ports. The 16.16 fixed-point and f32 arithmetic is kept as
//! in the C++ (Chrome builds Skia without `SK_RASTERIZE_EVEN_ROUNDING` and `SK_LEGACY_ALPHA_RUNS`);
//! integer overflow that C++ leaves to wrap wraps here too.

pub mod analytic_edge;
pub mod cubics;
pub mod edge_builder;
pub mod edge_clipper;
pub mod geometry;
pub mod path;
pub mod scan_aaa_path;
pub mod scan_antihair;
pub mod text;

/// `SkFixed`: 16.16 fixed point.
pub type Fixed = i32;
/// `SkFDot6`: 26.6 fixed point.
pub type FDot6 = i32;

pub const FIXED1: Fixed = 1 << 16;
pub const FIXED_HALF: Fixed = 1 << 15;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

impl Point {
    pub const fn new(x: f32, y: f32) -> Point {
        Point { x, y }
    }
}

/// `SkRect`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl Rect {
    /// `roundOut()`.
    pub fn round_out(&self) -> IRect {
        IRect {
            left: self.left.floor() as i32,
            top: self.top.floor() as i32,
            right: self.right.ceil() as i32,
            bottom: self.bottom.ceil() as i32,
        }
    }
}

/// `SkIRect`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct IRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl IRect {
    pub fn width(&self) -> i32 {
        self.right.wrapping_sub(self.left)
    }
    pub fn height(&self) -> i32 {
        self.bottom.wrapping_sub(self.top)
    }
    pub fn is_empty(&self) -> bool {
        let (w, h) = (i64::from(self.right) - i64::from(self.left), i64::from(self.bottom) - i64::from(self.top));
        w <= 0 || h <= 0 || w > i64::from(i32::MAX) || h > i64::from(i32::MAX)
    }
    pub fn contains(&self, r: &IRect) -> bool {
        !r.is_empty()
            && !self.is_empty()
            && self.left <= r.left
            && self.top <= r.top
            && self.right >= r.right
            && self.bottom >= r.bottom
    }
    /// `intersect(a, b)`: `None` if empty.
    pub fn intersect(a: &IRect, b: &IRect) -> Option<IRect> {
        let r = IRect {
            left: a.left.max(b.left),
            top: a.top.max(b.top),
            right: a.right.min(b.right),
            bottom: a.bottom.min(b.bottom),
        };
        (!r.is_empty()).then_some(r)
    }
}

pub fn fixed_round_to_int(x: Fixed) -> i32 {
    x.wrapping_add(FIXED_HALF) >> 16
}
pub fn fixed_ceil_to_int(x: Fixed) -> i32 {
    x.wrapping_add(FIXED1 - 1) >> 16
}
pub fn fixed_floor_to_int(x: Fixed) -> i32 {
    x >> 16
}
pub fn fixed_round_to_fixed(x: Fixed) -> Fixed {
    (x.wrapping_add(FIXED_HALF) as u32 & 0xFFFF_0000) as i32
}
pub fn fixed_ceil_to_fixed(x: Fixed) -> Fixed {
    (x.wrapping_add(FIXED1 - 1) as u32 & 0xFFFF_0000) as i32
}
pub fn fixed_floor_to_fixed(x: Fixed) -> Fixed {
    (x as u32 & 0xFFFF_0000) as i32
}
pub fn int_to_fixed(n: i32) -> Fixed {
    ((n as u32) << 16) as i32
}
pub fn fixed_mul(a: Fixed, b: Fixed) -> Fixed {
    ((i64::from(a) * i64::from(b)) >> 16) as i32
}
/// `SkFixedDiv`: clamped to 32 bits.
pub fn fixed_div(numer: i32, denom: i32) -> Fixed {
    ((i64::from(numer) << 16) / i64::from(denom)).clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}
pub fn fdot6_to_fixed(x: FDot6) -> Fixed {
    ((x as u32) << 10) as i32
}
pub fn fixed_to_fdot6(x: Fixed) -> FDot6 {
    x >> 10
}
pub fn fdot6_round(x: FDot6) -> i32 {
    x.wrapping_add(32) >> 6
}
pub fn fdot6_div(a: FDot6, b: FDot6) -> Fixed {
    if i32::from(a as i16) == a { ((a as u32) << 16) as i32 / b } else { fixed_div(a, b) }
}
pub fn pin_to_s32(x: i64) -> i32 {
    x.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}
pub fn sat_add(a: i32, b: i32) -> i32 {
    pin_to_s32(i64::from(a) + i64::from(b))
}
pub fn sat_sub(a: i32, b: i32) -> i32 {
    pin_to_s32(i64::from(a) - i64::from(b))
}
/// `SkLeftShift`.
pub fn left_shift(v: i32, s: u32) -> i32 {
    ((v as u32) << s) as i32
}
