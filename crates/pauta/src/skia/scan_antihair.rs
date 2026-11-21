//! Port of `SkScan::AntiFillRect` from Skia's `src/core/SkScan_Antihair.cpp` (chrome/m158): an
//! anti-aliased rectangle in 24.8 fixed point, the way `SkDraw::drawRect` fills one.

use super::scan_aaa_path::Blitter;
use super::{IRect, Rect};

/// 24.8 fixed point.
type FDot8 = i32;

fn fixed_to_fdot8(x: i32) -> FDot8 {
    x.wrapping_add(0x80) >> 8
}

/// `SkScalarToFixed`.
fn scalar_to_fixed(x: f32) -> i32 {
    (x * 65536.0) as i32
}

/// `SkAlphaMul`: `alpha256` is 0-256.
fn alpha_mul(value: i32, alpha256: i32) -> u8 {
    ((value * alpha256) >> 8) as u8
}

fn blit_v(b: &mut dyn Blitter, x: i32, y: i32, height: i32, alpha: u8) {
    for j in 0..height {
        b.blit(x, y + j, alpha);
    }
}

fn blit_h(b: &mut dyn Blitter, x: i32, y: i32, width: i32, alpha: u8) {
    for i in 0..width {
        b.blit(x + i, y, alpha);
    }
}

fn do_scanline(l: FDot8, top: i32, r: FDot8, alpha: i32, b: &mut dyn Blitter) {
    if (l >> 8) == ((r - 1) >> 8) {
        // 1x1 pixel
        b.blit(l >> 8, top, alpha_mul(alpha, r - l));
        return;
    }
    let mut left = l >> 8;
    if l & 0xFF != 0 {
        b.blit(left, top, alpha_mul(alpha, 256 - (l & 0xFF)));
        left += 1;
    }
    let rite = r >> 8;
    let width = rite - left;
    if width > 0 {
        blit_h(b, left, top, width, alpha as u8);
    }
    if r & 0xFF != 0 {
        b.blit(rite, top, alpha_mul(alpha, r & 0xFF));
    }
}

fn antifilldot8(l: FDot8, t: FDot8, r: FDot8, bt: FDot8, b: &mut dyn Blitter) {
    // empty in the reduced precision
    if l >= r || t >= bt {
        return;
    }
    let mut top = t >> 8;
    if top == ((bt - 1) >> 8) {
        // one scanline high
        do_scanline(l, top, r, bt - t - 1, b);
        return;
    }
    if t & 0xFF != 0 {
        do_scanline(l, top, r, 256 - (t & 0xFF), b);
        top += 1;
    }
    let bot = bt >> 8;
    let height = bot - top;
    if height > 0 {
        let mut left = l >> 8;
        if left == ((r - 1) >> 8) {
            // one pixel wide
            blit_v(b, left, top, height, (r - l - 1) as u8);
        } else {
            if l & 0xFF != 0 {
                blit_v(b, left, top, height, (256 - (l & 0xFF)) as u8);
                left += 1;
            }
            let rite = r >> 8;
            let width = rite - left;
            if width > 0 {
                for j in 0..height {
                    blit_h(b, left, top + j, width, 0xFF);
                }
            }
            if r & 0xFF != 0 {
                blit_v(b, rite, top, height, (r & 0xFF) as u8);
            }
        }
    }
    if bt & 0xFF != 0 {
        do_scanline(l, bot, r, bt & 0xFF, b);
    }
}

/// `SkScan::AntiFillRect` with a rectangular clip.
pub fn anti_fill_rect(rect: &Rect, clip: &IRect, b: &mut dyn Blitter) {
    let l = rect.left.max(clip.left as f32);
    let t = rect.top.max(clip.top as f32);
    let r = rect.right.min(clip.right as f32);
    let bt = rect.bottom.min(clip.bottom as f32);
    if !(l < r && t < bt) {
        return;
    }
    antifilldot8(
        fixed_to_fdot8(scalar_to_fixed(l)),
        fixed_to_fdot8(scalar_to_fixed(t)),
        fixed_to_fdot8(scalar_to_fixed(r)),
        fixed_to_fdot8(scalar_to_fixed(bt)),
        b,
    );
}
