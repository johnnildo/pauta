//! Port of `src/MusicalScore/Graphical/GraphicalStaffEntryLink.ts` (OSMD 1.9.7).

use crate::musical_score::graphical::graphical_music_sheet::GraphicalMusicSheet;
use crate::musical_score::graphical::ix::*;
use crate::musical_score::ix::StaffEntryLinkIx;

#[derive(Clone, Debug)]
pub struct GraphicalStaffEntryLink {
    pub staff_entry_link: StaffEntryLinkIx,
    /// One slot per linked source staff entry, `undefined` until filled.
    pub graphical_linked_staff_entries: Vec<Option<GraphicalStaffEntryIx>>,
}

impl GraphicalStaffEntryLink {
    pub fn new(g: &GraphicalMusicSheet, staff_entry_link: StaffEntryLinkIx) -> Self {
        let n = g.sheet.staff_entry_link(staff_entry_link).link_staff_entries.len();
        GraphicalStaffEntryLink { staff_entry_link, graphical_linked_staff_entries: vec![None; n] }
    }

    pub fn is_filled(&self) -> bool {
        self.graphical_linked_staff_entries.iter().all(Option::is_some)
    }

    /// The notes of the linked voice entry in all linked staff entries; `None` if
    /// `graphical_staff_entry` is not one of them.
    pub fn get_linked_staff_entries_graphical_notes(
        g: &GraphicalMusicSheet,
        this: GraphicalStaffEntryLinkIx,
        graphical_staff_entry: GraphicalStaffEntryIx,
    ) -> Option<Vec<GraphicalNoteIx>> {
        let link = &g[this];
        if !link.graphical_linked_staff_entries.contains(&Some(graphical_staff_entry)) {
            return None;
        }
        let linked_voice_entry = g.sheet.staff_entry_link(link.staff_entry_link).get_voice_entry();
        let mut notes = Vec::new();
        for gse in &link.graphical_linked_staff_entries {
            // an unfilled slot crashes OSMD here
            let gse = gse.expect("GraphicalStaffEntryLink.getLinkedStaffEntriesGraphicalNotes: unfilled slot");
            for &gve in &g[gse].graphical_voice_entries {
                for &gn in &g[gve].notes {
                    let note = g.sheet.note(g[gn].source_note);
                    let parent_se = note.parent_staff_entry.expect("note without ParentStaffEntry");
                    if g.sheet.source_staff_entry(parent_se).staff_entry_link.is_some()
                        && note.voice_entry == linked_voice_entry
                    {
                        notes.push(gn);
                    }
                }
            }
        }
        Some(notes)
    }
}
