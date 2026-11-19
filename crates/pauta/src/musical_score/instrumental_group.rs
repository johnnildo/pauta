//! Port of `src/MusicalScore/InstrumentalGroup.ts` (OSMD 1.9.7).
//!
//! `Instrument` extends `InstrumentalGroup` in OSMD; group member lists hold either kind,
//! hence [`GroupMember`]. An instrument's group fields live on the instrument.

use crate::musical_score::ix::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GroupMember {
    Group(InstrumentalGroupIx),
    Instrument(InstrumentIx),
}

#[derive(Clone, Debug)]
pub struct InstrumentalGroup {
    pub name: String,
    parent: Option<InstrumentalGroupIx>,
    pub instrumental_groups: Vec<GroupMember>,
}

impl InstrumentalGroup {
    pub fn new(name: impl Into<String>, parent: Option<InstrumentalGroupIx>) -> InstrumentalGroup {
        InstrumentalGroup { name: name.into(), parent, instrumental_groups: Vec::new() }
    }

    pub fn parent(&self) -> Option<InstrumentalGroupIx> {
        self.parent
    }
}
