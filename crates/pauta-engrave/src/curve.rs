//! Port of `src/curve.js` (VexFlow 1.2.93 + OSMD VexFlowPatch): curves for slurs. A plain struct
//! owned by the caller.
//!
//! `new Curve(from, to, options)` merges `options` into the defaults; here the caller builds
//! [`CurveRenderOptions`] with `..Default::default()`. String positions (`'nearHead'`,
//! `'nearTop'`) are [`CurvePosition::from_string`].

use crate::element::Element;
use crate::note::Note;
use crate::render_context::RenderContext;
use crate::stavetie::{tie_left_x, tie_right_x};
use crate::stem::StemExtents;
use crate::vex::{self, RuntimeError};
use crate::vf::{NoteId, Vf};

/// `Curve.Position`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CurvePosition {
    NearHead = 1,
    NearTop = 2,
}

impl CurvePosition {
    /// `Curve.PositionString`.
    pub fn from_string(s: &str) -> Option<CurvePosition> {
        match s {
            "nearHead" => Some(CurvePosition::NearHead),
            "nearTop" => Some(CurvePosition::NearTop),
            _ => None,
        }
    }

    pub fn from_value(v: f64) -> Option<CurvePosition> {
        if v == 1.0 {
            Some(CurvePosition::NearHead)
        } else if v == 2.0 {
            Some(CurvePosition::NearTop)
        } else {
            None
        }
    }
}

/// A control point offset `{ x, y }`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ControlPoint {
    pub x: f64,
    pub y: f64,
}

/// `render_options`.
#[derive(Clone, Debug, PartialEq)]
pub struct CurveRenderOptions {
    pub spacing: f64,
    pub thickness: f64,
    pub x_shift: f64,
    pub y_shift: f64,
    pub position: CurvePosition,
    pub position_end: CurvePosition,
    pub invert: bool,
    /// Two control points (JS reads `cps[0]` and `cps[1]`; the spacing counts them all).
    pub cps: Vec<ControlPoint>,
}

impl Default for CurveRenderOptions {
    fn default() -> Self {
        CurveRenderOptions {
            spacing: 2.0,
            thickness: 2.0,
            x_shift: 0.0,
            y_shift: 10.0,
            position: CurvePosition::NearHead,
            position_end: CurvePosition::NearHead,
            invert: false,
            cps: vec![ControlPoint { x: 0.0, y: 10.0 }, ControlPoint { x: 0.0, y: 10.0 }],
        }
    }
}

/// The `params` of `renderCurve`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CurveParams {
    pub first_x: f64,
    pub last_x: f64,
    pub first_y: f64,
    pub last_y: f64,
    pub direction: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Curve {
    pub element: Element,
    pub render_options: CurveRenderOptions,
    pub from: Option<NoteId>,
    pub to: Option<NoteId>,
}

fn metric(extents: StemExtents, near_top: bool) -> f64 {
    if near_top { extents.top_y } else { extents.base_y }
}

impl Curve {
    /// `new Curve(from, to, options)`. Panics without either note (JS throws); see
    /// [`Curve::try_new`].
    pub fn new(from: Option<NoteId>, to: Option<NoteId>, options: CurveRenderOptions) -> Curve {
        Curve::try_new(from, to, options).unwrap_or_else(|e| panic!("new Curve: {e}"))
    }

    pub fn try_new(from: Option<NoteId>, to: Option<NoteId>, options: CurveRenderOptions) -> vex::Result<Curve> {
        let element = Element::with_type("Curve");
        let mut curve = Curve { element, render_options: options, from: None, to: None };
        curve.set_notes(from, to)?;
        Ok(curve)
    }

    /// `setNotes(from, to)`.
    pub fn set_notes(&mut self, from: Option<NoteId>, to: Option<NoteId>) -> vex::Result<&mut Self> {
        if from.is_none() && to.is_none() {
            return Err(RuntimeError::new("BadArguments", "Curve needs to have either first_note or last_note set."));
        }
        self.from = from;
        self.to = to;
        Ok(self)
    }

    /// `isPartial()`: one end is missing (a slur across a system break).
    pub fn is_partial(&self) -> bool {
        self.from.is_none() || self.to.is_none()
    }

    /// `renderCurve(params)`.
    pub fn render_curve(&self, params: CurveParams, ctx: &mut dyn RenderContext) {
        let cps = &self.render_options.cps;

        let x_shift = self.render_options.x_shift;
        let y_shift = self.render_options.y_shift * params.direction;

        let first_x = params.first_x + x_shift;
        let first_y = params.first_y + y_shift;
        let last_x = params.last_x - x_shift;
        let last_y = params.last_y + y_shift;
        let thickness = self.render_options.thickness;

        let cp_spacing = (last_x - first_x) / (cps.len() as f64 + 2.0);

        ctx.begin_path();
        ctx.move_to(first_x, first_y);
        ctx.bezier_curve_to(
            first_x + cp_spacing + cps[0].x,
            first_y + (cps[0].y * params.direction),
            last_x - cp_spacing + cps[1].x,
            last_y + (cps[1].y * params.direction),
            last_x,
            last_y,
        );
        ctx.bezier_curve_to(
            last_x - cp_spacing + cps[1].x,
            last_y + ((cps[1].y + thickness) * params.direction),
            first_x + cp_spacing + cps[0].x,
            first_y + ((cps[0].y + thickness) * params.direction),
            first_x,
            first_y,
        );
        ctx.stroke();
        ctx.close_path();
        ctx.fill();
    }

    /// `setContext(ctx).draw()`.
    pub fn draw(&mut self, vf: &mut Vf, ctx: &mut dyn RenderContext) -> vex::Result<()> {
        self.element.set_rendered(true);

        let position = self.render_options.position;
        let position_end = self.render_options.position_end;
        let near_top = position == CurvePosition::NearTop;
        let end_near_top = position_end == CurvePosition::NearTop;

        let first_x;
        let last_x;
        let first_y;
        let last_y;
        let mut stem_direction = f64::NAN;
        if let Some(first_note) = self.from {
            Note::format_stave(vf, first_note);
            first_x = tie_right_x(vf, first_note);
            stem_direction = vf[first_note].get_stem_direction();
            first_y = metric(vf[first_note].get_stem_extents(), near_top);
        } else {
            let last_note = self.to.expect("checked by setNotes");
            first_x = vf[vf[last_note].stave.expect("curve.js draw: the note has no stave")].get_tie_start_x();
            first_y = metric(vf[last_note].get_stem_extents(), near_top);
        }

        if let Some(last_note) = self.to {
            Note::format_stave(vf, last_note);
            last_x = tie_left_x(vf, last_note);
            stem_direction = vf[last_note].get_stem_direction();
            last_y = metric(vf[last_note].get_stem_extents(), end_near_top);
        } else {
            let first_note = self.from.expect("checked by setNotes");
            last_x = vf[vf[first_note].stave.expect("curve.js draw: the note has no stave")].get_tie_end_x();
            last_y = metric(vf[first_note].get_stem_extents(), end_near_top);
        }

        let invert = if self.render_options.invert { -1.0 } else { 1.0 };
        self.render_curve(CurveParams { first_x, last_x, first_y, last_y, direction: stem_direction * invert }, ctx);
        Ok(())
    }
}
