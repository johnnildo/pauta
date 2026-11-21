//! Port of `src/MusicalScore/Graphical/VexFlow/VexFlowSlur.ts` (OSMD 1.9.7).
//!
//! The VexFlow curve OSMD can build for a slur (`calculateSlurs` keeps these per staff line;
//! the drawer draws OSMD's own `GraphicalSlur` curves instead). `curve_Options` and
//! `ICurveOptions` are unused by OSMD (the curve is built with VexFlow's defaults) and left out.

use pauta_engrave::curve::{Curve, CurveRenderOptions};
use pauta_engrave::vf::NoteId;

use crate::musical_score::ix::SlurIx;

/// `CurvePositionEnum`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CurvePositionEnum {
    NearHead = 1,
    NearTop = 2,
}

#[derive(Clone, Debug)]
pub struct VexFlowSlur {
    parent_slur: SlurIx,
    pub vf_start_note: Option<NoteId>,
    pub vf_end_note: Option<NoteId>,
    pub vf_curve: Option<Curve>,
}

impl VexFlowSlur {
    pub fn new(parent_slur: SlurIx) -> VexFlowSlur {
        VexFlowSlur { parent_slur, vf_start_note: None, vf_end_note: None, vf_curve: None }
    }

    /// A new VexFlowSlur for the same slur (notes and curve are not copied).
    pub fn create_from_vexflow_slur(vf_slur: &VexFlowSlur) -> VexFlowSlur {
        VexFlowSlur::new(vf_slur.parent_slur)
    }

    /// `vfSlur`: the source slur.
    pub fn vf_slur(&self) -> SlurIx {
        self.parent_slur
    }

    /// `new VF.Curve(vfStartNote, vfEndNote, undefined)`.
    pub fn create_vex_flow_curve(&mut self) {
        self.vf_curve = Some(Curve::new(self.vf_start_note, self.vf_end_note, CurveRenderOptions::default()));
    }
}
