//! Port of `src/MusicalScore/Graphical/GraphicalStaffEntry.ts` (OSMD 1.9.7) together with the
//! fields of `VexFlow/VexFlowStaffEntry.ts` (one concrete type).
//!
//! `VexFlowStaffEntry`'s methods (`calculateXPosition`, `setMaxAccidentals`,
//! `setModifierXOffsets`) are `PHASE B` hooks.

use crate::common::data_objects::Fraction;
use crate::musical_score::graphical::abstract_graphical_instruction::AbstractGraphicalInstruction;
use crate::musical_score::graphical::graphical_music_sheet::GraphicalMusicSheet;
use crate::musical_score::graphical::graphical_object::GraphicalObjectRef;
use crate::musical_score::graphical::ix::*;
use crate::musical_score::graphical::sky_bottom_line_calculator::SkyBottomLineCalculator;
use crate::musical_score::graphical::vex_flow::vex_flow_graphical_symbol_factory;
use crate::musical_score::ix::{NoteIx, SlurIx, SourceStaffEntryIx, TieIx, VoiceEntryIx, VoiceIx};

#[derive(Clone, Debug)]
pub struct GraphicalStaffEntry {
    pub position_and_shape: BoundingBoxIx,
    pub graphical_chord_containers: Vec<GraphicalChordSymbolContainerIx>,
    pub graphical_link: Option<GraphicalStaffEntryLinkIx>,
    /// Undefined without a source staff entry.
    pub rel_in_measure_timestamp: Option<Fraction>,
    pub source_staff_entry: Option<SourceStaffEntryIx>,
    pub parent_measure: GraphicalMeasureIx,
    pub graphical_voice_entries: Vec<GraphicalVoiceEntryIx>,
    pub staff_entry_parent: Option<GraphicalStaffEntryIx>,
    pub parent_vertical_container: Option<VerticalGraphicalStaffEntryContainerIx>,
    pub tab_staff_entry: Option<GraphicalStaffEntryIx>,
    pub max_accidentals: f64,
    /// `graphicalInstructions`: never filled by OSMD.
    pub graphical_instructions: Vec<AbstractGraphicalInstruction>,
    pub ties: Vec<TieIx>,
    pub graphical_ties: Vec<GraphicalTieIx>,
    pub lyrics_entries: Vec<GraphicalLyricEntryIx>,
    pub fingering_entries: Vec<GraphicalLabelIx>,
    pub vf: VexFlowStaffEntryPart,
}

/// The `VexFlowStaffEntry` field.
#[derive(Clone, Debug, Default)]
pub struct VexFlowStaffEntryPart {
    /// `vfClefBefore`: the in-measure clef change before this entry, as a VF.ClefNote.
    pub vf_clef_before: Option<pauta_engrave::vf::NoteId>,
}

impl GraphicalStaffEntry {
    /// `new VexFlowStaffEntry(measure, sourceStaffEntry, staffEntryParent)`.
    pub fn create(
        g: &mut GraphicalMusicSheet,
        parent_measure: GraphicalMeasureIx,
        source_staff_entry: Option<SourceStaffEntryIx>,
        staff_entry_parent: Option<GraphicalStaffEntryIx>,
    ) -> GraphicalStaffEntryIx {
        let ix = GraphicalStaffEntryIx::new(g.staff_entries.len());
        let (parent_box, parent_vertical_container) = match staff_entry_parent {
            Some(p) => (g[p].position_and_shape, g[p].parent_vertical_container),
            None => (g[parent_measure].position_and_shape, None),
        };
        let bb = g.boxes.create(Some(GraphicalObjectRef::StaffEntry(ix)), Some(parent_box), false);
        let rel_in_measure_timestamp =
            source_staff_entry.and_then(|se| g.sheet.source_staff_entry(se).timestamp(&g.sheet));
        g.staff_entries.push(GraphicalStaffEntry {
            position_and_shape: bb,
            graphical_chord_containers: Vec::new(),
            graphical_link: None,
            rel_in_measure_timestamp,
            source_staff_entry,
            parent_measure,
            graphical_voice_entries: Vec::new(),
            staff_entry_parent,
            parent_vertical_container,
            tab_staff_entry: None,
            max_accidentals: 0.0,
            graphical_instructions: Vec::new(),
            ties: Vec::new(),
            graphical_ties: Vec::new(),
            lyrics_entries: Vec::new(),
            fingering_entries: Vec::new(),
            vf: VexFlowStaffEntryPart::default(),
        });
        ix
    }

    /// The measure's absolute timestamp plus the entry's relative one.
    pub fn get_absolute_timestamp(g: &GraphicalMusicSheet, this: GraphicalStaffEntryIx) -> Fraction {
        let measure = g[g[this].parent_measure].parent_source_measure.expect("measure without parentSourceMeasure");
        let mut result = g.sheet.source_measure(measure).absolute_timestamp;
        if let Some(rel) = g[this].rel_in_measure_timestamp {
            result.add(&rel);
        }
        result
    }

    /// The note with the tie note's pitch at the tie note's timestamp.
    pub fn find_tie_graphical_note_from_note(
        g: &GraphicalMusicSheet,
        this: GraphicalStaffEntryIx,
        tie_note: NoteIx,
    ) -> Option<GraphicalNoteIx> {
        let tie_note = g.sheet.note(tie_note);
        let tie_pitch = tie_note.pitch.as_ref().expect("findTieGraphicalNoteFromNote: tie note without pitch");
        let tie_ts = tie_note.get_absolute_timestamp(&g.sheet);
        for &gve in &g[this].graphical_voice_entries {
            for &graphical_note in &g[gve].notes {
                let note = g.sheet.note(g[graphical_note].source_note);
                if note.is_rest() {
                    continue;
                }
                let pitch = note.pitch.as_ref().expect("non-rest note without pitch");
                if pitch.fundamental_note() == tie_pitch.fundamental_note()
                    && pitch.octave() == tie_pitch.octave()
                    && note.get_absolute_timestamp(&g.sheet).equals(&tie_ts)
                {
                    return Some(graphical_note);
                }
            }
        }
        None
    }

    /// The note of the tie note's voice entry that has a tie and the given slur.
    pub fn find_end_tie_graphical_note_from_note_with_starting_slur(
        g: &GraphicalMusicSheet,
        this: GraphicalStaffEntryIx,
        tie_note: Option<NoteIx>,
        slur: SlurIx,
    ) -> Option<GraphicalNoteIx> {
        let tie_note = tie_note?;
        let tie_voice_entry = g.sheet.note(tie_note).voice_entry;
        for &gve in &g[this].graphical_voice_entries {
            if g[gve].parent_voice_entry != tie_voice_entry {
                continue;
            }
            for &graphical_note in &g[gve].notes {
                let note = g.sheet.note(g[graphical_note].source_note);
                if note.tie.is_some() && note.slurs.contains(&slur) {
                    return Some(graphical_note);
                }
            }
        }
        None
    }

    pub fn find_graphical_note_from_grace_note(
        g: &GraphicalMusicSheet,
        this: GraphicalStaffEntryIx,
        grace_note: Option<NoteIx>,
    ) -> Option<GraphicalNoteIx> {
        let grace_note = grace_note?;
        let voice_entry = g.sheet.note(grace_note).voice_entry;
        for &gve in &g[this].graphical_voice_entries {
            if g[gve].parent_voice_entry != voice_entry {
                continue;
            }
            for &graphical_note in &g[gve].notes {
                if g[graphical_note].source_note == grace_note {
                    return Some(graphical_note);
                }
            }
        }
        None
    }

    /// The graphical note of `note`, if this entry is at the note's timestamp.
    pub fn find_graphical_note_from_note(
        g: &GraphicalMusicSheet,
        this: GraphicalStaffEntryIx,
        note: Option<NoteIx>,
    ) -> Option<GraphicalNoteIx> {
        let note = note?;
        let voice_entry = g.sheet.note(note).voice_entry;
        for &gve in &g[this].graphical_voice_entries {
            if g[gve].parent_voice_entry != voice_entry {
                continue;
            }
            for &graphical_note in &g[gve].notes {
                if g[graphical_note].source_note == note
                    && Self::get_absolute_timestamp(g, this)
                        .equals(&g.sheet.note(note).get_absolute_timestamp(&g.sheet))
                {
                    return Some(graphical_note);
                }
            }
        }
        None
    }

    pub fn get_graphical_note_duration_from_voice(
        g: &GraphicalMusicSheet,
        this: GraphicalStaffEntryIx,
        voice: VoiceIx,
    ) -> Fraction {
        for &gve in &g[this].graphical_voice_entries {
            if g.sheet.voice_entry(g[gve].parent_voice_entry).parent_voice != voice {
                continue;
            }
            return g[g[gve].notes[0]].graphical_note_length;
        }
        Fraction::of(0.0, 1.0)
    }

    /// The graphical notes of `voice_entry` in this entry.
    pub fn find_voice_entry_graphical_notes(
        g: &GraphicalMusicSheet,
        this: GraphicalStaffEntryIx,
        voice_entry: VoiceEntryIx,
    ) -> Option<Vec<GraphicalNoteIx>> {
        g[this]
            .graphical_voice_entries
            .iter()
            .find(|&&gve| g[gve].parent_voice_entry == voice_entry)
            .map(|&gve| g[gve].notes.clone())
    }

    /// Whether `voice_entry` belongs to another staff entry of this entry's staff entry link.
    pub fn is_voice_entry_part_of_linked_voice_entry(
        g: &GraphicalMusicSheet,
        this: GraphicalStaffEntryIx,
        voice_entry: VoiceEntryIx,
    ) -> bool {
        let source = g[this].source_staff_entry.expect("staff entry without sourceStaffEntry");
        if let Some(link) = g.sheet.source_staff_entry(source).staff_entry_link {
            for &s_entry in &g.sheet.staff_entry_link(link).link_staff_entries {
                if g.sheet.source_staff_entry(s_entry).voice_entries.contains(&voice_entry) && s_entry != source {
                    return true;
                }
            }
        }
        false
    }

    /// The shortest non-zero note length (`Number.MAX_VALUE` without notes).
    pub fn find_staff_entry_min_note_length(g: &GraphicalMusicSheet, this: GraphicalStaffEntryIx) -> Fraction {
        let mut min_length = Fraction::of(f64::MAX, 1.0);
        for &gve in &g[this].graphical_voice_entries {
            for &graphical_note in &g[gve].notes {
                let cal_note_len = g[graphical_note].graphical_note_length;
                if cal_note_len.lt(&min_length) && cal_note_len.get_expanded_numerator() > 0.0 {
                    min_length = cal_note_len;
                }
            }
        }
        min_length
    }

    pub fn find_staff_entry_max_note_length(g: &GraphicalMusicSheet, this: GraphicalStaffEntryIx) -> Fraction {
        let mut max_length = Fraction::of(0.0, 1.0);
        for &gve in &g[this].graphical_voice_entries {
            for &graphical_note in &g[gve].notes {
                let cal_note_len = g[graphical_note].graphical_note_length;
                if max_length.lt(&cal_note_len) && cal_note_len.get_expanded_numerator() > 0.0 {
                    max_length = cal_note_len;
                }
            }
        }
        max_length
    }

    /// The graphical voice entry of `voice_entry`, created (via the symbol factory) if missing.
    pub fn find_or_create_graphical_voice_entry(
        g: &mut GraphicalMusicSheet,
        this: GraphicalStaffEntryIx,
        voice_entry: VoiceEntryIx,
    ) -> GraphicalVoiceEntryIx {
        if let Some(&gve) =
            g[this].graphical_voice_entries.iter().find(|&&gve| g[gve].parent_voice_entry == voice_entry)
        {
            return gve;
        }
        let graphical_voice_entry = vex_flow_graphical_symbol_factory::create_voice_entry(g, voice_entry, this);
        g[this].graphical_voice_entries.push(graphical_voice_entry);
        graphical_voice_entry
    }

    /// The graphical voice entry of a tied note: its own if it is in this entry, else a new
    /// one for its source voice entry.
    pub fn find_or_create_graphical_voice_entry_from_graphical_note(
        g: &mut GraphicalMusicSheet,
        this: GraphicalStaffEntryIx,
        graphical_note: GraphicalNoteIx,
    ) -> GraphicalVoiceEntryIx {
        let parent = g[graphical_note].parent_voice_entry;
        if g[this].graphical_voice_entries.contains(&parent) {
            return parent;
        }
        let voice_entry = g.sheet.note(g[graphical_note].source_note).voice_entry;
        let graphical_voice_entry = vex_flow_graphical_symbol_factory::create_voice_entry(g, voice_entry, this);
        g[this].graphical_voice_entries.push(graphical_voice_entry);
        graphical_voice_entry
    }

    /// Inserts the note so that the list stays ordered by descending relative y (tie end
    /// notes are added after the others).
    pub fn add_graphical_note_to_list_at_correct_y_position(
        g: &mut GraphicalMusicSheet,
        gve: GraphicalVoiceEntryIx,
        graphical_note: GraphicalNoteIx,
    ) {
        let y = |g: &GraphicalMusicSheet, n: GraphicalNoteIx| g.boxes[g[n].position_and_shape].relative_position().y;
        let note_y = y(g, graphical_note);
        let notes = &g[gve].notes;
        if notes.is_empty() || note_y < y(g, notes[notes.len() - 1]) {
            g[gve].notes.push(graphical_note);
        } else {
            for i in (0..notes.len()).rev() {
                if y(g, g[gve].notes[i]) > note_y {
                    g[gve].notes.insert(i + 1, graphical_note);
                    break;
                }
                if i == 0 {
                    g[gve].notes.insert(0, graphical_note);
                    break;
                }
            }
        }
    }

    pub fn has_only_rests(g: &GraphicalMusicSheet, this: GraphicalStaffEntryIx) -> bool {
        let source = g[this].source_staff_entry.expect("staff entry without sourceStaffEntry");
        g.sheet.source_staff_entry(source).has_only_rests(&g.sheet)
    }

    /// The skyline minimum over the entry's x range; NaN where OSMD returns `undefined` (no
    /// staff line).
    pub fn get_skyline_min(g: &GraphicalMusicSheet, this: GraphicalStaffEntryIx) -> f64 {
        let Some(staff_line) = g[g[this].parent_measure].parent_staff_line else {
            return f64::NAN;
        };
        let (start, end) = Self::get_absolute_start_and_end(g, this);
        SkyBottomLineCalculator::get_sky_line_min_in_range(g, staff_line, start, end)
    }

    /// Highest y at the entry (negative is up), in absolute OSMD units.
    pub fn get_highest_y_at_entry(g: &GraphicalMusicSheet, this: GraphicalStaffEntryIx) -> f64 {
        let staff_line = g[g[this].parent_measure].parent_staff_line.expect("measure without ParentStaffLine");
        let base_y = g.boxes[g[staff_line].position_and_shape].absolute_position().y;
        base_y + Self::get_skyline_min(g, this)
    }

    /// Lowest y at the entry (positive is down), in absolute OSMD units.
    pub fn get_lowest_y_at_entry(g: &GraphicalMusicSheet, this: GraphicalStaffEntryIx) -> f64 {
        let staff_line = g[g[this].parent_measure].parent_staff_line.expect("measure without ParentStaffLine");
        let base_y = g.boxes[g[staff_line].position_and_shape].absolute_position().y;
        base_y + Self::get_bottomline_max(g, this)
    }

    /// The bottom line maximum over the entry's x range; NaN where OSMD returns `undefined`.
    pub fn get_bottomline_max(g: &GraphicalMusicSheet, this: GraphicalStaffEntryIx) -> f64 {
        let Some(staff_line) = g[g[this].parent_measure].parent_staff_line else {
            return f64::NAN;
        };
        let (start, end) = Self::get_absolute_start_and_end(g, this);
        SkyBottomLineCalculator::get_bottom_line_max_in_range(g, staff_line, start, end)
    }

    /// The entry's x range relative to its staff line.
    pub fn get_absolute_start_and_end(g: &GraphicalMusicSheet, this: GraphicalStaffEntryIx) -> (f64, f64) {
        let bb = &g.boxes[g[this].position_and_shape];
        let staff_line = g[g[this].parent_measure].parent_staff_line.expect("measure without ParentStaffLine");
        let mut start = bb.absolute_position().x;
        start -= g.boxes[g[staff_line].position_and_shape].absolute_position().x;
        let end = start + bb.size().width;
        (start, end)
    }

    /// `VexFlowStaffEntry.calculateXPosition`.
    /// Sets the staff entry (and voice entry) x positions from the formatted VexFlow notes.
    pub fn calculate_x_position(g: &mut GraphicalMusicSheet, this: GraphicalStaffEntryIx) {
        use crate::musical_score::graphical::graphical_voice_entry::GraphicalVoiceEntry;
        use crate::musical_score::graphical::vex_flow::vex_flow_converter::UNIT_IN_PIXELS;
        let measure = g[this].parent_measure;
        let stave = g[measure].vf.stave.expect("VexFlowStaffEntry.calculateXPosition: measure without stave");
        let mut last_border_left = 0.0;
        for gve in g[this].graphical_voice_entries.clone() {
            let Some(vf_note) = g[gve].vf.vf_stave_note else { continue };
            pauta_engrave::note::Note::set_stave(&mut g.vf, vf_note, stave);
            if !g.vf[vf_note].pre_formatted {
                continue;
            }
            GraphicalVoiceEntry::apply_borders_from_vexflow(g, gve);
            let first_source = g[g[gve].notes[0]].source_note;
            let mut is_secondary_whole_rest = false;
            let mut bbox_to_adjust = g[this].position_and_shape;
            if g.sheet.note(first_source).is_whole_rest(&g.sheet) && !Self::has_only_rests(g, this) {
                is_secondary_whole_rest = true;
                bbox_to_adjust = g[gve].position_and_shape;
            }
            let staff = g[measure].parent_staff.expect("measure without staff");
            if g.sheet.staff(staff).is_tab {
                let note = &g.vf[vf_note];
                let x = (note.get_absolute_x(&g.vf) + note.get_glyph_width()) / UNIT_IN_PIXELS;
                g.boxes[bbox_to_adjust].set_relative_x(x);
            } else {
                let bb = g.vf[vf_note]
                    .get_bounding_box(&g.vf)
                    .expect("VexFlowStaffEntry.calculateXPosition: getBoundingBox() is null");
                let mut x = bb.x / UNIT_IN_PIXELS;
                if is_secondary_whole_rest {
                    x -= g.vf[stave].get_note_start_x() / UNIT_IN_PIXELS;
                    x -= 1.3;
                }
                g.boxes[bbox_to_adjust].set_relative_x(x);
            }
            let source = g.sheet.note(first_source);
            let source_measure = g[measure].parent_source_measure.expect("measure without source measure");
            let active = g.sheet.source_measures[source_measure.ix()]
                .active_time_signature
                .expect("measure without ActiveTimeSignature");
            if source.is_rest() && source.length.real_value() == active.real_value() {
                let x = g.boxes[bbox_to_adjust].relative_position().x + g.sheet.rules.whole_rest_x_shift_vexflow - 0.1;
                g.boxes[bbox_to_adjust].set_relative_x(x);
                let gve_box = g[gve].position_and_shape;
                let b = &mut g.boxes[gve_box];
                b.set_border_left(-0.7);
                b.set_border_right(0.7);
            }
            let border_left = g.boxes[g[gve].position_and_shape].border_left();
            if border_left < last_border_left {
                last_border_left = border_left;
            }
        }
        let bb = g[this].position_and_shape;
        let x = g.boxes[bb].relative_position().x - last_border_left;
        g.boxes[bb].set_relative_x(x);
        g.boxes.calculate_bounding_box(bb, None);
    }

    /// `VexFlowStaffEntry.setMaxAccidentals`.
    pub fn set_max_accidentals(g: &mut GraphicalMusicSheet, this: GraphicalStaffEntryIx) -> f64 {
        use crate::common::data_objects::AccidentalEnum;
        let has_accidental = g[this]
            .graphical_voice_entries
            .iter()
            .any(|&gve| g[gve].notes.iter().any(|&n| g[n].drawn_accidental != AccidentalEnum::None));
        g[this].max_accidentals = if has_accidental { 1.0 } else { 0.0 };
        g[this].max_accidentals
    }

    /// `VexFlowStaffEntry.setModifierXOffsets`.
    /// x offsets for fingerings and string numbers of a chord, so close ones don't overlap. Grace
    /// voice entries are handled one by one, the other notes together.
    pub fn set_modifier_x_offsets(g: &mut GraphicalMusicSheet, this: GraphicalStaffEntryIx) {
        let mut non_grace_notes = Vec::new();
        for gve in g[this].graphical_voice_entries.clone() {
            if g.sheet.voice_entry(g[gve].parent_voice_entry).is_grace {
                let notes = g[gve].notes.clone();
                Self::apply_modifier_offsets(g, &notes);
            } else {
                non_grace_notes.extend(g[gve].notes.iter().copied());
            }
        }
        Self::apply_modifier_offsets(g, &non_grace_notes);
    }

    fn apply_modifier_offsets(g: &mut GraphicalMusicSheet, notes: &[GraphicalNoteIx]) {
        if notes.is_empty() {
            return;
        }
        // `staffLine` undefined: NaN in the differences, no collision
        let staff_lines: Vec<f64> = notes.iter().map(|&n| g[n].staff_line.unwrap_or(f64::NAN)).collect();
        let fingering_offsets = Self::calculate_modifier_x_offsets(&staff_lines, 0.5);
        let string_number_offsets = Self::calculate_modifier_x_offsets(&staff_lines, 1.0);
        for (i, &note) in notes.iter().enumerate() {
            g[note].base_fingering_x_offset = Some(fingering_offsets[i]);
            g[note].base_string_number_x_offset = Some(string_number_offsets[i]);
        }
    }

    pub(crate) fn calculate_modifier_x_offsets(staff_lines: &[f64], collision_distance: f64) -> Vec<f64> {
        let mut offsets: Vec<f64> = Vec::new();
        for i in 0..staff_lines.len() {
            let mut offset = 0.0;
            let mut collision_found = true;
            while collision_found {
                // `offsets[i]` is undefined in the first comparison (j = i)
                for j in (0..=i).rev() {
                    let line_diff = (staff_lines[i] - staff_lines[j]).abs();
                    if line_diff <= collision_distance && offsets.get(j) == Some(&offset) {
                        offset += 1.0;
                        collision_found = true;
                        break;
                    }
                    collision_found = false;
                }
            }
            offsets.push(offset);
        }
        offsets
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modifier_x_offsets_step_aside_for_close_lines() {
        // the undefined offsets[i] never matches, so the first note keeps 0
        assert_eq!(GraphicalStaffEntry::calculate_modifier_x_offsets(&[0.0, 0.5, 3.0], 0.5), vec![0.0, 1.0, 0.0]);
        assert_eq!(GraphicalStaffEntry::calculate_modifier_x_offsets(&[0.0, 0.5, 1.0], 1.0), vec![0.0, 1.0, 2.0]);
        assert_eq!(GraphicalStaffEntry::calculate_modifier_x_offsets(&[0.0, f64::NAN], 1.0), vec![0.0, 0.0]);
    }
    use crate::common::data_objects::PointF2D;
    use crate::musical_score::graphical::graphical_measure::{GraphicalMeasure, MeasureKind};
    use crate::musical_score::graphical::graphical_music_sheet::test_support::empty_graphical_sheet;
    use crate::musical_score::graphical::graphical_note::GraphicalNote;
    use crate::musical_score::graphical::graphical_note::test_support::voice_entry_with_notes;
    use crate::musical_score::graphical::graphical_voice_entry::GraphicalVoiceEntry;

    #[test]
    fn notes_are_kept_in_descending_y_order() {
        let mut g = empty_graphical_sheet();
        let m = GraphicalMeasure::create(&mut g, MeasureKind::Normal, None, None, None);
        let se = GraphicalStaffEntry::create(&mut g, m, None, None);
        let ve = voice_entry_with_notes(&mut g.sheet, &[(1.0, 4.0, 1), (1.0, 8.0, 1), (1.0, 2.0, 1)]);
        let gve = GraphicalVoiceEntry::create(&mut g, ve, Some(se));
        let notes = g.sheet.voice_entry(ve).notes.clone();
        let clef = crate::musical_score::voice_data::instructions::clef_instruction::ClefInstruction::default();
        let mut gns = Vec::new();
        for (&n, y) in notes.iter().zip([2.0, 5.0, -1.0]) {
            let gn = GraphicalNote::create(
                &mut g,
                n,
                gve,
                clef.clone(),
                crate::musical_score::voice_data::expressions::OctaveEnum::None,
                None,
            );
            let bb = g[gn].position_and_shape;
            g.boxes[bb].set_relative_position(PointF2D::new(0.0, y));
            GraphicalStaffEntry::add_graphical_note_to_list_at_correct_y_position(&mut g, gve, gn);
            gns.push(gn);
        }
        // y 5, 2, -1
        assert_eq!(g[gve].notes, vec![gns[1], gns[0], gns[2]]);
        g[se].graphical_voice_entries.push(gve);
        assert!(GraphicalStaffEntry::find_staff_entry_min_note_length(&g, se).equals(&Fraction::of(1.0, 8.0)));
        assert!(GraphicalStaffEntry::find_staff_entry_max_note_length(&g, se).equals(&Fraction::of(1.0, 2.0)));
        assert_eq!(GraphicalStaffEntry::find_or_create_graphical_voice_entry(&mut g, se, ve), gve);
    }
}
