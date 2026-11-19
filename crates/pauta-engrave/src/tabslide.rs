//! Port of `src/tabslide.js` (VexFlow 1.2.93 + OSMD VexFlowPatch). A TabSlide is a [`StaveTie`]
//! of kind [`TieKind::Slide`]: a TabTie drawn as a straight rising or falling line, with the
//! text `sl.`.
//!
//! Without a direction JS reads it from the TabNotes' first frets; that needs the arena, so it
//! is [`TabSlide::try_new_from_frets`].

use crate::render_context::RenderContext;
use crate::stavetie::{StaveTie, TieFont, TieKind, TieNotes, TieParams};
use crate::tabtie::TabTie;
use crate::note::NoteKind;
use crate::tabnote::Fret;
use crate::vex::{self, RuntimeError};
use crate::vf::{NoteId, Vf};

pub struct TabSlide;

impl TabSlide {
    pub const SLIDE_UP: f64 = 1.0;
    pub const SLIDE_DOWN: f64 = -1.0;

    /// `TabSlide.createSlideUp(notes)`.
    pub fn create_slide_up(notes: TieNotes) -> StaveTie {
        TabSlide::new(notes, TabSlide::SLIDE_UP)
    }

    /// `TabSlide.createSlideDown(notes)`.
    pub fn create_slide_down(notes: TieNotes) -> StaveTie {
        TabSlide::new(notes, TabSlide::SLIDE_DOWN)
    }

    /// `new TabSlide(notes, direction)`. Panics where JS throws; see [`TabSlide::try_new`].
    #[allow(clippy::new_ret_no_self)]
    pub fn new(notes: TieNotes, direction: f64) -> StaveTie {
        TabSlide::try_new(notes, direction).unwrap_or_else(|e| panic!("new TabSlide: {e}"))
    }

    /// `new TabSlide(notes, direction)` where `direction` may be falsy: then it slides down when
    /// the first note's first fret is higher than the last note's (`parseInt` comparison).
    pub fn try_new_from_frets(vf: &Vf, notes: TieNotes, direction: f64) -> vex::Result<StaveTie> {
        if vex::truthy(direction) {
            return TabSlide::try_new(notes, direction);
        }
        let first_fret = |note: Option<NoteId>| -> f64 {
            let note = note.expect("tabslide.js: notes.first_note/last_note.getPositions()");
            let NoteKind::Tab(tab) = &vf[note].kind else {
                panic!("tabslide.js: getPositions is not a function (not a TabNote)");
            };
            match &tab.positions[0].fret {
                Fret::Num(n) => vex::parse_int_number(*n),
                Fret::Str(s) => vex::js_parse_int(s),
            }
        };
        let first = first_fret(notes.first_note);
        let last = first_fret(notes.last_note);
        let direction = if first > last { TabSlide::SLIDE_DOWN } else { TabSlide::SLIDE_UP };
        TabSlide::try_new(notes, direction)
    }

    /// `new TabSlide(notes, direction)` with a truthy `direction`.
    pub fn try_new(notes: TieNotes, direction: f64) -> vex::Result<StaveTie> {
        let mut tie = TabTie::try_new(notes.clone(), Some("sl."))?;
        tie.element.set_attribute("type", "TabSlide");

        if !vex::truthy(direction) {
            return Err(RuntimeError::new("BadArguments", "TabSlide: no direction; use try_new_from_frets"));
        }

        tie.kind = TieKind::Slide { slide_direction: direction };
        tie.render_options.cp1 = 11.0;
        tie.render_options.cp2 = 14.0;
        tie.render_options.y_shift = 0.5;

        tie.set_font(TieFont { family: None, size: 10.0, style: "bold italic".into() });
        tie.set_notes(notes)?;
        Ok(tie)
    }

    /// TabSlide.prototype.renderTie: one straight line per index.
    pub fn render_tie(tie: &mut StaveTie, direction: f64, params: TieParams, ctx: &mut dyn RenderContext) -> vex::Result<()> {
        if params.first_ys.is_empty() || params.last_ys.is_empty() {
            return Err(RuntimeError::new("BadArguments", "No Y-values to render"));
        }

        let first_x_px = params.first_x_px;
        let first_ys = params.first_ys;
        let last_x_px = params.last_x_px;

        if direction != TabSlide::SLIDE_UP && direction != TabSlide::SLIDE_DOWN {
            return Err(RuntimeError::new("BadSlide", "Invalid slide direction"));
        }

        for &index in &tie.first_indices {
            let slide_y = first_ys.get(index).copied().unwrap_or(f64::NAN) + tie.render_options.y_shift;

            if slide_y.is_nan() {
                return Err(RuntimeError::new("BadArguments", "Bad indices for slide rendering."));
            }

            ctx.begin_path();
            ctx.move_to(first_x_px, slide_y + (3.0 * direction));
            ctx.line_to(last_x_px, slide_y - (3.0 * direction));
            ctx.close_path();
            ctx.stroke();
        }

        tie.element.set_rendered(true);
        Ok(())
    }
}
