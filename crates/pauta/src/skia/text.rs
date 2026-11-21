//! Glyph masks as Chrome 158 makes them for canvas text on Linux, where system fonts are Fontations
//! typefaces (`skia/ext/font_utils.cc`): the outline comes from skrifa (the version Chrome
//! bundles) hinted as `SkFontHinting::kSlight` asks (`SkTypeface_fontations.cpp`: light
//! autohinting for glyf outlines), drawn by `VerbsPointsPen` (`verbs_points_pen.rs`), offset by
//! the quarter-pixel subpixel position and filled into an A8 mask by the analytic scan converter
//! (`SkScalerContext::GenerateImageFromPath`). [`glyph_origin`] is the direct-mask positioning of
//! `SkGlyphRunPainter.cpp` (`prepare_for_direct_mask_drawing`, `SkPackedGlyphID`).
//!
//! Left out: the mask gamma/contrast table (`SkMaskGamma` preblend), which changes coverage
//! values but not which pixels are covered.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use skrifa::MetadataProvider;
use skrifa::instance::{LocationRef, Size};
use skrifa::outline::{
    DrawSettings, Engine, GlyphStyles, HintingInstance, HintingOptions, OutlineGlyphCollection, OutlinePen, SmoothMode,
    Target,
};

use super::path::{FillType, Path, Verb};
use super::scan_aaa_path::{Blitter, anti_fill_path};
use super::{IRect, Point};

/// A glyph's A8 mask and its offset from the rounded glyph origin.
#[derive(Debug)]
pub struct GlyphMask {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
    pub coverage: Vec<u8>,
}

/// `VerbsPointsPen`: y flipped; the move is emitted with the first segment; degenerate segments
/// are dropped.
struct VerbsPointsPen {
    verbs: Vec<Verb>,
    points: Vec<Point>,
    started: bool,
    current: Point,
}

impl VerbsPointsPen {
    fn going_to(&mut self, point: Point) {
        if !self.started {
            self.started = true;
            self.verbs.push(Verb::Move);
            self.points.push(self.current);
        }
        self.current = point;
    }
}

impl OutlinePen for VerbsPointsPen {
    fn move_to(&mut self, x: f32, y: f32) {
        if self.started {
            self.close();
            self.started = false;
        }
        self.current = Point::new(x, -y);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        let p = Point::new(x, -y);
        if self.current != p {
            self.going_to(p);
            self.verbs.push(Verb::Line);
            self.points.push(p);
        }
    }
    fn quad_to(&mut self, cx0: f32, cy0: f32, x: f32, y: f32) {
        let (p0, p1) = (Point::new(cx0, -cy0), Point::new(x, -y));
        if self.current != p0 || self.current != p1 {
            self.going_to(p1);
            self.verbs.push(Verb::Quad);
            self.points.extend([p0, p1]);
        }
    }
    fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        let (p0, p1, p2) = (Point::new(cx0, -cy0), Point::new(cx1, -cy1), Point::new(x, -y));
        if self.current != p0 || self.current != p1 || self.current != p2 {
            self.going_to(p2);
            self.verbs.push(Verb::Cubic);
            self.points.extend([p0, p1, p2]);
        }
    }
    fn close(&mut self) {
        if matches!(self.verbs.last(), Some(Verb::Quad | Verb::Cubic | Verb::Line | Verb::Move)) {
            self.verbs.push(Verb::Close);
        }
    }
}

struct FontEntry {
    outlines: OutlineGlyphCollection<'static>,
    styles: GlyphStyles,
    hinting: HashMap<u32, Arc<HintingInstance>>,
}

type FontKey = (usize, u32);

fn fonts() -> &'static Mutex<HashMap<FontKey, Option<FontEntry>>> {
    static FONTS: OnceLock<Mutex<HashMap<FontKey, Option<FontEntry>>>> = OnceLock::new();
    FONTS.get_or_init(|| Mutex::new(HashMap::new()))
}

/// The light-hinted outline of glyph `glyph_id` at `size` px (`generatePathForGlyphId`).
fn glyph_outline(data: &'static [u8], index: u32, glyph_id: u16, size: f32) -> Option<(Vec<Point>, Vec<Verb>)> {
    let mut fonts = fonts().lock().unwrap();
    let entry = fonts
        .entry((data.as_ptr() as usize, index))
        .or_insert_with(|| {
            let font = skrifa::FontRef::from_index(data, index).ok()?;
            let outlines = font.outline_glyphs();
            let styles = GlyphStyles::new(&outlines);
            Some(FontEntry { outlines, styles, hinting: HashMap::new() })
        })
        .as_mut()?;
    let hinting = match entry.hinting.get(&size.to_bits()) {
        Some(h) => h.clone(),
        None => {
            let options = HintingOptions {
                engine: Engine::Auto(Some(entry.styles.clone())),
                target: Target::Smooth {
                    mode: SmoothMode::Light,
                    symmetric_rendering: true,
                    preserve_linear_metrics: false,
                },
            };
            let h =
                Arc::new(HintingInstance::new(&entry.outlines, Size::new(size), LocationRef::default(), options).ok()?);
            entry.hinting.insert(size.to_bits(), h.clone());
            h
        }
    };
    let glyph = entry.outlines.get(skrifa::GlyphId::from(glyph_id))?;
    let mut pen = VerbsPointsPen { verbs: Vec::new(), points: Vec::new(), started: false, current: Point::default() };
    glyph.draw(DrawSettings::hinted(&hinting, false), &mut pen).ok()?;
    Some((pen.points, pen.verbs))
}

/// The A8 blitter onto a zeroed mask.
struct MaskBlitter<'a> {
    width: i32,
    height: i32,
    coverage: &'a mut [u8],
}

impl Blitter for MaskBlitter<'_> {
    fn blit(&mut self, x: i32, y: i32, alpha: u8) {
        if alpha == 0 || x < 0 || y < 0 || x >= self.width || y >= self.height {
            return;
        }
        let d = &mut self.coverage[(y * self.width + x) as usize];
        let (s, dv) = (u32::from(alpha), u32::from(*d));
        let v = s + (dv * (255 - s) + 128 + ((dv * (255 - s) + 128) >> 8)) / 256;
        *d = v.min(255) as u8;
    }
}

/// The mask of a glyph at subpixel offset `sub_x` (`SkScalerContext::internalMakeGlyph` +
/// `generateImageFromPath`); `None` for an empty glyph.
pub fn glyph_mask(data: &'static [u8], index: u32, glyph_id: u16, size: f32, sub_x: f32) -> Option<GlyphMask> {
    let (points, verbs) = glyph_outline(data, index, glyph_id, size)?;
    if verbs.is_empty() {
        return None;
    }
    let offset: Vec<Point> = points.iter().map(|p| Point::new(p.x + sub_x, p.y)).collect();
    let bounds = Path::new(offset.clone(), verbs.clone(), Vec::new(), FillType::Winding, None).bounds;
    let ir = bounds.round_out();
    let (width, height) = (ir.right - ir.left, ir.bottom - ir.top);
    if width <= 0 || height <= 0 {
        return None;
    }
    let (dx, dy) = (-ir.left as f32, -ir.top as f32);
    let device: Vec<Point> = offset.iter().map(|p| Point::new(p.x + dx, p.y + dy)).collect();
    let path = Path::new(device, verbs, Vec::new(), FillType::Winding, None);
    let mut coverage = vec![0u8; (width * height) as usize];
    let mut blitter = MaskBlitter { width, height, coverage: &mut coverage };
    anti_fill_path(&path, &IRect { left: 0, top: 0, right: width, bottom: height }, &mut blitter);
    Some(GlyphMask { left: ir.left, top: ir.top, width, height, coverage })
}

/// Where a glyph at blob position (`px`, `py`) lands for the device matrix (scale `sx`, `sy`,
/// translation `tx`, `ty` with the blob origin already pre-translated): the device pixel of its
/// origin and its subpixel x offset (x in quarter pixels, y rounded).
pub fn glyph_origin(px: f32, py: f32, sx: f32, sy: f32, tx: f32, ty: f32) -> (i32, i32, f32) {
    const SUBPIXEL_ROUND: f32 = 1.0 / 8.0;
    // the rounding constant is post-translated into the position matrix
    let (tx, ty) = (tx + SUBPIXEL_ROUND, ty + 0.5);
    let (mx, my) = if sx == 1.0 && sy == 1.0 { (px + tx, py + ty) } else { (px * sx + tx, py * sy + ty) };
    let sub = (((mx - mx.floor()) + 1.0) * 4.0) as i32 & 3;
    (mx.floor() as i32, my.floor() as i32, sub as f32 * 0.25)
}
