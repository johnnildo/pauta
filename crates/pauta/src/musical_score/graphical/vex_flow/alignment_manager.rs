//! Port of `src/MusicalScore/Graphical/VexFlow/AlignmentManager.ts` (OSMD 1.9.7).
//!
//! Lines up neighbouring dynamic expressions of one staff line vertically and squeezes
//! overlapping wedges. `rules` is `g.sheet.rules`.

use crate::common::data_objects::PointF2D;
use crate::common::js::js_max;
use crate::musical_score::graphical::abstract_graphical_expression::{GraphicalExpression, GraphicalExpressionKind};
use crate::musical_score::graphical::bounding_box::BoundingBox;
use crate::musical_score::graphical::graphical_continuous_dynamic_expression::GraphicalContinuousDynamicExpression;
use crate::musical_score::graphical::graphical_music_sheet::GraphicalMusicSheet;
use crate::musical_score::graphical::ix::{GraphicalExpressionIx, StaffLineIx};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AlignmentManager {
    pub parent_staffline: StaffLineIx,
}

impl AlignmentManager {
    pub fn new(staffline: StaffLineIx) -> AlignmentManager {
        AlignmentManager { parent_staffline: staffline }
    }

    /// Groups neighbouring expressions with the same placement that are closer than
    /// `DynamicExpressionMaxDistance`, moves each group to its lowest centre and squeezes
    /// wedges away from their neighbours.
    pub fn align_dynamic_expressions(g: &mut GraphicalMusicSheet, this: StaffLineIx) {
        let expressions = g[this].abstract_expressions.clone();
        let max_distance = g.sheet.rules.dynamic_expression_max_distance;
        let spacer = g.sheet.rules.dynamic_expression_spacer;
        let mut groups: Vec<Vec<GraphicalExpressionIx>> = Vec::new();
        let mut tmp_list: Vec<GraphicalExpressionIx> = Vec::new();
        for ae_idx in 0..expressions.len().saturating_sub(1) {
            let current = expressions[ae_idx];
            let next = expressions[ae_idx + 1];
            if GraphicalExpression::placement(g, current) == GraphicalExpression::placement(g, next) {
                let dist =
                    Self::get_distance(&g.boxes[g[current].position_and_shape], &g.boxes[g[next].position_and_shape]);
                if dist.x.abs() < max_distance {
                    if !tmp_list.contains(&current) {
                        tmp_list.push(current);
                    }
                    tmp_list.push(next);
                } else {
                    groups.push(tmp_list);
                    tmp_list = Vec::new();
                }
            }
        }
        groups.push(tmp_list);

        for aes in groups {
            if aes.is_empty() {
                continue;
            }
            let center_ys: Vec<f64> = aes.iter().map(|&e| g.boxes[g[e].position_and_shape].center().y).collect();
            let y_ideal = center_ys.iter().copied().fold(f64::NEG_INFINITY, js_max);
            for (expr_idx, &expr) in aes.iter().enumerate() {
                let center_offset = center_ys[expr_idx] - y_ideal;
                let is_continuous = matches!(g[expr].kind, GraphicalExpressionKind::ContinuousDynamic(_));
                if is_continuous {
                    GraphicalContinuousDynamicExpression::shift_y_position(g, expr, -center_offset);
                    GraphicalContinuousDynamicExpression::calc_psi(g, expr);
                } else {
                    let bb = g[expr].position_and_shape;
                    let y = g.boxes[bb].relative_position().y - center_offset * 0.8;
                    g.boxes[bb].set_relative_y(y);
                    g.boxes.calculate_bounding_box(bb, None);
                }
                // only wedges have `squeeze`
                if is_continuous {
                    let next_expression = aes.get(expr_idx + 1).copied();
                    let prev_expression = if expr_idx > 0 { Some(aes[expr_idx - 1]) } else { None };
                    if let Some(next) = next_expression {
                        let overlap_right = Self::get_overlap(
                            &g.boxes[g[expr].position_and_shape],
                            &g.boxes[g[next].position_and_shape],
                        );
                        GraphicalContinuousDynamicExpression::squeeze(g, expr, -(overlap_right.x + spacer));
                    }
                    if let Some(prev) = prev_expression {
                        let overlap_left = Self::get_overlap(
                            &g.boxes[g[prev].position_and_shape],
                            &g.boxes[g[expr].position_and_shape],
                        );
                        GraphicalContinuousDynamicExpression::squeeze(g, expr, overlap_left.x + spacer);
                    }
                }
            }
        }
    }

    fn get_distance(a: &BoundingBox, b: &BoundingBox) -> PointF2D {
        let right_border_a = a.relative_position().x + a.border_margin_right();
        let left_border_b = b.relative_position().x + b.border_margin_left();
        let bottom_border_a = a.relative_position().y + a.border_margin_bottom();
        let top_border_b = b.relative_position().y + b.border_margin_top();
        PointF2D::new(left_border_b - right_border_a, top_border_b - bottom_border_a)
    }

    fn get_overlap(a: &BoundingBox, b: &BoundingBox) -> PointF2D {
        PointF2D::new(
            (a.relative_position().x + a.border_margin_right()) - (b.relative_position().x + b.border_margin_left()),
            (a.relative_position().y + a.border_margin_bottom()) - (b.relative_position().y + b.border_margin_top()),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::musical_score::graphical::graphical_music_sheet::test_support::hand_built_sheet;
    use crate::musical_score::graphical::graphical_unknown_expression::GraphicalUnknownExpression;
    use crate::musical_score::voice_data::expressions::{AbstractExpression, PlacementEnum};

    fn expression(
        g: &mut GraphicalMusicSheet,
        sl: StaffLineIx,
        placement: PlacementEnum,
        x: f64,
        y: f64,
    ) -> GraphicalExpressionIx {
        let kind = GraphicalExpressionKind::Unknown(GraphicalUnknownExpression {
            expression: AbstractExpression::new(placement),
            source_multi_expression: None,
        });
        let e = GraphicalExpression::create(g, sl, kind, None);
        let bb = g[e].position_and_shape;
        let b = &mut g.boxes[bb];
        b.set_relative_position(PointF2D::new(x, y));
        b.set_border_left(-1.0);
        b.set_border_right(1.0);
        b.set_border_top(-1.0);
        b.set_border_bottom(1.0);
        b.set_border_margin_left(-1.0);
        b.set_border_margin_right(1.0);
        b.set_border_margin_top(-1.0);
        b.set_border_margin_bottom(1.0);
        e
    }

    #[test]
    fn close_expressions_move_to_the_lowest_centre() {
        let mut hb = hand_built_sheet();
        let g = &mut hb.g;
        let sl = hb.staff_line;
        let e1 = expression(g, sl, PlacementEnum::Above, 0.0, -3.0);
        let e2 = expression(g, sl, PlacementEnum::Above, 2.0, -5.0);
        let far = expression(g, sl, PlacementEnum::Above, 40.0, -9.0);
        let below = expression(g, sl, PlacementEnum::Below, 41.0, 7.0);
        AlignmentManager::align_dynamic_expressions(g, sl);
        let y =
            |g: &GraphicalMusicSheet, e: GraphicalExpressionIx| g.boxes[g[e].position_and_shape].relative_position().y;
        assert_eq!(y(g, e1), -3.0);
        // moved by 0.8 of its centre's distance to the lowest centre
        assert_eq!(y(g, e2), -5.0 + 2.0 * 0.8);
        assert_eq!(y(g, far), -9.0, "too far away: a group of its own");
        assert_eq!(y(g, below), 7.0);
    }
}
