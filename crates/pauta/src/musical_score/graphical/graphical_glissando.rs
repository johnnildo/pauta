//! Port of `src/MusicalScore/Graphical/GraphicalGlissando.ts` (OSMD 1.9.7) together with
//! `VexFlow/VexFlowGlissando.ts`'s field.

use crate::common::data_objects::PointF2D;
use crate::musical_score::graphical::bounding_box::ColDirEnum;
use crate::musical_score::graphical::drawing_enums::OutlineAndFillStyleEnum;
use crate::musical_score::graphical::graphical_line::GraphicalLine;
use crate::musical_score::graphical::graphical_music_sheet::GraphicalMusicSheet;
use crate::musical_score::graphical::graphical_staff_entry::GraphicalStaffEntry;
use crate::musical_score::graphical::ix::{GraphicalGlissandoIx, GraphicalNoteIx, GraphicalStaffEntryIx, StaffLineIx};
use crate::musical_score::ix::GlissandoIx;

#[derive(Clone, Debug)]
pub struct GraphicalGlissando {
    pub glissando: GlissandoIx,
    pub line: Option<GraphicalLine>,
    pub staff_entries: Vec<GraphicalStaffEntryIx>,
    pub staff_line: Option<StaffLineIx>,
    pub width: Option<f64>,
    /// VexFlow colour format; undefined = black.
    pub color: Option<String>,
    pub vf: VexFlowGlissandoPart,
}

/// VexFlow part: filled in phase B (`vfTie: VF.StaveTie`).
#[derive(Clone, Debug, Default)]
pub struct VexFlowGlissandoPart {
    /// `vfTie`: the tab glissando drawn as a VexFlow tie.
    pub vf_tie: Option<pauta_engrave::stavetie::StaveTie>,
}

impl GraphicalGlissando {
    pub fn new(glissando: GlissandoIx) -> Self {
        GraphicalGlissando {
            glissando,
            line: None,
            staff_entries: Vec::new(),
            staff_line: None,
            width: None,
            color: None,
            vf: VexFlowGlissandoPart::default(),
        }
    }

    /// Sets `line` from the start and end notes (or the staff line's ends, for a glissando
    /// crossing a system break).
    pub fn calculate_line(g: &mut GraphicalMusicSheet, this: GraphicalGlissandoIx) {
        let rules = &g.sheet.rules;
        let gliss = &g[this];
        let source = g.sheet.glissando(gliss.glissando);
        let start_staff_entry = gliss.staff_entries[0];
        let end_staff_entry = *gliss.staff_entries.last().unwrap();

        let gliss_start_note =
            GraphicalStaffEntry::find_graphical_note_from_note(g, start_staff_entry, Some(source.start_note));
        let gliss_end_note = GraphicalStaffEntry::find_graphical_note_from_note(g, end_staff_entry, source.end_note);
        if gliss_start_note.is_none() && gliss_end_note.is_none() {
            return; // OSMD: "otherwise causes error" (M4_G_L19)
        }

        let staff_line = g[g[start_staff_entry].parent_measure].parent_staff_line;
        // x of a note relative to the staff line
        let note_x = |n: GraphicalNoteIx| {
            let se = g[g[n].parent_voice_entry].parent_staff_entry.expect("voice entry without staff entry");
            g.boxes[g[n].position_and_shape].relative_position().x
                + g.boxes[g[se].position_and_shape].relative_position().x
                + g.boxes[g[g[se].parent_measure].position_and_shape].relative_position().x
        };
        let abs_y = |n: Option<GraphicalNoteIx>| {
            // OSMD crashes on the missing note here
            g.boxes[g[n.expect("GraphicalGlissando.calculateLine: missing note")].position_and_shape]
                .absolute_position()
                .y
        };

        let mut start_x;
        let end_x;
        let start_y;
        let end_y;
        let start_on_this_line = g[g[start_staff_entry].parent_measure].parent_staff_line == gliss.staff_line;
        if let Some(start_note) = gliss_start_note
            && start_on_this_line
        {
            start_x = note_x(start_note) + rules.glissando_note_offset;
            // the relative position is imprecise (to the notehead), so OSMD takes the absolute one
            start_y = abs_y(gliss_start_note);
        } else {
            start_x = g[g[end_staff_entry].parent_measure].begin_instructions_width - 0.4;
            let sign = if source.direction == ColDirEnum::Down { -1.0 } else { 1.0 };
            start_y = abs_y(gliss_end_note) + sign * rules.glissando_staffline_start_y_distance_to_note;
        }
        let end_on_this_line = g[g[end_staff_entry].parent_measure].parent_staff_line == gliss.staff_line;
        if let Some(end_note) = gliss_end_note
            && end_on_this_line
        {
            // -0.5: the notehead's width (x is the notehead's centre)
            end_x = note_x(end_note) - 0.5 - rules.glissando_note_offset;
            if start_x > end_x {
                start_x = end_x - rules.glissando_staffline_start_minimum_width;
            }
            end_y = abs_y(gliss_end_note);
        } else {
            let staff_line = staff_line.expect("measure without staff line");
            let last_measure = *g[staff_line].measures.last().expect("staff line without measures");
            let last_source = g[last_measure].parent_source_measure.expect("measure without source measure");
            if g.sheet.source_measures[last_source.ix()].has_end_line {
                return;
            }
            end_x = g.boxes[g[staff_line].position_and_shape].size().width;
            if end_x - start_x > rules.glissando_staffline_end_offset {
                start_x = end_x - rules.glissando_staffline_end_offset;
            }
            let sign = if source.direction == ColDirEnum::Down { 1.0 } else { -1.0 };
            end_y = abs_y(gliss_start_note) + sign * rules.glissando_staffline_start_y_distance_to_note;
        }

        let start = PointF2D::new(start_x, start_y);
        let end = PointF2D::new(end_x, end_y);
        let width = gliss.width.unwrap_or(rules.glissando_default_width);
        let line = GraphicalLine::new(start, end, width, OutlineAndFillStyleEnum::BaseWritingColor, None);
        let gliss = &mut g[this];
        gliss.width = Some(width);
        gliss.line = Some(line);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::musical_score::graphical::graphical_slur::tests::fixture;
    use crate::musical_score::voice_data::Glissando;
    use crate::musical_score::voice_data::expressions::PlacementEnum;

    fn with_glissando(on_this_line: bool) -> (GraphicalMusicSheet, GraphicalGlissandoIx) {
        let (mut g, gs, sl) = fixture(PlacementEnum::Above);
        let notes: Vec<_> = (0..2).map(crate::musical_score::ix::NoteIx::new).collect();
        let gl = Glissando::create(&mut g.sheet, notes[0]);
        Glissando::add_note(&mut g.sheet, gl, notes[1]);
        g.sheet.glissando_mut(gl).end_note = Some(notes[1]);
        let mut gg = GraphicalGlissando::new(gl);
        gg.staff_entries = g[gs].staff_entries.clone();
        gg.staff_line = if on_this_line { Some(sl) } else { None };
        g.glissandi.push(gg);
        let system = g[g[sl].parent_music_system].position_and_shape;
        g.boxes.calculate_absolute_positions_recursive(system, 0.0, 0.0);
        (g, GraphicalGlissandoIx::new(0))
    }

    #[test]
    fn line_between_notes_on_the_same_staff_line() {
        let (mut g, gl) = with_glissando(true);
        GraphicalGlissando::calculate_line(&mut g, gl);
        let line = g[gl].line.clone().unwrap();
        // note x + offset 0.5; end: note x - notehead 0.5 - offset 0.5; y: the notes' absolute y
        assert_eq!(line.start, PointF2D::new(5.5, 1.0));
        assert_eq!(line.end, PointF2D::new(14.0, 1.0));
        assert_eq!(g[gl].width, Some(g.sheet.rules.glissando_default_width));
        assert_eq!(line.width, g.sheet.rules.glissando_default_width);
    }

    #[test]
    fn line_continued_from_and_to_other_staff_lines() {
        let (mut g, gl) = with_glissando(false);
        GraphicalGlissando::calculate_line(&mut g, gl);
        let rules = g.sheet.rules.clone();
        let line = g[gl].line.clone().unwrap();
        // neither note on this line: from the begin instructions to the line end, at most
        // GlissandoStafflineEndOffset long; equal pitches count as going down
        assert_eq!(line.end.x, 20.0);
        assert_eq!(line.start.x, 20.0 - rules.glissando_staffline_end_offset);
        assert_eq!(line.start.y, 1.0 - rules.glissando_staffline_start_y_distance_to_note);
        assert_eq!(line.end.y, 1.0 + rules.glissando_staffline_start_y_distance_to_note);
    }
}
