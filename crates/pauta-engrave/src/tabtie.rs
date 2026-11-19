//! Port of `src/tabtie.js` (VexFlow 1.2.93 + OSMD VexFlowPatch).
//!
//! TODO(port): not ported yet. A plain struct owned by the caller: a TabTie is a
//! [`StaveTie`] with tab defaults.

use crate::stavetie::{StaveTie, TieNotes};

pub struct TabTie;

impl TabTie {
    /// `new TabTie(notes, text)`.
    #[allow(clippy::new_ret_no_self)]
    pub fn new(notes: TieNotes, text: Option<&str>) -> StaveTie {
        let _ = (notes, text);
        todo!("TODO(port): tabtie.js constructor")
    }
}
