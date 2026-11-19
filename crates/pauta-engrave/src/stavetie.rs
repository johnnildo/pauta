//! Port of `src/stavetie.js` (VexFlow 1.2.93 + OSMD VexFlowPatch). A plain struct owned by the
//! caller.
//!
//! TabTie and TabSlide (`tabtie.rs`, `tabslide.rs`) are this struct with another [`TieKind`]:
//! their constructors return a `StaveTie` and `draw` / `render_tie` dispatch on the kind.
//!
//! Left out: `setAttribute('el', ...)` (the SVG group element). JS also keeps the font in
//! `render_options.font`, aliased by `this.font` until `setFont`; only [`StaveTie::font`] is
//! kept (nothing reads the other).
//!
//! DIVERGENCE: an empty index list counts as absent and becomes `[0]` ([`TieNotes`] has no
//! `undefined`); JS keeps an explicit `[]` and draws nothing.

use crate::element::Element;
use crate::note::{Note, NoteKind};
use crate::render_context::RenderContext;
use crate::stavenote::StaveNote;
use crate::vex::{self, RuntimeError};
use crate::vf::{NoteId, Vf};

/// The `notes` struct of `new StaveTie(notes, text)`. An empty index list is JS's absent one
/// (`[0]`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TieNotes {
    pub first_note: Option<NoteId>,
    pub last_note: Option<NoteId>,
    pub first_indices: Vec<usize>,
    pub last_indices: Vec<usize>,
}

/// The tie's font (`{ family, size, style }`). `family` is `None` where JS leaves it
/// `undefined` (TabSlide's `setFont({ font: 'Times', ... })`).
#[derive(Clone, Debug, PartialEq)]
pub struct TieFont {
    pub family: Option<String>,
    pub size: f64,
    pub style: String,
}

/// `render_options` (without `font`, see the module docs).
#[derive(Clone, Debug, PartialEq)]
pub struct StaveTieRenderOptions {
    /// Curve control point 1.
    pub cp1: f64,
    /// Curve control point 2.
    pub cp2: f64,
    pub text_shift_x: f64,
    pub first_x_shift: f64,
    pub last_x_shift: f64,
    pub y_shift: f64,
    pub tie_spacing: f64,
}

/// The JS class of the tie.
#[derive(Clone, Debug, PartialEq)]
pub enum TieKind {
    Stave,
    /// `TabTie`: always face up, own control points.
    Tab,
    /// `TabSlide` (a TabTie drawn as a straight line).
    Slide { slide_direction: f64 },
}

/// The `params` of `renderTie`.
#[derive(Clone, Copy, Debug)]
pub struct TieParams<'a> {
    pub first_x_px: f64,
    pub last_x_px: f64,
    pub first_ys: &'a [f64],
    pub last_ys: &'a [f64],
    pub direction: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StaveTie {
    pub element: Element,
    pub kind: TieKind,
    pub first_note: Option<NoteId>,
    pub first_indices: Vec<usize>,
    pub last_note: Option<NoteId>,
    pub last_indices: Vec<usize>,
    pub text: Option<String>,
    /// `setDirection`; `None` (or 0) follows the stems.
    pub direction: Option<f64>,
    pub render_options: StaveTieRenderOptions,
    pub font: TieFont,
}

/// `note.getTieRightX()` (StaveNote and TabNote have it).
pub fn tie_right_x(vf: &Vf, note: NoteId) -> f64 {
    let n = &vf[note];
    match n.kind {
        NoteKind::Stave(_) => StaveNote::get_tie_right_x(n, vf),
        NoteKind::Tab(_) => crate::tabnote::TabNote::get_tie_right_x(n, vf),
        _ => panic!("note.getTieRightX is not a function ({})", n.element.attrs.type_),
    }
}

/// `note.getTieLeftX()` (StaveNote and TabNote have it).
pub fn tie_left_x(vf: &Vf, note: NoteId) -> f64 {
    let n = &vf[note];
    match n.kind {
        NoteKind::Stave(_) => StaveNote::get_tie_left_x(n, vf),
        NoteKind::Tab(_) => crate::tabnote::TabNote::get_tie_left_x(n, vf),
        _ => panic!("note.getTieLeftX is not a function ({})", n.element.attrs.type_),
    }
}

impl StaveTie {
    /// `new StaveTie(notes, text)`. Panics where JS throws (no note at all, index lists of
    /// different lengths); see [`StaveTie::try_new`].
    pub fn new(notes: TieNotes, text: Option<&str>) -> StaveTie {
        StaveTie::try_new(notes, text).unwrap_or_else(|e| panic!("new StaveTie: {e}"))
    }

    pub fn try_new(notes: TieNotes, text: Option<&str>) -> vex::Result<StaveTie> {
        let element = Element::with_type("StaveTie");
        let mut tie = StaveTie {
            element,
            kind: TieKind::Stave,
            first_note: None,
            first_indices: Vec::new(),
            last_note: None,
            last_indices: Vec::new(),
            text: text.map(str::to_string),
            direction: None,
            render_options: StaveTieRenderOptions {
                cp1: 8.0,
                cp2: 12.0,
                text_shift_x: 0.0,
                first_x_shift: 0.0,
                last_x_shift: 0.0,
                y_shift: 7.0,
                tie_spacing: 0.0,
            },
            font: TieFont { family: Some("Arial".into()), size: 10.0, style: String::new() },
        };
        tie.set_notes(notes)?;
        Ok(tie)
    }

    pub fn set_font(&mut self, font: TieFont) -> &mut Self {
        self.font = font;
        self
    }

    pub fn set_direction(&mut self, direction: Option<f64>) -> &mut Self {
        self.direction = direction;
        self
    }

    /// `setNotes(notes)`.
    pub fn set_notes(&mut self, mut notes: TieNotes) -> vex::Result<&mut Self> {
        if notes.first_note.is_none() && notes.last_note.is_none() {
            return Err(RuntimeError::new("BadArguments", "Tie needs to have either first_note or last_note set."));
        }

        if notes.first_indices.is_empty() {
            notes.first_indices = vec![0];
        }
        if notes.last_indices.is_empty() {
            notes.last_indices = vec![0];
        }

        if notes.first_indices.len() != notes.last_indices.len() {
            return Err(RuntimeError::new("BadArguments", "Tied notes must have similar index sizes"));
        }

        self.first_note = notes.first_note;
        self.first_indices = notes.first_indices;
        self.last_note = notes.last_note;
        self.last_indices = notes.last_indices;
        Ok(self)
    }

    /// `isPartial()`: one end is missing (a tie across a system break).
    pub fn is_partial(&self) -> bool {
        self.first_note.is_none() || self.last_note.is_none()
    }

    /// `renderTie(params)`, with TabSlide's override.
    pub fn render_tie(&mut self, params: TieParams, ctx: &mut dyn RenderContext, vf: &Vf) -> vex::Result<()> {
        if let TieKind::Slide { slide_direction } = self.kind {
            return crate::tabslide::TabSlide::render_tie(self, slide_direction, params, ctx);
        }
        if params.first_ys.is_empty() || params.last_ys.is_empty() {
            return Err(RuntimeError::new("BadArguments", "No Y-values to render"));
        }

        let mut cp1 = self.render_options.cp1;
        let mut cp2 = self.render_options.cp2;

        if (params.last_x_px - params.first_x_px).abs() < 10.0 {
            cp1 = 2.0;
            cp2 = 8.0;
        }

        let first_x_shift = self.render_options.first_x_shift;
        let last_x_shift = self.render_options.last_x_shift;
        let y_shift = self.render_options.y_shift * params.direction;

        for i in 0..self.first_indices.len() {
            let cp_x = ((params.last_x_px + last_x_shift) + (params.first_x_px + first_x_shift)) / 2.0;
            let y = |ys: &[f64], index: usize| ys.get(index).copied().unwrap_or(f64::NAN);
            let first_y_px = y(params.first_ys, self.first_indices[i]) + y_shift;
            let last_y_px = y(params.last_ys, self.last_indices[i]) + y_shift;

            if first_y_px.is_nan() || last_y_px.is_nan() {
                return Err(RuntimeError::new("BadArguments", "Bad indices for tie rendering."));
            }

            let top_cp_y = ((first_y_px + last_y_px) / 2.0) + (cp1 * params.direction);
            let bottom_cp_y = ((first_y_px + last_y_px) / 2.0) + (cp2 * params.direction);

            let id = self.first_note.map(|n| format!("{}-tie", vf[n].element.attrs.id));
            ctx.open_group(Some("stavetie"), id.as_deref(), None);
            ctx.begin_path();
            ctx.move_to(params.first_x_px + first_x_shift, first_y_px);
            ctx.quadratic_curve_to(cp_x, top_cp_y, params.last_x_px + last_x_shift, last_y_px);
            ctx.quadratic_curve_to(cp_x, bottom_cp_y, params.first_x_px + first_x_shift, first_y_px);
            ctx.close_path();
            ctx.fill();
            ctx.close_group();
        }
        Ok(())
    }

    /// `renderText(first_x_px, last_x_px)`: the text centred above the stave. The text is
    /// measured in the context's font of the moment, before the tie's font is set (as in JS).
    pub fn render_text(&self, vf: &Vf, first_x_px: f64, last_x_px: f64, ctx: &mut dyn RenderContext) {
        let Some(text) = self.text.as_deref().filter(|t| !t.is_empty()) else { return };
        let mut center_x = (first_x_px + last_x_px) / 2.0;
        center_x -= ctx.measure_text(text).width / 2.0;

        let note = self.first_note.or(self.last_note).expect("checked by setNotes");
        let stave = &vf[vf[note].stave.expect("stavetie.js renderText: the note has no stave")];
        ctx.save();
        // DIVERGENCE: an `undefined` family (TabSlide) is passed as "undefined", which SVG
        // writes for it; the JS call itself has `undefined`.
        ctx.set_font(self.font.family.as_deref().unwrap_or("undefined"), self.font.size, Some(&self.font.style));
        ctx.fill_text(text, center_x + self.render_options.text_shift_x, stave.get_y_for_top_text(f64::NAN) - 1.0);
        ctx.restore();
    }

    /// `setContext(ctx).draw()`, with TabTie's override (TabSlide inherits it).
    pub fn draw(&mut self, vf: &mut Vf, ctx: &mut dyn RenderContext) -> vex::Result<()> {
        self.element.set_rendered(true);
        let tab = !matches!(self.kind, TieKind::Stave);

        let first_x_px;
        let last_x_px;
        let first_ys: Vec<f64>;
        let last_ys: Vec<f64>;
        let mut stem_direction = f64::NAN;
        if let Some(first_note) = self.first_note {
            Note::format_stave(vf, first_note);
            first_x_px = tie_right_x(vf, first_note) + self.render_options.tie_spacing;
            stem_direction = vf[first_note].get_stem_direction();
            first_ys = vf[first_note].get_ys()?.to_vec();
        } else {
            let last_note = self.last_note.expect("checked by setNotes");
            first_x_px = vf[vf[last_note].stave.expect("stavetie.js draw: the note has no stave")].get_tie_start_x();
            first_ys = vf[last_note].get_ys()?.to_vec();
            self.first_indices = self.last_indices.clone();
        }

        if let Some(last_note) = self.last_note {
            Note::format_stave(vf, last_note);
            last_x_px = tie_left_x(vf, last_note) + self.render_options.tie_spacing;
            stem_direction = vf[last_note].get_stem_direction();
            last_ys = vf[last_note].get_ys()?.to_vec();
        } else {
            let first_note = self.first_note.expect("checked by setNotes");
            last_x_px = vf[vf[first_note].stave.expect("stavetie.js draw: the note has no stave")].get_tie_end_x();
            last_ys = vf[first_note].get_ys()?.to_vec();
            self.last_indices = self.first_indices.clone();
        }

        let direction = if tab {
            -1.0
        } else {
            match self.direction.filter(|&d| vex::truthy(d)) {
                Some(d) => d,
                None => stem_direction,
            }
        };

        self.render_tie(TieParams { first_x_px, last_x_px, first_ys: &first_ys, last_ys: &last_ys, direction }, ctx, vf)?;

        self.render_text(vf, first_x_px, last_x_px, ctx);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn indices_default_and_must_match() {
        let t = StaveTie::new(TieNotes { first_note: Some(NoteId(0)), ..TieNotes::default() }, None);
        assert_eq!((t.first_indices.clone(), t.last_indices.clone()), (vec![0], vec![0]));
        assert!(t.is_partial());
        assert!(StaveTie::try_new(TieNotes::default(), None).is_err());
        let bad = TieNotes { first_note: Some(NoteId(0)), first_indices: vec![0, 1], last_indices: vec![0], ..TieNotes::default() };
        assert!(StaveTie::try_new(bad, None).is_err());
    }
}
