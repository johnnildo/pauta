//! Port of `src/tabtie.js` (VexFlow 1.2.93 + OSMD VexFlowPatch). A TabTie is a [`StaveTie`] of
//! kind [`TieKind::Tab`]: other control points, and always drawn face up (see
//! `StaveTie::draw`).

use crate::stavetie::{StaveTie, TieKind, TieNotes};
use crate::vex;

pub struct TabTie;

impl TabTie {
    /// `TabTie.createHammeron(notes)`.
    pub fn create_hammeron(notes: TieNotes) -> StaveTie {
        TabTie::new(notes, Some("H"))
    }

    /// `TabTie.createPulloff(notes)`.
    pub fn create_pulloff(notes: TieNotes) -> StaveTie {
        TabTie::new(notes, Some("P"))
    }

    /// `new TabTie(notes, text)`. Panics where JS throws; see [`TabTie::try_new`].
    #[allow(clippy::new_ret_no_self)]
    pub fn new(notes: TieNotes, text: Option<&str>) -> StaveTie {
        TabTie::try_new(notes, text).unwrap_or_else(|e| panic!("new TabTie: {e}"))
    }

    pub fn try_new(notes: TieNotes, text: Option<&str>) -> vex::Result<StaveTie> {
        let mut tie = StaveTie::try_new(notes.clone(), text)?;
        tie.element.set_attribute("type", "TabTie");
        tie.kind = TieKind::Tab;

        tie.render_options.cp1 = 9.0;
        tie.render_options.cp2 = 11.0;
        tie.render_options.y_shift = 3.0;

        tie.set_notes(notes)?;
        Ok(tie)
    }
}
