//! Port of `src/MusicalScore/Graphical/GraphicalContinuousDynamicExpression.ts` (OSMD 1.9.7),
//! with the constructor of `VexFlow/VexFlowContinuousDynamicExpression.ts` (the verbal label).
//! `ISqueezable` has this one implementation and is not a trait here.
//!
//! ALIAS: OSMD shares point objects between the wedge lines and the expression's box:
//! - `addWedgeLines` gives both lines of a pair the same start point, so moving the start of
//!   `lines[0]` moves `lines[1]` (pairs from `addDoubleLines` do not share);
//! - `calcPsi` assigns `PositionAndShape.RelativePosition = lines[0].Start`, so until the lines
//!   are recreated, moving that start moves the box (and the reverse).
//!
//! Both are tracked (`pair_shares_start`, `psi_is_line0_start`) and every write through this
//! module keeps the shared points equal. Code elsewhere that moves the box of a wedge in place
//! (`RelativePosition.x/y = ...` after `calcPsi`) moves `lines[0].Start` in OSMD; it must call
//! [`GraphicalContinuousDynamicExpression::sync_line_start_from_psi`] afterwards.

use crate::common::data_objects::PointF2D;
use crate::common::enums::{FontStyles, TextAlignmentEnum};
use crate::musical_score::graphical::abstract_graphical_expression::{GraphicalExpression, GraphicalExpressionKind};
use crate::musical_score::graphical::engraving_rules::EngravingRules;
use crate::musical_score::graphical::graphical_label::GraphicalLabel;
use crate::musical_score::graphical::graphical_line::GraphicalLine;
use crate::musical_score::graphical::graphical_music_sheet::GraphicalMusicSheet;
use crate::musical_score::graphical::ix::*;
use crate::musical_score::graphical::sky_bottom_line_calculator::SkyBottomLineCalculator;
use crate::musical_score::ix::{ContinuousDynamicExpressionIx, SourceMeasureIx};
use crate::musical_score::label::Label;
use crate::musical_score::voice_data::expressions::{ContDynamicEnum, PlacementEnum};

/// The subclass fields; the shared ones are on
/// [`GraphicalExpression`](super::abstract_graphical_expression::GraphicalExpression).
#[derive(Clone, Debug)]
pub struct GraphicalContinuousDynamicExpression {
    pub expression: ContinuousDynamicExpressionIx,
    /// The wedge reaches over a system border and is split.
    pub is_splitted_part: bool,
    pub not_to_be_removed: bool,
    /// Change only through this module's methods (see the module docs on ALIAS).
    pub lines: Vec<GraphicalLine>,
    pub start_measure: Option<GraphicalMeasureIx>,
    pub end_measure: Option<GraphicalMeasureIx>,
    pub is_soft_accent: bool,
    /// ALIAS: per pair of lines (`lines[2k]`, `lines[2k+1]`), whether they share their start point.
    pair_shares_start: Vec<bool>,
    /// ALIAS: the box's relative position is `lines[0].start`.
    psi_is_line0_start: bool,
}

impl GraphicalContinuousDynamicExpression {
    pub fn new(expression: ContinuousDynamicExpressionIx) -> Self {
        GraphicalContinuousDynamicExpression {
            expression,
            is_splitted_part: false,
            not_to_be_removed: false,
            lines: Vec::new(),
            start_measure: None,
            end_measure: None,
            is_soft_accent: false,
            pair_shares_start: Vec::new(),
            psi_is_line0_start: false,
        }
    }

    /// `new VexFlowContinuousDynamicExpression(continuousDynamic, staffLine, measure, textHeight)`.
    pub fn create(
        g: &mut GraphicalMusicSheet,
        continuous_dynamic: ContinuousDynamicExpressionIx,
        staff_line: StaffLineIx,
        measure: Option<SourceMeasureIx>,
        text_height: Option<f64>,
    ) -> GraphicalExpressionIx {
        let ix = GraphicalExpression::create(
            g,
            staff_line,
            GraphicalExpressionKind::ContinuousDynamic(Self::new(continuous_dynamic)),
            measure,
        );
        if Self::is_verbal(g, ix) {
            let cd = g.sheet.continuous_dynamic_expression(continuous_dynamic);
            let source_label = Label::from_text(cd.label());
            let color_xml = cd.base.color_xml.clone();
            let height = match text_height {
                Some(h) if h != 0.0 => h,
                _ => g.sheet.rules.continuous_dynamic_text_height,
            };
            let psi = g[ix].position_and_shape;
            let label = GraphicalLabel::create(g, source_label, height, TextAlignmentEnum::LeftCenter, Some(psi));
            g[ix].label = Some(label);
            g[label].label.font_style = Some(FontStyles::Italic);
            GraphicalLabel::set_label_position_and_shape_borders(g, label);
            g.boxes.calculate_bounding_box(psi, None);
            if let Some(color) = color_xml
                && !color.is_empty()
                && g.sheet.rules.expressions_use_xml_color
            {
                g[label].color_xml = Some(color);
            }
        }
        ix
    }

    fn get(g: &GraphicalMusicSheet, this: GraphicalExpressionIx) -> &GraphicalContinuousDynamicExpression {
        match &g[this].kind {
            GraphicalExpressionKind::ContinuousDynamic(c) => c,
            _ => panic!("not a GraphicalContinuousDynamicExpression"),
        }
    }

    fn get_mut(g: &mut GraphicalMusicSheet, this: GraphicalExpressionIx) -> &mut GraphicalContinuousDynamicExpression {
        match &mut g[this].kind {
            GraphicalExpressionKind::ContinuousDynamic(c) => c,
            _ => panic!("not a GraphicalContinuousDynamicExpression"),
        }
    }

    fn dynamic_type(g: &GraphicalMusicSheet, this: GraphicalExpressionIx) -> Option<ContDynamicEnum> {
        g.sheet.continuous_dynamic_expression(Self::get(g, this).expression).dynamic_type
    }

    /// The staff line where the expression ends.
    pub fn end_staff_line(g: &GraphicalMusicSheet, this: GraphicalExpressionIx) -> Option<StaffLineIx> {
        Self::get(g, this).end_measure.and_then(|m| g[m].parent_staff_line)
    }

    /// A text instruction ("cresc.") rather than a wedge.
    pub fn is_verbal(g: &GraphicalMusicSheet, this: GraphicalExpressionIx) -> bool {
        !g.sheet.continuous_dynamic_expression(Self::get(g, this).expression).label().is_empty()
    }

    /// `Err` where `updateInRange` throws in OSMD (an inverted range).
    pub fn update_sky_bottom_line(g: &mut GraphicalMusicSheet, this: GraphicalExpressionIx) -> Result<(), String> {
        let staff_line = g[this].parent_staff_line;
        let is_verbal = Self::is_verbal(g, this);
        let label_box = g[this].label.map(|l| g[l].position_and_shape);
        let (left, right) = if is_verbal {
            let lb = &g.boxes[label_box.expect("verbal continuous dynamic without label")];
            (lb.relative_position().x + lb.border_margin_left(), lb.relative_position().x + lb.border_margin_right())
        } else {
            (0.0, 0.0)
        };
        let cde = Self::get(g, this);
        let is_soft_accent = cde.is_soft_accent;
        let lines = cde.lines.clone();
        let dynamic_type = Self::dynamic_type(g, this);
        let placement = GraphicalExpression::placement(g, this);
        match placement {
            PlacementEnum::Above => {
                if is_soft_accent {
                    SkyBottomLineCalculator::update_sky_line_with_wedge(g, staff_line, lines[0].start, lines[0].end);
                    SkyBottomLineCalculator::update_sky_line_with_wedge(g, staff_line, lines[2].end, lines[2].start);
                    SkyBottomLineCalculator::update_sky_line_with_line(
                        g,
                        staff_line,
                        lines[0].end,
                        lines[2].end,
                        lines[0].end.y,
                    );
                } else if !is_verbal {
                    if dynamic_type == Some(ContDynamicEnum::Crescendo) {
                        SkyBottomLineCalculator::update_sky_line_with_wedge(
                            g,
                            staff_line,
                            lines[0].start,
                            lines[0].end,
                        );
                    } else if dynamic_type == Some(ContDynamicEnum::Diminuendo) {
                        SkyBottomLineCalculator::update_sky_line_with_wedge(
                            g,
                            staff_line,
                            lines[0].end,
                            lines[0].start,
                        );
                    }
                } else {
                    let lb = &g.boxes[label_box.expect("verbal continuous dynamic without label")];
                    let y_value = lb.border_margin_top() + lb.relative_position().y;
                    SkyBottomLineCalculator::update_sky_line_in_range(g, staff_line, left, right, y_value)?;
                }
            }
            PlacementEnum::Below => {
                if !is_verbal {
                    if dynamic_type == Some(ContDynamicEnum::Crescendo) {
                        SkyBottomLineCalculator::update_bottom_line_with_wedge(
                            g,
                            staff_line,
                            lines[1].start,
                            lines[1].end,
                        );
                    } else if dynamic_type == Some(ContDynamicEnum::Diminuendo) {
                        SkyBottomLineCalculator::update_bottom_line_with_wedge(
                            g,
                            staff_line,
                            lines[1].end,
                            lines[1].start,
                        );
                    }
                } else {
                    let lb = &g.boxes[label_box.expect("verbal continuous dynamic without label")];
                    let y_value = lb.border_margin_bottom() + lb.relative_position().y;
                    SkyBottomLineCalculator::update_bottom_line_in_range(g, staff_line, left, right, y_value)?;
                }
            }
            _ => {} // OSMD logs an error
        }
        Ok(())
    }

    /// Crescendo lines for a whole wedge. `None` arguments take the rules' defaults.
    pub fn create_crescendo_lines(
        g: &mut GraphicalMusicSheet,
        this: GraphicalExpressionIx,
        start_x: f64,
        end_x: f64,
        y: f64,
        wedge_opening_length: Option<f64>,
        wedge_line_width: Option<f64>,
    ) {
        let rules = &g.sheet.rules;
        let wedge_opening_length = wedge_opening_length.unwrap_or(rules.wedge_opening_length);
        let wedge_line_width = wedge_line_width.unwrap_or(rules.wedge_line_width);
        let line_start = PointF2D::new(start_x, y);
        let upper_line_end = PointF2D::new(end_x, y - wedge_opening_length / 2.0);
        let lower_line_end = PointF2D::new(end_x, y + wedge_opening_length / 2.0);
        Self::add_wedge_lines(g, this, line_start, upper_line_end, lower_line_end, wedge_line_width);
    }

    /// Crescendo lines of the first part of a wedge split by a system break.
    pub fn create_first_half_crescendo_lines(
        g: &mut GraphicalMusicSheet,
        this: GraphicalExpressionIx,
        start_x: f64,
        end_x: f64,
        y: f64,
        wedge_measure_end_opening_length: Option<f64>,
        wedge_line_width: Option<f64>,
    ) {
        let rules = &g.sheet.rules;
        let wedge_measure_end_opening_length =
            wedge_measure_end_opening_length.unwrap_or(rules.wedge_measure_end_opening_length);
        let wedge_line_width = wedge_line_width.unwrap_or(rules.wedge_line_width);
        let line_start = PointF2D::new(start_x, y);
        let upper_line_end = PointF2D::new(end_x, y - wedge_measure_end_opening_length / 2.0);
        let lower_line_end = PointF2D::new(end_x, y + wedge_measure_end_opening_length / 2.0);
        Self::add_wedge_lines(g, this, line_start, upper_line_end, lower_line_end, wedge_line_width);
    }

    /// Crescendo lines of the second part of a split wedge.
    #[allow(clippy::too_many_arguments)]
    pub fn create_second_half_crescendo_lines(
        g: &mut GraphicalMusicSheet,
        this: GraphicalExpressionIx,
        start_x: f64,
        end_x: f64,
        y: f64,
        wedge_measure_begin_opening_length: Option<f64>,
        wedge_opening_length: Option<f64>,
        wedge_line_width: Option<f64>,
    ) {
        let rules = &g.sheet.rules;
        let wedge_measure_begin_opening_length =
            wedge_measure_begin_opening_length.unwrap_or(rules.wedge_measure_begin_opening_length);
        let wedge_opening_length = wedge_opening_length.unwrap_or(rules.wedge_opening_length);
        let wedge_line_width = wedge_line_width.unwrap_or(rules.wedge_line_width);
        let upper_line_start = PointF2D::new(start_x, y - wedge_measure_begin_opening_length / 2.0);
        let lower_line_start = PointF2D::new(start_x, y + wedge_measure_begin_opening_length / 2.0);
        let upper_line_end = PointF2D::new(end_x, y - wedge_opening_length / 2.0);
        let lower_line_end = PointF2D::new(end_x, y + wedge_opening_length / 2.0);
        Self::add_double_lines(
            g,
            this,
            upper_line_start,
            upper_line_end,
            lower_line_start,
            lower_line_end,
            wedge_line_width,
        );
    }

    /// Recreates the crescendo lines (whole wedge or either split part).
    pub fn recalculate_crescendo_lines(
        g: &mut GraphicalMusicSheet,
        this: GraphicalExpressionIx,
        start_x: f64,
        end_x: f64,
        y: f64,
    ) {
        let cde = Self::get(g, this);
        let is_second_half_split = (cde.lines[0].start.y - cde.lines[1].start.y).abs() > 0.0001;
        let is_splitted_part = cde.is_splitted_part;
        Self::clean_up(g, this);
        if is_second_half_split {
            Self::create_second_half_crescendo_lines(g, this, start_x, end_x, y, None, None, None);
        } else if is_splitted_part {
            Self::create_first_half_crescendo_lines(g, this, start_x, end_x, y, None, None);
        } else {
            Self::create_crescendo_lines(g, this, start_x, end_x, y, None, None);
        }
    }

    /// Diminuendo lines for a whole wedge.
    pub fn create_diminuendo_lines(
        g: &mut GraphicalMusicSheet,
        this: GraphicalExpressionIx,
        start_x: f64,
        end_x: f64,
        y: f64,
        wedge_opening_length: Option<f64>,
        wedge_line_width: Option<f64>,
    ) {
        let rules = &g.sheet.rules;
        let wedge_opening_length = wedge_opening_length.unwrap_or(rules.wedge_opening_length);
        let wedge_line_width = wedge_line_width.unwrap_or(rules.wedge_line_width);
        let upper_wedge_start = PointF2D::new(start_x, y - wedge_opening_length / 2.0);
        let lower_wedge_start = PointF2D::new(start_x, y + wedge_opening_length / 2.0);
        let wedge_end = PointF2D::new(end_x, y);
        Self::add_wedge_lines(g, this, wedge_end, upper_wedge_start, lower_wedge_start, wedge_line_width);
    }

    /// Diminuendo lines of the first part of a split wedge.
    #[allow(clippy::too_many_arguments)]
    pub fn create_first_half_diminuendo_lines(
        g: &mut GraphicalMusicSheet,
        this: GraphicalExpressionIx,
        start_x: f64,
        end_x: f64,
        y: f64,
        wedge_opening_length: Option<f64>,
        wedge_measure_end_opening_length: Option<f64>,
        wedge_line_width: Option<f64>,
    ) {
        let rules = &g.sheet.rules;
        let wedge_opening_length = wedge_opening_length.unwrap_or(rules.wedge_opening_length);
        let wedge_measure_end_opening_length =
            wedge_measure_end_opening_length.unwrap_or(rules.wedge_measure_end_opening_length);
        let wedge_line_width = wedge_line_width.unwrap_or(rules.wedge_line_width);
        let upper_line_start = PointF2D::new(start_x, y - wedge_opening_length / 2.0);
        let lower_line_start = PointF2D::new(start_x, y + wedge_opening_length / 2.0);
        let upper_line_end = PointF2D::new(end_x, y - wedge_measure_end_opening_length / 2.0);
        let lower_line_end = PointF2D::new(end_x, y + wedge_measure_end_opening_length / 2.0);
        Self::add_double_lines(
            g,
            this,
            upper_line_start,
            upper_line_end,
            lower_line_start,
            lower_line_end,
            wedge_line_width,
        );
    }

    /// Diminuendo lines of the second part of a split wedge.
    pub fn create_second_half_diminuendo_lines(
        g: &mut GraphicalMusicSheet,
        this: GraphicalExpressionIx,
        start_x: f64,
        end_x: f64,
        y: f64,
        wedge_measure_begin_opening_length: Option<f64>,
        wedge_line_width: Option<f64>,
    ) {
        let rules = &g.sheet.rules;
        let wedge_measure_begin_opening_length =
            wedge_measure_begin_opening_length.unwrap_or(rules.wedge_measure_begin_opening_length);
        let wedge_line_width = wedge_line_width.unwrap_or(rules.wedge_line_width);
        let upper_line_start = PointF2D::new(start_x, y - wedge_measure_begin_opening_length / 2.0);
        let lower_line_start = PointF2D::new(start_x, y + wedge_measure_begin_opening_length / 2.0);
        let line_end = PointF2D::new(end_x, y);
        Self::add_wedge_lines(g, this, line_end, upper_line_start, lower_line_start, wedge_line_width);
    }

    /// Recreates the diminuendo lines (whole wedge or either split part).
    pub fn recalculate_diminuendo_lines(
        g: &mut GraphicalMusicSheet,
        this: GraphicalExpressionIx,
        start_x: f64,
        end_x: f64,
        y_position: f64,
    ) {
        let cde = Self::get(g, this);
        let is_first_half_split = (cde.lines[0].end.y - cde.lines[1].end.y).abs() > 0.0001;
        let is_splitted_part = cde.is_splitted_part;
        Self::clean_up(g, this);
        if is_first_half_split {
            Self::create_first_half_diminuendo_lines(g, this, start_x, end_x, y_position, None, None, None);
        } else if is_splitted_part {
            Self::create_second_half_diminuendo_lines(g, this, start_x, end_x, y_position, None, None);
        } else {
            Self::create_diminuendo_lines(g, this, start_x, end_x, y_position, None, None);
        }
    }

    /// `createFirstHalfCrescendoLines` or `createFirstHalfDiminuendoLines` by dynamic type.
    #[allow(clippy::too_many_arguments)]
    pub fn create_first_half_lines(
        g: &mut GraphicalMusicSheet,
        this: GraphicalExpressionIx,
        start_x: f64,
        end_x: f64,
        y: f64,
        wedge_opening_length: Option<f64>,
        wedge_measure_end_opening_length: Option<f64>,
        wedge_line_width: Option<f64>,
    ) {
        match Self::dynamic_type(g, this) {
            Some(ContDynamicEnum::Crescendo) => Self::create_first_half_crescendo_lines(
                g,
                this,
                start_x,
                end_x,
                y,
                wedge_measure_end_opening_length,
                wedge_line_width,
            ),
            Some(ContDynamicEnum::Diminuendo) => Self::create_first_half_diminuendo_lines(
                g,
                this,
                start_x,
                end_x,
                y,
                wedge_opening_length,
                wedge_measure_end_opening_length,
                wedge_line_width,
            ),
            None => {}
        }
    }

    /// `createSecondHalfCrescendoLines` or `createSecondHalfDiminuendoLines` by dynamic type.
    #[allow(clippy::too_many_arguments)]
    pub fn create_second_half_lines(
        g: &mut GraphicalMusicSheet,
        this: GraphicalExpressionIx,
        start_x: f64,
        end_x: f64,
        y: f64,
        wedge_measure_begin_opening_length: Option<f64>,
        wedge_opening_length: Option<f64>,
        wedge_line_width: Option<f64>,
    ) {
        match Self::dynamic_type(g, this) {
            Some(ContDynamicEnum::Crescendo) => Self::create_second_half_crescendo_lines(
                g,
                this,
                start_x,
                end_x,
                y,
                wedge_measure_begin_opening_length,
                wedge_opening_length,
                wedge_line_width,
            ),
            Some(ContDynamicEnum::Diminuendo) => Self::create_second_half_diminuendo_lines(
                g,
                this,
                start_x,
                end_x,
                y,
                wedge_measure_begin_opening_length,
                wedge_line_width,
            ),
            None => {}
        }
    }

    /// `createCrescendoLines` or `createDiminuendoLines` by dynamic type.
    pub fn create_lines(
        g: &mut GraphicalMusicSheet,
        this: GraphicalExpressionIx,
        start_x: f64,
        end_x: f64,
        y: f64,
        wedge_opening_length: Option<f64>,
        wedge_line_width: Option<f64>,
    ) {
        match Self::dynamic_type(g, this) {
            Some(ContDynamicEnum::Crescendo) => {
                Self::create_crescendo_lines(g, this, start_x, end_x, y, wedge_opening_length, wedge_line_width)
            }
            Some(ContDynamicEnum::Diminuendo) => {
                Self::create_diminuendo_lines(g, this, start_x, end_x, y, wedge_opening_length, wedge_line_width)
            }
            None => {}
        }
    }

    /// Sets the box around the wedge (or around the label of a verbal expression).
    pub fn calc_psi(g: &mut GraphicalMusicSheet, this: GraphicalExpressionIx) {
        let psi = g[this].position_and_shape;
        if Self::is_verbal(g, this) {
            g.boxes.calculate_bounding_box(psi, None);
            return;
        }
        let dynamic_type = Self::dynamic_type(g, this);
        let cde = Self::get_mut(g, this);
        cde.psi_is_line0_start = true;
        let l0 = cde.lines[0].clone();
        let l1 = cde.lines[1].clone();
        let soft_accent_right = if cde.is_soft_accent { Some(cde.lines[3].start.x - l0.start.x) } else { None };
        let bb = &mut g.boxes[psi];
        bb.set_relative_position(l0.start);
        bb.set_border_margin_top(l0.end.y - l0.start.y);
        bb.set_border_margin_bottom(l1.end.y - l1.start.y);
        // `PositionAndShape.Center.y = ...` writes into a temporary point: no effect.
        if let Some(right) = soft_accent_right {
            bb.set_border_margin_left(0.0);
            bb.set_border_margin_right(right);
        } else if dynamic_type == Some(ContDynamicEnum::Crescendo) {
            bb.set_border_margin_left(0.0);
            bb.set_border_margin_right(l0.end.x - l0.start.x);
        } else {
            bb.set_border_margin_left(l0.end.x - l0.start.x);
            bb.set_border_margin_right(0.0);
        }
    }

    /// `cleanUp` (and `Lines.clear()`): the box keeps the old start point, now shared with no line.
    pub fn clean_up(g: &mut GraphicalMusicSheet, this: GraphicalExpressionIx) {
        let cde = Self::get_mut(g, this);
        cde.lines.clear();
        cde.pair_shares_start.clear();
        cde.psi_is_line0_start = false;
    }

    /// Shifts the wedge (or the verbal label's box) vertically. For split pairs (not sharing a
    /// start) only the upper line's start moves, as in OSMD.
    pub fn shift_y_position(g: &mut GraphicalMusicSheet, this: GraphicalExpressionIx, shift: f64) {
        if Self::is_verbal(g, this) {
            let psi = g[this].position_and_shape;
            let y = g.boxes[psi].relative_position().y + shift;
            g.boxes[psi].set_relative_y(y);
            g.boxes.calculate_bounding_box(psi, None);
        } else {
            let y = Self::get(g, this).lines[0].start.y + shift;
            Self::set_line_start(g, this, 0, None, Some(y));
            let cde = Self::get_mut(g, this);
            cde.lines[0].end.y += shift;
            cde.lines[1].end.y += shift;
        }
    }

    /// Shortens the wedge by `value`: positive from the left, negative from the right.
    pub fn squeeze(g: &mut GraphicalMusicSheet, this: GraphicalExpressionIx, value: f64) {
        if Self::is_verbal(g, this) {
            return;
        }
        let cde = Self::get(g, this);
        let width = (cde.lines[0].end.x - cde.lines[0].start.x).abs();
        if width < value.abs() {
            return;
        }
        let start_x = cde.lines[0].start.x;
        let move_start =
            if Self::dynamic_type(g, this) == Some(ContDynamicEnum::Crescendo) { value > 0.0 } else { value < 0.0 };
        if move_start {
            Self::set_line_start(g, this, 0, Some(start_x + value), None);
        } else {
            let cde = Self::get_mut(g, this);
            cde.lines[0].end.x += value;
            cde.lines[1].end.x += value;
        }
        Self::calc_psi(g, this);
    }

    /// ALIAS: after code outside this module moved the box in place, carries the move over to
    /// `lines[0].Start` (and the line sharing it), as the shared point does in OSMD.
    pub fn sync_line_start_from_psi(g: &mut GraphicalMusicSheet, this: GraphicalExpressionIx) {
        if !Self::get(g, this).psi_is_line0_start {
            return;
        }
        let p = g.boxes[g[this].position_and_shape].relative_position();
        Self::set_line_start(g, this, 0, Some(p.x), Some(p.y));
    }

    /// Writes the start point of `lines[index]` and every point shared with it.
    fn set_line_start(
        g: &mut GraphicalMusicSheet,
        this: GraphicalExpressionIx,
        index: usize,
        x: Option<f64>,
        y: Option<f64>,
    ) {
        let psi = g[this].position_and_shape;
        let cde = Self::get_mut(g, this);
        let mut targets = vec![index];
        if cde.pair_shares_start.get(index / 2).copied().unwrap_or(false) {
            targets.push(index ^ 1);
        }
        for &i in &targets {
            if let Some(x) = x {
                cde.lines[i].start.x = x;
            }
            if let Some(y) = y {
                cde.lines[i].start.y = y;
            }
        }
        if cde.psi_is_line0_start && targets.contains(&0) {
            let bb = &mut g.boxes[psi];
            if let Some(x) = x {
                bb.set_relative_x(x);
            }
            if let Some(y) = y {
                bb.set_relative_y(y);
            }
        }
    }

    fn colored_line(rules: &EngravingRules, start: PointF2D, end: PointF2D, width: f64) -> GraphicalLine {
        let mut line = GraphicalLine::with_defaults(start, end);
        line.width = width;
        if let Some(color) = &rules.default_color_music
            && !color.is_empty()
        {
            line.color_hex = Some(color.clone());
        }
        line
    }

    /// Two lines from one wedge point (the shared start).
    fn add_wedge_lines(
        g: &mut GraphicalMusicSheet,
        this: GraphicalExpressionIx,
        wedge_point: PointF2D,
        upper_wedge_end: PointF2D,
        lower_wedge_end: PointF2D,
        wedge_line_width: f64,
    ) {
        let upper_line = Self::colored_line(&g.sheet.rules, wedge_point, upper_wedge_end, wedge_line_width);
        let lower_line = Self::colored_line(&g.sheet.rules, wedge_point, lower_wedge_end, wedge_line_width);
        let cde = Self::get_mut(g, this);
        Self::push_pair(cde, upper_line, lower_line, true);
    }

    /// Upper and lower line of a continuing wedge (no shared point).
    #[allow(clippy::too_many_arguments)]
    fn add_double_lines(
        g: &mut GraphicalMusicSheet,
        this: GraphicalExpressionIx,
        upper_line_start: PointF2D,
        upper_line_end: PointF2D,
        lower_line_start: PointF2D,
        lower_line_end: PointF2D,
        wedge_line_width: f64,
    ) {
        let upper_line = Self::colored_line(&g.sheet.rules, upper_line_start, upper_line_end, wedge_line_width);
        let lower_line = Self::colored_line(&g.sheet.rules, lower_line_start, lower_line_end, wedge_line_width);
        let cde = Self::get_mut(g, this);
        Self::push_pair(cde, upper_line, lower_line, false);
    }

    fn push_pair(&mut self, upper_line: GraphicalLine, lower_line: GraphicalLine, shares_start: bool) {
        self.lines.push(upper_line);
        self.lines.push(lower_line);
        self.pair_shares_start.push(shares_start);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::data_objects::Fraction;
    use crate::musical_score::graphical::graphical_music_sheet::test_support::empty_graphical_sheet;
    use crate::musical_score::graphical::music_system::MusicSystem;
    use crate::musical_score::graphical::staff_line::StaffLine;
    use crate::musical_score::ix::{InstrumentIx, MultiExpressionIx, SourceMeasureIx};
    use crate::musical_score::voice_data::expressions::ContinuousDynamicExpression;
    use crate::musical_score::voice_data::{SourceMeasure, Staff};

    fn setup(dynamic_type: ContDynamicEnum, label: &str) -> (GraphicalMusicSheet, GraphicalExpressionIx) {
        let mut g = empty_graphical_sheet();
        let mut measure = SourceMeasure::new(1);
        measure.duration = Fraction::of(1.0, 1.0);
        g.sheet.source_measures.push(measure);
        let cd = g.sheet.push_continuous_dynamic_expression(ContinuousDynamicExpression::new(
            Some(dynamic_type),
            PlacementEnum::Below,
            0.0,
            SourceMeasureIx(0),
            1.0,
            label,
            MultiExpressionIx(0),
        ));
        let system = MusicSystem::create(&mut g, 0);
        let staff = g.sheet.push_staff(Staff::new(InstrumentIx(0), 1));
        let staff_line = StaffLine::create(&mut g, system, staff);
        let e = GraphicalContinuousDynamicExpression::create(&mut g, cd, staff_line, Some(SourceMeasureIx(0)), None);
        (g, e)
    }

    fn lines(g: &GraphicalMusicSheet, e: GraphicalExpressionIx) -> Vec<(PointF2D, PointF2D)> {
        GraphicalContinuousDynamicExpression::get(g, e).lines.iter().map(|l| (l.start, l.end)).collect()
    }

    #[test]
    fn crescendo_wedge_and_psi() {
        let (mut g, e) = setup(ContDynamicEnum::Crescendo, "");
        g.sheet.rules.wedge_opening_length = 2.0;
        g.sheet.rules.wedge_line_width = 0.1;
        GraphicalContinuousDynamicExpression::create_lines(&mut g, e, 2.0, 10.0, 5.0, None, None);
        assert_eq!(
            lines(&g, e),
            vec![
                (PointF2D::new(2.0, 5.0), PointF2D::new(10.0, 4.0)),
                (PointF2D::new(2.0, 5.0), PointF2D::new(10.0, 6.0))
            ]
        );
        assert_eq!(GraphicalContinuousDynamicExpression::get(&g, e).lines[0].width, 0.1);
        GraphicalContinuousDynamicExpression::calc_psi(&mut g, e);
        let bb = &g.boxes[g[e].position_and_shape];
        assert_eq!(bb.relative_position(), PointF2D::new(2.0, 5.0));
        assert_eq!((bb.border_margin_top(), bb.border_margin_bottom()), (-1.0, 1.0));
        assert_eq!((bb.border_margin_left(), bb.border_margin_right()), (0.0, 8.0));
    }

    #[test]
    fn diminuendo_wedge_starts_at_the_opening() {
        let (mut g, e) = setup(ContDynamicEnum::Diminuendo, "");
        GraphicalContinuousDynamicExpression::create_lines(&mut g, e, 2.0, 10.0, 5.0, Some(2.0), Some(0.1));
        // both lines start at the wedge point (the end x)
        assert_eq!(
            lines(&g, e),
            vec![
                (PointF2D::new(10.0, 5.0), PointF2D::new(2.0, 4.0)),
                (PointF2D::new(10.0, 5.0), PointF2D::new(2.0, 6.0))
            ]
        );
        GraphicalContinuousDynamicExpression::calc_psi(&mut g, e);
        let bb = &g.boxes[g[e].position_and_shape];
        assert_eq!(bb.relative_position(), PointF2D::new(10.0, 5.0));
        assert_eq!((bb.border_margin_left(), bb.border_margin_right()), (-8.0, 0.0));
    }

    #[test]
    fn squeeze_moves_the_shared_start_and_the_box() {
        let (mut g, e) = setup(ContDynamicEnum::Crescendo, "");
        GraphicalContinuousDynamicExpression::create_lines(&mut g, e, 2.0, 10.0, 5.0, Some(2.0), Some(0.1));
        GraphicalContinuousDynamicExpression::calc_psi(&mut g, e);
        GraphicalContinuousDynamicExpression::squeeze(&mut g, e, 1.5);
        let l = lines(&g, e);
        assert_eq!((l[0].0.x, l[1].0.x), (3.5, 3.5));
        let bb = &g.boxes[g[e].position_and_shape];
        assert_eq!(bb.relative_position().x, 3.5);
        assert_eq!(bb.border_margin_right(), 6.5);
        // from the right: the ends move
        GraphicalContinuousDynamicExpression::squeeze(&mut g, e, -0.5);
        let l = lines(&g, e);
        assert_eq!((l[0].1.x, l[1].1.x), (9.5, 9.5));
        // wider than the wedge: no change
        GraphicalContinuousDynamicExpression::squeeze(&mut g, e, 100.0);
        assert_eq!(lines(&g, e), l);
    }

    #[test]
    fn shift_y_moves_shared_start_but_not_a_split_lower_start() {
        let (mut g, e) = setup(ContDynamicEnum::Crescendo, "");
        GraphicalContinuousDynamicExpression::create_lines(&mut g, e, 0.0, 4.0, 5.0, Some(2.0), Some(0.1));
        GraphicalContinuousDynamicExpression::calc_psi(&mut g, e);
        GraphicalContinuousDynamicExpression::shift_y_position(&mut g, e, 1.0);
        let l = lines(&g, e);
        assert_eq!((l[0].0.y, l[1].0.y, l[0].1.y, l[1].1.y), (6.0, 6.0, 5.0, 7.0));
        assert_eq!(g.boxes[g[e].position_and_shape].relative_position().y, 6.0);

        // second half of a split crescendo: two separate starts
        GraphicalContinuousDynamicExpression::clean_up(&mut g, e);
        GraphicalContinuousDynamicExpression::create_second_half_lines(
            &mut g,
            e,
            0.0,
            4.0,
            5.0,
            Some(1.0),
            Some(2.0),
            Some(0.1),
        );
        assert_eq!(
            lines(&g, e),
            vec![
                (PointF2D::new(0.0, 4.5), PointF2D::new(4.0, 4.0)),
                (PointF2D::new(0.0, 5.5), PointF2D::new(4.0, 6.0))
            ]
        );
        GraphicalContinuousDynamicExpression::shift_y_position(&mut g, e, 1.0);
        let l = lines(&g, e);
        assert_eq!((l[0].0.y, l[1].0.y, l[0].1.y, l[1].1.y), (5.5, 5.5, 5.0, 7.0));
    }

    #[test]
    fn recalculate_keeps_the_split_kind() {
        let (mut g, e) = setup(ContDynamicEnum::Diminuendo, "");
        GraphicalContinuousDynamicExpression::create_first_half_lines(
            &mut g,
            e,
            0.0,
            4.0,
            5.0,
            Some(2.0),
            Some(1.0),
            Some(0.1),
        );
        // first half of a diminuendo: opening 2 at the start, 1 at the measure end
        assert_eq!(
            lines(&g, e),
            vec![
                (PointF2D::new(0.0, 4.0), PointF2D::new(4.0, 4.5)),
                (PointF2D::new(0.0, 6.0), PointF2D::new(4.0, 5.5))
            ]
        );
        GraphicalContinuousDynamicExpression::recalculate_diminuendo_lines(&mut g, e, 1.0, 3.0, 2.0);
        let rules = &g.sheet.rules;
        let (open, end_open) = (rules.wedge_opening_length, rules.wedge_measure_end_opening_length);
        assert_eq!(
            lines(&g, e),
            vec![
                (PointF2D::new(1.0, 2.0 - open / 2.0), PointF2D::new(3.0, 2.0 - end_open / 2.0)),
                (PointF2D::new(1.0, 2.0 + open / 2.0), PointF2D::new(3.0, 2.0 + end_open / 2.0))
            ]
        );
    }

    #[test]
    fn soft_accent_box_spans_both_wedges() {
        let (mut g, e) = setup(ContDynamicEnum::Crescendo, "");
        GraphicalContinuousDynamicExpression::get_mut(&mut g, e).is_soft_accent = true;
        GraphicalContinuousDynamicExpression::create_first_half_crescendo_lines(
            &mut g,
            e,
            0.0,
            2.0,
            5.0,
            Some(1.0),
            Some(0.1),
        );
        GraphicalContinuousDynamicExpression::create_second_half_diminuendo_lines(
            &mut g,
            e,
            2.0,
            4.0,
            5.0,
            Some(1.0),
            Some(0.1),
        );
        GraphicalContinuousDynamicExpression::calc_psi(&mut g, e);
        let l = lines(&g, e);
        assert_eq!(l[3].0, PointF2D::new(4.0, 5.0));
        let bb = &g.boxes[g[e].position_and_shape];
        assert_eq!((bb.border_margin_left(), bb.border_margin_right()), (0.0, 4.0));
    }

    #[test]
    fn verbal_expression_gets_an_italic_label() {
        let (g, e) = setup(ContDynamicEnum::Crescendo, "cresc.");
        assert!(GraphicalContinuousDynamicExpression::is_verbal(&g, e));
        let label = g[e].label.unwrap();
        assert_eq!(g[label].label.font_style, Some(FontStyles::Italic));
        assert_eq!(g[label].label.text_alignment, TextAlignmentEnum::LeftCenter);
        let lb = &g.boxes[g[label].position_and_shape];
        let h = g.sheet.rules.continuous_dynamic_text_height;
        // "cresc." is 6 chars wide at half the height each
        assert_eq!(lb.border_right(), 3.0 * h);
        let psi = &g.boxes[g[e].position_and_shape];
        assert_eq!(psi.border_right(), 3.0 * h);
    }

    #[test]
    fn wedge_updates_sky_and_bottom_line() {
        let (mut g, e) = setup(ContDynamicEnum::Crescendo, "");
        g.sheet.rules.sampling_unit = 1.0;
        let sl = g[e].parent_staff_line;
        g[sl].sky_bottom_line.sky_line = Some(vec![0.0; 10]);
        g[sl].sky_bottom_line.bottom_line = Some(vec![4.0; 10]);
        GraphicalContinuousDynamicExpression::create_lines(&mut g, e, 2.0, 6.0, -2.0, Some(2.0), Some(0.1));
        GraphicalExpression::update_sky_bottom_line(&mut g, e).unwrap();
        let bottom = g[sl].sky_bottom_line.bottom_line.clone().unwrap();
        assert_eq!(bottom[1..7], [4.0, -2.0, -1.75, -1.5, -1.25, 4.0]);
        let cd = GraphicalContinuousDynamicExpression::get(&g, e).expression;
        g.sheet.continuous_dynamic_expression_mut(cd).set_placement(PlacementEnum::Above);
        GraphicalExpression::update_sky_bottom_line(&mut g, e).unwrap();
        let sky = g[sl].sky_bottom_line.sky_line.clone().unwrap();
        assert_eq!(sky[1..7], [0.0, -2.0, -2.25, -2.5, -2.75, 0.0]);
    }
}
