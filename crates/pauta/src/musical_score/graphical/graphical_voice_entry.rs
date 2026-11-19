//! Port of `src/MusicalScore/Graphical/GraphicalVoiceEntry.ts` (OSMD 1.9.7) together with the
//! fields of `VexFlow/VexFlowVoiceEntry.ts` (one concrete type).

use crate::musical_score::graphical::graphical_music_sheet::GraphicalMusicSheet;
use crate::musical_score::graphical::graphical_object::GraphicalObjectRef;
use crate::musical_score::graphical::ix::*;
use crate::musical_score::ix::VoiceEntryIx;
use crate::musical_score::voice_data::expressions::OctaveEnum;

#[derive(Clone, Debug)]
pub struct GraphicalVoiceEntry {
    pub position_and_shape: BoundingBoxIx,
    pub parent_voice_entry: VoiceEntryIx,
    pub parent_staff_entry: Option<GraphicalStaffEntryIx>,
    pub notes: Vec<GraphicalNoteIx>,
    /// Octave shift (octave bracket) affecting this entry; undefined until set.
    pub octave_shift_value: Option<OctaveEnum>,
    pub grace_slash: Option<bool>,
    pub vf: VexFlowVoiceEntryPart,
}

/// VexFlow part: filled in phase B (`mVexFlowStaveNote: VF.StemmableNote`,
/// `vfGhostNotes: VF.GhostNote[]`).
#[derive(Clone, Debug, Default)]
pub struct VexFlowVoiceEntryPart {}

impl GraphicalVoiceEntry {
    /// `new VexFlowVoiceEntry(parentVoiceEntry, parentStaffEntry)` (a symbol box).
    pub fn create(
        g: &mut GraphicalMusicSheet,
        parent_voice_entry: VoiceEntryIx,
        parent_staff_entry: Option<GraphicalStaffEntryIx>,
    ) -> GraphicalVoiceEntryIx {
        let ix = GraphicalVoiceEntryIx::new(g.voice_entries.len());
        let parent_box = parent_staff_entry.map(|se| g[se].position_and_shape);
        let bb = g.boxes.create(Some(GraphicalObjectRef::VoiceEntry(ix)), parent_box, true);
        g.voice_entries.push(GraphicalVoiceEntry {
            position_and_shape: bb,
            parent_voice_entry,
            parent_staff_entry,
            notes: Vec::new(),
            octave_shift_value: None,
            grace_slash: None,
            vf: VexFlowVoiceEntryPart::default(),
        });
        ix
    }
}
