//! Port of `src/MusicalScore/Graphical/GraphicalSlur.ts` (OSMD 1.9.7).
//!
//! `GraphicalSlur extends GraphicalCurve`: the curve is the [`GraphicalSlur::curve`] field.
//! Slurs live in `GraphicalMusicSheet::slurs`; methods that follow links take the sheet and the
//! slur's index. The private helpers that only use the rules take them as an argument.
//! `SVGElement` is left out (no DOM).
//!
//! Sky/bottom line indices are JS numbers (they can be -1 for an empty line); they stay `f64`.

use std::cmp::Ordering;

use crate::common::data_objects::{Fraction, Matrix2D, PointF2D};
use crate::common::js::{js_max, js_min};
use crate::musical_score::graphical::engraving_rules::EngravingRules;
use crate::musical_score::graphical::graphical_curve::GraphicalCurve;
use crate::musical_score::graphical::graphical_measure::GraphicalMeasure;
use crate::musical_score::graphical::graphical_music_sheet::GraphicalMusicSheet;
use crate::musical_score::graphical::graphical_staff_entry::GraphicalStaffEntry;
use crate::musical_score::graphical::ix::*;
use crate::musical_score::graphical::sky_bottom_line_calculator::SkyBottomLineCalculator;
use crate::musical_score::ix::{NoteIx, SlurIx};
use crate::musical_score::voice_data::expressions::PlacementEnum;
use crate::musical_score::voice_data::expressions::continuous_expressions::slur::Slur;
use crate::musical_score::voice_data::voice_entry::StemDirectionType;

const DEGREES_TO_RADIANS_FACTOR: f64 = std::f64::consts::PI / 180.0;

#[derive(Clone, Debug)]
pub struct GraphicalSlur {
    pub curve: GraphicalCurve,
    pub slur: SlurIx,
    pub staff_entries: Vec<GraphicalStaffEntryIx>,
    /// Undefined until calculated.
    pub placement: Option<PlacementEnum>,
    pub grace_start: bool,
    pub grace_end: bool,
}

/// Values that are `undefined` in OSMD propagate as NaN through the arithmetic.
fn is_meaningless(y: f64) -> bool {
    (y - f64::MAX).abs() < 0.0001 || (y - (-f64::MAX)).abs() < 0.0001
}

impl GraphicalSlur {
    pub fn new(slur: SlurIx) -> Self {
        GraphicalSlur {
            curve: GraphicalCurve::default(),
            slur,
            staff_entries: Vec::new(),
            placement: None,
            grace_start: false,
            grace_end: false,
        }
    }

    /// `GraphicalSlur.Compare`: by time span. A slur without staff entries is always smaller
    /// (even than another empty one, as in OSMD).
    pub fn compare(g: &GraphicalMusicSheet, x: GraphicalSlurIx, y: GraphicalSlurIx) -> Ordering {
        let (x, y) = (&g[x], &g[y]);
        if x.staff_entries.is_empty() {
            return Ordering::Less;
        } else if y.staff_entries.is_empty() {
            return Ordering::Greater;
        }
        let span = |s: &GraphicalSlur| {
            Fraction::minus(
                GraphicalStaffEntry::get_absolute_timestamp(g, *s.staff_entries.last().unwrap()),
                GraphicalStaffEntry::get_absolute_timestamp(g, s.staff_entries[0]),
            )
        };
        let x_span = span(x);
        let y_span = span(y);
        if x_span.real_value() > y_span.real_value() {
            return Ordering::Greater;
        }
        if y_span.real_value() > x_span.real_value() {
            return Ordering::Less;
        }
        Ordering::Equal
    }

    /// Calculates the curve (placement, end points, control points) and writes it into the staff
    /// line's sky- or bottom line.
    pub fn calculate_curve(g: &mut GraphicalMusicSheet, this: GraphicalSlurIx) {
        let rules = g.sheet.rules.clone();
        let source_slur = g.sheet.slur(g[this].slur).clone();
        let staff_entries = g[this].staff_entries.clone();
        let grace_start = g[this].grace_start;
        let grace_end = g[this].grace_end;
        let start_staff_entry = staff_entries[0];
        let end_staff_entry = *staff_entries.last().unwrap();

        // where the slur (not this graphical part of it) starts and ends; may be on another staff line
        let mut slur_start_note =
            GraphicalStaffEntry::find_graphical_note_from_note(g, start_staff_entry, source_slur.start_note);
        if slur_start_note.is_none() && grace_start {
            slur_start_note =
                GraphicalStaffEntry::find_graphical_note_from_grace_note(g, start_staff_entry, source_slur.start_note);
        }
        if slur_start_note.is_none() {
            slur_start_note = GraphicalStaffEntry::find_end_tie_graphical_note_from_note_with_starting_slur(
                g,
                start_staff_entry,
                source_slur.start_note,
                g[this].slur,
            );
        }
        let mut slur_end_note =
            GraphicalStaffEntry::find_graphical_note_from_note(g, end_staff_entry, source_slur.end_note);
        if slur_end_note.is_none() && grace_end {
            slur_end_note =
                GraphicalStaffEntry::find_graphical_note_from_grace_note(g, end_staff_entry, source_slur.end_note);
        }

        let staff_line = g[g[start_staff_entry].parent_measure].parent_staff_line.expect("measure without staff line");

        Self::calculate_placement(g, this, staff_line);

        let (start_x, mut start_y, end_x, mut end_y) =
            Self::calculate_start_and_end(g, this, slur_start_note, slur_end_note, staff_line, &rules);
        let min_angle = rules.slur_tangent_min_angle;
        let max_angle = rules.slur_tangent_max_angle;

        let rel = |g: &GraphicalMusicSheet, bb: BoundingBoxIx| g.boxes[bb].relative_position();
        let first = staff_entries[0];
        let last = *staff_entries.last().unwrap();
        let first_measure = g[first].parent_measure;
        let last_measure = g[last].parent_measure;
        let first_box = g[first].position_and_shape;
        let last_box = g[last].position_and_shape;
        let first_measure_box = g[first_measure].position_and_shape;
        let last_measure_box = g[last_measure].position_and_shape;
        let end_parent_x = || {
            let parent = g[end_staff_entry].staff_entry_parent.expect("grace staff entry without staffEntryParent");
            g.boxes[g[parent].position_and_shape].relative_position().x
        };
        let above = g[this].placement == Some(PlacementEnum::Above);

        if above {
            start_y -= rules.slur_note_head_y_offset;
            end_y -= rules.slur_note_head_y_offset;
        } else {
            start_y += rules.slur_note_head_y_offset;
            end_y += rules.slur_note_head_y_offset;
        }
        // the start's upper (lower) right and the end's upper (lower) left point
        let mut start_point = PointF2D::new(rel(g, first_measure_box).x + rel(g, first_box).x, start_y);
        if slur_start_note.is_some() {
            start_point.x += g.boxes[first_box].border_right();
        } else {
            // continued from the previous staff line: start after the first measure's instructions
            start_point.x = g[first_measure].begin_instructions_width;
        }
        if grace_start {
            start_point.x += rel(g, g[end_staff_entry].position_and_shape).x;
        }
        let mut end_point = PointF2D::new(rel(g, last_measure_box).x + rel(g, last_box).x, end_y);
        if slur_end_note.is_some() {
            end_point.x += g.boxes[last_box].border_left();
        } else {
            // continues on the next staff line: reach the end of this one
            end_point.x = rel(g, last_measure_box).x + g.boxes[last_measure_box].size().width;
        }
        if grace_end {
            end_point.x += end_parent_x();
        }

        let mut points = if above {
            Self::calculate_top_points(g, start_point, end_point, staff_line)
        } else {
            Self::calculate_bottom_points(g, start_point, end_point, staff_line)
        };
        if points.is_empty() {
            points.push(PointF2D::new(
                (end_point.x - start_point.x) / 2.0 + start_point.x,
                (end_point.y - start_point.y) / 2.0 + start_point.y,
            ));
        }

        let start_end_line_angle_radians = ((end_y - start_y) / (end_x - start_x)).atan();
        // translate the origin to the start (above: positive y upwards) and rotate so that the
        // end lies on the x axis; the inverse rotation is the transposed matrix
        let start2 = PointF2D::new(0.0, 0.0);
        let (rotation_matrix, mut end2) = if above {
            (
                Matrix2D::get_rotation_matrix(start_end_line_angle_radians),
                PointF2D::new(end_x - start_x, -(end_y - start_y)),
            )
        } else {
            (
                Matrix2D::get_rotation_matrix(-start_end_line_angle_radians),
                PointF2D::new(end_x - start_x, end_y - start_y),
            )
        };
        let transpose_matrix = rotation_matrix.get_transpose_matrix();
        end2 = rotation_matrix.vector_multiplication(&end2);
        let transformed_points = if above {
            Self::calculate_translated_and_rotated_point_list_above(&points, start_x, start_y, &rotation_matrix)
        } else {
            Self::calculate_translated_and_rotated_point_list_below(&points, start_x, start_y, &rotation_matrix)
        };

        let start_line_slope = Self::calculate_max_left_slope(&transformed_points, start2, end2);
        let end_line_slope = Self::calculate_max_right_slope(&transformed_points, start2, end2);
        // OSMD also computes the tangents' intersection point here (debug output only)
        let same_slope = (start_line_slope.abs() - end_line_slope.abs()).abs() < 0.0001;

        let height_width_ratio = Self::calculate_height_width_ratio(end2.x, &transformed_points);

        // the y offsets that would move the ends away from close objects are commented out in OSMD
        let start_y_offset = 0.0;
        let end_y_offset = 0.0;

        let mut start_angle = min_angle;
        let mut end_angle = -min_angle;
        if !same_slope {
            (start_angle, end_angle) = Self::calculate_angles(min_angle, start_line_slope, end_line_slope, max_angle);
        }

        let (mut start_control_point, mut end_control_point) = Self::calculate_control_points(
            &rules,
            end2.x,
            start_angle,
            end_angle,
            &transformed_points,
            height_width_ratio,
            start_y,
            end_y,
        );

        // back to the staff line's coordinates
        start_control_point = transpose_matrix.vector_multiplication(&start_control_point);
        start_control_point.x += start_x;
        end_control_point = transpose_matrix.vector_multiplication(&end_control_point);
        end_control_point.x += start_x;
        if above {
            start_control_point.y = -start_control_point.y + start_y;
            end_control_point.y = -end_control_point.y + start_y;
            g[this].curve = GraphicalCurve {
                bezier_start_pt: PointF2D::new(start_x, start_y - start_y_offset),
                bezier_start_control_pt: PointF2D::new(start_control_point.x, start_control_point.y - start_y_offset),
                bezier_end_control_pt: PointF2D::new(end_control_point.x, end_control_point.y - end_y_offset),
                bezier_end_pt: PointF2D::new(end_x, end_y - end_y_offset),
            };
        } else {
            start_control_point.y += start_y;
            end_control_point.y += start_y;
            g[this].curve = GraphicalCurve {
                bezier_start_pt: PointF2D::new(start_x, start_y + start_y_offset),
                bezier_start_control_pt: PointF2D::new(start_control_point.x, start_control_point.y + start_y_offset),
                bezier_end_control_pt: PointF2D::new(end_control_point.x, end_control_point.y + end_y_offset),
                bezier_end_pt: PointF2D::new(end_x, end_y + end_y_offset),
            };
        }

        // sample the curve into the sky (bottom) line
        let curve = g[this].curve.clone();
        let length = {
            let calc = &g[staff_line].sky_bottom_line;
            let line = if above { &calc.sky_line } else { &calc.bottom_line };
            line.as_ref().expect("sky/bottom line not calculated").len()
        };
        let start_index =
            SkyBottomLineCalculator::get_left_index_for_point_x(g, staff_line, curve.bezier_start_pt.x, length);
        let end_index =
            SkyBottomLineCalculator::get_left_index_for_point_x(g, staff_line, curve.bezier_end_pt.x, length);
        let distance = curve.bezier_end_pt.x - curve.bezier_start_pt.x;
        let sampling_unit = SkyBottomLineCalculator::sampling_unit(g);
        let mut i = start_index;
        while i < end_index {
            let diff = i / sampling_unit - curve.bezier_start_pt.x;
            let curve_point = curve.calculate_curve_point_at_index(diff.abs() / distance);
            let mut index = SkyBottomLineCalculator::get_left_index_for_point_x(g, staff_line, curve_point.x, length);
            let calc = &mut g[staff_line].sky_bottom_line;
            let line = if above { calc.sky_line.as_mut() } else { calc.bottom_line.as_mut() }.unwrap();
            let update = |v: f64| if above { js_min(v, curve_point.y) } else { js_max(v, curve_point.y) };
            if index >= start_index {
                line[index as usize] = update(line[index as usize]);
            }
            index += 1.0;
            if index < length as f64 {
                line[index as usize] = update(line[index as usize]);
            }
            i += 1.0;
        }
    }

    /// Start and end of the curve, relative to the staff line: `(startX, startY, endX, endY)`.
    /// Writes a placement VexFlow chose into the end voice entry's articulations.
    fn calculate_start_and_end(
        g: &mut GraphicalMusicSheet,
        this: GraphicalSlurIx,
        slur_start_note: Option<GraphicalNoteIx>,
        slur_end_note: Option<GraphicalNoteIx>,
        staff_line: StaffLineIx,
        rules: &EngravingRules,
    ) -> (f64, f64, f64, f64) {
        let placement = g[this].placement;
        let above = placement == Some(PlacementEnum::Above);
        let below = placement == Some(PlacementEnum::Below);
        let mut start_x;
        let mut start_y = 0.0;
        let mut end_x;
        let mut end_y = 0.0;

        // x of a note relative to the staff line, and its voice entry
        let note_x = |g: &GraphicalMusicSheet, note: GraphicalNoteIx, grace: bool| {
            let ve = g[note].parent_voice_entry;
            let se = g[ve].parent_staff_entry.expect("voice entry without staff entry");
            let m = g[se].parent_measure;
            let mut x = g.boxes[g[note].position_and_shape].relative_position().x
                + g.boxes[g[se].position_and_shape].relative_position().x
                + g.boxes[g[m].position_and_shape].relative_position().x;
            if grace {
                let parent = g[se].staff_entry_parent.expect("grace staff entry without staffEntryParent");
                x += g.boxes[g[parent].position_and_shape].relative_position().x;
            }
            (x, ve, se)
        };

        if let Some(start_note) = slur_start_note {
            let (x, ve, se) = note_x(g, start_note, g[this].grace_start);
            start_x = x;
            let ve_box = &g.boxes[g[ve].position_and_shape];
            if above {
                start_y = ve_box.relative_position().y + ve_box.border_top();
                if rules.slur_placement_use_sky_bottom_line {
                    // OSMD compares with endY, which is still 0 here
                    start_y = js_min(end_y, GraphicalStaffEntry::get_skyline_min(g, se));
                }
            } else {
                start_y = ve_box.relative_position().y + ve_box.border_bottom();
                if rules.slur_placement_use_sky_bottom_line {
                    start_y = js_max(end_y, GraphicalStaffEntry::get_bottomline_max(g, se));
                }
            }
            // move towards the notehead when the stem is on the slur's side
            let stem = g.sheet.voice_entry(g[ve].parent_voice_entry).stem_direction;
            if stem == StemDirectionType::Down && below {
                start_x -= 0.5;
            }
            if stem == StemDirectionType::Up && above {
                start_x += 0.5;
            }
        } else {
            start_x = 0.0;
        }

        if let Some(end_note) = slur_end_note {
            let (x, ve, se) = note_x(g, end_note, g[this].grace_end);
            end_x = x;
            // an articulation on the end note moves the end outwards
            let source_ve = g[ve].parent_voice_entry;
            let mut articulation_placement: Option<PlacementEnum> = None;
            for a in 0..g.sheet.voice_entry(source_ve).articulations.len() {
                articulation_placement = g.sheet.voice_entry(source_ve).articulations[a].placement;
                if articulation_placement == Some(PlacementEnum::NotYetDefined)
                    && let Some(p) = Self::articulation_placement_from_vexflow(g, end_note)
                {
                    g.sheet.voice_entry_mut(source_ve).articulations[a].placement = Some(p);
                    articulation_placement = Some(p);
                }
            }
            let ve_box = &g.boxes[g[ve].position_and_shape];
            if above {
                end_y = ve_box.relative_position().y + ve_box.border_top();
                if rules.slur_placement_use_sky_bottom_line {
                    end_y = js_min(end_y, GraphicalStaffEntry::get_skyline_min(g, se));
                }
                if articulation_placement == Some(PlacementEnum::Above) {
                    end_y -= rules.slur_end_articulation_y_offset;
                }
            } else {
                end_y = ve_box.relative_position().y + ve_box.border_bottom();
                if rules.slur_placement_use_sky_bottom_line {
                    end_y = js_max(end_y, GraphicalStaffEntry::get_bottomline_max(g, se));
                }
                if articulation_placement == Some(PlacementEnum::Below) {
                    end_y += rules.slur_end_articulation_y_offset;
                }
            }
            let stem = g.sheet.voice_entry(source_ve).stem_direction;
            if stem == StemDirectionType::Down && below {
                end_x -= 0.5;
            }
            if stem == StemDirectionType::Up && above {
                end_x += 0.5;
            }
        } else {
            end_x = g.boxes[g[staff_line].position_and_shape].size().width;
        }

        // a slur broken over systems: the open end at the height of the known one
        if slur_start_note.is_none() && slur_end_note.is_none() {
            start_y = -1.5;
            end_y = -1.5;
        }
        if slur_start_note.is_none() {
            start_y = if above { end_y - 1.0 } else { end_y + 1.0 };
        }
        if slur_end_note.is_none() {
            end_y = if above { start_y - 1.0 } else { start_y + 1.0 };
        }

        // a second slur starting/ending at the same note gets an offset
        let slur = g[this].slur;
        if Slur::start_note_has_more_starting_slurs(&g.sheet, slur) && Slur::is_slur_longer(&g.sheet, slur) {
            if above {
                start_y -= rules.slurs_starting_at_same_staff_entry_y_offset;
            } else {
                start_y += rules.slurs_starting_at_same_staff_entry_y_offset;
            }
        }
        if Slur::end_note_has_more_ending_slurs(&g.sheet, slur) && Slur::is_slur_longer(&g.sheet, slur) {
            if above {
                end_y -= rules.slurs_starting_at_same_staff_entry_y_offset;
            } else {
                end_y += rules.slurs_starting_at_same_staff_entry_y_offset;
            }
        }

        if above {
            start_y = js_min(start_y, 1.5);
            end_y = js_min(end_y, 1.5);
        } else {
            let staff_height = g[staff_line].staff_height;
            start_y = js_max(start_y, staff_height - 1.5);
            end_y = js_max(end_y, staff_height - 1.5);
        }

        (start_x, start_y, end_x, end_y)
    }

    /// The placement VexFlow gave the first articulation modifier of the note's `vfnote`, for an
    /// articulation whose placement is `NotYetDefined`; `None` without such a modifier.
    fn articulation_placement_from_vexflow(g: &GraphicalMusicSheet, note: GraphicalNoteIx) -> Option<PlacementEnum> {
        use pauta_engrave::modifier::{ModifierKind, Position};
        let (vf_note, _) = g[note].vf.vfnote?;
        for &modifier in &g.vf[vf_note].modifiers {
            let m = &g.vf[modifier];
            if matches!(m.kind, ModifierKind::Articulation(_)) {
                return match m.position {
                    Position::Above => Some(PlacementEnum::Above),
                    Position::Below => Some(PlacementEnum::Below),
                    _ => None,
                };
            }
        }
        None
    }

    fn calculate_placement(g: &mut GraphicalMusicSheet, this: GraphicalSlurIx, staff_line: StaffLineIx) {
        let source_slur = g.sheet.slur(g[this].slur).clone();
        if g.sheet.rules.slur_placement_from_xml && source_slur.placement_xml != Some(PlacementEnum::NotYetDefined) {
            g[this].placement = source_slur.placement_xml;
            return;
        }

        // a measure with several voices: below if the start or end note is in a linked voice
        let staff_entries = g[this].staff_entries.clone();
        for &gse in &staff_entries {
            if GraphicalMeasure::has_multiple_voices(g, g[gse].parent_measure) {
                let in_linked_voice = |n: Option<NoteIx>| {
                    let ve = g.sheet.note(n.expect("slur without start/end note")).voice_entry;
                    g.sheet.voice(g.sheet.voice_entry(ve).parent_voice).master.is_some()
                };
                g[this].placement = if in_linked_voice(source_slur.start_note) || in_linked_voice(source_slur.end_note)
                {
                    Some(PlacementEnum::Below)
                } else {
                    Some(PlacementEnum::Above)
                };
                return;
            }
        }

        // lyrics: above
        for &gse in &staff_entries {
            if !g[gse].lyrics_entries.is_empty() {
                g[this].placement = Some(PlacementEnum::Above);
                return;
            }
        }
        let start_staff_entry = staff_entries[0];
        let end_staff_entry = *staff_entries.last().unwrap();

        // single voice: opposite to the stems
        let stem_of = |se: GraphicalStaffEntryIx| {
            g.sheet.voice_entry(g[g[se].graphical_voice_entries[0]].parent_voice_entry).stem_direction
        };
        let start_stem_direction = stem_of(start_staff_entry);
        let end_stem_direction = stem_of(end_staff_entry);
        if start_stem_direction == end_stem_direction {
            let mut placement =
                if start_stem_direction == StemDirectionType::Up { PlacementEnum::Below } else { PlacementEnum::Above };
            if g.sheet.rules.slur_placement_at_stems {
                placement = if start_stem_direction == StemDirectionType::Up {
                    PlacementEnum::Above
                } else {
                    PlacementEnum::Below
                };
            }
            g[this].placement = Some(placement);
        } else {
            // the side with more room
            let start_box = &g.boxes[g[start_staff_entry].position_and_shape];
            let end_box = &g.boxes[g[end_staff_entry].position_and_shape];
            let start_measure_box = &g.boxes[g[g[start_staff_entry].parent_measure].position_and_shape];
            let end_measure_box = &g.boxes[g[g[end_staff_entry].parent_measure].position_and_shape];
            let mut s_x =
                start_box.border_left() + start_box.relative_position().x + start_measure_box.relative_position().x;
            let mut e_x =
                end_box.border_right() + end_box.relative_position().x + end_measure_box.relative_position().x;
            if g[this].grace_start {
                s_x += end_box.relative_position().x;
            }
            if g[this].grace_end {
                let parent = g[end_staff_entry].staff_entry_parent.expect("grace staff entry without staffEntryParent");
                e_x += g.boxes[g[parent].position_and_shape].relative_position().x;
            }
            // OSMD passes x positions where the method expects indices; it scales them itself
            let min_above = -SkyBottomLineCalculator::get_sky_line_min_in_range(g, staff_line, s_x, e_x);
            let max_below = SkyBottomLineCalculator::get_bottom_line_max_in_range(g, staff_line, s_x, e_x)
                - g[staff_line].staff_height;
            g[this].placement = Some(if max_below > min_above { PlacementEnum::Above } else { PlacementEnum::Below });
        }
    }

    /// The skyline points between start and end (case above); the default 0 is left out.
    fn calculate_top_points(
        g: &GraphicalMusicSheet,
        start: PointF2D,
        end: PointF2D,
        staff_line: StaffLineIx,
    ) -> Vec<PointF2D> {
        let line = g[staff_line].sky_bottom_line.sky_line.as_ref().expect("skyline not calculated");
        Self::calculate_line_points(g, start, end, staff_line, line)
    }

    /// The bottom line points between start and end (case below). OSMD skips 0 here too,
    /// although the comment says the default is 4.
    fn calculate_bottom_points(
        g: &GraphicalMusicSheet,
        start: PointF2D,
        end: PointF2D,
        staff_line: StaffLineIx,
    ) -> Vec<PointF2D> {
        let line = g[staff_line].sky_bottom_line.bottom_line.as_ref().expect("bottom line not calculated");
        Self::calculate_line_points(g, start, end, staff_line, line)
    }

    fn calculate_line_points(
        g: &GraphicalMusicSheet,
        start: PointF2D,
        end: PointF2D,
        staff_line: StaffLineIx,
        line: &[f64],
    ) -> Vec<PointF2D> {
        let mut points = Vec::new();
        let len = line.len();
        let mut start_index = SkyBottomLineCalculator::get_right_index_for_point_x(g, staff_line, start.x, len);
        let mut end_index = SkyBottomLineCalculator::get_left_index_for_point_x(g, staff_line, end.x, len);
        if start_index < 0.0 {
            start_index = 0.0;
        }
        if end_index >= len as f64 {
            end_index = len as f64 - 1.0;
        }
        let sampling_unit = SkyBottomLineCalculator::sampling_unit(g);
        let mut i = start_index;
        while i < end_index {
            let value = line[i as usize];
            if value != 0.0 {
                points.push(PointF2D::new((0.5 + i) / sampling_unit, value));
            }
            i += 1.0;
        }
        points
    }

    /// The steepest slope from the start to any point (at least the start-end slope), limited
    /// to 80 degrees.
    pub fn calculate_max_left_slope(points: &[PointF2D], start: PointF2D, end: PointF2D) -> f64 {
        let mut slope = -f64::MAX;
        let (x, y) = (start.x, start.y);
        for p in points {
            if is_meaningless(p.y) {
                continue;
            }
            slope = js_max(slope, (p.y - y) / (p.x - x));
        }
        slope = js_max(slope, (end.y - y).abs() / (end.x - x));
        js_min(slope, 5.6713)
    }

    /// The steepest slope from any point to the end, limited to -80 degrees.
    pub fn calculate_max_right_slope(points: &[PointF2D], start: PointF2D, end: PointF2D) -> f64 {
        let mut slope = f64::MAX;
        let (x, y) = (end.x, end.y);
        for p in points {
            if is_meaningless(p.y) {
                continue;
            }
            slope = js_min(slope, (y - p.y) / (x - p.x));
        }
        slope = js_min(slope, (y - start.y) / (x - start.x));
        js_max(slope, -5.6713)
    }

    pub fn get_point_list_max_y(points: &[PointF2D]) -> f64 {
        let mut max = -f64::MAX;
        for p in points {
            if is_meaningless(p.y) {
                continue;
            }
            max = js_max(max, p.y);
        }
        max
    }

    pub fn calculate_translated_and_rotated_point_list_above(
        points: &[PointF2D],
        start_x: f64,
        start_y: f64,
        rotation_matrix: &Matrix2D,
    ) -> Vec<PointF2D> {
        points
            .iter()
            .filter(|p| !is_meaningless(p.y))
            .map(|p| rotation_matrix.vector_multiplication(&PointF2D::new(p.x - start_x, -(p.y - start_y))))
            .collect()
    }

    pub fn calculate_translated_and_rotated_point_list_below(
        points: &[PointF2D],
        start_x: f64,
        start_y: f64,
        rotation_matrix: &Matrix2D,
    ) -> Vec<PointF2D> {
        points
            .iter()
            .filter(|p| !is_meaningless(p.y))
            .map(|p| rotation_matrix.vector_multiplication(&PointF2D::new(p.x - start_x, p.y - start_y)))
            .collect()
    }

    /// The highest (non-negative) point over the start-end distance.
    pub fn calculate_height_width_ratio(end_x: f64, points: &[PointF2D]) -> f64 {
        if points.is_empty() {
            return 0.0;
        }
        let max = js_max(0.0, Self::get_point_list_max_y(points));
        max / end_x
    }

    /// The two control points, in the rotated system where the end is `(end_x, 0)`.
    #[allow(clippy::too_many_arguments)]
    pub fn calculate_control_points(
        rules: &EngravingRules,
        end_x: f64,
        start_angle: f64,
        end_angle: f64,
        _points: &[PointF2D],
        height_width_ratio: f64,
        _start_y: f64,
        _end_y: f64,
    ) -> (PointF2D, PointF2D) {
        let mut height_factor = rules.slur_height_factor;
        let mut width_flatten_factor = 1.0;
        let cutoff_angle = rules.slur_height_flatten_long_slurs_cutoff_angle;
        let cutoff_width = rules.slur_height_flatten_long_slurs_cutoff_width;
        if start_angle > cutoff_angle && end_x > cutoff_width {
            // flatten steep, wide slurs: twice for width 70 (factor by width 1), more for steeper ones
            width_flatten_factor += end_x / 70.0 * rules.slur_height_flatten_long_slurs_factor_by_width;
            width_flatten_factor *= 1.0 + (start_angle / 30.0 * rules.slur_height_flatten_long_slurs_factor_by_angle);
            height_factor /= width_flatten_factor;
        }

        // the tangent lengths, as a share of the start-end distance
        let factor_start = js_min(
            0.5,
            js_max(0.1, 1.7 * start_angle / 80.0 * height_factor * js_max(height_width_ratio, 0.05).powf(0.4)),
        );
        let factor_end = js_min(
            0.5,
            js_max(0.1, 1.7 * (-end_angle) / 80.0 * height_factor * js_max(height_width_ratio, 0.05).powf(0.4)),
        );

        let mut start_control_point = PointF2D::new(
            end_x * factor_start * (start_angle * DEGREES_TO_RADIANS_FACTOR).cos(),
            end_x * factor_start * (start_angle * DEGREES_TO_RADIANS_FACTOR).sin(),
        );
        let mut end_control_point = PointF2D::new(
            end_x - (end_x * factor_end * (end_angle * DEGREES_TO_RADIANS_FACTOR).cos()),
            -(end_x * factor_end * (end_angle * DEGREES_TO_RADIANS_FACTOR).sin()),
        );
        // soften the slur "brute-force" (`undefined` and 0 disable it)
        let mut control_point_y_diff = start_control_point.y - end_control_point.y;
        while let Some(max_distance) = rules.slur_maximum_y_control_point_distance.filter(|&d| d != 0.0 && !d.is_nan())
            && control_point_y_diff.abs() > max_distance
        {
            if control_point_y_diff < 0.0 {
                start_control_point.y += 1.0;
                end_control_point.y -= 1.0;
            } else {
                start_control_point.y -= 1.0;
                end_control_point.y += 1.0;
            }
            control_point_y_diff = start_control_point.y - end_control_point.y;
        }
        (start_control_point, end_control_point)
    }

    /// The tangent angles in degrees from the slopes, 20 degrees steeper, clamped to
    /// `[min_angle, max_angle]` (start) and `[-max_angle, -min_angle]` (end).
    pub fn calculate_angles(min_angle: f64, start_line_slope: f64, end_line_slope: f64, max_angle: f64) -> (f64, f64) {
        let angle = 20.0;
        let mut calculated_start_angle = start_line_slope.atan() / DEGREES_TO_RADIANS_FACTOR;
        if start_line_slope > 0.0 {
            calculated_start_angle += angle;
        } else {
            calculated_start_angle -= angle;
        }
        let mut calculated_end_angle = end_line_slope.atan() / DEGREES_TO_RADIANS_FACTOR;
        if end_line_slope < 0.0 {
            calculated_end_angle -= angle;
        } else {
            calculated_end_angle += angle;
        }
        let left_angle = js_min(js_max(min_angle, calculated_start_angle), max_angle);
        let right_angle = js_max(js_min(-min_angle, calculated_end_angle), -max_angle);
        (left_angle, right_angle)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::common::data_objects::{AccidentalEnum, NoteEnum, Pitch};
    use crate::musical_score::graphical::graphical_measure::MeasureKind;
    use crate::musical_score::graphical::graphical_music_sheet::test_support::HalfWidthTextMeasurer;
    use crate::musical_score::graphical::graphical_note::GraphicalNote;
    use crate::musical_score::graphical::graphical_voice_entry::GraphicalVoiceEntry;
    use crate::musical_score::graphical::music_system::MusicSystem;
    use crate::musical_score::graphical::staff_line::StaffLine;
    use crate::musical_score::instrument::Instrument;
    use crate::musical_score::ix::SourceMeasureIx;
    use crate::musical_score::music_sheet::MusicSheet;
    use crate::musical_score::voice_data::expressions::OctaveEnum;
    use crate::musical_score::voice_data::instructions::clef_instruction::{ClefEnum, ClefInstruction};
    use crate::musical_score::voice_data::{Note, SourceMeasure, SourceStaffEntry, Staff, Voice, VoiceEntry};

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn angles_from_slopes() {
        let (s, e) = GraphicalSlur::calculate_angles(30.0, 1.0, -1.0, 80.0);
        assert!(close(s, 65.0) && close(e, -65.0), "{s} {e}");
        // flat slopes: clamped to the minimum angle
        assert_eq!(GraphicalSlur::calculate_angles(30.0, 0.0, 0.0, 80.0), (30.0, -30.0));
        // steep: clamped to the maximum
        assert_eq!(GraphicalSlur::calculate_angles(30.0, 100.0, -100.0, 80.0), (80.0, -80.0));
    }

    #[test]
    fn max_slopes_skip_meaningless_points_and_are_limited() {
        let start = PointF2D::new(0.0, 0.0);
        let end = PointF2D::new(4.0, 0.0);
        let pts = [PointF2D::new(1.0, 1.0), PointF2D::new(2.0, 3.0), PointF2D::new(3.0, f64::MAX)];
        assert_eq!(GraphicalSlur::calculate_max_left_slope(&pts, start, end), 1.5);
        assert_eq!(GraphicalSlur::calculate_max_right_slope(&pts, start, end), -1.5);
        let steep = [PointF2D::new(0.1, 10.0)];
        assert_eq!(GraphicalSlur::calculate_max_left_slope(&steep, start, end), 5.6713);
        // no points: the start-end slope (absolute value on the left side)
        assert_eq!(GraphicalSlur::calculate_max_left_slope(&[], start, PointF2D::new(4.0, -2.0)), 0.5);
        assert_eq!(GraphicalSlur::calculate_max_right_slope(&[], start, PointF2D::new(4.0, -2.0)), -0.5);
    }

    #[test]
    fn height_width_ratio_and_max_y() {
        let pts = [PointF2D::new(1.0, 1.0), PointF2D::new(2.0, 3.0), PointF2D::new(2.5, -f64::MAX)];
        assert_eq!(GraphicalSlur::get_point_list_max_y(&pts), 3.0);
        assert_eq!(GraphicalSlur::calculate_height_width_ratio(4.0, &pts), 0.75);
        assert_eq!(GraphicalSlur::calculate_height_width_ratio(4.0, &[PointF2D::new(1.0, -2.0)]), 0.0);
        assert_eq!(GraphicalSlur::calculate_height_width_ratio(4.0, &[]), 0.0);
        assert_eq!(GraphicalSlur::get_point_list_max_y(&[]), -f64::MAX);
    }

    #[test]
    fn translate_and_rotate_point_lists() {
        let quarter = Matrix2D::get_rotation_matrix(std::f64::consts::FRAC_PI_2);
        let pts = [PointF2D::new(3.0, 1.0), PointF2D::new(0.0, f64::MAX)];
        // above: y flips sign (positive up), then rotation by 90 degrees
        let above = GraphicalSlur::calculate_translated_and_rotated_point_list_above(&pts, 1.0, 2.0, &quarter);
        assert_eq!(above.len(), 1);
        assert!(close(above[0].x, -1.0) && close(above[0].y, 2.0), "{:?}", above[0]);
        let below = GraphicalSlur::calculate_translated_and_rotated_point_list_below(&pts, 1.0, 2.0, &quarter);
        assert!(close(below[0].x, 1.0) && close(below[0].y, 2.0), "{:?}", below[0]);
    }

    #[test]
    fn control_points_symmetric_flattened_and_softened() {
        let mut rules = EngravingRules::default();
        let (s, e) = GraphicalSlur::calculate_control_points(&rules, 10.0, 30.0, -30.0, &[], 0.25, 0.0, 0.0);
        let factor = 1.7 * 30.0 / 80.0 * 1.0 * 0.25f64.powf(0.4);
        let rad = 30.0 * DEGREES_TO_RADIANS_FACTOR;
        assert!(close(s.x, 10.0 * factor * rad.cos()) && close(s.y, 10.0 * factor * rad.sin()));
        assert!(close(e.x, 10.0 - 10.0 * factor * rad.cos()) && close(e.y, s.y));

        // steep and wide: flattened
        let (s2, _) = GraphicalSlur::calculate_control_points(&rules, 20.0, 60.0, -60.0, &[], 0.25, 0.0, 0.0);
        let wff = (1.0 + 20.0 / 70.0 * 0.24) * (1.0 + 60.0 / 30.0 * 0.36);
        let f2 = js_min(0.5, js_max(0.1, 1.7 * 60.0 / 80.0 * (1.0 / wff) * 0.25f64.powf(0.4)));
        assert!(close(s2.x, 20.0 * f2 * (60.0 * DEGREES_TO_RADIANS_FACTOR).cos()));

        // asymmetric with a maximum control point distance: moved in steps of 1
        let (a, b) = GraphicalSlur::calculate_control_points(&rules, 20.0, 80.0, -30.0, &[], 1.0, 0.0, 0.0);
        rules.slur_maximum_y_control_point_distance = Some(1.0);
        let (a2, b2) = GraphicalSlur::calculate_control_points(&rules, 20.0, 80.0, -30.0, &[], 1.0, 0.0, 0.0);
        assert!((a.y - b.y).abs() > 1.0);
        assert!((a2.y - b2.y).abs() <= 1.0);
        let steps = (a.y - a2.y).round();
        assert!(close(a.y - a2.y, steps) && close(b2.y - b.y, steps));
    }

    /// One staff line 20 wide with one measure and two staff entries (x 5 and 15) holding a
    /// quarter note each, and a slur between them.
    pub(crate) fn fixture(placement_xml: PlacementEnum) -> (GraphicalMusicSheet, GraphicalSlurIx, StaffLineIx) {
        let mut sheet = MusicSheet::new();
        let inst = sheet.push_instrument(Instrument::new(0, "P1", None));
        let staff = sheet.push_staff(Staff::new(inst, 1));
        sheet.staves.push(staff);
        let voice = sheet.push_voice(Voice::new(inst, 1.0));
        sheet.source_measures.push(SourceMeasure::new(1));
        let m = SourceMeasureIx(0);
        let mut notes = Vec::new();
        for k in 0..2 {
            let sse = sheet.push_source_staff_entry(SourceStaffEntry::new(None, Some(staff)));
            let ve = VoiceEntry::create(&mut sheet, Fraction::of(k as f64, 4.0), voice, Some(sse), false, false, false);
            let pitch = Pitch::new(NoteEnum::C, 1, AccidentalEnum::None);
            let note = sheet.push_note(Note::new(ve, Some(sse), Fraction::of(1.0, 4.0), Some(pitch), m, false));
            sheet.voice_entry_mut(ve).notes.push(note);
            notes.push(note);
        }
        let slur = sheet.push_slur(Slur {
            start_note: Some(notes[0]),
            end_note: Some(notes[1]),
            placement_xml: Some(placement_xml),
        });
        for &n in &notes {
            sheet.note_mut(n).slurs.push(slur);
        }

        let mut g = GraphicalMusicSheet::new(sheet, Box::new(HalfWidthTextMeasurer));
        let system = MusicSystem::create(&mut g, 0);
        let sl = StaffLine::create(&mut g, system, staff);
        let sl_box = g[sl].position_and_shape;
        g.boxes[sl_box].set_border_right(20.0);
        let gm = GraphicalMeasure::create(&mut g, MeasureKind::Normal, Some(staff), Some(m), Some(sl));
        g[sl].measures.push(gm);
        g[gm].begin_instructions_width = 2.0;
        let mut gses = Vec::new();
        for (k, &n) in notes.iter().enumerate() {
            let sse = g.sheet.note(n).parent_staff_entry;
            let gse = GraphicalStaffEntry::create(&mut g, gm, sse, None);
            g[gse].rel_in_measure_timestamp = Some(Fraction::of(k as f64, 4.0));
            let bb = g[gse].position_and_shape;
            g.boxes[bb].set_relative_position(PointF2D::new(5.0 + 10.0 * k as f64, 0.0));
            g.boxes[bb].set_border_left(-0.7);
            g.boxes[bb].set_border_right(0.7);
            g[gm].staff_entries.push(gse);
            let ve = g.sheet.note(n).voice_entry;
            let gve = GraphicalVoiceEntry::create(&mut g, ve, Some(gse));
            g[gse].graphical_voice_entries.push(gve);
            let vbb = g[gve].position_and_shape;
            g.boxes[vbb].set_relative_position(PointF2D::new(0.0, 1.0));
            g.boxes[vbb].set_border_top(-0.5);
            g.boxes[vbb].set_border_bottom(0.5);
            let gn = GraphicalNote::create(
                &mut g,
                n,
                gve,
                ClefInstruction::new(ClefEnum::G, 0.0, 2.0),
                OctaveEnum::None,
                None,
            );
            g[gve].notes.push(gn);
            gses.push(gse);
        }
        let len = (20.0 * g.sheet.rules.sampling_unit) as usize;
        let mut sky = vec![0.0; len];
        // an obstacle above the staff around x = 10
        for v in &mut sky[(9.5 * g.sheet.rules.sampling_unit) as usize..(10.5 * g.sheet.rules.sampling_unit) as usize] {
            *v = -3.0;
        }
        g[sl].sky_bottom_line.sky_line = Some(sky);
        g[sl].sky_bottom_line.bottom_line = Some(vec![4.0; len]);
        g.slurs.push(GraphicalSlur::new(slur));
        let gs = GraphicalSlurIx::new(0);
        g[gs].staff_entries = gses;
        (g, gs, sl)
    }

    #[test]
    fn curve_above_clears_obstacle_and_updates_skyline() {
        let (mut g, gs, sl) = fixture(PlacementEnum::Above);
        GraphicalSlur::calculate_curve(&mut g, gs);
        let su = g.sheet.rules.sampling_unit;
        let c = &g[gs].curve;
        assert_eq!(g[gs].placement, Some(PlacementEnum::Above));
        // the voice entry's top (0.5), minus the notehead offset
        assert_eq!(c.bezier_start_pt, PointF2D::new(5.0, 0.0));
        assert_eq!(c.bezier_end_pt, PointF2D::new(15.0, 0.0));
        assert!(c.bezier_start_control_pt.y < -3.0 && c.bezier_end_control_pt.y < -3.0, "{c:?}");
        assert!(c.bezier_start_control_pt.x > 5.0 && c.bezier_end_control_pt.x < 15.0);
        let mid = c.calculate_curve_point_at_index(0.5);
        // the tangent heuristic does not guarantee clearing the obstacle (-3) completely
        assert!(mid.y < -2.9, "{mid:?}");
        let sky = g[sl].sky_bottom_line.sky_line.as_ref().unwrap();
        // the skyline now follows the curve between the ends, and is untouched outside
        assert!(sky[(7.0 * su) as usize] < -1.0);
        assert!(sky[(10.0 * su) as usize] <= -3.0);
        assert_eq!(sky[(4.0 * su) as usize], 0.0);
        assert_eq!(sky[(16.0 * su) as usize], 0.0);
    }

    #[test]
    fn curve_below_updates_bottom_line() {
        let (mut g, gs, sl) = fixture(PlacementEnum::Below);
        GraphicalSlur::calculate_curve(&mut g, gs);
        let su = g.sheet.rules.sampling_unit;
        let c = &g[gs].curve;
        // the voice entry's bottom (1.5) is clamped to staff height - 1.5, plus the notehead offset
        assert_eq!(c.bezier_start_pt, PointF2D::new(5.0, 3.0));
        assert_eq!(c.bezier_end_pt, PointF2D::new(15.0, 3.0));
        // a flat bottom line gives equal slopes at both ends: the fixed minimum angles (30)
        let factor = 1.7 * 30.0 / 80.0 * (1.0f64 / 10.0).powf(0.4);
        let rad = 30.0 * DEGREES_TO_RADIANS_FACTOR;
        assert!(close(c.bezier_start_control_pt.x, 5.0 + 10.0 * factor * rad.cos()));
        assert!(close(c.bezier_start_control_pt.y, 3.0 + 10.0 * factor * rad.sin()));
        assert!(close(c.bezier_end_control_pt.y, c.bezier_start_control_pt.y));
        // the curve stays above 4, so the bottom line keeps its values
        let bottom = g[sl].sky_bottom_line.bottom_line.as_ref().unwrap();
        assert!(bottom.iter().all(|&v| v == 4.0));
        assert!(c.calculate_curve_point_at_index(0.5).y < 4.0);
        let _ = su;
    }

    #[test]
    fn placement_from_stems_and_compare() {
        let (mut g, gs, _) = fixture(PlacementEnum::NotYetDefined);
        let ves: Vec<_> = g.sheet.voice_entries.iter().map(|_| ()).collect();
        assert_eq!(ves.len(), 2);
        for ve in g.sheet.voice_entries.iter_mut() {
            ve.stem_direction = StemDirectionType::Up;
        }
        GraphicalSlur::calculate_curve(&mut g, gs);
        assert_eq!(g[gs].placement, Some(PlacementEnum::Below));

        // compare by span: a slur over both entries is longer than one over the first only
        g.slurs.push(GraphicalSlur::new(g[gs].slur));
        let short = GraphicalSlurIx::new(1);
        g[short].staff_entries = vec![g[gs].staff_entries[0]];
        assert_eq!(GraphicalSlur::compare(&g, gs, short), Ordering::Greater);
        assert_eq!(GraphicalSlur::compare(&g, short, gs), Ordering::Less);
        g.slurs.push(GraphicalSlur::new(g[gs].slur));
        let empty = GraphicalSlurIx::new(2);
        assert_eq!(GraphicalSlur::compare(&g, empty, empty), Ordering::Less);
    }
}
