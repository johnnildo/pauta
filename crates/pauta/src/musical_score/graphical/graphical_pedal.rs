//! Port of `src/MusicalScore/Graphical/GraphicalPedal.ts` (OSMD 1.9.7) together with the
//! non-VexFlow parts of `VexFlow/VexFlowPedal.ts`.
//!
//! `VexFlowPedal` keeps the VexFlow notes the marking starts and ends at; the voice entries
//! they belong to (`start_vf_voice_entry`, `end_vf_voice_entry`) are kept here.

use crate::common::data_objects::Fraction;
use crate::musical_score::graphical::graphical_music_sheet::GraphicalMusicSheet;
use crate::musical_score::graphical::graphical_object::GraphicalObjectRef;
use crate::musical_score::graphical::graphical_octave_shift::has_vf_stave_note;
use crate::musical_score::graphical::ix::*;
use crate::musical_score::graphical::music_symbol::MusicSymbol;
use crate::musical_score::ix::PedalIx;

/// `VF.PedalMarking.Styles`, with the styles OSMD's VexFlowPatch adds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PedalMarkingStyle {
    Text,
    Bracket,
    Mixed,
    MixedOpenEnd,
    BracketOpenBegin,
    BracketOpenEnd,
    BracketOpenBoth,
}

#[derive(Clone, Debug)]
pub struct GraphicalPedal {
    pub position_and_shape: BoundingBoxIx,
    pub get_pedal: PedalIx,
    pub pedal_symbol: MusicSymbol,
    // VexFlowPedal
    pub vf_style: PedalMarkingStyle,
    pub depress_text: Option<String>,
    pub release_text: Option<String>,
    pub start_vf_voice_entry: Option<GraphicalVoiceEntryIx>,
    pub end_vf_voice_entry: Option<GraphicalVoiceEntryIx>,
    pub end_measure: Option<GraphicalMeasureIx>,
    pub change_begin: bool,
    pub change_end: bool,
    pub line: f64,
    /// Only for pedal symbols (`Ped.` ... `*`).
    pub end_symbol_position_and_shape: Option<BoundingBoxIx>,
    pub vf: VexFlowPedalPart,
}

/// `VexFlowPedal.startNote`/`endNote`: the `vfStaveNote`s of the start and end voice entries.
#[derive(Clone, Debug, Default)]
pub struct VexFlowPedalPart {
    pub start_note: Option<pauta_engrave::vf::NoteId>,
    pub end_note: Option<pauta_engrave::vf::NoteId>,
}

impl GraphicalPedal {
    /// `new VexFlowPedal(pedal, parent, openBegin, openEnd)`.
    pub fn create(
        g: &mut GraphicalMusicSheet,
        pedal: PedalIx,
        parent: BoundingBoxIx,
        open_begin: bool,
        open_end: bool,
    ) -> GraphicalPedalIx {
        let ix = GraphicalPedalIx::new(g.pedals.len());
        let source = g.sheet.pedal(pedal);
        let pedal_symbol = Self::set_symbol(source.is_line(), source.is_sign());
        let (change_begin, change_end) = (source.change_begin, source.change_end);
        let bb = g.boxes.create(Some(GraphicalObjectRef::Pedal(ix)), Some(parent), false);
        let mut end_symbol_position_and_shape = None;
        let vf_style = match pedal_symbol {
            MusicSymbol::PEDAL_SYMBOL => {
                end_symbol_position_and_shape =
                    Some(g.boxes.create(Some(GraphicalObjectRef::Pedal(ix)), Some(parent), false));
                PedalMarkingStyle::Text
            }
            MusicSymbol::PEDAL_MIXED => match (open_begin, open_end) {
                (true, true) => PedalMarkingStyle::BracketOpenBoth,
                (true, false) => PedalMarkingStyle::BracketOpenBegin,
                (false, true) => PedalMarkingStyle::MixedOpenEnd,
                (false, false) => PedalMarkingStyle::Mixed,
            },
            _ => match (open_begin, open_end) {
                (true, true) => PedalMarkingStyle::BracketOpenBoth,
                (true, false) => PedalMarkingStyle::BracketOpenBegin,
                (false, true) => PedalMarkingStyle::BracketOpenEnd,
                (false, false) => PedalMarkingStyle::Bracket,
            },
        };
        g.pedals.push(GraphicalPedal {
            position_and_shape: bb,
            get_pedal: pedal,
            pedal_symbol,
            vf_style,
            depress_text: None,
            release_text: None,
            start_vf_voice_entry: None,
            end_vf_voice_entry: None,
            end_measure: None,
            change_begin,
            change_end,
            line: -3.0,
            end_symbol_position_and_shape,
            vf: VexFlowPedalPart::default(),
        });
        ix
    }

    fn set_symbol(is_line: bool, is_sign: bool) -> MusicSymbol {
        if !is_line && is_sign {
            MusicSymbol::PEDAL_SYMBOL
        } else if is_line && is_sign {
            MusicSymbol::PEDAL_MIXED
        } else {
            MusicSymbol::PEDAL_BRACKET
        }
    }

    /// `setStartNote`: the first voice entry of the staff entry that has a VexFlow note.
    pub fn set_start_note(
        g: &mut GraphicalMusicSheet,
        this: GraphicalPedalIx,
        staff_entry: Option<GraphicalStaffEntryIx>,
    ) -> bool {
        let Some(staff_entry) = staff_entry else {
            return false;
        };
        for &gve in &g[staff_entry].graphical_voice_entries {
            if has_vf_stave_note(g, gve) {
                g[this].start_vf_voice_entry = Some(gve);
                g[this].vf.start_note = g[gve].vf.vf_stave_note;
                return true;
            }
        }
        false
    }

    /// `setEndNote`, as [`Self::set_start_note`].
    pub fn set_end_note(
        g: &mut GraphicalMusicSheet,
        this: GraphicalPedalIx,
        staff_entry: Option<GraphicalStaffEntryIx>,
    ) -> bool {
        let Some(staff_entry) = staff_entry else {
            return false;
        };
        for &gve in &g[staff_entry].graphical_voice_entries {
            if has_vf_stave_note(g, gve) {
                g[this].end_vf_voice_entry = Some(gve);
                g[this].vf.end_note = g[gve].vf.vf_stave_note;
                return true;
            }
        }
        false
    }

    pub fn set_end_measure(&mut self, graphical_measure: GraphicalMeasureIx) {
        self.end_measure = Some(graphical_measure);
    }

    /// `CalculateBoundingBox`: empty in OSMD.
    pub fn calculate_bounding_box(&mut self) {}

    pub fn set_line(&mut self, line: f64) {
        self.line = line;
    }

    /// `getPedalMarking`: the `VF.PedalMarking` from the start to the end note.
    pub fn get_pedal_marking(
        g: &GraphicalMusicSheet,
        this: GraphicalPedalIx,
    ) -> pauta_engrave::pedalmarking::PedalMarking {
        use pauta_engrave::pedalmarking::{PedalMarking, PedalStyle};
        let pedal = &g[this];
        let mut pedal_marking = PedalMarking::new(vec![pedal.vf.start_note, pedal.vf.end_note]);
        if let Some(end_measure) = pedal.end_measure {
            let stave =
                crate::musical_score::graphical::graphical_measure::GraphicalMeasure::get_vf_stave(g, end_measure);
            pedal_marking.set_end_stave(&g.vf, stave);
        }
        pedal_marking.set_style(match pedal.vf_style {
            PedalMarkingStyle::Text => PedalStyle::Text,
            PedalMarkingStyle::Bracket => PedalStyle::Bracket,
            PedalMarkingStyle::Mixed => PedalStyle::Mixed,
            PedalMarkingStyle::MixedOpenEnd => PedalStyle::MixedOpenEnd,
            PedalMarkingStyle::BracketOpenBegin => PedalStyle::BracketOpenBegin,
            PedalMarkingStyle::BracketOpenEnd => PedalStyle::BracketOpenEnd,
            PedalMarkingStyle::BracketOpenBoth => PedalStyle::BracketOpenBoth,
        });
        pedal_marking.set_line(pedal.line);
        pedal_marking.set_custom_text(pedal.depress_text.as_deref(), pedal.release_text.as_deref());
        let source = g.sheet.pedal(pedal.get_pedal);
        if pedal.end_vf_voice_entry.is_none() || source.ends_stave {
            pedal_marking.ends_stave = true;
        }
        if source.begins_stave {
            pedal_marking.begins_stave = true;
        }
        pedal_marking.change_begin = pedal.change_begin;
        pedal_marking.change_end = pedal.change_end;
        pedal_marking
    }

    /// Marks the source pedal as ending at the stave end when it ends at or after the measure end.
    pub fn set_ends_stave(
        g: &mut GraphicalMusicSheet,
        this: GraphicalPedalIx,
        end_measure: GraphicalMeasureIx,
        end_time_stamp: Option<Fraction>,
    ) {
        let source_measure = g[end_measure].parent_source_measure.expect("measure without source measure");
        let duration = g.sheet.source_measures[source_measure.ix()].duration;
        if end_time_stamp.is_some_and(|ts| ts.gte(&duration)) {
            let pedal = g[this].get_pedal;
            g.sheet.pedal_mut(pedal).ends_stave = true;
        }
    }

    /// Marks the source pedal as beginning at the stave start (a rest at the measure start).
    pub fn set_begins_stave(
        g: &mut GraphicalMusicSheet,
        this: GraphicalPedalIx,
        is_rest: bool,
        start_time_stamp: Fraction,
    ) {
        if is_rest && start_time_stamp.real_value() == 0.0 {
            let pedal = g[this].get_pedal;
            g.sheet.pedal_mut(pedal).begins_stave = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::musical_score::graphical::graphical_measure::{GraphicalMeasure, MeasureKind};
    use crate::musical_score::graphical::graphical_music_sheet::test_support::empty_graphical_sheet;
    use crate::musical_score::graphical::graphical_octave_shift::{GraphicalOctaveShift, TextBracketPosition};
    use crate::musical_score::ix::SourceMeasureIx;
    use crate::musical_score::voice_data::SourceMeasure;
    use crate::musical_score::voice_data::expressions::{OctaveEnum, OctaveShift, Pedal};

    #[test]
    fn pedal_symbol_and_style() {
        let mut g = empty_graphical_sheet();
        let parent = g.boxes.create(None, None, false);
        let sign = g.sheet.push_pedal(Pedal::new(false, true));
        let mixed = g.sheet.push_pedal(Pedal::new(true, true));
        let bracket = g.sheet.push_pedal(Pedal::new(true, false));
        let p = GraphicalPedal::create(&mut g, sign, parent, false, false);
        assert_eq!((g[p].pedal_symbol, g[p].vf_style), (MusicSymbol::PEDAL_SYMBOL, PedalMarkingStyle::Text));
        assert!(g[p].end_symbol_position_and_shape.is_some());
        assert_eq!(g[p].line, -3.0);
        let p = GraphicalPedal::create(&mut g, mixed, parent, false, true);
        assert_eq!((g[p].pedal_symbol, g[p].vf_style), (MusicSymbol::PEDAL_MIXED, PedalMarkingStyle::MixedOpenEnd));
        let p = GraphicalPedal::create(&mut g, bracket, parent, true, false);
        assert_eq!(
            (g[p].pedal_symbol, g[p].vf_style),
            (MusicSymbol::PEDAL_BRACKET, PedalMarkingStyle::BracketOpenBegin)
        );
        assert!(g[p].end_symbol_position_and_shape.is_none());
    }

    #[test]
    fn ends_and_begins_stave() {
        let mut g = empty_graphical_sheet();
        let mut m = SourceMeasure::new(1);
        m.duration = Fraction::of(3.0, 4.0);
        g.sheet.source_measures.push(m);
        let measure = GraphicalMeasure::create(&mut g, MeasureKind::Normal, None, Some(SourceMeasureIx(0)), None);
        let parent = g.boxes.create(None, None, false);
        let pedal = g.sheet.push_pedal(Pedal::new(false, true));
        let p = GraphicalPedal::create(&mut g, pedal, parent, false, false);
        GraphicalPedal::set_ends_stave(&mut g, p, measure, Some(Fraction::of(1.0, 2.0)));
        assert!(!g.sheet.pedal(pedal).ends_stave);
        GraphicalPedal::set_ends_stave(&mut g, p, measure, Some(Fraction::of(3.0, 4.0)));
        assert!(g.sheet.pedal(pedal).ends_stave);
        GraphicalPedal::set_begins_stave(&mut g, p, false, Fraction::of(0.0, 1.0));
        assert!(!g.sheet.pedal(pedal).begins_stave);
        GraphicalPedal::set_begins_stave(&mut g, p, true, Fraction::of(0.0, 1.0));
        assert!(g.sheet.pedal(pedal).begins_stave);
    }

    #[test]
    fn octave_shift_symbol_and_bracket_text() {
        let mut g = empty_graphical_sheet();
        let parent = g.boxes.create(None, None, false);
        for (value, symbol, position, text) in [
            (OctaveEnum::VA8, MusicSymbol::VA8, TextBracketPosition::Top, "8"),
            (OctaveEnum::MB15, MusicSymbol::MB15, TextBracketPosition::Bottom, "15"),
        ] {
            let mut shift = OctaveShift::new("down", 8.0);
            shift.octave_value = value;
            let s = g.sheet.push_octave_shift(shift);
            let o = GraphicalOctaveShift::create(&mut g, s, parent);
            assert_eq!((g[o].octave_symbol, g[o].position, g[o].text), (symbol, Some(position), Some(text)));
        }
    }
}
