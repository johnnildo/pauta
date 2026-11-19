//! Port of `src/multimeasurerest.js` (VexFlow 1.2.93 + OSMD VexFlowPatch, which subtracts the
//! end barline's padding).
//!
//! A plain struct owned by the caller; `stave` is the id `setStave` was given.

use std::cell::Cell;

use crate::element::Element;
use crate::glyph::Glyph;
use crate::render_context::RenderContext;
use crate::stavemodifier::{Position, StaveModifierKind};
use crate::tables;
use crate::timesignature::TimeSignature;
use crate::vf::{StaveId, Vf};

/// `render_options`. NaN is `undefined` (JS only tests these with `isNaN`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MultiMeasureRestRenderOptions {
    /// Show the number of measures or not.
    pub show_number: bool,
    /// Staff line of the number.
    pub number_line: f64,
    /// Size of the number glyphs (as TimeSignature).
    pub number_glyph_point: f64,
    /// Left padding from the stave x.
    pub padding_left: f64,
    /// Right padding from the stave end.
    pub padding_right: f64,
    /// Staff line of the rest line or symbols.
    pub line: f64,
    /// Spacing between staff lines, for the serif height and the 2- and 4-bar symbols.
    pub spacing_between_lines_px: f64,
    pub line_thickness: f64,
    pub serif_thickness: f64,
    /// Rest symbols instead of the H-shaped line.
    pub use_symbols: bool,
    pub symbol_spacing: f64,
    /// Size of the 1-bar (semibreve) rest glyph, as NoteHead.
    pub semibrave_rest_glyph_scale: f64,
}

impl Default for MultiMeasureRestRenderOptions {
    fn default() -> Self {
        MultiMeasureRestRenderOptions {
            show_number: true,
            number_line: -0.5,
            number_glyph_point: 40.0,
            padding_left: f64::NAN,
            padding_right: f64::NAN,
            line: 2.0,
            spacing_between_lines_px: 10.0,
            line_thickness: f64::NAN,
            serif_thickness: 2.0,
            use_symbols: false,
            symbol_spacing: f64::NAN,
            semibrave_rest_glyph_scale: tables::DEFAULT_NOTATION_FONT_SCALE,
        }
    }
}

/// `xs`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Xs {
    pub left: f64,
    pub right: f64,
}

/// What `get_semibrave_rest()` caches: metrics of a whole-rest NoteHead.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SemibraveRest {
    pub glyph_font_scale: f64,
    pub glyph_code: &'static str,
    pub width: f64,
}

thread_local! {
    /// The module-level cache of multimeasurerest.js: only the first call builds the NoteHead,
    /// so only it draws Element ids.
    static SEMIBRAVE_REST: Cell<Option<SemibraveRest>> = const { Cell::new(None) };
}

/// `get_semibrave_rest()`: `new NoteHead({ duration: 'w', note_type: 'r' })` read for its glyph
/// scale, code and width.
///
/// TODO(port): build a `notehead::NoteHead` once notehead.js is ported. Until then this draws
/// the same two Element ids its constructor does (the NoteHead, then the Glyph that
/// `getWidth` builds) and reads the same tables.
pub fn get_semibrave_rest() -> SemibraveRest {
    if let Some(r) = SEMIBRAVE_REST.with(Cell::get) {
        return r;
    }
    let _notehead_id = Element::new_id();
    let glyph = tables::get_glyph_props("w", Some("r"))
        .expect("whole rest duration")
        .expect("whole rest glyph");
    let glyph_font_scale = tables::DEFAULT_NOTATION_FONT_SCALE;
    let r = SemibraveRest {
        glyph_font_scale,
        glyph_code: glyph.code_head.expect("whole rest code_head"),
        width: glyph.get_width(Some(glyph_font_scale)),
    };
    SEMIBRAVE_REST.with(|c| c.set(Some(r)));
    r
}

#[derive(Clone, Debug, PartialEq)]
pub struct MultiMeasureRest {
    pub element: Element,
    pub render_options: MultiMeasureRestRenderOptions,
    pub number_of_measures: f64,
    pub xs: Xs,
    pub stave: Option<StaveId>,
}

impl MultiMeasureRest {
    /// `new MultiMeasureRest(number_of_measures, options)`; callers merge their options into
    /// `MultiMeasureRestRenderOptions::default()`.
    pub fn new(number_of_measures: f64, render_options: MultiMeasureRestRenderOptions) -> MultiMeasureRest {
        let element = Element::with_type("MultiMeasureRest");
        MultiMeasureRest {
            element,
            render_options,
            number_of_measures,
            xs: Xs { left: f64::NAN, right: f64::NAN },
            stave: None,
        }
    }

    pub fn get_xs(&self) -> Xs {
        self.xs
    }

    pub fn set_stave(&mut self, stave: StaveId) -> &mut Self {
        self.stave = Some(stave);
        self
    }

    pub fn get_stave(&self) -> Option<StaveId> {
        self.stave
    }

    fn stave_id(&self) -> StaveId {
        self.stave.expect("multimeasurerest.js: no stave set")
    }

    /// Leaves a `save()` without `restore()` on the context, as JS does.
    pub fn draw_line(&self, vf: &Vf, ctx: &mut dyn RenderContext, mut left: f64, mut right: f64, sbl: f64) {
        let y = vf[self.stave_id()].get_y_for_line(self.render_options.line);
        let padding = (right - left) * 0.1;

        left += padding;
        right -= padding;

        let serif_thickness = self.render_options.serif_thickness;
        let serif_height = sbl;
        let mut line_thickness_half = sbl * 0.25;
        if !self.render_options.line_thickness.is_nan() {
            line_thickness_half = self.render_options.line_thickness * 0.5;
        }

        ctx.save();
        ctx.begin_path();
        ctx.move_to(left, y - serif_height);
        ctx.line_to(left + serif_thickness, y - serif_height);
        ctx.line_to(left + serif_thickness, y - line_thickness_half);
        ctx.line_to(right - serif_thickness, y - line_thickness_half);
        ctx.line_to(right - serif_thickness, y - serif_height);
        ctx.line_to(right, y - serif_height);
        ctx.line_to(right, y + serif_height);
        ctx.line_to(right - serif_thickness, y + serif_height);
        ctx.line_to(right - serif_thickness, y + line_thickness_half);
        ctx.line_to(left + serif_thickness, y + line_thickness_half);
        ctx.line_to(left + serif_thickness, y + serif_height);
        ctx.line_to(left, y + serif_height);
        ctx.close_path();
        ctx.fill();
    }

    pub fn draw_symbols(&self, vf: &Vf, ctx: &mut dyn RenderContext, left: f64, right: f64, sbl: f64) {
        let n4 = (self.number_of_measures / 4.0).floor();
        let n = self.number_of_measures % 4.0;
        let n2 = (n / 2.0).floor();
        let n1 = n % 2.0;

        let semibrave_rest = get_semibrave_rest();
        let semibrave_rest_width =
            semibrave_rest.width * (self.render_options.semibrave_rest_glyph_scale / semibrave_rest.glyph_font_scale);
        let glyph2_width = semibrave_rest_width * 0.5;
        let glyph2_height = sbl;
        let glyph1_width = semibrave_rest_width;

        let mut spacing = semibrave_rest_width * 1.35;
        if !self.render_options.symbol_spacing.is_nan() {
            spacing = self.render_options.symbol_spacing;
        }

        let width = (n4 * glyph2_width) + (n2 * glyph2_width) + (n1 * glyph1_width) + ((n4 + n2 + n1 - 1.0) * spacing);
        let mut x = left + ((right - left) * 0.5) - (width * 0.5);
        let stave = &vf[self.stave_id()];
        let y_top = stave.get_y_for_line(self.render_options.line - 1.0);
        let y_middle = stave.get_y_for_line(self.render_options.line);
        let y_bottom = stave.get_y_for_line(self.render_options.line + 1.0);

        ctx.save();
        ctx.set_stroke_style("none");
        ctx.set_line_width(0.0);

        let mut i = 0.0;
        while i < n4 {
            ctx.fill_rect(x, y_middle - glyph2_height, glyph2_width, glyph2_height);
            ctx.fill_rect(x, y_bottom - glyph2_height, glyph2_width, glyph2_height);
            x += glyph2_width + spacing;
            i += 1.0;
        }
        let mut i = 0.0;
        while i < n2 {
            ctx.fill_rect(x, y_middle - glyph2_height, glyph2_width, glyph2_height);
            x += glyph2_width + spacing;
            i += 1.0;
        }
        let mut i = 0.0;
        while i < n1 {
            Glyph::render_glyph(ctx, x, y_top, self.render_options.semibrave_rest_glyph_scale, semibrave_rest.glyph_code);
            x += glyph1_width + spacing;
            i += 1.0;
        }

        ctx.restore();
    }

    pub fn draw(&mut self, vf: &mut Vf, ctx: &mut dyn RenderContext) {
        self.element.set_rendered(true);

        let sid = self.stave_id();
        let sbl = self.render_options.spacing_between_lines_px;

        let stave = &mut vf[sid];
        let mut left = stave.get_note_start_x();
        let mut right = stave.get_note_end_x();

        let mut mods = std::mem::take(&mut stave.modifiers);
        let beg_modifiers = stave_modifiers_at(&mods, Position::Begin);
        if beg_modifiers.len() == 1 && mods[beg_modifiers[0]].get_category() == "barlines" {
            left -= mods[beg_modifiers[0]].get_width(stave);
        }
        // VexFlowPatch: getNoteEndX() does not include the end barline's width.
        let end_modifiers = stave_modifiers_at(&mods, Position::End);
        if !end_modifiers.is_empty() && mods[end_modifiers[0]].get_category() == "barlines" {
            right -= mods[end_modifiers[0]].get_padding(stave, None);
        }
        stave.modifiers = mods;

        if !self.render_options.padding_left.is_nan() {
            left = stave.get_x() + self.render_options.padding_left;
        }

        if !self.render_options.padding_right.is_nan() {
            right = stave.get_x() + stave.get_width() - self.render_options.padding_right;
        }

        self.xs.left = left;
        self.xs.right = right;

        if self.render_options.use_symbols {
            self.draw_symbols(vf, ctx, left, right, sbl);
        } else {
            self.draw_line(vf, ctx, left, right, sbl);
        }

        if self.render_options.show_number {
            let time_spec = format!("/{}", crate::vex::js_number_to_string(self.number_of_measures));
            let mut time_sig =
                TimeSignature::new(None, None, Some(false)).expect("a TimeSignature without spec cannot fail");
            let StaveModifierKind::TimeSignature(t) = &mut time_sig.kind else { unreachable!() };
            t.point = self.render_options.number_glyph_point;
            t.set_time_sig(&time_spec).unwrap_or_else(|e| panic!("multimeasurerest.js draw: {e}"));
            let glyph_width = t.time_sig.as_ref().expect("just set").get_metrics().width;
            t.bottom_line = self.render_options.number_line;
            time_sig.x = left + ((right - left) * 0.5) - (glyph_width * 0.5);
            TimeSignature::draw(&mut time_sig, &vf[sid], ctx);
        }
    }
}

/// `stave.getModifiers(position)` on a modifier list taken out of its stave.
fn stave_modifiers_at(mods: &[crate::stavemodifier::StaveModifier], position: Position) -> Vec<usize> {
    (0..mods.len()).filter(|&i| mods[i].get_position() == position).collect()
}
