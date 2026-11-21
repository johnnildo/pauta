//! Port of Skia's `src/core/SkScan_AAAPath.cpp` (chrome/m158), analytic anti-aliased path
//! filling, with its entry `SkScan::AntiFillPath` (`SkScan_AntiPath.cpp`, which always takes the
//! analytic path now), `SkBlitter::blitFatAntiRect` and `SkAlphaRuns`' arithmetic.
//!
//! Left out: inverse fill types and `forceRLE` (an anti-aliased clip); the canvas uses neither.
//! The RLE alpha runs are kept as one alpha per pixel, which `SkAlphaRuns::Break` makes
//! equivalent.

use super::analytic_edge::{AnalyticEdge, DEFAULT_ACCURACY, NONE};
use super::edge_builder::EdgeBuilder;
use super::path::{FillType, Path};
use super::*;

/// The real blitter: composites coverage `alpha` at (x, y); pixels outside the target are
/// ignored (the canvas clip).
pub trait Blitter {
    fn blit(&mut self, x: i32, y: i32, alpha: u8);
}

fn real_blit_h(b: &mut dyn Blitter, x: i32, y: i32, width: i32) {
    for i in 0..width {
        b.blit(x + i, y, 0xFF);
    }
}

fn real_blit_v(b: &mut dyn Blitter, x: i32, y: i32, height: i32, alpha: u8) {
    for i in 0..height {
        b.blit(x, y + i, alpha);
    }
}

/// `SkBlitter::blitAntiRect`.
fn real_blit_anti_rect(b: &mut dyn Blitter, mut x: i32, y: i32, width: i32, height: i32, left: u8, right: u8) {
    if left > 0 {
        real_blit_v(b, x, y, height, left);
    }
    x += 1;
    if width > 0 {
        for j in 0..height {
            real_blit_h(b, x, y + j, width);
        }
        x += width;
    }
    if right > 0 {
        real_blit_v(b, x, y, height, right);
    }
}

/// `CatchOverflow`: 0-255 from 0-256 (wraps above, as the release build does).
fn catch_overflow(alpha: i32) -> u8 {
    (alpha - (alpha >> 8)) as u8
}

fn add_alpha(alpha: &mut u8, delta: u8) {
    *alpha = catch_overflow(i32::from(*alpha) + i32::from(delta));
}

fn safely_add_alpha(alpha: &mut u8, delta: u8) {
    *alpha = (i32::from(*alpha) + i32::from(delta)).min(0xFF) as u8;
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// `MaskAdditiveBlitter`.
    Mask,
    /// `RunBasedAdditiveBlitter`.
    RunBased,
    /// `SafeRLEAdditiveBlitter`.
    SafeRle,
}

/// The additive blitters of `SkScan_AAAPath.cpp`.
struct Additive<'a> {
    real: &'a mut dyn Blitter,
    kind: Kind,
    // MaskAdditiveBlitter: the mask with one byte of slack before it (rows of `bounds.width()`)
    mask: Vec<u8>,
    mask_bounds: IRect,
    mask_clip: IRect,
    // RunBasedAdditiveBlitter
    curr_y: i32,
    width: i32,
    left: i32,
    top: i32,
    row: Vec<u8>,
}

impl<'a> Additive<'a> {
    fn new_mask(real: &'a mut dyn Blitter, ir: &IRect, clip_bounds: &IRect) -> Additive<'a> {
        let clip = IRect::intersect(ir, clip_bounds).unwrap_or_default();
        Additive {
            real,
            kind: Kind::Mask,
            mask: vec![0; (ir.width() * ir.height()) as usize + 2],
            mask_bounds: *ir,
            mask_clip: clip,
            curr_y: 0,
            width: 0,
            left: 0,
            top: 0,
            row: Vec::new(),
        }
    }

    fn new_run_based(real: &'a mut dyn Blitter, ir: &IRect, clip_bounds: &IRect, kind: Kind) -> Additive<'a> {
        let sect = IRect::intersect(ir, clip_bounds).unwrap_or_default();
        let width = sect.right - sect.left;
        Additive {
            real,
            kind,
            mask: Vec::new(),
            mask_bounds: IRect::default(),
            mask_clip: IRect::default(),
            curr_y: sect.top - 1,
            width,
            left: sect.left,
            top: sect.top,
            row: vec![0; width.max(0) as usize + 1],
        }
    }

    fn can_handle_rect(bounds: &IRect) -> bool {
        const MAX_WIDTH: i32 = 32;
        const MAX_STORAGE: i64 = 1024;
        let width = bounds.width();
        if width > MAX_WIDTH {
            return false;
        }
        let rb = i64::from((width + 3) & !3);
        rb * i64::from(bounds.height()) <= MAX_STORAGE
    }

    /// `MaskAdditiveBlitter::getRow`: the index of (0, y) in `mask` (x indexes from there).
    fn get_row(&self, y: i32) -> isize {
        1 + (y - self.mask_bounds.top) as isize * self.mask_bounds.width() as isize - self.mask_bounds.left as isize
    }

    fn mask_at(&mut self, row: isize, x: i32) -> Option<&mut u8> {
        let i = row + x as isize;
        if i < 0 { None } else { self.mask.get_mut(i as usize) }
    }

    fn mask_add(&mut self, row: isize, x: i32, delta: u8) {
        if let Some(a) = self.mask_at(row, x) {
            add_alpha(a, delta);
        }
    }

    fn mask_safely_add(&mut self, row: isize, x: i32, delta: u8) {
        if let Some(a) = self.mask_at(row, x) {
            safely_add_alpha(a, delta);
        }
    }

    fn mask_set(&mut self, row: isize, x: i32, alpha: u8) {
        if let Some(a) = self.mask_at(row, x) {
            *a = alpha;
        }
    }

    fn check(&self, x: i32, width: i32) -> bool {
        x >= 0 && width >= 0 && x + width <= self.width
    }

    fn flush(&mut self) {
        if self.curr_y >= self.top {
            // blitting 0xFF and 0 is faster, so alphas close to them snap
            let mut any = false;
            for a in &mut self.row[..self.width as usize] {
                *a = if *a > 247 {
                    0xFF
                } else if *a < 8 {
                    0
                } else {
                    *a
                };
                any |= *a != 0;
            }
            if any {
                for x in 0..self.width {
                    let a = self.row[x as usize];
                    if a != 0 {
                        self.real.blit(self.left + x, self.curr_y, a);
                    }
                }
                self.row.iter_mut().for_each(|a| *a = 0);
            }
            self.curr_y = self.top - 1;
        }
    }

    fn check_y(&mut self, y: i32) {
        if y != self.curr_y {
            self.flush();
            self.curr_y = y;
        }
    }

    fn flush_if_y_changed(&mut self, y: Fixed, next_y: Fixed) {
        if self.kind != Kind::Mask && fixed_floor_to_int(y) != fixed_floor_to_int(next_y) {
            self.flush();
        }
    }

    /// `blitAntiH(x, y, antialias[], len)` (not for the mask blitter).
    fn blit_anti_h_arr(&mut self, x: i32, y: i32, antialias: &[u8]) {
        debug_assert!(self.kind != Kind::Mask, "add alphas to the mask directly");
        self.check_y(y);
        let mut x = x - self.left;
        let mut len = antialias.len() as i32;
        let mut aa = antialias;
        if x < 0 {
            len += x;
            aa = &aa[(-x) as usize..];
            x = 0;
        }
        len = len.min(self.width - x);
        if len <= 0 {
            return;
        }
        for i in 0..len as usize {
            let a = &mut self.row[x as usize + i];
            if self.kind == Kind::SafeRle { safely_add_alpha(a, aa[i]) } else { add_alpha(a, aa[i]) }
        }
    }

    /// `blitAntiH(x, y, alpha)`.
    fn blit_anti_h1(&mut self, x: i32, y: i32, alpha: u8) {
        if self.kind == Kind::Mask {
            let row = self.get_row(y);
            self.mask_add(row, x, alpha);
            return;
        }
        self.check_y(y);
        let x = x - self.left;
        if self.check(x, 1) {
            let a = &mut self.row[x as usize];
            if self.kind == Kind::SafeRle { safely_add_alpha(a, alpha) } else { add_alpha(a, alpha) }
        }
    }

    /// `blitAntiH(x, y, width, alpha)`.
    fn blit_anti_hn(&mut self, x: i32, y: i32, width: i32, alpha: u8) {
        if self.kind == Kind::Mask {
            let row = self.get_row(y);
            for i in 0..width {
                self.mask_add(row, x + i, alpha);
            }
            return;
        }
        self.check_y(y);
        let mut x = x - self.left;
        let mut width = width;
        if x < 0 {
            width += x;
            x = 0;
        }
        width = width.min(self.width - x);
        if width <= 0 {
            return;
        }
        if self.check(x, width) {
            for i in x..x + width {
                let a = &mut self.row[i as usize];
                if self.kind == Kind::SafeRle { safely_add_alpha(a, alpha) } else { add_alpha(a, alpha) }
            }
        }
    }

    // getRealBlitter(): the mask blitter is its own real blitter (and sets alphas there)

    fn real_blit_v(&mut self, x: i32, y: i32, height: i32, alpha: u8) {
        if self.kind == Kind::Mask {
            if alpha == 0 {
                return;
            }
            let w = self.mask_bounds.width() as isize;
            let row = self.get_row(y);
            for i in 0..height as isize {
                self.mask_set(row + i * w, x, alpha);
            }
        } else {
            real_blit_v(self.real, x, y, height, alpha);
        }
    }

    fn real_blit_anti_rect(&mut self, x: i32, y: i32, width: i32, height: i32, left: u8, right: u8) {
        if self.kind == Kind::Mask {
            self.real_blit_v(x, y, height, left);
            self.real_blit_v(x + 1 + width, y, height, right);
            let w = self.mask_bounds.width() as isize;
            let row = self.get_row(y);
            for j in 0..height as isize {
                for i in 0..width {
                    self.mask_set(row + j * w, x + 1 + i, 0xFF);
                }
            }
        } else {
            real_blit_anti_rect(self.real, x, y, width, height, left, right);
        }
    }

    fn real_blit_h(&mut self, x: i32, y: i32, width: i32) {
        debug_assert!(self.kind != Kind::Mask);
        real_blit_h(self.real, x, y, width);
    }

    fn real_blit_anti_h(&mut self, x: i32, y: i32, alphas: &[u8]) {
        debug_assert!(self.kind != Kind::Mask);
        for (i, &a) in alphas.iter().enumerate() {
            self.real.blit(x + i as i32, y, a);
        }
    }

    /// The destructors: the mask blitter blits its mask, the RLE blitters flush.
    fn finish(mut self) {
        if self.kind == Kind::Mask {
            let c = self.mask_clip;
            for y in c.top..c.bottom {
                let row = self.get_row(y);
                for x in c.left..c.right {
                    let a = self.mask[(row + x as isize) as usize];
                    if a != 0 {
                        self.real.blit(x, y, a);
                    }
                }
            }
        } else {
            self.flush();
        }
    }
}

/// The alpha of a trapezoid whose height is 1.
fn trapezoid_to_alpha(l1: Fixed, l2: Fixed) -> u8 {
    let area = (l1 + l2) / 2;
    (area >> 8) as u8
}

/// The alpha of right-triangle (a, a*b).
fn partial_triangle_to_alpha(a: Fixed, b: Fixed) -> u8 {
    // approximates SkFixedMul(a, SkFixedMul(a, b)) / 2
    let area = (a >> 11).wrapping_mul(a >> 11).wrapping_mul(b >> 11);
    ((area >> 8) & 0xFF) as u8
}

fn get_partial_alpha(alpha: u8, partial_height: Fixed) -> u8 {
    fixed_round_to_int(i32::from(alpha).wrapping_mul(partial_height)) as u8
}

fn get_partial_alpha_u8(alpha: u8, full_alpha: u8) -> u8 {
    ((i32::from(alpha) * i32::from(full_alpha)) >> 8) as u8
}

/// 0xFF for SK_Fixed1 (a plain shift would give 256); only for blitting rectangles.
fn fixed_to_alpha(f: Fixed) -> u8 {
    get_partial_alpha(0xFF, f)
}

/// Very coarsely, the x of the intersection of (l1, y)-(r1, y+1) and (l2, y)-(r2, y+1).
fn approximate_intersection(mut l1: Fixed, mut r1: Fixed, mut l2: Fixed, mut r2: Fixed) -> Fixed {
    if l1 > r1 {
        std::mem::swap(&mut l1, &mut r1);
    }
    if l2 > r2 {
        std::mem::swap(&mut l2, &mut r2);
    }
    (l1.max(l2) + r1.min(r2)) / 2
}

/// l < SK_Fixed1; the first alpha is `alphas[0]`.
fn compute_alpha_above_line(alphas: &mut [u8], l: Fixed, r: Fixed, d_y: Fixed, full_alpha: u8) {
    let rr = fixed_ceil_to_int(r);
    if rr == 0 {
        return;
    }
    if rr == 1 {
        alphas[0] = get_partial_alpha_u8((((rr << 17) - l - r) >> 9) as u8, full_alpha);
        return;
    }
    let first = FIXED1 - l; // horizontal edge of the left-most triangle
    let last = r - ((rr - 1) << 16); // horizontal edge of the right-most triangle
    let first_h = fixed_mul(first, d_y); // vertical edge of the left-most triangle
    alphas[0] = (fixed_mul(first, first_h) >> 9) as u8; // triangle alpha
    let mut alpha16 = sat_add(first_h, d_y >> 1); // rectangle plus triangle
    for a in alphas.iter_mut().take((rr - 1) as usize).skip(1) {
        *a = (alpha16 >> 8) as u8;
        alpha16 = sat_add(alpha16, d_y);
    }
    alphas[(rr - 1) as usize] = (i32::from(full_alpha) - i32::from(partial_triangle_to_alpha(last, d_y))) as u8;
}

/// l < SK_Fixed1; the first alpha is `alphas[0]`.
fn compute_alpha_below_line(alphas: &mut [u8], l: Fixed, r: Fixed, d_y: Fixed, full_alpha: u8) {
    let rr = fixed_ceil_to_int(r);
    if rr == 0 {
        return;
    }
    if rr == 1 {
        alphas[0] = get_partial_alpha_u8(trapezoid_to_alpha(l, r), full_alpha);
        return;
    }
    let first = FIXED1 - l;
    let last = r - ((rr - 1) << 16);
    let last_h = fixed_mul(last, d_y); // vertical edge of the right-most triangle
    alphas[(rr - 1) as usize] = (fixed_mul(last, last_h) >> 9) as u8;
    let mut alpha16 = sat_add(last_h, d_y >> 1);
    let mut i = rr - 2;
    while i > 0 {
        alphas[i as usize] = ((alpha16 >> 8) & 0xFF) as u8;
        alpha16 = sat_add(alpha16, d_y);
        i -= 1;
    }
    alphas[0] = (i32::from(full_alpha) - i32::from(partial_triangle_to_alpha(first, d_y))) as u8;
}

/// fullAlpha != 0xFF multiplies alpha by it.
#[allow(clippy::too_many_arguments)]
fn blit_single_alpha(
    b: &mut Additive,
    y: i32,
    x: i32,
    alpha: u8,
    full_alpha: u8,
    mask_row: Option<isize>,
    no_real_blitter: bool,
) {
    if let Some(row) = mask_row {
        if full_alpha == 0xFF && !no_real_blitter {
            b.mask_set(row, x, alpha);
        } else {
            b.mask_safely_add(row, x, get_partial_alpha_u8(alpha, full_alpha));
        }
    } else if full_alpha == 0xFF && !no_real_blitter {
        b.real_blit_v(x, y, 1, alpha);
    } else {
        b.blit_anti_h1(x, y, get_partial_alpha_u8(alpha, full_alpha));
    }
}

#[allow(clippy::too_many_arguments)]
fn blit_two_alphas(
    b: &mut Additive,
    y: i32,
    x: i32,
    a1: u8,
    a2: u8,
    full_alpha: u8,
    mask_row: Option<isize>,
    no_real_blitter: bool,
) {
    if let Some(row) = mask_row {
        b.mask_safely_add(row, x, a1);
        b.mask_safely_add(row, x + 1, a2);
    } else if full_alpha == 0xFF && !no_real_blitter {
        b.real_blit_anti_h(x, y, &[a1, a2]);
    } else {
        b.blit_anti_h1(x, y, a1);
        b.blit_anti_h1(x + 1, y, a2);
    }
}

fn blit_full_alpha(
    b: &mut Additive,
    y: i32,
    x: i32,
    len: i32,
    full_alpha: u8,
    mask_row: Option<isize>,
    no_real_blitter: bool,
) {
    if let Some(row) = mask_row {
        for i in 0..len {
            b.mask_safely_add(row, x + i, full_alpha);
        }
    } else if full_alpha == 0xFF && !no_real_blitter {
        b.real_blit_h(x, y, len);
    } else {
        b.blit_anti_hn(x, y, len, full_alpha);
    }
}

#[allow(clippy::too_many_arguments)]
fn blit_aaa_trapezoid_row(
    b: &mut Additive,
    y: i32,
    ul: Fixed,
    ur: Fixed,
    ll: Fixed,
    lr: Fixed,
    l_dy: Fixed,
    r_dy: Fixed,
    full_alpha: u8,
    mask_row: Option<isize>,
    no_real_blitter: bool,
) {
    let l = fixed_floor_to_int(ul);
    let r = fixed_ceil_to_int(lr);
    let len = r - l;

    if len == 1 {
        let alpha = trapezoid_to_alpha(ur - ul, lr - ll);
        blit_single_alpha(b, y, l, alpha, full_alpha, mask_row, no_real_blitter);
        return;
    }

    let n = len.max(0) as usize;
    let mut alphas = vec![full_alpha; n + 1];
    let mut temp_alphas = vec![0u8; n + 1];

    let u_l = fixed_floor_to_int(ul);
    let l_l = fixed_ceil_to_int(ll);
    if u_l + 2 == l_l {
        // only two triangles
        let first = int_to_fixed(u_l) + FIXED1 - ul;
        let second = ll - ul - first;
        let a1 = (i32::from(full_alpha) - i32::from(partial_triangle_to_alpha(first, l_dy))) as u8;
        let a2 = partial_triangle_to_alpha(second, l_dy);
        alphas[0] = alphas[0].saturating_sub(a1);
        alphas[1] = alphas[1].saturating_sub(a2);
    } else {
        compute_alpha_below_line(
            &mut temp_alphas[(u_l - l) as usize..],
            ul - int_to_fixed(u_l),
            ll - int_to_fixed(u_l),
            l_dy,
            full_alpha,
        );
        for i in u_l..l_l {
            let k = (i - l) as usize;
            alphas[k] = alphas[k].saturating_sub(temp_alphas[k]);
        }
    }

    let u_r = fixed_floor_to_int(ur);
    let l_r = fixed_ceil_to_int(lr);
    if u_r + 2 == l_r {
        let first = int_to_fixed(u_r) + FIXED1 - ur;
        let second = lr - ur - first;
        let a1 = partial_triangle_to_alpha(first, r_dy);
        let a2 = (i32::from(full_alpha) - i32::from(partial_triangle_to_alpha(second, r_dy))) as u8;
        alphas[n - 2] = alphas[n - 2].saturating_sub(a1);
        alphas[n - 1] = alphas[n - 1].saturating_sub(a2);
    } else {
        compute_alpha_above_line(
            &mut temp_alphas[(u_r - l) as usize..],
            ur - int_to_fixed(u_r),
            lr - int_to_fixed(u_r),
            r_dy,
            full_alpha,
        );
        for i in u_r..l_r {
            let k = (i - l) as usize;
            alphas[k] = alphas[k].saturating_sub(temp_alphas[k]);
        }
    }

    if let Some(row) = mask_row {
        for (i, &a) in alphas[..n].iter().enumerate() {
            b.mask_safely_add(row, l + i as i32, a);
        }
    } else if full_alpha == 0xFF && !no_real_blitter {
        b.real_blit_anti_h(l, y, &alphas[..n]);
    } else {
        b.blit_anti_h_arr(l, y, &alphas[..n]);
    }
}

#[allow(clippy::too_many_arguments)]
fn blit_trapezoid_row(
    b: &mut Additive,
    y: i32,
    mut ul: Fixed,
    mut ur: Fixed,
    mut ll: Fixed,
    mut lr: Fixed,
    l_dy: Fixed,
    r_dy: Fixed,
    full_alpha: u8,
    mask_row: Option<isize>,
    no_real_blitter: bool,
) {
    if ul > ur {
        return;
    }
    // edges cross (precision limit): approximate very coarsely
    if ll > lr {
        ll = approximate_intersection(ul, ll, ur, lr);
        lr = ll;
    }
    if ul == ur && ll == lr {
        return; // empty trapezoid
    }
    // the left line ul-ll and the right line ur-lr exclude what the path does not cover; swapping
    // their ends does not change that
    if ul > ll {
        std::mem::swap(&mut ul, &mut ll);
    }
    if ur > lr {
        std::mem::swap(&mut ur, &mut lr);
    }

    let join_left = fixed_ceil_to_fixed(ll);
    let join_rite = fixed_floor_to_fixed(ur);
    if join_left <= join_rite {
        // a rect from join_left to join_rite
        if ul < join_left {
            let len = fixed_ceil_to_int(join_left - ul);
            if len == 1 {
                let alpha = trapezoid_to_alpha(join_left - ul, join_left - ll);
                blit_single_alpha(b, y, ul >> 16, alpha, full_alpha, mask_row, no_real_blitter);
            } else if len == 2 {
                let first = join_left - FIXED1 - ul;
                let second = ll - ul - first;
                let a1 = partial_triangle_to_alpha(first, l_dy);
                let a2 = (i32::from(full_alpha) - i32::from(partial_triangle_to_alpha(second, l_dy))) as u8;
                blit_two_alphas(b, y, ul >> 16, a1, a2, full_alpha, mask_row, no_real_blitter);
            } else {
                blit_aaa_trapezoid_row(
                    b,
                    y,
                    ul,
                    join_left,
                    ll,
                    join_left,
                    l_dy,
                    i32::MAX,
                    full_alpha,
                    mask_row,
                    no_real_blitter,
                );
            }
        }
        // left to right: [ul, join_left] before [join_left, join_rite]
        if join_left < join_rite {
            blit_full_alpha(
                b,
                y,
                fixed_floor_to_int(join_left),
                fixed_floor_to_int(join_rite - join_left),
                full_alpha,
                mask_row,
                no_real_blitter,
            );
        }
        if lr > join_rite {
            let len = fixed_ceil_to_int(lr - join_rite);
            if len == 1 {
                let alpha = trapezoid_to_alpha(ur - join_rite, lr - join_rite);
                blit_single_alpha(b, y, join_rite >> 16, alpha, full_alpha, mask_row, no_real_blitter);
            } else if len == 2 {
                let first = join_rite + FIXED1 - ur;
                let second = lr - ur - first;
                let a1 = (i32::from(full_alpha) - i32::from(partial_triangle_to_alpha(first, r_dy))) as u8;
                let a2 = partial_triangle_to_alpha(second, r_dy);
                blit_two_alphas(b, y, join_rite >> 16, a1, a2, full_alpha, mask_row, no_real_blitter);
            } else {
                blit_aaa_trapezoid_row(
                    b,
                    y,
                    join_rite,
                    ur,
                    join_rite,
                    lr,
                    i32::MAX,
                    r_dy,
                    full_alpha,
                    mask_row,
                    no_real_blitter,
                );
            }
        }
    } else {
        blit_aaa_trapezoid_row(b, y, ul, ur, ll, lr, l_dy, r_dy, full_alpha, mask_row, no_real_blitter);
    }
}

fn compare_edges(a: &AnalyticEdge, b: &AnalyticEdge) -> bool {
    if a.upper_y != b.upper_y {
        return a.upper_y < b.upper_y;
    }
    if a.x != b.x {
        return a.x < b.x;
    }
    a.dx < b.dx
}

/// `SkTQSort` (introsort; the order of equal edges follows it).
fn tq_sort(list: &mut [usize], less: &impl Fn(usize, usize) -> bool) {
    let n = list.len();
    if n <= 1 {
        return;
    }
    // SkNextLog2(n - 1)
    let m = (n - 1) as u32;
    let next_log2 = 32 - (m - 1).leading_zeros() as i32;
    intro_sort(2 * next_log2, list, less);
}

fn insertion_sort(list: &mut [usize], less: &impl Fn(usize, usize) -> bool) {
    for next in 1..list.len() {
        if !less(list[next], list[next - 1]) {
            continue;
        }
        let insert = list[next];
        let mut hole = next;
        loop {
            list[hole] = list[hole - 1];
            hole -= 1;
            if !(0 < hole && less(insert, list[hole - 1])) {
                break;
            }
        }
        list[hole] = insert;
    }
}

fn heap_sift_down(a: &mut [usize], mut root: usize, bottom: usize, less: &impl Fn(usize, usize) -> bool) {
    let x = a[root - 1];
    let mut child = root << 1;
    while child <= bottom {
        if child < bottom && less(a[child - 1], a[child]) {
            child += 1;
        }
        if less(x, a[child - 1]) {
            a[root - 1] = a[child - 1];
            root = child;
            child = root << 1;
        } else {
            break;
        }
    }
    a[root - 1] = x;
}

fn heap_sift_up(a: &mut [usize], mut root: usize, bottom: usize, less: &impl Fn(usize, usize) -> bool) {
    let x = a[root - 1];
    let start = root;
    let mut j = root << 1;
    while j <= bottom {
        if j < bottom && less(a[j - 1], a[j]) {
            j += 1;
        }
        a[root - 1] = a[j - 1];
        root = j;
        j = root << 1;
    }
    j = root >> 1;
    while j >= start {
        if less(a[j - 1], x) {
            a[root - 1] = a[j - 1];
            root = j;
            j = root >> 1;
        } else {
            break;
        }
    }
    a[root - 1] = x;
}

fn heap_sort(a: &mut [usize], less: &impl Fn(usize, usize) -> bool) {
    let count = a.len();
    let mut i = count >> 1;
    while i > 0 {
        heap_sift_down(a, i, count, less);
        i -= 1;
    }
    let mut i = count - 1;
    while i > 0 {
        a.swap(0, i);
        heap_sift_up(a, 1, i, less);
        i -= 1;
    }
}

fn partition(list: &mut [usize], pivot: usize, less: &impl Fn(usize, usize) -> bool) -> usize {
    let right = list.len() - 1;
    let pivot_value = list[pivot];
    list.swap(pivot, right);
    let mut new_pivot = 0;
    for left in 0..right {
        if less(list[left], pivot_value) {
            list.swap(left, new_pivot);
            new_pivot += 1;
        }
    }
    list.swap(new_pivot, right);
    new_pivot
}

fn intro_sort(mut depth: i32, mut list: &mut [usize], less: &impl Fn(usize, usize) -> bool) {
    loop {
        if list.len() <= 32 {
            insertion_sort(list, less);
            return;
        }
        if depth == 0 {
            heap_sort(list, less);
            return;
        }
        depth -= 1;
        let middle = (list.len() - 1) >> 1;
        let pivot = partition(list, middle, less);
        let (lo, hi) = list.split_at_mut(pivot);
        intro_sort(depth, lo, less);
        list = &mut hi[1..];
    }
}

/// `is_smooth_enough(thisEdge, nextEdge, stop_y)`: dx barely changes and dy is large enough.
fn is_smooth_enough_edge(this: &AnalyticEdge, next: &AnalyticEdge) -> bool {
    if this.curve_count < 0 {
        let ddshift = u32::from(this.curve_shift);
        (this.c_dx.wrapping_abs() >> 1) >= (this.c_ddx.wrapping_abs() >> ddshift)
            && (this.c_dy.wrapping_abs() >> 1) >= (this.c_ddy.wrapping_abs() >> ddshift)
            // the current dy is (fCDy - (fCDDy >> ddshift)) >> dshift
            && (this.c_dy.wrapping_sub(this.c_ddy >> ddshift) >> this.to_fixed_shift) >= FIXED1
    } else if this.curve_count > 0 {
        (this.q_dx.wrapping_abs() >> 1) >= this.q_ddx.wrapping_abs()
            && (this.q_dy.wrapping_abs() >> 1) >= this.q_ddy.wrapping_abs()
            // the current dy is (fQDy - fQDDy) >> shift
            && (this.q_dy.wrapping_sub(this.q_ddy) >> this.curve_shift) >= FIXED1
    } else {
        sat_sub(next.dx, this.dx).wrapping_abs() <= FIXED1 && next.lower_y.wrapping_sub(next.upper_y) >= FIXED1
    }
}

/// Whether the left and right edges change smoothly, so fractional y can be skipped.
fn is_smooth_enough(e: &[AnalyticEdge], left_e: usize, rite_e: usize, curr_e: usize, stop_y: i32) -> bool {
    if e[curr_e].upper_y >= left_shift(stop_y, 16) {
        return false; // at the end
    }
    if e[left_e].lower_y.wrapping_add(FIXED1) < e[rite_e].lower_y {
        return is_smooth_enough_edge(&e[left_e], &e[curr_e]); // only the left edge changes
    } else if e[left_e].lower_y > e[rite_e].lower_y.wrapping_add(FIXED1) {
        return is_smooth_enough_edge(&e[rite_e], &e[curr_e]); // only the right edge changes
    }
    // both change: the second next edge
    let mut curr_e = curr_e;
    let mut next_curr_e = e[curr_e].next;
    if e[next_curr_e].upper_y >= stop_y << 16 {
        return false;
    }
    // curr_e is the next left edge and next_curr_e the next right one
    if e[next_curr_e].upper_x < e[curr_e].upper_x {
        std::mem::swap(&mut curr_e, &mut next_curr_e);
    }
    is_smooth_enough_edge(&e[left_e], &e[curr_e]) && is_smooth_enough_edge(&e[rite_e], &e[next_curr_e])
}

/// `std::clamp`.
fn clamp_c(v: i32, lo: i32, hi: i32) -> i32 {
    if v < lo {
        lo
    } else if hi < v {
        hi
    } else {
        v
    }
}

#[allow(clippy::too_many_arguments)]
fn aaa_walk_convex_edges(
    e: &mut [AnalyticEdge],
    prev_head: usize,
    b: &mut Additive,
    _start_y: i32,
    stop_y: i32,
    left_bound: Fixed,
    rite_bound: Fixed,
    is_using_mask: bool,
) {
    let mut left_e = e[prev_head].next;
    let mut rite_e = e[left_e].next;
    let mut curr_e = e[rite_e].next;

    let mut y = e[left_e].upper_y.max(e[rite_e].upper_y);

    'walk: loop {
        // lower_y first: some edges may be alone in a scan line (precision limit)
        while e[left_e].lower_y <= y || e[rite_e].lower_y <= y {
            // the smooth jump may pass several short edges
            while e[left_e].lower_y <= y {
                if !e[left_e].update(y) {
                    if fixed_floor_to_int(e[curr_e].upper_y) >= stop_y {
                        break 'walk;
                    }
                    left_e = curr_e;
                    curr_e = e[curr_e].next;
                }
            }
            while e[rite_e].lower_y <= y {
                if !e[rite_e].update(y) {
                    if fixed_floor_to_int(e[curr_e].upper_y) >= stop_y {
                        break 'walk;
                    }
                    rite_e = curr_e;
                    curr_e = e[curr_e].next;
                }
            }
            let prev_y = y;
            y = y.max(e[left_e].upper_y).max(e[rite_e].upper_y);
            b.flush_if_y_changed(prev_y, y);
        }

        // the bottom clip
        if fixed_floor_to_int(y) >= stop_y {
            break;
        }

        e[left_e].go_y(y);
        e[rite_e].go_y(y);

        if e[left_e].x > e[rite_e].x || (e[left_e].x == e[rite_e].x && e[left_e].dx > e[rite_e].dx) {
            std::mem::swap(&mut left_e, &mut rite_e);
        }

        let mut local_bot_fixed = e[left_e].lower_y.min(e[rite_e].lower_y);
        if is_smooth_enough(e, left_e, rite_e, curr_e, stop_y) {
            local_bot_fixed = fixed_ceil_to_fixed(local_bot_fixed);
        }
        local_bot_fixed = local_bot_fixed.min(int_to_fixed(stop_y));

        let mut left = clamp_c(e[left_e].x, left_bound, rite_bound);
        let d_left = e[left_e].dx;
        let mut rite = clamp_c(e[rite_e].x, left_bound, rite_bound);
        let d_rite = e[rite_e].dx;
        if 0 == (d_left | d_rite) {
            let full_left = fixed_ceil_to_int(left);
            let full_rite = fixed_floor_to_int(rite);
            let partial_left = int_to_fixed(full_left) - left;
            let partial_rite = rite - int_to_fixed(full_rite);
            let full_top = fixed_ceil_to_int(y);
            let full_bot = fixed_floor_to_int(local_bot_fixed);
            let mut partial_top = int_to_fixed(full_top) - y;
            let mut partial_bot = local_bot_fixed - int_to_fixed(full_bot);
            if full_top > full_bot {
                // the rectangle is within one pixel row
                partial_top -= FIXED1 - partial_bot;
                partial_bot = 0;
            }

            if full_rite >= full_left {
                if partial_top > 0 {
                    // first partial row
                    if partial_left > 0 {
                        b.blit_anti_h1(
                            full_left - 1,
                            full_top - 1,
                            fixed_to_alpha(fixed_mul(partial_top, partial_left)),
                        );
                    }
                    b.blit_anti_hn(full_left, full_top - 1, full_rite - full_left, fixed_to_alpha(partial_top));
                    if partial_rite > 0 {
                        b.blit_anti_h1(full_rite, full_top - 1, fixed_to_alpha(fixed_mul(partial_top, partial_rite)));
                    }
                    b.flush_if_y_changed(y, y + partial_top);
                }

                // full rows from full_top to full_bot (an empty rect is not blitted: chromium:662800)
                if full_bot > full_top
                    && (full_rite > full_left || fixed_to_alpha(partial_left) > 0 || fixed_to_alpha(partial_rite) > 0)
                {
                    b.real_blit_anti_rect(
                        full_left - 1,
                        full_top,
                        full_rite - full_left,
                        full_bot - full_top,
                        fixed_to_alpha(partial_left),
                        fixed_to_alpha(partial_rite),
                    );
                }

                if partial_bot > 0 {
                    // last partial row
                    if partial_left > 0 {
                        b.blit_anti_h1(full_left - 1, full_bot, fixed_to_alpha(fixed_mul(partial_bot, partial_left)));
                    }
                    b.blit_anti_hn(full_left, full_bot, full_rite - full_left, fixed_to_alpha(partial_bot));
                    if partial_rite > 0 {
                        b.blit_anti_h1(full_rite, full_bot, fixed_to_alpha(fixed_mul(partial_bot, partial_rite)));
                    }
                }
            } else {
                // left and rite in the same pixel; both clipped away when the width is not positive
                let width = rite - left;
                if width > 0 {
                    if partial_top > 0 {
                        b.blit_anti_hn(full_left - 1, full_top - 1, 1, fixed_to_alpha(fixed_mul(partial_top, width)));
                        b.flush_if_y_changed(y, y + partial_top);
                    }
                    if full_bot > full_top {
                        b.real_blit_v(full_left - 1, full_top, full_bot - full_top, fixed_to_alpha(width));
                    }
                    if partial_bot > 0 {
                        b.blit_anti_hn(full_left - 1, full_bot, 1, fixed_to_alpha(fixed_mul(partial_bot, width)));
                    }
                }
            }

            y = local_bot_fixed;
        } else {
            // x snaps to 1/16 pixel (speed, no tiny triangles, fewer precision edge cases)
            const SNAP_DIGIT: Fixed = FIXED1 >> 4;
            const SNAP_HALF: Fixed = SNAP_DIGIT >> 1;
            const SNAP_MASK: Fixed = -1 ^ (SNAP_DIGIT - 1);
            left += SNAP_HALF;
            rite += SNAP_HALF; // for fast rounding
            let min_x = left_bound + SNAP_HALF;
            let max_x = rite_bound + SNAP_HALF;

            // the number of blit_trapezoid_row calls
            let mut count = fixed_ceil_to_int(local_bot_fixed) - fixed_floor_to_int(y);

            let mut mask_row = is_using_mask.then(|| b.get_row(y >> 16));

            // partial top row, full rows, partial bottom row
            if count > 1 {
                if (y as u32 & 0xFFFF_0000) as i32 != y {
                    // partial top row
                    count -= 1;
                    let next_y = fixed_ceil_to_fixed(y + 1);
                    let d_y = next_y - y;
                    let next_left = clamp_c(sat_add(left, fixed_mul(d_left, d_y)), min_x, max_x);
                    let next_rite = clamp_c(sat_add(rite, fixed_mul(d_rite, d_y)), min_x, max_x);
                    blit_trapezoid_row(
                        b,
                        y >> 16,
                        left & SNAP_MASK,
                        rite & SNAP_MASK,
                        next_left & SNAP_MASK,
                        next_rite & SNAP_MASK,
                        e[left_e].dy,
                        e[rite_e].dy,
                        get_partial_alpha(0xFF, d_y),
                        mask_row,
                        false,
                    );
                    b.flush_if_y_changed(y, next_y);
                    left = next_left;
                    rite = next_rite;
                    y = next_y;
                }

                while count > 1 {
                    // full rows in the middle
                    count -= 1;
                    if is_using_mask {
                        mask_row = Some(b.get_row(y >> 16));
                    }
                    let next_y = y + FIXED1;
                    let next_left = clamp_c(sat_add(left, d_left), min_x, max_x);
                    let next_rite = clamp_c(sat_add(rite, d_rite), min_x, max_x);
                    blit_trapezoid_row(
                        b,
                        y >> 16,
                        left & SNAP_MASK,
                        rite & SNAP_MASK,
                        next_left & SNAP_MASK,
                        next_rite & SNAP_MASK,
                        e[left_e].dy,
                        e[rite_e].dy,
                        0xFF,
                        mask_row,
                        false,
                    );
                    b.flush_if_y_changed(y, next_y);
                    left = next_left;
                    rite = next_rite;
                    y = next_y;
                }
            }

            if is_using_mask {
                mask_row = Some(b.get_row(y >> 16));
            }

            // partial bottom row; the smooth jump to integer y may push the last x out of bounds
            let d_y = local_bot_fixed - y;
            let next_left = clamp_c(sat_add(left, fixed_mul(d_left, d_y)), min_x, max_x);
            let next_rite = clamp_c(sat_add(rite, fixed_mul(d_rite, d_y)), min_x, max_x);
            blit_trapezoid_row(
                b,
                y >> 16,
                left & SNAP_MASK,
                rite & SNAP_MASK,
                next_left & SNAP_MASK,
                next_rite & SNAP_MASK,
                e[left_e].dy,
                e[rite_e].dy,
                get_partial_alpha(0xFF, d_y),
                mask_row,
                false,
            );
            b.flush_if_y_changed(y, local_bot_fixed);
            left = next_left;
            rite = next_rite;
            y = local_bot_fixed;
            left -= SNAP_HALF;
            rite -= SNAP_HALF;
        }

        e[left_e].x = left;
        e[rite_e].x = rite;
        e[left_e].y = y;
        e[rite_e].y = y;
    }
}

fn update_next_next_y(y: Fixed, next_y: Fixed, next_next_y: &mut Fixed) {
    *next_next_y = if y > next_y && y < *next_next_y { y } else { *next_next_y };
}

fn check_intersection(e: &[AnalyticEdge], edge: usize, next_y: Fixed, next_next_y: &mut Fixed) {
    let prev = e[edge].prev;
    if e[prev].prev != NONE && e[prev].x.wrapping_add(e[prev].dx) > e[edge].x.wrapping_add(e[edge].dx) {
        *next_next_y = next_y + (FIXED1 >> DEFAULT_ACCURACY);
    }
}

fn check_intersection_fwd(e: &[AnalyticEdge], edge: usize, next_y: Fixed, next_next_y: &mut Fixed) {
    let next = e[edge].next;
    if e[next].next != NONE && e[edge].x.wrapping_add(e[edge].dx) > e[next].x.wrapping_add(e[next].dx) {
        *next_next_y = next_y + (FIXED1 >> DEFAULT_ACCURACY);
    }
}

fn remove_edge(e: &mut [AnalyticEdge], edge: usize) {
    let (prev, next) = (e[edge].prev, e[edge].next);
    e[prev].next = next;
    e[next].prev = prev;
}

fn insert_edge_after(e: &mut [AnalyticEdge], edge: usize, after_me: usize) {
    let after_next = e[after_me].next;
    e[edge].prev = after_me;
    e[edge].next = after_next;
    e[after_next].prev = edge;
    e[after_me].next = edge;
}

fn backward_insert_edge_based_on_x(e: &mut [AnalyticEdge], edge: usize) {
    let x = e[edge].x;
    let mut prev = e[edge].prev;
    while e[prev].prev != NONE && e[prev].x > x {
        prev = e[prev].prev;
    }
    if e[prev].next != edge {
        remove_edge(e, edge);
        insert_edge_after(e, edge, prev);
    }
}

fn backward_insert_start(e: &[AnalyticEdge], mut prev: usize, x: Fixed) -> usize {
    while e[prev].prev != NONE && e[prev].x > x {
        prev = e[prev].prev;
    }
    prev
}

fn insert_new_edges(e: &mut [AnalyticEdge], mut new_edge: usize, y: Fixed, next_next_y: &mut Fixed) {
    if e[new_edge].upper_y > y {
        update_next_next_y(e[new_edge].upper_y, y, next_next_y);
        return;
    }
    let prev = e[new_edge].prev;
    if e[prev].x <= e[new_edge].x {
        while e[new_edge].upper_y <= y {
            check_intersection(e, new_edge, y, next_next_y);
            update_next_next_y(e[new_edge].lower_y, y, next_next_y);
            new_edge = e[new_edge].next;
        }
        update_next_next_y(e[new_edge].upper_y, y, next_next_y);
        return;
    }
    // the first x position to insert at
    let mut start = backward_insert_start(e, prev, e[new_edge].x);
    // insert the lot, fixing up the links on the way
    loop {
        let next = e[new_edge].next;
        let mut already_there = false;
        loop {
            if e[start].next == new_edge {
                already_there = true;
                break;
            }
            let after = e[start].next;
            if e[after].x >= e[new_edge].x {
                break;
            }
            start = after;
        }
        if !already_there {
            remove_edge(e, new_edge);
            insert_edge_after(e, new_edge, start);
        }
        check_intersection(e, new_edge, y, next_next_y);
        check_intersection_fwd(e, new_edge, y, next_next_y);
        update_next_next_y(e[new_edge].lower_y, y, next_next_y);
        start = new_edge;
        new_edge = next;
        if e[new_edge].upper_y > y {
            break;
        }
    }
    update_next_next_y(e[new_edge].upper_y, y, next_next_y);
}

/// Whether prev.x and next.x are too close in the current pixel row.
fn edges_too_close(e: &[AnalyticEdge], prev: usize, next: usize, lower_y: Fixed) -> bool {
    // SLACK = 1 makes it true for edges within one pixel even when next.dx == 0
    const SLACK: Fixed = FIXED1;
    next != NONE
        && prev != NONE
        && e[next].upper_y < lower_y
        && e[prev].x.wrapping_add(SLACK) >= e[next].x.wrapping_sub(e[next].dx.wrapping_abs())
}

/// For a previous right edge removed because its lower_y <= next_y.
fn edges_too_close_rite(prev_rite: i32, ul: Fixed, ll: Fixed) -> bool {
    prev_rite > fixed_floor_to_int(ul) || prev_rite > fixed_floor_to_int(ll)
}

#[allow(clippy::too_many_arguments)]
fn aaa_walk_edges(
    e: &mut [AnalyticEdge],
    prev_head: usize,
    next_tail: usize,
    fill_type: FillType,
    b: &mut Additive,
    start_y: i32,
    stop_y: i32,
    left_clip: Fixed,
    right_clip: Fixed,
    is_using_mask: bool,
    skip_intersect: bool,
) {
    e[prev_head].x = left_clip;
    e[prev_head].upper_x = left_clip;
    e[next_tail].x = right_clip;
    e[next_tail].upper_x = right_clip;
    let mut y = e[e[prev_head].next].upper_y.max(int_to_fixed(start_y));
    let mut next_next_y = i32::MAX;

    {
        let mut edge = e[prev_head].next;
        while e[edge].upper_y <= y {
            e[edge].go_y(y);
            update_next_next_y(e[edge].lower_y, y, &mut next_next_y);
            edge = e[edge].next;
        }
        update_next_next_y(e[edge].upper_y, y, &mut next_next_y);
    }

    let winding_mask = if fill_type == FillType::EvenOdd { 1 } else { -1 };

    loop {
        let mut w: i32 = 0;
        let mut in_interval = false;
        let mut prev_x = e[prev_head].x;
        let mut next_y = next_next_y.min(fixed_ceil_to_fixed(y + 1));
        let mut curr_e = e[prev_head].next;
        let mut left_e = prev_head;
        let mut left = left_clip;
        let mut left_dy = 0;
        let mut prev_rite = fixed_floor_to_int(left_clip);

        next_next_y = i32::MAX;

        let mut y_shift = 0;
        if (next_y - y) & (FIXED1 >> 2) != 0 {
            y_shift = 2;
            next_y = y + (FIXED1 >> 2);
        } else if (next_y - y) & (FIXED1 >> 1) != 0 {
            y_shift = 1;
        }

        let full_alpha = fixed_to_alpha(next_y - y);

        let mask_row = is_using_mask.then(|| b.get_row(fixed_floor_to_int(y)));

        // without forceRLE, the real blitter is used where possible
        let no_real_blitter = false;

        while e[curr_e].upper_y <= y {
            w += i32::from(e[curr_e].winding);
            let prev_in_interval = in_interval;
            in_interval = (w & winding_mask) != 0;

            let is_left = in_interval && !prev_in_interval;
            let is_rite = !in_interval && prev_in_interval;

            if is_rite {
                let mut rite = e[curr_e].x;
                e[curr_e].go_y_shift(next_y, y_shift);
                let next_left = left_clip.max(e[left_e].x);
                rite = right_clip.min(rite);
                let next_rite = right_clip.min(e[curr_e].x);
                let too_close = full_alpha == 0xFF
                    && (edges_too_close_rite(prev_rite, left, e[left_e].x)
                        || edges_too_close(e, curr_e, e[curr_e].next, next_y));
                blit_trapezoid_row(
                    b,
                    y >> 16,
                    left,
                    rite,
                    next_left,
                    next_rite,
                    left_dy,
                    e[curr_e].dy,
                    full_alpha,
                    mask_row,
                    no_real_blitter || too_close,
                );
                prev_rite = fixed_ceil_to_int(rite.max(e[curr_e].x));
            } else {
                if is_left {
                    left = e[curr_e].x.max(left_clip);
                    left_dy = e[curr_e].dy;
                    left_e = curr_e;
                }
                e[curr_e].go_y_shift(next_y, y_shift);
            }

            let next = e[curr_e].next;

            while e[curr_e].lower_y <= next_y {
                if e[curr_e].curve_count < 0 {
                    e[curr_e].keep_continuous_cubic();
                    if !e[curr_e].update_cubic() {
                        break;
                    }
                } else if e[curr_e].curve_count > 0 {
                    e[curr_e].keep_continuous_quadratic();
                    if !e[curr_e].update_quadratic() {
                        break;
                    }
                } else {
                    break;
                }
            }

            if e[curr_e].lower_y <= next_y {
                remove_edge(e, curr_e);
            } else {
                update_next_next_y(e[curr_e].lower_y, next_y, &mut next_next_y);
                let new_x = e[curr_e].x;
                if new_x < prev_x {
                    // ripple curr_e backwards until it is x-sorted
                    backward_insert_edge_based_on_x(e, curr_e);
                } else {
                    prev_x = new_x;
                }
                if !skip_intersect {
                    check_intersection(e, curr_e, next_y, &mut next_next_y);
                }
            }

            curr_e = next;
        }

        // the right edge was culled away
        if in_interval {
            let left_prev = e[left_e].prev;
            let too_close = full_alpha == 0xFF && edges_too_close(e, left_prev, left_e, next_y);
            blit_trapezoid_row(
                b,
                y >> 16,
                left,
                right_clip,
                left_clip.max(e[left_e].x),
                right_clip,
                left_dy,
                0,
                full_alpha,
                mask_row,
                no_real_blitter || too_close,
            );
        }

        y = next_y;
        if y >= int_to_fixed(stop_y) {
            break;
        }

        // curr_e is the first edge whose upper_y is past the previous y
        insert_new_edges(e, curr_e, y, &mut next_next_y);
    }
}

#[allow(clippy::too_many_arguments)]
fn aaa_fill_path(
    path: &Path,
    clip_rect: &IRect,
    b: &mut Additive,
    mut start_y: i32,
    mut stop_y: i32,
    path_contained_in_clip: bool,
    is_using_mask: bool,
) {
    let mut e = EdgeBuilder::build_edges(path, if path_contained_in_clip { None } else { Some(clip_rect) });
    let count = e.len();
    if count == 0 {
        return;
    }

    let mut list: Vec<usize> = (0..count).collect();
    {
        let edges = &e;
        tq_sort(&mut list, &|a, b| compare_edges(&edges[a], &edges[b]));
    }
    for i in 1..count {
        e[list[i - 1]].next = list[i];
        e[list[i]].prev = list[i - 1];
    }
    let (first, last) = (list[0], list[count - 1]);

    let head = e.len();
    let tail = head + 1;
    e.push(AnalyticEdge {
        prev: NONE,
        next: first,
        upper_y: i32::MIN,
        lower_y: i32::MIN,
        x: i32::MIN,
        dx: 0,
        dy: i32::MAX,
        upper_x: i32::MIN,
        ..AnalyticEdge::default()
    });
    e[first].prev = head;
    e.push(AnalyticEdge {
        prev: last,
        next: NONE,
        upper_y: i32::MAX,
        lower_y: i32::MAX,
        x: i32::MAX,
        dx: 0,
        dy: i32::MAX,
        upper_x: i32::MAX,
        ..AnalyticEdge::default()
    });
    e[last].next = tail;

    if !path_contained_in_clip && start_y < clip_rect.top {
        start_y = clip_rect.top;
    }
    if !path_contained_in_clip && stop_y > clip_rect.bottom {
        stop_y = clip_rect.bottom;
    }

    let mut left_bound = int_to_fixed(clip_rect.left);
    let mut right_bound = int_to_fixed(clip_rect.right);
    if is_using_mask {
        // within the path bounds, or the edge drift may write outside the mask
        let ir = path.bounds.round_out();
        left_bound = left_bound.max(int_to_fixed(ir.left));
        right_bound = right_bound.min(int_to_fixed(ir.right));
    }

    if path.convexity.is_convex() && count >= 2 {
        aaa_walk_convex_edges(&mut e, head, b, start_y, stop_y, left_bound, right_bound, is_using_mask);
    } else {
        // many points probably give enough fractional scan lines already
        let skip_intersect = path.points.len() > ((stop_y - start_y) * 2).max(0) as usize;
        aaa_walk_edges(
            &mut e,
            head,
            tail,
            path.fill_type,
            b,
            start_y,
            stop_y,
            left_bound,
            right_bound,
            is_using_mask,
            skip_intersect,
        );
    }
}

/// `alpha * 255`, snapped to 0 and 0xFF near them.
fn scalar_to_alpha(a: f32) -> u8 {
    let alpha = (a * 255.0) as u8;
    if alpha > 247 {
        0xFF
    } else if alpha < 8 {
        0
    } else {
        alpha
    }
}

/// `SkBlitter::blitFatAntiRect` (the rect is at least 3 pixels wide).
fn blit_fat_anti_rect(b: &mut dyn Blitter, rect: &Rect) {
    let bounds = rect.round_out();
    if bounds.height() == 0 {
        return;
    }
    let w = bounds.width();
    let partial_l = (bounds.left + 1) as f32 - rect.left;
    let partial_r = rect.right - (bounds.right - 1) as f32;
    let mut partial_t = (bounds.top + 1) as f32 - rect.top;
    let partial_b = rect.bottom - (bounds.bottom - 1) as f32;
    if bounds.height() == 1 {
        partial_t = rect.bottom - rect.top;
    }

    let row = |b: &mut dyn Blitter, y: i32, partial: f32| {
        b.blit(bounds.left, y, scalar_to_alpha(partial_l * partial));
        let middle = scalar_to_alpha(partial);
        for x in bounds.left + 1..bounds.right - 1 {
            b.blit(x, y, middle);
        }
        b.blit(bounds.right - 1, y, scalar_to_alpha(partial_r * partial));
    };
    row(b, bounds.top, partial_t);
    if bounds.height() > 2 {
        real_blit_anti_rect(
            b,
            bounds.left,
            bounds.top + 1,
            w - 2,
            bounds.height() - 2,
            scalar_to_alpha(partial_l),
            scalar_to_alpha(partial_r),
        );
    }
    if bounds.height() > 1 {
        row(b, bounds.bottom - 1, partial_b);
    }
}

/// A rect path that is fat enough after clipping is blitted directly.
fn try_blit_fat_anti_rect(b: &mut dyn Blitter, path: &Path, clip: &IRect) -> bool {
    let Some(rect) = path.is_rect() else { return false };
    let l = rect.left.max(clip.left as f32);
    let t = rect.top.max(clip.top as f32);
    let r = rect.right.min(clip.right as f32);
    let bt = rect.bottom.min(clip.bottom as f32);
    if !(l < r && t < bt) {
        return true; // empty intersection: done
    }
    let rect = Rect { left: l, top: t, right: r, bottom: bt };
    if rect.round_out().width() < 3 {
        return false; // not fat
    }
    blit_fat_anti_rect(b, &rect);
    true
}

/// `SkScan::AAAFillPath`.
fn aaa_fill_path_entry(path: &Path, b: &mut dyn Blitter, ir: &IRect, clip_bounds: &IRect) {
    let contained_in_clip = clip_bounds.contains(ir);
    // the mask blitter is faster for small regions; a simple rect is blitted directly
    if Additive::can_handle_rect(ir) {
        if !try_blit_fat_anti_rect(b, path, clip_bounds) {
            let mut additive = Additive::new_mask(b, ir, clip_bounds);
            aaa_fill_path(path, clip_bounds, &mut additive, ir.top, ir.bottom, contained_in_clip, true);
            additive.finish();
        }
    } else if path.convexity.is_convex() {
        // the convex walk never accumulates alphas above 255
        let mut additive = Additive::new_run_based(b, ir, clip_bounds, Kind::RunBased);
        aaa_fill_path(path, clip_bounds, &mut additive, ir.top, ir.bottom, contained_in_clip, false);
        additive.finish();
    } else {
        let mut additive = Additive::new_run_based(b, ir, clip_bounds, Kind::SafeRle);
        aaa_fill_path(path, clip_bounds, &mut additive, ir.top, ir.bottom, contained_in_clip, false);
        additive.finish();
    }
}

/// `SkScan::AntiFillPath` for a canvas of `width` x `height` pixels (a rectangular clip).
pub fn anti_fill_path(path: &Path, clip: &IRect, b: &mut dyn Blitter) {
    if clip.is_empty() || path.verbs.is_empty() {
        return;
    }
    let mut ir = path.bounds.round_out();
    // a smaller huge rect, so a huge one is not empty for overflowing
    let limit = i32::MAX >> 2;
    ir = IRect::intersect(&ir, &IRect { left: -limit, top: -limit, right: limit, bottom: limit }).unwrap_or_default();
    if ir.is_empty() {
        return;
    }
    if IRect::intersect(&ir, clip).is_none() {
        return;
    }
    aaa_fill_path_entry(path, b, &ir, clip);
}
