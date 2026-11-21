//! Text measurement matching headless Chrome's SVG text layout (`SVGContext.measureText` calls
//! `getBBox()` on an SVG `<text>`). No JS counterpart: in VexFlow the browser measures.
//!
//! The model, from Blink, Skia and FreeType sources (Chrome 157 on Linux), checked against the
//! calibration goldens in `tests/golden/text/measure.json` (`tools/golden/text-measure.mjs`):
//!
//! - Font size: Blink keeps `floorf(px * 100) / 100` (`FontDescription::EffectiveFontSize`).
//!   Skia hands FreeType that size truncated to 26.6 (`SkScalarToFDot6`).
//! - Advances: Chrome asks for slight hinting, for which Skia uses linear metrics, so each
//!   advance is FreeType's `linearHoriAdvance` (the hmtx advance at the 26.6 size, in 16.16).
//!   HarfBuzz takes it as is; its own adjustments (kerning, GPOS) are scaled by the `hb_font`
//!   scale `(int)(size * 65536)`, not the 26.6 size.
//! - Logical box: the advance sum rounded up to a LayoutUnit (1/64 px) wide, and
//!   `round(ascent) + round(descent)` of the primary font high (Skia `fAscent`/`fDescent`).
//! - `getBBox` is the union of that box with the ink bounds of every glyph: Skia glyph bounds,
//!   i.e. the 26.6 control box of the hinted outline rounded out to whole pixels, placed at the
//!   glyph's (fractional) pen position. Italics and small sizes often reach past the advance.
//! - Whitespace collapses as in CSS `white-space: normal`; leading and trailing spaces vanish,
//!   and an empty result measures 0 x 0.
//!
//! The ink bounds are where this falls short: FreeType's light hinting runs the TrueType
//! bytecode in the vertical direction. That interpreter is not reproduced; vertical extremes are
//! the unhinted ones rounded to the pixel grid, which is what the hints do for most glyphs but
//! not all. So the height can be 1-2 px short where a glyph reaches past the ascent or descent
//! (`Ä`, Times `(`, `_`, `}` ...). Horizontally light hinting leaves outlines alone, apart from
//! rare moves in italics. Synthetic bold (only fallback glyphs get it) is approximated.
//!
//! Fonts are resolved as Chrome does on the machine the goldens came from (Arch Linux with the
//! Microsoft core fonts, Noto and DejaVu installed): see [`resolve_family`] and
//! [`SYSTEM_FALLBACK`]. Without Arial or Times New Roman, their metric-compatible Liberation
//! replacements are used: same advances, different ink bounds.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use crate::render_context::{CssFont, TextMetrics};

pub struct TextMeasurer {
    db: fontdb::Database,
    loaded: Mutex<HashMap<fontdb::ID, Option<&'static LoadedFace>>>,
    selected: Mutex<HashMap<(String, Style), Option<FontRun>>>,
}

struct LoadedFace {
    face: rustybuzz::Face<'static>,
    data: &'static [u8],
    index: u32,
    weight: u16,
    italic: bool,
    /// The ascender and descender Skia reads (font units, descender negative).
    ascender: i32,
    descender: i32,
}

/// A face as used for one run: Blink's `FontPlatformData` (face plus synthetic styles).
#[derive(Clone, Copy)]
struct FontRun {
    face: &'static LoadedFace,
    synthetic_bold: bool,
    synthetic_italic: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Style {
    weight: u16,
    italic: bool,
}

const REGULAR: Style = Style { weight: 400, italic: false };

/// The installed families a (lower-case) CSS family name may stand for, in order of preference.
/// The generics are Chrome's default font settings, `times` and `helvetica` fontconfig aliases
/// that Skia accepts, the others fontconfig's metric-compatible replacements.
fn resolve_family(name: &str) -> Vec<&str> {
    match name {
        "serif" | "times" | "times new roman" => vec!["times new roman", "liberation serif", "tinos"],
        "sans-serif" | "helvetica" | "arial" => vec!["arial", "liberation sans", "arimo"],
        _ => vec![name],
    }
}

/// Chrome's standard font, used when no family in the list is installed.
const STANDARD_FAMILY: &str = "serif";

/// What fontconfig offers for characters the CSS families lack, in its order on the reference
/// machine (`FcFontSort` for the character, without family or style). Blink takes the regular
/// face and synthesizes bold and italic.
const SYSTEM_FALLBACK: &[&str] = &["noto sans", "dejavu sans", "noto sans cjk kr", "freeserif"];

/// Blink's `kBoldThreshold`.
const BOLD_THRESHOLD: u16 = 600;

impl TextMeasurer {
    /// The process-wide measurer (loading the system fonts is expensive).
    pub fn shared() -> &'static TextMeasurer {
        static SHARED: OnceLock<TextMeasurer> = OnceLock::new();
        SHARED.get_or_init(|| {
            let mut db = fontdb::Database::new();
            db.load_system_fonts();
            TextMeasurer { db, loaded: Mutex::default(), selected: Mutex::default() }
        })
    }

    pub fn measure(&self, text: &str, font: &CssFont) -> TextMetrics {
        self.measure_scaled(text, font, 1.0)
    }

    /// [`TextMeasurer::measure`] for text whose screen transform scales by `screen_scale`: Blink
    /// lays SVG text out with the font size times that factor (`LayoutSVGInlineText`'s scaled
    /// font, `CalculateScreenFontSizeScalingFactor`) and divides the result by it.
    pub fn measure_scaled(&self, text: &str, font: &CssFont, screen_scale: f32) -> TextMetrics {
        let text = collapse_white_space(text);
        let size = effective_size_f32(font.size_px() as f32 * screen_scale);
        if text.is_empty() || size.is_nan() || size <= 0.0 {
            return TextMetrics::default();
        }
        let style = Style { weight: parse_weight(&font.weight), italic: is_italic(&font.style) };
        let mut families = Vec::new();
        let mut fonts = Vec::new();
        for family in parse_family_list(&font.family) {
            if let Some((name, f)) = self.select_family(&family, style) {
                families.push(name);
                fonts.push(f);
            }
        }
        if fonts.is_empty() {
            let Some((name, f)) = self.select_family(STANDARD_FAMILY, style) else {
                return TextMetrics::default();
            };
            families.push(name);
            fonts.push(f);
        }
        let scale = Scale::new(size);

        let mut layout = Layout::default();
        for (run_font, run_text) in self.segment(&text, &families, &fonts, style) {
            layout.shape(run_font, run_text, &scale);
        }

        let (ascent, descent) = fonts[0].ascent_descent(&scale);
        let mut left = 0f32;
        let mut right = (layout.pen as f32 / 65536.0 * 64.0).ceil() / 64.0;
        let mut top = -ascent;
        let mut bottom = descent;
        for ink in &layout.ink {
            left = left.min(ink.left);
            right = right.max(ink.right);
            top = top.min(ink.top);
            bottom = bottom.max(ink.bottom);
        }
        TextMetrics {
            x: (left / screen_scale) as f64,
            y: (top / screen_scale) as f64,
            width: ((right - left) / screen_scale) as f64,
            height: ((bottom - top) / screen_scale) as f64,
        }
    }

    /// Canvas `measureText(text).width` (OSMD's `VexFlowTextMeasurer` and VexFlow's
    /// `CanvasContext` measure on a 2D canvas): the advance sum of the text shaped as
    /// [`TextMeasurer::canvas_layout`] does, unrounded.
    pub fn advance_width(&self, text: &str, font: &CssFont) -> f64 {
        self.place(&canvas_white_space(text), font, true).1 as f64 / 65536.0
    }

    /// Splits `text` into runs by the font that renders each character.
    fn segment<'t>(
        &self,
        text: &'t str,
        families: &[String],
        fonts: &[FontRun],
        style: Style,
    ) -> Vec<(FontRun, &'t str)> {
        let mut runs = Vec::new();
        let mut start = 0;
        let mut current: Option<FontRun> = None;
        for (i, c) in text.char_indices() {
            let font = self.font_for_char(c, families, fonts, style);
            if let Some(cur) = current
                && !std::ptr::eq(cur.face, font.face)
            {
                runs.push((cur, &text[start..i]));
                start = i;
            }
            current = Some(font);
        }
        if let Some(cur) = current {
            runs.push((cur, &text[start..]));
        }
        runs
    }

    /// The first CSS family that has `c`, then the regular faces of those families (Blink's
    /// `FallbackOnStandardFontStyle`), then the system fallback.
    fn font_for_char(&self, c: char, families: &[String], fonts: &[FontRun], style: Style) -> FontRun {
        let has = |f: &FontRun| f.face.face.glyph_index(c).is_some();
        if c == ' ' || c.is_control() {
            return fonts[0];
        }
        if let Some(f) = fonts.iter().find(|f| has(f)) {
            return *f;
        }
        let standard_style = style.weight >= BOLD_THRESHOLD || style.italic;
        let regular_families = families.iter().filter(|_| standard_style).map(String::as_str);
        regular_families
            .chain(SYSTEM_FALLBACK.iter().copied())
            .filter_map(|family| self.select_face(family, REGULAR))
            .map(|f| f.synthesized(style))
            .find(has)
            .unwrap_or(fonts[0])
    }

    /// The first installed family `family` stands for, and its face for `style`.
    fn select_family(&self, family: &str, style: Style) -> Option<(String, FontRun)> {
        resolve_family(family)
            .into_iter()
            .find_map(|name| self.select_face(name, style).map(|f| (name.to_string(), f)))
    }

    fn select_face(&self, family: &str, style: Style) -> Option<FontRun> {
        let key = (family.to_string(), style);
        if let Some(f) = self.selected.lock().unwrap().get(&key) {
            return *f;
        }
        let f = self.match_face(family, style);
        self.selected.lock().unwrap().insert(key, f);
        f
    }

    /// CSS font matching within one family (CSS Fonts 4 §5.2), plus Blink's synthetic bold and
    /// italic when the chosen face lacks them.
    fn match_face(&self, family: &str, style: Style) -> Option<FontRun> {
        let is_italic = |f: &fontdb::FaceInfo| f.style != fontdb::Style::Normal;
        let candidates: Vec<&fontdb::FaceInfo> = self
            .db
            .faces()
            .filter(|f| f.families.iter().any(|(n, _)| n.eq_ignore_ascii_case(family)))
            .filter(|f| f.stretch == fontdb::Stretch::Normal)
            .collect();
        let same_slope = candidates.iter().any(|f| is_italic(f) == style.italic);
        let best = candidates
            .into_iter()
            .filter(|f| !same_slope || is_italic(f) == style.italic)
            .min_by_key(|f| weight_rank(style.weight, f.weight.0))?;
        let face = self.load(best.id)?;
        Some(FontRun { face, synthetic_bold: false, synthetic_italic: false }.synthesized(style))
    }

    fn load(&self, id: fontdb::ID) -> Option<&'static LoadedFace> {
        let mut loaded = self.loaded.lock().unwrap();
        *loaded.entry(id).or_insert_with(|| {
            let (source, index) = self.db.face_source(id)?;
            let data: Vec<u8> = match source {
                fontdb::Source::File(path) => std::fs::read(path).ok()?,
                fontdb::Source::Binary(b) | fontdb::Source::SharedFile(_, b) => (*b).as_ref().to_vec(),
            };
            // The measurer lives for the whole process, so its fonts may too.
            let data: &'static [u8] = Box::leak(data.into_boxed_slice());
            let face = rustybuzz::Face::from_slice(data, index)?;
            let info = self.db.face(id)?;
            let (ascender, descender) = skia_ascender_descender(&face);
            Some(&*Box::leak(Box::new(LoadedFace {
                face,
                data,
                index,
                weight: info.weight.0,
                italic: info.style != fontdb::Style::Normal,
                ascender,
                descender,
            })))
        })
    }
}

impl FontRun {
    fn synthesized(self, style: Style) -> FontRun {
        FontRun {
            face: self.face,
            synthetic_bold: style.weight >= BOLD_THRESHOLD && self.face.weight < BOLD_THRESHOLD,
            synthetic_italic: style.italic && !self.face.italic,
        }
    }

    /// Blink's rounded ascent and descent (`FontMetrics::AscentDescentWithHacks`) of Skia's
    /// float metrics.
    fn ascent_descent(&self, scale: &Scale) -> (f32, f32) {
        let upem = self.face.face.units_per_em() as f32;
        let ascent = -(self.face.ascender as f32) / upem * scale.size;
        let descent = -(self.face.descender as f32) / upem * scale.size;
        ((-ascent + 0.5).floor(), (descent + 0.5).floor())
    }
}

/// Skia's `generateFontMetrics`: OS/2 typo metrics if `USE_TYPO_METRICS` is set, else FreeType's
/// `face->ascender`/`descender` (hhea, else OS/2 typo, else OS/2 win).
fn skia_ascender_descender(face: &ttf_parser::Face) -> (i32, i32) {
    let os2 = face.tables().os2;
    if let Some(os2) = os2
        && os2.use_typographic_metrics()
    {
        return (os2.typographic_ascender() as i32, os2.typographic_descender() as i32);
    }
    let hhea = face.tables().hhea;
    if hhea.ascender != 0 || hhea.descender != 0 {
        return (hhea.ascender as i32, hhea.descender as i32);
    }
    match os2 {
        Some(os2) if os2.typographic_ascender() != 0 || os2.typographic_descender() != 0 => {
            (os2.typographic_ascender() as i32, os2.typographic_descender() as i32)
        }
        Some(os2) => (os2.windows_ascender() as i32, -(os2.windows_descender() as i32)),
        None => (0, 0),
    }
}

/// A glyph of laid-out text, for backends that draw text themselves (the debug raster
/// backend): its face, and where and how big Chrome would put it.
#[derive(Clone, Copy)]
pub struct PlacedGlyph {
    pub face: &'static ttf_parser::Face<'static>,
    /// The font file and the face's index in it.
    pub font_data: &'static [u8],
    pub face_index: u32,
    /// Blink's effective font size (px).
    pub size: f32,
    pub glyph_id: ttf_parser::GlyphId,
    /// The glyph origin relative to the text origin (the baseline start), in px, y down.
    pub x: f64,
    pub y: f64,
    /// px per font unit.
    pub scale: f64,
    /// Blink synthesizes the style the face lacks: skew x by y / 4, embolden by 1/24 em.
    pub synthetic_italic: bool,
    pub synthetic_bold: bool,
}

impl TextMeasurer {
    /// The glyphs of `text` as [`TextMeasurer::measure`] lays them out (same white-space
    /// collapsing, font selection, fallback and advances).
    pub fn layout(&self, text: &str, font: &CssFont) -> Vec<PlacedGlyph> {
        self.place(&collapse_white_space(text), font, false).0
    }

    /// The glyphs of canvas `fillText(text)`. Canvas text keeps its white space (each
    /// white-space character becomes a space) and goes through Blink's `CachingWordShaper`:
    /// with the default `fontKerning` and `textRendering` each word and each space is shaped on
    /// its own, so kerning pairs with a space (Times New Roman's ` A`, ` T`, ...) do not apply.
    pub fn canvas_layout(&self, text: &str, font: &CssFont) -> Vec<PlacedGlyph> {
        self.place(&canvas_white_space(text), font, true).0
    }

    /// Shapes `text` (white space already handled) as one run or word by word; returns the
    /// glyphs and the pen position after them (16.16 px).
    fn place(&self, text: &str, font: &CssFont, by_word: bool) -> (Vec<PlacedGlyph>, i64) {
        let size = effective_size(font.size_px());
        if text.is_empty() || size.is_nan() || size <= 0.0 {
            return (Vec::new(), 0);
        }
        let style = Style { weight: parse_weight(&font.weight), italic: is_italic(&font.style) };
        let mut families = Vec::new();
        let mut fonts = Vec::new();
        for family in parse_family_list(&font.family) {
            if let Some((name, f)) = self.select_family(&family, style) {
                families.push(name);
                fonts.push(f);
            }
        }
        if fonts.is_empty() {
            let Some((name, f)) = self.select_family(STANDARD_FAMILY, style) else { return (Vec::new(), 0) };
            families.push(name);
            fonts.push(f);
        }
        let scale = Scale::new(size);

        let mut glyphs = Vec::new();
        let mut pen = 0i64;
        let words = if by_word { blink_words(text) } else { vec![text] };
        for word in words {
            for (run_font, run_text) in self.segment(word, &families, &fonts, style) {
                let face = &run_font.face.face;
                let upem = face.units_per_em() as i64;
                let ft_scale = scale.ft_scale(upem);
                let mut buffer = rustybuzz::UnicodeBuffer::new();
                buffer.push_str(run_text);
                let shaped = rustybuzz::shape(face, &[], buffer);
                for (info, pos) in shaped.glyph_infos().iter().zip(shaped.glyph_positions()) {
                    let gid = ttf_parser::GlyphId(info.glyph_id as u16);
                    let hmtx = face.glyph_hor_advance(gid).unwrap_or(0) as i64;
                    let advance = ft_mul_div(hmtx, ft_scale, 64) + scale.hb_units(pos.x_advance as i64 - hmtx, upem);
                    let ttf: &'static ttf_parser::Face<'static> = &run_font.face.face;
                    glyphs.push(PlacedGlyph {
                        face: ttf,
                        font_data: run_font.face.data,
                        face_index: run_font.face.index,
                        size,
                        glyph_id: gid,
                        x: (pen + scale.hb_units(pos.x_offset as i64, upem)) as f64 / 65536.0,
                        y: -(scale.hb_units(pos.y_offset as i64, upem) as f64 / 65536.0),
                        scale: f64::from(size) / upem as f64,
                        synthetic_italic: run_font.synthetic_italic,
                        synthetic_bold: run_font.synthetic_bold,
                    });
                    pen += advance;
                }
            }
        }
        (glyphs, pen)
    }
}

/// Canvas text (`CanvasRenderingContext2D`'s space normalization): each white-space character
/// becomes a space, nothing collapses.
fn canvas_white_space(text: &str) -> String {
    text.chars().map(|c| if matches!(c, '\t' | '\n' | '\r' | '\u{c}') { ' ' } else { c }).collect()
}

/// Blink's `CachingWordShapeIterator::NextWordEndIndex`: a space or tab is a word of its own,
/// as is each CJK ideograph; other characters run until one of those.
fn blink_words(text: &str) -> Vec<&str> {
    let is_delimiter = |c: char| c == ' ' || c == '\t';
    let mut words = Vec::new();
    let mut rest = text;
    while let Some(first) = rest.chars().next() {
        let end = if is_delimiter(first) || is_cjk_ideograph_or_symbol(first) {
            first.len_utf8()
        } else {
            rest.char_indices()
                .skip(1)
                .find(|&(_, c)| is_delimiter(c) || is_cjk_ideograph_or_symbol(c))
                .map_or(rest.len(), |(i, _)| i)
        };
        words.push(&rest[..end]);
        rest = &rest[end..];
    }
    words
}

/// The main ranges of Blink's `Character::IsCJKIdeographOrSymbol` (ideographs, radicals, CJK
/// punctuation, kana, full-width forms). DIVERGENCE: Blink keeps marks, emoji modifiers and
/// script-less CJK symbols with the ideograph before them; that only matters for kerning across
/// them, which CJK fonts do not do by default.
fn is_cjk_ideograph_or_symbol(c: char) -> bool {
    matches!(c as u32,
        0x2E80..=0x2FDF | 0x2FF0..=0x31FF | 0x3200..=0x33FF | 0x3400..=0x4DBF | 0x4E00..=0x9FFF
        | 0xF900..=0xFAFF | 0xFE30..=0xFE4F | 0xFF00..=0xFFEF | 0x20000..=0x3FFFD)
}

/// The size-dependent fixed-point factors.
struct Scale {
    /// Blink's effective font size (px).
    size: f32,
    /// FreeType's char size in 26.6.
    size_26_6: i64,
    /// `hb_font_t` scale (16.16).
    hb_scale: i64,
}

impl Scale {
    fn new(size: f32) -> Scale {
        Scale { size, size_26_6: (size * 64.0) as i64, hb_scale: (size * 65536.0) as i64 }
    }

    /// FreeType `x_scale`: `FT_DivFix(size_26_6, upem)`.
    fn ft_scale(&self, upem: i64) -> i64 {
        ((self.size_26_6 << 16) + (upem >> 1)) / upem
    }

    /// HarfBuzz `em_mult`: font units to 16.16 at the `hb_font_t` scale.
    fn hb_units(&self, v: i64, upem: i64) -> i64 {
        let mult = (self.hb_scale << 16) / upem;
        (v * mult + 32768) >> 16
    }
}

/// `FT_MulDiv` (rounding, sign-symmetric).
fn ft_mul_div(a: i64, b: i64, c: i64) -> i64 {
    let v = (a.abs() * b.abs() + c / 2) / c;
    if (a < 0) != (b < 0) { -v } else { v }
}

/// `FT_MulFix`: `a * b / 0x10000`, rounding half away from zero.
fn ft_mul_fix(a: i64, b: i64) -> i64 {
    let v = (a.abs() * b.abs() + 0x8000) >> 16;
    if (a < 0) != (b < 0) { -v } else { v }
}

#[derive(Default)]
struct Layout {
    /// Pen position in 16.16 px.
    pen: i64,
    ink: Vec<Ink>,
}

/// Ink box of one glyph in text coordinates (y down).
struct Ink {
    left: f32,
    right: f32,
    top: f32,
    bottom: f32,
}

impl Layout {
    fn shape(&mut self, font: FontRun, text: &str, scale: &Scale) {
        let face = &font.face.face;
        let upem = face.units_per_em() as i64;
        let ft_scale = scale.ft_scale(upem);
        let mut buffer = rustybuzz::UnicodeBuffer::new();
        buffer.push_str(text);
        let glyphs = rustybuzz::shape(face, &[], buffer);
        for (info, pos) in glyphs.glyph_infos().iter().zip(glyphs.glyph_positions()) {
            let gid = ttf_parser::GlyphId(info.glyph_id as u16);
            let hmtx = face.glyph_hor_advance(gid).unwrap_or(0) as i64;
            let advance =
                ft_mul_div(hmtx, ft_scale, 64) + scale.hb_units(pos.x_advance as i64 - hmtx, upem);
            if let Some(b) = glyph_bounds(font, gid, ft_scale) {
                let x = (self.pen + scale.hb_units(pos.x_offset as i64, upem)) as f32 / 65536.0;
                let y = scale.hb_units(pos.y_offset as i64, upem) as f32 / 65536.0;
                self.ink.push(Ink {
                    left: x + b.left as f32,
                    right: x + b.right as f32,
                    top: b.top as f32 - y,
                    bottom: b.bottom as f32 - y,
                });
            }
            self.pen += advance;
        }
    }
}

/// Whole-pixel glyph bounds (y down), as Skia's `SkGlyph` rect.
struct PixelBounds {
    left: i64,
    right: i64,
    top: i64,
    bottom: i64,
}

fn glyph_bounds(font: FontRun, gid: ttf_parser::GlyphId, ft_scale: i64) -> Option<PixelBounds> {
    struct Points(Vec<(f32, f32)>);
    impl ttf_parser::OutlineBuilder for Points {
        fn move_to(&mut self, x: f32, y: f32) {
            self.0.push((x, y));
        }
        fn line_to(&mut self, x: f32, y: f32) {
            self.0.push((x, y));
        }
        fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
            self.0.extend([(x1, y1), (x, y)]);
        }
        fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
            self.0.extend([(x1, y1), (x2, y2), (x, y)]);
        }
        fn close(&mut self) {}
    }
    let face = &font.face.face;
    let mut points = Points(Vec::new());
    face.outline_glyph(gid, &mut points)?;
    // FreeType places TrueType outlines so that their left edge is at the hmtx side bearing,
    // whatever the glyf bounding box says.
    let shift = match (face.tables().glyf, face.glyph_bounding_box(gid), face.glyph_hor_side_bearing(gid)) {
        (Some(_), Some(bbox), Some(lsb)) => ft_mul_fix(bbox.x_min as i64 - lsb as i64, ft_scale),
        _ => 0,
    };
    let (mut x_min, mut x_max, mut y_min, mut y_max) = (i64::MAX, i64::MIN, i64::MAX, i64::MIN);
    for &(x, y) in &points.0 {
        let x = ft_mul_fix(x.round() as i64, ft_scale) - shift;
        let y = ft_mul_fix(y.round() as i64, ft_scale);
        // Synthetic italic: Skia's skewX of -1/4 becomes FreeType's transform x += y / 4.
        let x = if font.synthetic_italic { x + ft_mul_fix(y, 0x4000) } else { x };
        x_min = x_min.min(x);
        x_max = x_max.max(x);
        y_min = y_min.min(y);
        y_max = y_max.max(y);
    }
    if x_min >= x_max || y_min >= y_max {
        return None;
    }
    if font.synthetic_bold {
        // Skia emboldens by 1/24 em (FT_Outline_Embolden); growing evenly on all sides fits
        // the goldens best.
        let half = ft_mul_fix(face.units_per_em() as i64, ft_scale) / 48;
        (x_min, x_max, y_min, y_max) = (x_min - half, x_max + half, y_min - half, y_max + half);
    }
    let grid = |v: i64| (v + 32) & !63;
    Some(PixelBounds {
        left: x_min >> 6,
        right: (x_max + 63) >> 6,
        top: -(grid(y_max) >> 6),
        bottom: -(grid(y_min) >> 6),
    })
}

/// Blink's `FontDescription::EffectiveFontSize`.
fn effective_size(px: f64) -> f32 {
    effective_size_f32(px as f32)
}

fn effective_size_f32(px: f32) -> f32 {
    (px * 100.0).floor() / 100.0
}

/// CSS `white-space: normal` on a single line: runs of white space become one space, and the
/// line's leading and trailing spaces are removed.
fn collapse_white_space(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut pending_space = false;
    for c in text.chars() {
        if matches!(c, ' ' | '\t' | '\n' | '\r') {
            pending_space = !out.is_empty();
        } else {
            if pending_space {
                out.push(' ');
                pending_space = false;
            }
            out.push(c);
        }
    }
    out
}

/// The `font-family` list: comma-separated, optionally quoted, case-insensitive.
fn parse_family_list(family: &str) -> Vec<String> {
    family
        .split(',')
        .map(|f| f.trim().trim_matches(|c| c == '"' || c == '\'').trim().to_lowercase())
        .filter(|f| !f.is_empty())
        .collect()
}

/// `bolder`/`lighter` are relative to the parent's `normal`.
fn parse_weight(weight: &str) -> u16 {
    match weight.trim() {
        "bold" | "bolder" => 700,
        "lighter" => 100,
        w => w.parse::<f64>().ok().filter(|w| (1.0..=1000.0).contains(w)).map_or(400, |w| w as u16),
    }
}

fn is_italic(style: &str) -> bool {
    let s = style.trim();
    s == "italic" || s.starts_with("oblique")
}

/// Preference of an available weight for a desired one (CSS Fonts 4 §5.2), lowest first.
fn weight_rank(desired: u16, available: u16) -> (u8, u16) {
    let (d, a) = (desired, available);
    if a == d {
        (0, 0)
    } else if (400..=500).contains(&d) {
        if a > d && a <= 500 {
            (1, a - d)
        } else if a < d {
            (2, d - a)
        } else {
            (3, a - d)
        }
    } else if (d < 400) == (a < d) {
        (1, a.abs_diff(d))
    } else {
        (2, a.abs_diff(d))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Samples of `tests/golden/text/measure.json` that this model misses, all through the
    /// TrueType hinting it does not run (see the module docs):
    /// - height 1-2 px short: vertical hints push `Ä`, Times `(` `)` `[` `}`, `_` and Times `q`
    ///   at 16 px past the rounded outline;
    /// - width off by 1 px: italic hints move Times bold italic `z` (or `s`) horizontally.
    const KNOWN_MISSES: &[(&str, &str, &str, &str, &str)] = &[
        ("Ä", "Arial", "12pt", "normal", "normal"),
        ("Ä", "Arial", "8pt", "bold", "normal"),
        ("Ä", "Arial", "12pt", "bold", "normal"),
        ("Ä", "Arial", "12pt", "normal", "italic"),
        ("Ä", "Arial", "8pt", "bold", "italic"),
        ("Ä", "Arial", "9pt", "bold", "italic"),
        ("Ä", "Arial", "12pt", "bold", "italic"),
        ("_", "Arial", "16px", "normal", "normal"),
        ("_", "Arial", "16px", "normal", "italic"),
        ("(", "Times New Roman", "7.142857142857143pt", "normal", "normal"),
        ("Ä", "Times New Roman", "7.142857142857143pt", "normal", "normal"),
        ("Andante (q = 72)", "Times New Roman", "7.142857142857143pt", "normal", "normal"),
        ("(", "Times New Roman", "8pt", "normal", "normal"),
        ("Andante (q = 72)", "Times New Roman", "8pt", "normal", "normal"),
        ("Ä", "Times New Roman", "9pt", "normal", "normal"),
        ("(", "Times New Roman", "11pt", "normal", "normal"),
        ("Andante (q = 72)", "Times New Roman", "11pt", "normal", "normal"),
        ("q = 120", "Times New Roman", "12pt", "normal", "normal"),
        ("(", "Times New Roman", "12pt", "normal", "normal"),
        ("[1.]", "Times New Roman", "12pt", "normal", "normal"),
        ("Allegro con brio", "Times New Roman", "12pt", "normal", "normal"),
        ("Cmaj7", "Times New Roman", "12pt", "normal", "normal"),
        ("Ä", "Times New Roman", "12pt", "normal", "normal"),
        ("yjgpq", "Times New Roman", "12pt", "normal", "normal"),
        ("Andante (q = 72)", "Times New Roman", "12pt", "normal", "normal"),
        ("(", "Times New Roman", "7pt", "bold", "normal"),
        ("Ä", "Times New Roman", "7pt", "bold", "normal"),
        ("Andante (q = 72)", "Times New Roman", "7pt", "bold", "normal"),
        ("(", "Times New Roman", "7.142857142857143pt", "bold", "normal"),
        ("Ä", "Times New Roman", "7.142857142857143pt", "bold", "normal"),
        ("Andante (q = 72)", "Times New Roman", "7.142857142857143pt", "bold", "normal"),
        ("(", "Times New Roman", "8pt", "bold", "normal"),
        ("Ä", "Times New Roman", "8pt", "bold", "normal"),
        ("Andante (q = 72)", "Times New Roman", "8pt", "bold", "normal"),
        ("q = 120", "Times New Roman", "12pt", "bold", "normal"),
        ("(", "Times New Roman", "12pt", "bold", "normal"),
        ("[1.]", "Times New Roman", "12pt", "bold", "normal"),
        ("Allegro con brio", "Times New Roman", "12pt", "bold", "normal"),
        ("Cmaj7", "Times New Roman", "12pt", "bold", "normal"),
        ("Ä", "Times New Roman", "12pt", "bold", "normal"),
        ("yjgpq", "Times New Roman", "12pt", "bold", "normal"),
        ("Andante (q = 72)", "Times New Roman", "12pt", "bold", "normal"),
        ("Ä", "Times New Roman", "6pt", "normal", "italic"),
        ("(", "Times New Roman", "8pt", "normal", "italic"),
        ("Andante (q = 72)", "Times New Roman", "8pt", "normal", "italic"),
        ("(", "Times New Roman", "11pt", "normal", "italic"),
        ("Andante (q = 72)", "Times New Roman", "11pt", "normal", "italic"),
        ("(", "Times New Roman", "12pt", "normal", "italic"),
        ("Andante (q = 72)", "Times New Roman", "12pt", "normal", "italic"),
        ("Ä", "Times New Roman", "6pt", "bold", "italic"),
        ("(", "Times New Roman", "8pt", "bold", "italic"),
        ("[1.]", "Times New Roman", "8pt", "bold", "italic"),
        ("sfz", "Times New Roman", "8pt", "bold", "italic"),
        ("Ä", "Times New Roman", "8pt", "bold", "italic"),
        ("Andante (q = 72)", "Times New Roman", "8pt", "bold", "italic"),
        ("sfz", "Times New Roman", "16pt", "bold", "italic"),
        (")", "Times New Roman", "16px", "normal", "normal"),
        ("_", "Times New Roman", "16px", "normal", "normal"),
        ("q", "Times New Roman", "16px", "normal", "normal"),
        ("}", "Times New Roman", "16px", "normal", "normal"),
        (")", "Times New Roman", "16px", "bold", "normal"),
        ("_", "Times New Roman", "16px", "bold", "normal"),
        ("q", "Times New Roman", "16px", "bold", "normal"),
        ("}", "Times New Roman", "16px", "bold", "normal"),
        (")", "Times New Roman", "16px", "normal", "italic"),
        ("_", "Times New Roman", "16px", "normal", "italic"),
        ("}", "Times New Roman", "16px", "normal", "italic"),
        ("(", "times", "12pt", "normal", "italic"),
        ("(", "Serif", "15pt", "normal", "italic"),
    ];

    /// Canvas `measureText(text).width` from headless Chrome (OSMD's label measurement).
    #[test]
    fn advance_width_matches_chrome_canvas() {
        if !reference_fonts_installed() {
            return;
        }
        let cases = [
            ("normal", "normal", "'Times New Roman'", "Untitled Score", 116.083984375),
            ("normal", "normal", "'Times New Roman'", "Piano", 45.556640625),
            ("normal", "bold", "'Times New Roman'", "Allegro moderato", 150.146484375),
            ("italic", "normal", "'Times New Roman'", "cresc.", 46.455078125),
            ("normal", "normal", "'Times New Roman'", "F\u{fc}-\u{df}e  da", 75.537109375),
            ("normal", "normal", "'Arial'", "Composer Name 1", 167.841796875),
            ("italic", "bold", "'Times New Roman'", "dolce espressivo", 131.630859375),
            ("normal", "normal", "'Times New Roman'", " lead", 38.310546875),
            ("normal", "normal", "'Times New Roman'", "Un poco Adagio", 132.197265625),
            ("normal", "bold", "'Times New Roman'", "OSMD Function Test - All", 223.720703125),
            ("italic", "normal", "'Arial'", "Wolfgang Amadeus Mozart", 241.220703125),
            ("normal", "normal", "'Times New Roman'", "\u{62d4}\u{8403}", 39.999969482421875),
        ];
        let m = TextMeasurer::shared();
        for (style, weight, family, text, width) in cases {
            let font = CssFont { family: family.into(), size: "20px".into(), weight: weight.into(), style: style.into() };
            assert_eq!(m.advance_width(text, &font), width, "{text:?} {style} {weight} {family}");
        }
    }

    fn reference_fonts_installed() -> bool {
        let m = TextMeasurer::shared();
        ["arial", "times new roman", "noto sans", "dejavu sans", "noto sans cjk kr"]
            .iter()
            .all(|f| m.match_face(f, REGULAR).is_some())
    }

    #[test]
    fn matches_chrome_calibration_goldens() {
        if !reference_fonts_installed() {
            eprintln!("skipped: the goldens need Arial, Times New Roman, Noto Sans, DejaVu Sans and Noto Sans CJK");
            return;
        }
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/golden/text/measure.json");
        let golden: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let measurer = TextMeasurer::shared();
        let mut failures = Vec::new();
        let mut max_error = 0f64;
        let mut known = 0;
        for sample in golden["measures"].as_array().unwrap() {
            let s = |i: usize| sample[i].as_str().unwrap();
            let n = |i: usize| sample[i].as_f64().unwrap();
            let font = CssFont { family: s(1).into(), size: s(2).into(), weight: s(3).into(), style: s(4).into() };
            let got = measurer.measure(s(0), &font);
            let ok = (got.width - n(7)).abs() <= 1e-3 && got.height == n(8);
            if KNOWN_MISSES.contains(&(s(0), s(1), s(2), s(3), s(4))) {
                known += 1;
                assert!((got.width - n(7)).abs() <= 1.0 + 1e-3 && (got.height - n(8)).abs() <= 2.0, "{sample}: {got:?}");
                continue;
            }
            max_error = max_error.max((got.width - n(7)).abs());
            if !ok {
                failures.push(format!("{sample}: got {got:?}"));
            }
        }
        assert_eq!(known, KNOWN_MISSES.len(), "a known miss is no longer in the goldens");
        assert!(failures.is_empty(), "{} mismatches:\n{}", failures.len(), failures.join("\n"));
        assert!(max_error <= 1e-3, "max width error {max_error}");
    }

    #[test]
    fn collapses_white_space() {
        assert_eq!(collapse_white_space("  a \t\n b  "), "a b");
        assert_eq!(collapse_white_space(" \t "), "");
        assert_eq!(collapse_white_space("a\u{a0}b"), "a\u{a0}b");
    }

    #[test]
    fn effective_size_floors_to_hundredths() {
        assert_eq!(effective_size(40.0 / 3.0), 13.33);
        assert_eq!(effective_size(9.25), 9.25);
    }

    #[test]
    fn parses_family_lists() {
        assert_eq!(parse_family_list("\"Times New Roman\", 'Arial' ,serif"), ["times new roman", "arial", "serif"]);
    }
}
