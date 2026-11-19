//! Port of `src/MusicalScore/VoiceData/StaffEntryLink.ts` (OSMD 1.9.7). Used for linked voices.

use crate::musical_score::ix::*;

#[derive(Clone, Debug)]
pub struct StaffEntryLink {
    voice_entry: VoiceEntryIx,
    pub link_staff_entries: Vec<SourceStaffEntryIx>,
}

impl StaffEntryLink {
    pub fn new(voice_entry: VoiceEntryIx) -> StaffEntryLink {
        StaffEntryLink { voice_entry, link_staff_entries: Vec::new() }
    }

    pub fn get_voice_entry(&self) -> VoiceEntryIx {
        self.voice_entry
    }
}
