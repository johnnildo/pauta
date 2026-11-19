//! Port of `src/MusicalScore/Graphical/MusicSystem.ts` (OSMD 1.9.7) together with
//! `VexFlow/VexFlowMusicSystem.ts` (one concrete type).
//!
//! `rules` is `g.sheet.rules`. `ObjectsToRedraw` is never filled by OSMD and is left out.
//! The VexFlow overrides (`calculateBorders`, `createSystemLine`, the brackets) are ported here.

use indexmap::IndexMap;

use crate::common::data_objects::{Fraction, PointF2D};
use crate::common::enums::TextAlignmentEnum;
use crate::common::js::js_max;
use crate::musical_score::graphical::graphical_comment::GraphicalComment;
use crate::musical_score::graphical::graphical_label::GraphicalLabel;
use crate::musical_score::graphical::graphical_marked_area::GraphicalMarkedArea;
use crate::musical_score::graphical::graphical_measure::GraphicalMeasure;
use crate::musical_score::graphical::graphical_music_sheet::GraphicalMusicSheet;
use crate::musical_score::graphical::graphical_object::GraphicalObjectRef;
use crate::musical_score::graphical::ix::*;
use crate::musical_score::graphical::system_line::SystemLine;
use crate::musical_score::graphical::system_line_position::SystemLinePosition;
use crate::musical_score::graphical::system_lines_enum::SystemLinesEnum;
use crate::musical_score::graphical::vex_flow::vex_flow_converter;
use crate::musical_score::graphical::vex_flow::vex_flow_instrument_bracket::InstrumentBracket;
use crate::musical_score::instrumental_group::GroupMember;
use crate::musical_score::ix::{InstrumentIx, StaffIx};
use crate::musical_score::label::Label;
use crate::musical_score::music_sheet::MusicSheet;

#[derive(Clone, Debug)]
pub struct MusicSystem {
    pub position_and_shape: BoundingBoxIx,
    pub needs_to_be_redrawn: bool,
    pub parent: Option<GraphicalMusicPageIx>,
    pub id: usize,
    pub staff_lines: Vec<StaffLineIx>,
    pub graphical_measures: Vec<Vec<GraphicalMeasureIx>>,
    /// `Dictionary<Instrument, GraphicalLabel>`: keyed by `Instrument.toString()` (unique),
    /// iterated in insertion order.
    pub labels: IndexMap<InstrumentIx, GraphicalLabelIx>,
    pub measure_number_labels: Vec<GraphicalLabelIx>,
    pub max_label_length: f64,
    pub instrument_brackets: Vec<InstrumentBracketIx>,
    pub group_brackets: Vec<InstrumentBracketIx>,
    pub graphical_marked_areas: Vec<GraphicalMarkedArea>,
    pub graphical_comments: Vec<GraphicalComment>,
    pub system_lines: Vec<SystemLineIx>,
    pub breaks_page: bool,
}

impl MusicSystem {
    /// `new VexFlowMusicSystem(id, rules)` (the factory's `createMusicSystem`).
    pub fn create(g: &mut GraphicalMusicSheet, id: usize) -> MusicSystemIx {
        let ix = MusicSystemIx::new(g.systems.len());
        let bb = g.boxes.create(Some(GraphicalObjectRef::MusicSystem(ix)), None, false);
        g.systems.push(MusicSystem {
            position_and_shape: bb,
            needs_to_be_redrawn: true,
            parent: None,
            id,
            staff_lines: Vec::new(),
            graphical_measures: Vec::new(),
            labels: IndexMap::new(),
            measure_number_labels: Vec::new(),
            max_label_length: 0.0,
            instrument_brackets: Vec::new(),
            group_brackets: Vec::new(),
            graphical_marked_areas: Vec::new(),
            graphical_comments: Vec::new(),
            system_lines: Vec::new(),
            breaks_page: false,
        });
        ix
    }

    /// `Parent = value`: removes the system from its old page's list (but does not add it to
    /// the new one) and re-parents the box.
    pub fn set_parent(g: &mut GraphicalMusicSheet, this: MusicSystemIx, value: GraphicalMusicPageIx) {
        if let Some(old) = g[this].parent {
            let systems = &mut g[old].music_systems;
            if let Some(index) = systems.iter().position(|&s| s == this) {
                systems.remove(index);
            }
        }
        g[this].parent = Some(value);
        let (bb, page_bb) = (g[this].position_and_shape, g[value].position_and_shape);
        g.boxes.set_parent(bb, page_bb);
    }

    /// `NextSystem`. A system missing from its page's list gives the page's first system
    /// (`indexOf` -1 + 1), as in OSMD.
    pub fn next_system(g: &GraphicalMusicSheet, this: MusicSystemIx) -> Option<MusicSystemIx> {
        let parent = g[this].parent.expect("MusicSystem.NextSystem: no parent page");
        let systems = &g[parent].music_systems;
        let next = systems.iter().position(|&s| s == this).map_or(0, |i| i + 1);
        systems.get(next).copied()
    }

    /// `Labels`: the dictionary's values.
    pub fn labels(&self) -> Vec<GraphicalLabelIx> {
        self.labels.values().copied().collect()
    }

    /// The left vertical line connecting all staves.
    pub fn create_system_left_line(
        g: &mut GraphicalMusicSheet,
        this: MusicSystemIx,
        line_width: f64,
        system_labels_right_margin: f64,
        is_first_system: bool,
    ) {
        let mut x_position = -line_width / 2.0;
        if is_first_system {
            x_position = g[this].max_label_length + system_labels_right_margin - line_width / 2.0;
        }
        let staff_lines = g[this].staff_lines.clone();
        let top = g[staff_lines[0]].measures[0];
        let mut bottom = None;
        if staff_lines.len() > 1 {
            bottom = Some(g[staff_lines[staff_lines.len() - 1]].measures[0]);
        }
        let left_system_line = Self::create_system_line(
            g,
            this,
            x_position,
            line_width,
            SystemLinesEnum::SingleThin,
            SystemLinePosition::MeasureBegin,
            Some(top),
            bottom,
        );
        g[this].system_lines.push(left_system_line);
        let bb = g[left_system_line].position_and_shape;
        let parent = g.boxes[bb].parent().expect("SystemLine box has the system as parent");
        let (parent_top, parent_bottom) = (g.boxes[parent].border_top(), g.boxes[parent].border_bottom());
        let b = &mut g.boxes[bb];
        b.set_relative_position(PointF2D::new(x_position, 0.0));
        b.set_border_left(0.0);
        b.set_border_right(line_width);
        b.set_border_top(parent_top);
        b.set_border_bottom(parent_bottom);
        Self::create_lines_for_system_line(g, left_system_line);
    }

    /// The vertical line after (or before) a measure, created for the first staff of an
    /// instrument and reaching down to its last visible staff.
    #[allow(clippy::too_many_arguments)]
    pub fn create_vertical_line_for_measure(
        g: &mut GraphicalMusicSheet,
        this: MusicSystemIx,
        x_position: f64,
        line_width: f64,
        line_type: SystemLinesEnum,
        line_position: SystemLinePosition,
        measure_index: usize,
        measure: GraphicalMeasureIx,
    ) {
        let staff_line = g[measure].parent_staff_line.expect("MusicSystem.createVerticalLineForMeasure: no staff line");
        let staff_line_relative = g.boxes[g[staff_line].position_and_shape].relative_position();
        let parent_staff = g[staff_line].parent_staff;
        let instrument = g.sheet.staff(parent_staff).parent_instrument;
        let staves = g.sheet.instrument(instrument).staves.clone();
        if parent_staff == staves[0] {
            let mut bottom_measure = None;
            if staves.len() > 1 {
                let bottom_line = Self::get_bottom_staff_line(g, staff_line)
                    .expect("MusicSystem.createVerticalLineForMeasure: no bottom staff line");
                bottom_measure = g[bottom_line].measures.get(measure_index).copied();
            }
            let single_vertical_line_after_measure = Self::create_system_line(
                g,
                this,
                x_position,
                line_width,
                line_type,
                line_position,
                Some(measure),
                bottom_measure,
            );
            let system_x_position = staff_line_relative.x + x_position;
            let bb = g[single_vertical_line_after_measure].position_and_shape;
            let b = &mut g.boxes[bb];
            b.set_relative_position(PointF2D::new(system_x_position, 0.0));
            b.set_border_left(0.0);
            b.set_border_right(line_width);
            g[this].system_lines.push(single_vertical_line_after_measure);
        }
    }

    /// Empty in OSMD (and not overridden by `VexFlowMusicSystem`).
    pub fn set_y_positions_to_vertical_line_objects_and_create_lines(
        _g: &mut GraphicalMusicSheet,
        _this: MusicSystemIx,
    ) {
    }

    /// `VexFlowMusicSystem.calculateBorders`.
    pub fn calculate_borders(g: &mut GraphicalMusicSheet, this: MusicSystemIx) {
        if g[this].staff_lines.is_empty() {
            return;
        }
        let width = Self::calc_brackets_width(g, this);
        let bb = g[this].position_and_shape;
        g.boxes[bb].set_border_left(-width);
        g.boxes[bb].set_border_margin_left(-width);
        g.boxes[bb].x_borders_have_been_set = true;
        let first = g[this].staff_lines[0];
        let top = g[first].sky_bottom_line.get_sky_line_min();
        g.boxes[bb].set_border_top(top);
        g.boxes[bb].set_border_margin_top(top);
        let last = *g[this].staff_lines.last().expect("checked above");
        let bottom =
            g[last].sky_bottom_line.get_bottom_line_max() + g.boxes[g[last].position_and_shape].relative_position().y;
        let b = &mut g.boxes[bb];
        b.set_border_bottom(bottom);
        b.set_border_margin_bottom(bottom);
        b.x_borders_have_been_set = true;
        b.y_borders_have_been_set = true;
    }

    /// Empty in OSMD.
    pub fn align_begin_instructions(_g: &mut GraphicalMusicSheet, _this: MusicSystemIx) {}

    pub fn get_left_border_absolute_x_position(g: &GraphicalMusicSheet, this: MusicSystemIx) -> f64 {
        let first = g[this].staff_lines[0];
        g.boxes[g[first].position_and_shape].absolute_position().x + g[g[first].measures[0]].begin_instructions_width
    }

    pub fn get_right_border_absolute_x_position(g: &GraphicalMusicSheet, this: MusicSystemIx) -> f64 {
        let first = g[this].staff_lines[0];
        let line_end = g[first].staff_lines[0].as_ref().expect("MusicSystem: staff line without lines").end.x;
        g.boxes[g[first].position_and_shape].absolute_position().x + line_end
    }

    pub fn add_graphical_measures(
        g: &mut GraphicalMusicSheet,
        this: MusicSystemIx,
        graphical_measures: Vec<GraphicalMeasureIx>,
    ) {
        for &m in &graphical_measures {
            g[m].parent_music_system = Some(this);
        }
        g[this].graphical_measures.push(graphical_measures);
    }

    pub fn get_systems_first_time_stamp(g: &GraphicalMusicSheet, this: MusicSystemIx) -> Fraction {
        let m = g[g[this].graphical_measures[0][0]].parent_source_measure.expect("measure without source measure");
        g.sheet.source_measure(m).absolute_timestamp
    }

    pub fn get_systems_last_time_stamp(g: &GraphicalMusicSheet, this: MusicSystemIx) -> Fraction {
        let measures = &g[this].graphical_measures;
        let m = g[measures[measures.len() - 1][0]].parent_source_measure.expect("measure without source measure");
        let m = g.sheet.source_measure(m);
        Fraction::plus(m.absolute_timestamp, m.duration)
    }

    /// A brace for each instrument with more than one staff.
    pub fn create_instrument_brackets(
        g: &mut GraphicalMusicSheet,
        this: MusicSystemIx,
        instruments: &[InstrumentIx],
        _staff_height: f64,
    ) {
        for &instrument in instruments {
            let staves = g.sheet.instrument(instrument).staves.clone();
            if staves.len() > 1 {
                let mut first_staff_line = None;
                let mut last_staff_line = None;
                for &staff_line in &g[this].staff_lines {
                    let staff = g[staff_line].parent_staff;
                    if staff == staves[0] && g.sheet.staff(staff).visible {
                        first_staff_line = Some(staff_line);
                    }
                    if staff == staves[staves.len() - 1] && g.sheet.staff(staff).visible {
                        last_staff_line = Some(staff_line);
                    }
                }
                if let (Some(first), Some(last)) = (first_staff_line, last_staff_line) {
                    Self::create_instrument_bracket(g, this, first, last);
                }
            }
        }
    }

    /// A bracket for each instrumental group (recursively, braces below the top level).
    pub fn create_group_brackets(
        g: &mut GraphicalMusicSheet,
        this: MusicSystemIx,
        instrument_groups: &[GroupMember],
        _staff_height: f64,
        recursion_depth: usize,
    ) {
        for &instrument_group in instrument_groups {
            let members = group_members(&g.sheet, instrument_group).to_vec();
            if members.is_empty() {
                continue;
            }
            let instrument1 = Self::find_first_visible_instrument_in_instrumental_group(&g.sheet, &members);
            let instrument2 = Self::find_last_visible_instrument_in_instrumental_group(&g.sheet, &members);
            let (Some(instrument1), Some(instrument2)) = (instrument1, instrument2) else {
                continue;
            };
            let first_staff = g.sheet.instrument(instrument1).staves[0];
            let last_staff = g.sheet.instrument(instrument2).staves[0];
            let mut first_staff_line = None;
            let mut last_staff_line = None;
            for &staff_line in &g[this].staff_lines {
                if g[staff_line].parent_staff == first_staff {
                    first_staff_line = Some(staff_line);
                }
                if g[staff_line].parent_staff == last_staff {
                    last_staff_line = Some(staff_line);
                }
            }
            if let (Some(first), Some(last)) = (first_staff_line, last_staff_line) {
                Self::create_group_bracket(g, this, first, last, recursion_depth);
            }
            Self::create_group_brackets(g, this, &members, _staff_height, recursion_depth + 1);
        }
    }

    /// The instrument name labels (part names on the first system, abbreviations after).
    pub fn create_music_system_label(
        g: &mut GraphicalMusicSheet,
        this: MusicSystemIx,
        instrument_label_text_height: f64,
        system_labels_right_margin: f64,
        _label_margin_border_factor: f64,
        is_first_system: bool,
    ) {
        let original_system_labels_right_margin = system_labels_right_margin;
        let mut system_labels_right_margin = system_labels_right_margin;
        let staff_lines = g[this].staff_lines.clone();
        for staff_line in staff_lines {
            let instrument_ix = g.sheet.staff(g[staff_line].parent_staff).parent_instrument;
            let instrument = g.sheet.instrument(instrument_ix);
            let name_label = instrument.name_label.clone();
            let abbreviation = instrument.part_abbreviation.clone().unwrap_or_default();
            let instr_name_label: Label;
            if is_first_system {
                if !g.sheet.rules.render_part_names || !name_label.print {
                    instr_name_label = Label::new("", name_label.text_alignment, name_label.font, true);
                    system_labels_right_margin = 0.0;
                } else {
                    instr_name_label = name_label.clone();
                }
            } else {
                let rules = &g.sheet.rules;
                if !rules.render_part_abbreviations
                    || !rules.render_part_names
                    || g[this].staff_lines.len() == 1
                    || abbreviation.is_empty()
                {
                    return;
                }
                instr_name_label = Label::new(abbreviation, name_label.text_alignment, name_label.font, true);
            }
            if name_label.print {
                let bb = g[this].position_and_shape;
                let graphical_label = GraphicalLabel::create(
                    g,
                    instr_name_label,
                    instrument_label_text_height,
                    TextAlignmentEnum::LeftCenter,
                    Some(bb),
                );
                GraphicalLabel::set_label_position_and_shape_borders(g, graphical_label);
                g[this].labels.insert(instrument_ix, graphical_label);
            } else {
                system_labels_right_margin = 0.0;
            }
        }
        g[this].max_label_length = 0.0;
        for label in g[this].labels() {
            if !g[label].label.print {
                continue;
            }
            let width = g.boxes[g[label].position_and_shape].size().width;
            if width > g[this].max_label_length {
                g[this].max_label_length = width;
                system_labels_right_margin = original_system_labels_right_margin;
            }
        }
        Self::update_music_system_staff_line_x_position(g, this, system_labels_right_margin);
    }

    /// Each instrument label goes to the mean y of its instrument's staff lines, plus 2.
    pub fn set_music_system_labels_y_position(g: &mut GraphicalMusicSheet, this: MusicSystemIx) {
        let labels: Vec<(InstrumentIx, GraphicalLabelIx)> = g[this].labels.iter().map(|(&k, &v)| (k, v)).collect();
        let staff_lines = g[this].staff_lines.clone();
        let instrument_of =
            |g: &GraphicalMusicSheet, sl: StaffLineIx| g.sheet.staff(g[sl].parent_staff).parent_instrument;
        for (key, value) in labels {
            let mut yposition_sum = 0.0;
            let mut staff_counter = 0usize;
            for i in 0..staff_lines.len() {
                if instrument_of(g, staff_lines[i]) == key {
                    for &staff_line in &staff_lines[i..] {
                        if instrument_of(g, staff_line) != key {
                            break;
                        }
                        yposition_sum += g.boxes[g[staff_line].position_and_shape].relative_position().y;
                        staff_counter += 1;
                    }
                    break;
                }
            }
            if staff_counter > 0 {
                let bb = g[value].position_and_shape;
                g.boxes[bb].set_relative_position(PointF2D::new(0.0, yposition_sum / staff_counter as f64 + 2.0));
            }
        }
    }

    /// Whether two adjacent staff lines both have a staff entry with a staff entry link
    /// (needed by the y-spacing).
    pub fn check_staff_entries_for_staff_entry_link(g: &GraphicalMusicSheet, this: MusicSystemIx) -> bool {
        let has_link = |staff_line: StaffLineIx| {
            let mut found = false;
            for &measure in &g[staff_line].measures {
                for &staff_entry in &g[measure].staff_entries {
                    let source = g[staff_entry].source_staff_entry.expect("staff entry without sourceStaffEntry");
                    if g.sheet.source_staff_entry(source).staff_entry_link.is_some() {
                        found = true;
                    }
                }
            }
            found
        };
        let staff_lines = &g[this].staff_lines;
        let mut first = false;
        let mut second = false;
        for i in 0..staff_lines.len().saturating_sub(1) {
            if has_link(staff_lines[i]) {
                first = true;
            }
            if has_link(staff_lines[i + 1]) {
                second = true;
            }
        }
        first && second
    }

    /// The staff line of the last visible staff of `top_staff_line`'s instrument, in
    /// `top_staff_line`'s system.
    pub fn get_bottom_staff_line(g: &GraphicalMusicSheet, top_staff_line: StaffLineIx) -> Option<StaffLineIx> {
        let instrument = g.sheet.staff(g[top_staff_line].parent_staff).parent_instrument;
        let staves = &g.sheet.instrument(instrument).staves;
        let last_staff: Option<StaffIx> = staves.iter().rev().copied().find(|&s| g.sheet.staff(s).visible);
        let system = g[top_staff_line].parent_music_system;
        g[system].staff_lines.iter().copied().find(|&line| Some(g[line].parent_staff) == last_staff)
    }

    /// `VexFlowMusicSystem.createSystemLine`.
    #[allow(clippy::too_many_arguments)]
    pub fn create_system_line(
        g: &mut GraphicalMusicSheet,
        this: MusicSystemIx,
        _x_position: f64,
        _line_width: f64,
        line_type: SystemLinesEnum,
        line_position: SystemLinePosition,
        top_measure: Option<GraphicalMeasureIx>,
        bottom_measure: Option<GraphicalMeasureIx>,
    ) -> SystemLineIx {
        let mut render_initial_line = false;
        if let Some(bottom) = bottom_measure {
            render_initial_line = true;
            GraphicalMeasure::add_measure_line(g, bottom, line_type, line_position, true);
            if let Some(top) = top_measure {
                GraphicalMeasure::add_measure_line(g, top, line_type, line_position, render_initial_line);
            }
            let top = top_measure.expect("VexFlowMusicSystem.createSystemLine: bottom measure without top measure");
            let mut connector_x_shift = 0.0;
            if line_type == SystemLinesEnum::BoldThinDots
                && line_position == SystemLinePosition::MeasureBegin
                && g[top].begin_instructions_width > 0.0
            {
                let stave = GraphicalMeasure::get_vf_stave(g, top);
                connector_x_shift = g.vf[stave].get_modifier_x_shift(0);
            }
            GraphicalMeasure::line_to(
                g,
                bottom,
                top,
                vex_flow_converter::line(line_type, line_position),
                connector_x_shift,
            );
            if line_type == SystemLinesEnum::DotsBoldBoldDots {
                let bottom_line = g[bottom].parent_staff_line.expect("measure without staff line");
                let top_line = g[top].parent_staff_line.expect("measure without staff line");
                // `indexOf` is -1 for a measure not in its staff line: the next index is then 0
                let next_index = g[bottom_line].measures.iter().position(|&m| m == bottom).map_or(0, |i| i + 1);
                let next_bottom = g[bottom_line].measures.get(next_index).copied();
                let next_top = g[top_line].measures.get(next_index).copied();
                if let (Some(next_bottom), Some(next_top)) = (next_bottom, next_top) {
                    GraphicalMeasure::line_to(
                        g,
                        next_bottom,
                        next_top,
                        vex_flow_converter::line(SystemLinesEnum::BoldThinDots, line_position),
                        0.0,
                    );
                    GraphicalMeasure::add_measure_line(
                        g,
                        next_bottom,
                        SystemLinesEnum::BoldThinDots,
                        line_position,
                        true,
                    );
                }
            }
        } else if let Some(top) = top_measure {
            GraphicalMeasure::add_measure_line(g, top, line_type, line_position, render_initial_line);
        }
        SystemLine::create(g, line_type, line_position, this, top_measure, bottom_measure)
    }

    /// Empty in OSMD (and not overridden).
    pub fn create_lines_for_system_line(_g: &mut GraphicalMusicSheet, _system_line: SystemLineIx) {}

    /// The widest group or instrument bracket.
    pub fn calc_brackets_width(g: &GraphicalMusicSheet, this: MusicSystemIx) -> f64 {
        let mut width: f64 = 0.0;
        for &bracket in &g[this].group_brackets {
            width = js_max(width, g.boxes[g[bracket].position_and_shape].size().width);
        }
        for &bracket in &g[this].instrument_brackets {
            width = js_max(width, g.boxes[g[bracket].position_and_shape].size().width);
        }
        width
    }

    /// `VexFlowMusicSystem.createInstrumentBracket`: a `VexFlowInstrumentBrace`.
    pub fn create_instrument_bracket(
        g: &mut GraphicalMusicSheet,
        this: MusicSystemIx,
        first_staff_line: StaffLineIx,
        last_staff_line: StaffLineIx,
    ) {
        let bracket = Self::new_instrument_bracket(g, first_staff_line, last_staff_line, true, 0);
        g[this].instrument_brackets.push(bracket);
    }

    /// `VexFlowMusicSystem.createGroupBracket`: a bracket at depth 0, a brace below.
    pub fn create_group_bracket(
        g: &mut GraphicalMusicSheet,
        this: MusicSystemIx,
        first_staff_line: StaffLineIx,
        last_staff_line: StaffLineIx,
        recursion_depth: usize,
    ) {
        let bracket =
            Self::new_instrument_bracket(g, first_staff_line, last_staff_line, recursion_depth != 0, recursion_depth);
        g[this].group_brackets.push(bracket);
    }

    /// `new VexFlowInstrumentBracket/Brace(first, last, depth)`.
    fn new_instrument_bracket(
        g: &mut GraphicalMusicSheet,
        first_staff_line: StaffLineIx,
        last_staff_line: StaffLineIx,
        is_brace: bool,
        depth: usize,
    ) -> InstrumentBracketIx {
        InstrumentBracket::create(g, first_staff_line, last_staff_line, is_brace, depth)
    }

    fn find_first_visible_instrument_in_instrumental_group(
        sheet: &MusicSheet,
        members: &[GroupMember],
    ) -> Option<InstrumentIx> {
        for &member in members {
            match member {
                GroupMember::Instrument(i) => {
                    if sheet.instrument(i).is_visible(sheet) {
                        return Some(i);
                    }
                    continue;
                }
                GroupMember::Group(_) => {
                    return Self::find_first_visible_instrument_in_instrumental_group(
                        sheet,
                        group_members(sheet, member),
                    );
                }
            }
        }
        None
    }

    fn find_last_visible_instrument_in_instrumental_group(
        sheet: &MusicSheet,
        members: &[GroupMember],
    ) -> Option<InstrumentIx> {
        for &member in members.iter().rev() {
            match member {
                GroupMember::Instrument(i) => {
                    if sheet.instrument(i).is_visible(sheet) {
                        return Some(i);
                    }
                    continue;
                }
                GroupMember::Group(_) => {
                    return Self::find_last_visible_instrument_in_instrumental_group(
                        sheet,
                        group_members(sheet, member),
                    );
                }
            }
        }
        None
    }

    /// Moves the staff lines right of the labels and shortens them (and their lines) to match.
    fn update_music_system_staff_line_x_position(
        g: &mut GraphicalMusicSheet,
        this: MusicSystemIx,
        system_labels_right_margin: f64,
    ) {
        let max_label_length = g[this].max_label_length;
        let system_width = g.boxes[g[this].position_and_shape].size().width;
        for staff_line in g[this].staff_lines.clone() {
            let bb = g[staff_line].position_and_shape;
            let mut relative = g.boxes[bb].relative_position();
            relative.x = max_label_length + system_labels_right_margin;
            g.boxes[bb].set_relative_position(relative);
            g.boxes[bb].set_border_right(system_width - max_label_length - system_labels_right_margin);
            let width = g.boxes[bb].size().width;
            for line in g[staff_line].staff_lines.iter_mut() {
                // an unset line crashes OSMD here (`undefined.End`)
                let line =
                    line.as_mut().expect("MusicSystem.updateMusicSystemStaffLineXPosition: staff line not created");
                line.end = PointF2D::new(width, line.end.y);
            }
        }
    }
}

/// `InstrumentalGroups` of a group member (an instrument's own, usually empty, list).
fn group_members(sheet: &MusicSheet, member: GroupMember) -> &[GroupMember] {
    match member {
        GroupMember::Group(group) => &sheet.instrumental_group(group).instrumental_groups,
        GroupMember::Instrument(i) => &sheet.instrument(i).group.instrumental_groups,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::musical_score::graphical::graphical_line::GraphicalLine;
    use crate::musical_score::graphical::graphical_measure::{GraphicalMeasure, MeasureKind};
    use crate::musical_score::graphical::graphical_music_sheet::test_support::empty_graphical_sheet;
    use crate::musical_score::graphical::staff_line::StaffLine;
    use crate::musical_score::instrument::Instrument;
    use crate::musical_score::voice_data::Staff;

    /// A piano (two staves) in one system 100 wide, staff lines at y 0 and 10.
    fn piano_system() -> (GraphicalMusicSheet, MusicSystemIx, Vec<StaffLineIx>) {
        let mut g = empty_graphical_sheet();
        let mut piano = Instrument::new(0, "P1", None);
        piano.set_name("Piano");
        g.sheet.instruments.push(piano);
        for id in 1..=2 {
            let s = g.sheet.push_staff(Staff::new(InstrumentIx(0), id));
            g.sheet.instruments[0].staves.push(s);
        }
        let sys = MusicSystem::create(&mut g, 0);
        let sys_bb = g[sys].position_and_shape;
        g.boxes[sys_bb].set_border_right(100.0);
        let mut lines = Vec::new();
        for (i, &staff) in g.sheet.instruments[0].staves.clone().iter().enumerate() {
            let sl = StaffLine::create(&mut g, sys, staff);
            let bb = g[sl].position_and_shape;
            g.boxes[bb].set_relative_position(PointF2D::new(0.0, 10.0 * i as f64));
            for (j, line) in g[sl].staff_lines.iter_mut().enumerate() {
                let y = j as f64;
                *line = Some(GraphicalLine::with_defaults(PointF2D::new(0.0, y), PointF2D::new(100.0, y)));
            }
            let m = GraphicalMeasure::create(&mut g, MeasureKind::Normal, Some(staff), None, Some(sl));
            g[sl].measures.push(m);
            g[sys].staff_lines.push(sl);
            lines.push(sl);
        }
        (g, sys, lines)
    }

    #[test]
    fn labels_shift_staff_lines_and_center_vertically() {
        let (mut g, sys, lines) = piano_system();
        MusicSystem::create_music_system_label(&mut g, sys, 2.0, 1.0, 0.1, true);
        // "Piano": 5 chars * 0.5 * height 2 (test measurer)
        assert_eq!(g[sys].max_label_length, 5.0);
        // one label per instrument, though both staves created one
        assert_eq!(g[sys].labels().len(), 1);
        for &sl in &lines {
            let bb = &g.boxes[g[sl].position_and_shape];
            assert_eq!(bb.relative_position().x, 6.0);
            assert_eq!(bb.border_right(), 94.0);
            assert_eq!(g[sl].staff_lines[4].as_ref().unwrap().end, PointF2D::new(94.0, 4.0));
        }
        MusicSystem::set_music_system_labels_y_position(&mut g, sys);
        let label = g[sys].labels()[0];
        assert_eq!(g.boxes[g[label].position_and_shape].relative_position(), PointF2D::new(0.0, 7.0));

        // later systems: no abbreviation, no labels
        let (mut g2, sys2, _) = piano_system();
        MusicSystem::create_music_system_label(&mut g2, sys2, 2.0, 1.0, 0.1, false);
        assert!(g2[sys2].labels.is_empty());
    }

    #[test]
    fn left_line_brace_and_bottom_staff_line() {
        let (mut g, sys, lines) = piano_system();
        assert_eq!(MusicSystem::get_bottom_staff_line(&g, lines[0]), Some(lines[1]));
        let sys_bb = g[sys].position_and_shape;
        g.boxes[sys_bb].set_border_top(-3.0);
        g.boxes[sys_bb].set_border_bottom(14.0);
        MusicSystem::create_system_left_line(&mut g, sys, 0.2, 1.0, false);
        let line = g[sys].system_lines[0];
        assert_eq!(g[line].top_measure, Some(g[lines[0]].measures[0]));
        assert_eq!(g[line].bottom_measure, Some(g[lines[1]].measures[0]));
        let bb = &g.boxes[g[line].position_and_shape];
        assert_eq!((bb.relative_position().x, bb.border_top(), bb.border_bottom()), (-0.1, -3.0, 14.0));

        MusicSystem::create_instrument_brackets(&mut g, sys, &[InstrumentIx(0)], 4.0);
        assert_eq!(g[sys].instrument_brackets.len(), 1);
        assert!(g[g[sys].instrument_brackets[0]].is_brace);
        // the brace's size comes from VexFlow (phase B)
        assert_eq!(MusicSystem::calc_brackets_width(&g, sys), 0.0);

        let m = g[lines[0]].measures[0];
        MusicSystem::create_vertical_line_for_measure(
            &mut g,
            sys,
            30.0,
            0.2,
            SystemLinesEnum::ThinBold,
            SystemLinePosition::MeasureEnd,
            0,
            m,
        );
        let end_line = *g[sys].system_lines.last().unwrap();
        assert_eq!(g.boxes[g[end_line].position_and_shape].relative_position().x, 30.0);
        // only the instrument's first staff creates the line
        let m2 = g[lines[1]].measures[0];
        MusicSystem::create_vertical_line_for_measure(
            &mut g,
            sys,
            30.0,
            0.2,
            SystemLinesEnum::ThinBold,
            SystemLinePosition::MeasureEnd,
            0,
            m2,
        );
        assert_eq!(g[sys].system_lines.len(), 2);
    }
}
