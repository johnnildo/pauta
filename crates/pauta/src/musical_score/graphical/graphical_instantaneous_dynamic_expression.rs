//! Port of `src/MusicalScore/Graphical/GraphicalInstantaneousDynamicExpression.ts` (OSMD 1.9.7),
//! with the constructor of `VexFlow/VexFlowInstantaneousDynamicExpression.ts` (the label).

use crate::common::enums::{FontStyles, TextAlignmentEnum};
use crate::musical_score::graphical::abstract_graphical_expression::{GraphicalExpression, GraphicalExpressionKind};
use crate::musical_score::graphical::graphical_label::GraphicalLabel;
use crate::musical_score::graphical::graphical_music_sheet::GraphicalMusicSheet;
use crate::musical_score::graphical::ix::*;
use crate::musical_score::graphical::sky_bottom_line_calculator::SkyBottomLineCalculator;
use crate::musical_score::ix::InstantaneousDynamicExpressionIx;
use crate::musical_score::label::Label;
use crate::musical_score::voice_data::expressions::{DynamicEnum, PlacementEnum};

#[derive(Clone, Debug)]
pub struct GraphicalInstantaneousDynamicExpression {
    pub instantaneous_dynamic_expression: InstantaneousDynamicExpressionIx,
    /// `mMeasure`.
    pub measure: GraphicalMeasureIx,
}

impl GraphicalInstantaneousDynamicExpression {
    /// `new VexFlowInstantaneousDynamicExpression(instantaneousDynamicExpression, staffLine, measure)`.
    pub fn create(
        g: &mut GraphicalMusicSheet,
        instantaneous_dynamic: InstantaneousDynamicExpressionIx,
        staff_line: StaffLineIx,
        measure: GraphicalMeasureIx,
    ) -> GraphicalExpressionIx {
        let parent_measure = g[measure].parent_source_measure;
        let ix = GraphicalExpression::create(
            g,
            staff_line,
            GraphicalExpressionKind::InstantaneousDynamic(GraphicalInstantaneousDynamicExpression {
                instantaneous_dynamic_expression: instantaneous_dynamic,
                measure,
            }),
            parent_measure,
        );
        let text = Self::expression(g, ix);
        let height = g.sheet.rules.continuous_dynamic_text_height;
        let psi = g[ix].position_and_shape;
        let label =
            GraphicalLabel::create(g, Label::from_text(text), height, TextAlignmentEnum::CenterCenter, Some(psi));
        g[ix].label = Some(label);
        g[label].label.font_style = Some(FontStyles::BoldItalic);
        GraphicalLabel::set_label_position_and_shape_borders(g, label);
        g.boxes.calculate_bounding_box(psi, None);
        ix
    }

    /// `Expression`: the name of the dynamic (`DynamicEnum[DynEnum]`, e.g. `"mf"`).
    pub fn expression(g: &GraphicalMusicSheet, this: GraphicalExpressionIx) -> String {
        let GraphicalExpressionKind::InstantaneousDynamic(i) = &g[this].kind else {
            panic!("not a GraphicalInstantaneousDynamicExpression");
        };
        let dynamic = g.sheet.instantaneous_dynamic_expression(i.instantaneous_dynamic_expression).dynamic_enum;
        // `DynamicEnum[undefined]` is undefined and the label's `text.trim()` throws in OSMD
        let dynamic = dynamic.expect("VexFlowInstantaneousDynamicExpression: unknown dynamic");
        dynamic_enum_name(dynamic).to_string()
    }

    /// `Err` where `updateInRange` throws in OSMD (an inverted range).
    pub fn update_sky_bottom_line(g: &mut GraphicalMusicSheet, this: GraphicalExpressionIx) -> Result<(), String> {
        let staff_line = g[this].parent_staff_line;
        let bb = &g.boxes[g[this].position_and_shape];
        let left = bb.relative_position().x + bb.border_margin_left();
        let right = bb.relative_position().x + bb.border_margin_right();
        let (top, bottom) =
            (bb.relative_position().y + bb.border_margin_top(), bb.relative_position().y + bb.border_margin_bottom());
        match GraphicalExpression::placement(g, this) {
            PlacementEnum::Above => SkyBottomLineCalculator::update_sky_line_in_range(g, staff_line, left, right, top),
            PlacementEnum::Below => {
                SkyBottomLineCalculator::update_bottom_line_in_range(g, staff_line, left, right, bottom)
            }
            _ => Ok(()), // OSMD logs an error
        }
    }
}

/// The TS member name of a `DynamicEnum` value.
pub fn dynamic_enum_name(dynamic: DynamicEnum) -> &'static str {
    use DynamicEnum::*;
    match dynamic {
        Pppppp => "pppppp",
        Ppppp => "ppppp",
        Pppp => "pppp",
        Ppp => "ppp",
        Pp => "pp",
        P => "p",
        Mp => "mp",
        Mf => "mf",
        F => "f",
        Ff => "ff",
        Fff => "fff",
        Ffff => "ffff",
        Fffff => "fffff",
        Ffffff => "ffffff",
        Sf => "sf",
        Sff => "sff",
        Sfp => "sfp",
        Sfpp => "sfpp",
        Fp => "fp",
        Rf => "rf",
        Rfz => "rfz",
        Sfz => "sfz",
        Sffz => "sffz",
        Fz => "fz",
        Other => "other",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::musical_score::graphical::graphical_measure::{GraphicalMeasure, MeasureKind};
    use crate::musical_score::graphical::graphical_music_sheet::test_support::empty_graphical_sheet;
    use crate::musical_score::graphical::music_system::MusicSystem;
    use crate::musical_score::graphical::staff_line::StaffLine;
    use crate::musical_score::ix::{InstrumentIx, MultiExpressionIx, SourceMeasureIx};
    use crate::musical_score::voice_data::expressions::InstantaneousDynamicExpression;
    use crate::musical_score::voice_data::{SourceMeasure, Staff};

    #[test]
    fn label_is_the_dynamic_name_centered() {
        let mut g = empty_graphical_sheet();
        g.sheet.source_measures.push(SourceMeasure::new(1));
        let system = MusicSystem::create(&mut g, 0);
        let staff = g.sheet.push_staff(Staff::new(InstrumentIx(0), 1));
        let staff_line = StaffLine::create(&mut g, system, staff);
        let measure = GraphicalMeasure::create(&mut g, MeasureKind::Normal, None, Some(SourceMeasureIx(0)), None);
        let d = g.sheet.push_instantaneous_dynamic_expression(InstantaneousDynamicExpression::new(
            "MF",
            0.0,
            PlacementEnum::Below,
            0.0,
            SourceMeasureIx(0),
            MultiExpressionIx(0),
        ));
        let e = GraphicalInstantaneousDynamicExpression::create(&mut g, d, staff_line, measure);
        assert_eq!(g[e].parent_measure, Some(SourceMeasureIx(0)));
        assert_eq!(g[staff_line].abstract_expressions, vec![e]);
        assert_eq!(GraphicalExpression::placement(&g, e), PlacementEnum::Below);
        let label = &g[g[e].label.unwrap()];
        assert_eq!(label.label.text, "mf");
        assert_eq!(label.label.font_style, Some(FontStyles::BoldItalic));
        let h = g.sheet.rules.continuous_dynamic_text_height;
        let psi = &g.boxes[g[e].position_and_shape];
        assert_eq!((psi.border_left(), psi.border_right()), (-h / 2.0, h / 2.0));
        assert_eq!((psi.border_top(), psi.border_bottom()), (-h / 2.0, h / 2.0));
    }

    #[test]
    fn every_dynamic_has_its_ts_name() {
        assert_eq!(dynamic_enum_name(DynamicEnum::Sfpp), "sfpp");
        for name in ["pppppp", "mp", "sffz", "fz", "other"] {
            assert_eq!(dynamic_enum_name(DynamicEnum::from_key(name).unwrap()), name);
        }
    }
}
