//! Port of `src/MusicalScore/ScoreIO/MusicSymbolModules/TemposCalculator.ts` (OSMD 1.9.7).
//!
//! Sorts the tempo expressions, gives instantaneous tempos a BPM and computes the start and
//! end tempo of continuous ones. Three OSMD quirks decide the result:
//! - `mte.AbsoluteTimestamp !== previousMte.AbsoluteTimestamp` compares two freshly built
//!   Fractions by reference, so it is always true and the branch merging expressions with
//!   equal timestamps never runs;
//! - the discard test `InstantaneousTempo === null && ContinuousTempo === null` never matches
//!   the `undefined` of an unset tempo, so every expression is kept;
//! - `cleanExpListStartingEntry` prepends its generated expression to a local copy of the
//!   list only, its "*generated" tempo matches no tempo word (BPM undefined), and its
//!   moderato fallback indexes the function `getDefaultValueForInstTempo` (undefined). Each
//!   undefined BPM is NaN here.

use std::cmp::Ordering;

use crate::common::data_objects::Fraction;
use crate::musical_score::graphical::system_lines_enum::SystemLinesEnum;
use crate::musical_score::interfaces::IAfterSheetReadingModule;
use crate::musical_score::ix::*;
use crate::musical_score::music_sheet::MusicSheet;
use crate::common::js::{js_max, js_min};
use crate::musical_score::voice_data::expressions::{
    AbstractTempoExpressionRef, ChangeSubType, ContinuousTempoExpression, InstantaneousTempoExpression,
    MultiTempoExpression, PlacementEnum, TempoType,
};

#[derive(Clone, Copy, Debug, Default)]
pub struct TemposCalculator;

impl IAfterSheetReadingModule for TemposCalculator {
    fn calculate(&mut self, music_sheet: &mut MusicSheet) {
        TemposCalculator::process_tempo_expressions(music_sheet);
    }
}

impl TemposCalculator {
    fn process_tempo_expressions(music_sheet: &mut MusicSheet) {
        let mut all_exp: Vec<MultiTempoExpressionIx> = Vec::new();
        for source_measure_index in 0..music_sheet.source_measures.len() {
            let mut tempo_expressions = music_sheet.source_measures[source_measure_index].tempo_expressions.clone();
            tempo_expressions.sort_by(|&x, &y| TempoSorter::compare(music_sheet, x, y));
            music_sheet.source_measures[source_measure_index].tempo_expressions = tempo_expressions.clone();
            for mte1 in tempo_expressions {
                if let Some(it) = music_sheet.multi_tempo_expression(mte1).instantaneous_tempo
                    && music_sheet.instantaneous_tempo_expression(it).tempo_type == Some(TempoType::None)
                {
                    // bad input: an instantaneous tempo without type counts as inst
                    music_sheet.instantaneous_tempo_expression_mut(it).tempo_type = Some(TempoType::Inst);
                }
                all_exp.push(mte1);
            }
        }
        all_exp.sort_by(|&x, &y| TempoSorter::compare(music_sheet, x, y));
        let primo_tempo = Self::clean_exp_list_starting_entry(music_sheet, &all_exp);
        let mut expressions_list: Vec<MultiTempoExpressionIx> = Vec::new();
        let mut previous_tempo = primo_tempo;
        for &mte in &all_exp {
            if let Some(it) = music_sheet.multi_tempo_expression(mte).instantaneous_tempo
                && music_sheet.instantaneous_tempo_expression(it).tempo_in_bpm() == 0.0
            {
                let ite = music_sheet.instantaneous_tempo_expression_mut(it);
                // bad input: a metronome mark without BPM is taken as "a tempo"
                if ite.is_metronome_mark {
                    ite.set_tempo_in_bpm(previous_tempo);
                }
                if ite.tempo_type != Some(TempoType::Change) {
                    ite.set_tempo_in_bpm(InstantaneousTempoExpression::get_default_value_for_inst_tempo(ite.inst_tempo));
                }
                if ite.tempo_type == Some(TempoType::Change) {
                    match ite.change_sub_type {
                        Some(ChangeSubType::Atempo) => ite.set_tempo_in_bpm(previous_tempo),
                        Some(ChangeSubType::DoppioMovimento) => ite.set_tempo_in_bpm(previous_tempo * 2.0),
                        Some(ChangeSubType::Tempoprimo) => ite.set_tempo_in_bpm(primo_tempo),
                        _ => {}
                    }
                }
                previous_tempo = ite.tempo_in_bpm();
            }
            expressions_list.push(mte);
        }
        previous_tempo = primo_tempo;
        let measure_count = music_sheet.source_measures.len();
        for exp_index in 0..expressions_list.len() {
            let mte = music_sheet.multi_tempo_expression(expressions_list[exp_index]);
            let (instantaneous_tempo, continuous_tempo, source_measure) =
                (mte.instantaneous_tempo, mte.continuous_tempo, mte.source_measure);
            if let Some(it) = instantaneous_tempo {
                previous_tempo = music_sheet.instantaneous_tempo_expression(it).tempo_in_bpm();
            }
            let Some(cte) = continuous_tempo else { continue };
            music_sheet.continuous_tempo_expression_mut(cte).set_start_tempo(previous_tempo);
            let start_measure_idx = music_sheet.source_measure(source_measure).measure_list_index;
            let mut end_measure_idx = start_measure_idx;
            let max_end_measure_idx = js_min(
                start_measure_idx as f64 + music_sheet.rules.tempo_change_measure_validity,
                measure_count as f64 - 1.0,
            );
            while end_measure_idx as f64 <= max_end_measure_idx {
                let current_measure = &music_sheet.source_measures[end_measure_idx];
                // ends a repetition or a movement (final barline), or is the last measure
                let ends_movement = current_measure.ending_bar_style_enum == SystemLinesEnum::ThinBold;
                if current_measure.ends_with_line_repetition(music_sheet)
                    || ends_movement
                    || end_measure_idx == measure_count - 1
                {
                    break;
                } else if end_measure_idx > start_measure_idx && current_measure.begins_with_repetition(music_sheet) {
                    end_measure_idx -= 1;
                    break;
                } else {
                    end_measure_idx += 1;
                }
            }
            let end_measure = &music_sheet.source_measures[end_measure_idx];
            // slightly before the measure end, so the next measure's first note is not included
            let mut end_timestamp = Fraction::plus(
                end_measure.absolute_timestamp,
                Fraction::minus(end_measure.duration, Fraction::of(1.0, 64.0)),
            );
            if exp_index < expressions_list.len() - 1 {
                let next_timestamp =
                    music_sheet.multi_tempo_expression(expressions_list[exp_index + 1]).absolute_timestamp(music_sheet);
                if next_timestamp.real_value() < end_timestamp.real_value() {
                    end_timestamp = next_timestamp;
                }
            }
            ContinuousTempoExpression::set_absolute_end_timestamp(music_sheet, cte, end_timestamp);
            let tempo_continous_factor = music_sheet.rules.tempo_continous_factor;
            let expression = music_sheet.continuous_tempo_expression_mut(cte);
            let mut adjustment =
                expression.start_tempo() * (1.0 - tempo_continous_factor) * expression.get_tempo_factor(None);
            // some length influence, not too much: 4th root, 1.0 after 2 measures, at least 0.6
            adjustment *= js_max(0.6, js_min(expression.absolute_time_span, 2.0) / 2.0).powf(1.0 / 4.0);
            let end_tempo = expression.start_tempo() + adjustment;
            expression.set_end_tempo(end_tempo);
        }
        let first_instantaneous = expressions_list
            .first()
            .and_then(|&first| music_sheet.multi_tempo_expression(first).instantaneous_tempo);
        music_sheet.timestamp_sorted_tempo_expressions_list = expressions_list;
        if let Some(it) = first_instantaneous {
            let tempo = music_sheet.instantaneous_tempo_expression(it).tempo_in_bpm();
            music_sheet.set_default_start_tempo_in_bpm(tempo);
        }
    }

    /// Makes sure the first expression at 0 has an instantaneous tempo with a BPM and returns
    /// that BPM (the "tempo primo").
    fn clean_exp_list_starting_entry(ms: &mut MusicSheet, exp_list: &[MultiTempoExpressionIx]) -> f64 {
        // The expression OSMD generates when none starts at 0 never reaches the caller's list,
        // and the tempo it returns from it is undefined (see the module comment).
        let Some(&first) = exp_list.first() else { return f64::NAN };
        if !ms.multi_tempo_expression(first).absolute_timestamp(ms).equals(&Fraction::of(0.0, 1.0)) {
            return f64::NAN;
        }
        if ms.multi_tempo_expression(first).instantaneous_tempo.is_none() {
            let generated = InstantaneousTempoExpression::new(
                ms,
                Some("*generated".to_string()),
                PlacementEnum::Above,
                1.0,
                0.0,
                first,
                true,
            );
            let generated = ms.push_instantaneous_tempo_expression(generated);
            MultiTempoExpression::add_expression(ms, first, AbstractTempoExpressionRef::Instantaneous(generated), "");
        }
        let default_start_tempo = ms.default_start_tempo_in_bpm();
        let inst0 = ms.multi_tempo_expression(first).instantaneous_tempo.expect("set above");
        let inst0 = ms.instantaneous_tempo_expression_mut(inst0);
        if inst0.tempo_in_bpm() != 0.0 {
            return inst0.tempo_in_bpm();
        }
        if inst0.tempo_in_bpm() == 0.0 && default_start_tempo > 0.0 {
            inst0.set_tempo_in_bpm(default_start_tempo);
        }
        if inst0.tempo_in_bpm() == 0.0 {
            // OSMD: `getDefaultValueForInstTempo[InstTempo.moderato]`, a property of the function
            inst0.set_tempo_in_bpm(f64::NAN);
        }
        inst0.tempo_in_bpm()
    }
}

pub struct TempoSorter;

impl TempoSorter {
    /// By absolute timestamp, then metronome mark, inst, a tempo, tempo primo, the rest, and
    /// expressions without instantaneous tempo last.
    pub fn compare(sheet: &MusicSheet, x: MultiTempoExpressionIx, y: MultiTempoExpressionIx) -> Ordering {
        let ret = Self::compare_number(
            sheet.multi_tempo_expression(x).absolute_timestamp(sheet).real_value(),
            sheet.multi_tempo_expression(y).absolute_timestamp(sheet).real_value(),
        );
        if ret != Ordering::Equal {
            return ret;
        }
        Self::compare_number(Self::calc_sort_priority(sheet, x), Self::calc_sort_priority(sheet, y))
    }

    pub fn calc_sort_priority(sheet: &MusicSheet, z: MultiTempoExpressionIx) -> f64 {
        let Some(it) = sheet.multi_tempo_expression(z).instantaneous_tempo else { return 9.0 };
        let ite = sheet.instantaneous_tempo_expression(it);
        match ite.tempo_type {
            Some(TempoType::MetronomeMark) => 1.0,
            Some(TempoType::Inst) => 2.0,
            Some(TempoType::Change) => match ite.change_sub_type {
                Some(ChangeSubType::Atempo | ChangeSubType::DoppioMovimento) => 3.0,
                Some(ChangeSubType::Tempoprimo) => 4.0,
                _ => 5.0,
            },
            _ => 5.0,
        }
    }

    /// -1, 0, 1; anything involving NaN is "greater" (1).
    pub fn compare_number(a: f64, b: f64) -> Ordering {
        if a < b {
            Ordering::Less
        } else if a == b {
            Ordering::Equal
        } else {
            Ordering::Greater
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::musical_score::voice_data::SourceMeasure;

    fn sheet_with_measures(count: usize) -> MusicSheet {
        let mut sheet = MusicSheet::new();
        for i in 0..count {
            let mut measure = SourceMeasure::new(1);
            measure.absolute_timestamp = Fraction::of(i as f64, 1.0);
            measure.duration = Fraction::of(1.0, 1.0);
            sheet.add_measure(measure);
        }
        sheet
    }

    fn add_mte(sheet: &mut MusicSheet, measure: usize, timestamp: Fraction) -> MultiTempoExpressionIx {
        let m = SourceMeasureIx::new(measure);
        let mte = sheet.push_multi_tempo_expression(MultiTempoExpression::new(m, timestamp));
        sheet.source_measure_mut(m).tempo_expressions.push(mte);
        mte
    }

    fn add_inst(sheet: &mut MusicSheet, mte: MultiTempoExpressionIx, label: Option<&str>, sound_tempo: f64) {
        let ite = InstantaneousTempoExpression::new(
            sheet,
            label.map(str::to_string),
            PlacementEnum::Above,
            1.0,
            sound_tempo,
            mte,
            label.is_none(),
        );
        let ite = sheet.push_instantaneous_tempo_expression(ite);
        MultiTempoExpression::add_expression(sheet, mte, AbstractTempoExpressionRef::Instantaneous(ite), "");
    }

    fn add_cont(sheet: &mut MusicSheet, mte: MultiTempoExpressionIx, label: &str) -> ContinuousTempoExpressionIx {
        let cte = ContinuousTempoExpression::new(label.to_string(), PlacementEnum::Above, 1.0, mte);
        let cte = sheet.push_continuous_tempo_expression(cte);
        MultiTempoExpression::add_expression(sheet, mte, AbstractTempoExpressionRef::Continuous(cte), "");
        cte
    }

    #[test]
    fn continuous_tempo_runs_to_end_of_last_measure() {
        let mut sheet = sheet_with_measures(2);
        let accel = add_mte(&mut sheet, 0, Fraction::of(1.0, 2.0));
        let cte = add_cont(&mut sheet, accel, "accel");
        let allegro = add_mte(&mut sheet, 0, Fraction::of(0.0, 1.0));
        add_inst(&mut sheet, allegro, Some("Allegro"), 0.0);
        TemposCalculator.calculate(&mut sheet);

        assert_eq!(sheet.source_measure(SourceMeasureIx::new(0)).tempo_expressions, [allegro, accel]);
        assert_eq!(sheet.timestamp_sorted_tempo_expressions_list, [allegro, accel]);
        assert_eq!(sheet.default_start_tempo_in_bpm(), 130.0);
        assert_eq!(sheet.get_expressions_start_tempo_in_bpm(), 130.0);
        let cte = sheet.continuous_tempo_expression(cte);
        assert_eq!(cte.start_tempo(), 130.0);
        assert!(cte.absolute_end_timestamp(&sheet).equals(&Fraction::of(127.0, 64.0)));
        assert_eq!(cte.absolute_time_span, 95.0 / 64.0);
        let adjustment = 130.0 * (1.0 - 0.7) * (95.0_f64 / 64.0 / 2.0).powf(0.25);
        assert_eq!(cte.end_tempo(), 130.0 + adjustment);
    }

    #[test]
    fn continuous_tempo_stops_at_next_expression() {
        let mut sheet = sheet_with_measures(3);
        let rit = add_mte(&mut sheet, 0, Fraction::of(0.0, 1.0));
        add_inst(&mut sheet, rit, None, 100.0);
        let cte = add_cont(&mut sheet, rit, "rit.");
        let a_tempo = add_mte(&mut sheet, 1, Fraction::of(0.0, 1.0));
        add_inst(&mut sheet, a_tempo, Some("a tempo"), 0.0);
        TemposCalculator.calculate(&mut sheet);

        let cte = sheet.continuous_tempo_expression(cte);
        assert!(cte.absolute_end_timestamp(&sheet).equals(&Fraction::of(1.0, 1.0)));
        // the minimum length factor 0.6 applies to spans under 1.2
        assert_eq!(cte.end_tempo(), 100.0 + 100.0 * (1.0 - 0.7) * 0.6_f64.powf(0.25));
        // "a tempo" keeps BPM 0: ChangeSubType is never set
        let a_tempo = sheet.multi_tempo_expression(a_tempo).instantaneous_tempo.unwrap();
        assert_eq!(sheet.instantaneous_tempo_expression(a_tempo).tempo_in_bpm(), 0.0);
    }

    #[test]
    fn generated_start_tempo_is_undefined() {
        let mut sheet = sheet_with_measures(1);
        let accel = add_mte(&mut sheet, 0, Fraction::of(0.0, 1.0));
        let cte = add_cont(&mut sheet, accel, "accel");
        TemposCalculator.calculate(&mut sheet);

        let generated = sheet.multi_tempo_expression(accel).instantaneous_tempo.unwrap();
        let generated = sheet.instantaneous_tempo_expression(generated);
        assert_eq!(generated.base.label.as_deref(), Some("*generated"));
        assert!(generated.tempo_in_bpm().is_nan());
        assert!(sheet.continuous_tempo_expression(cte).start_tempo().is_nan());
        assert!(sheet.default_start_tempo_in_bpm().is_nan());
    }

    #[test]
    fn missing_bpm_gets_default_value() {
        let mut sheet = sheet_with_measures(2);
        sheet.set_default_start_tempo_in_bpm(88.0);
        let first = add_mte(&mut sheet, 0, Fraction::of(0.0, 1.0));
        add_inst(&mut sheet, first, Some("molto"), 0.0);
        let later = add_mte(&mut sheet, 1, Fraction::of(0.0, 1.0));
        add_inst(&mut sheet, later, Some("Presto"), 0.0);
        TemposCalculator.calculate(&mut sheet);

        let tempo = |mte: MultiTempoExpressionIx| {
            let it = sheet.multi_tempo_expression(mte).instantaneous_tempo.unwrap();
            sheet.instantaneous_tempo_expression(it).tempo_in_bpm()
        };
        // the addon at 0 takes the default start tempo
        assert_eq!(tempo(first), 88.0);
        assert_eq!(tempo(later), 184.0);
        assert_eq!(sheet.default_start_tempo_in_bpm(), 88.0);
    }

    #[test]
    fn sorter_priorities() {
        let mut sheet = sheet_with_measures(1);
        let none = add_mte(&mut sheet, 0, Fraction::of(0.0, 1.0));
        let change = add_mte(&mut sheet, 0, Fraction::of(0.0, 1.0));
        add_inst(&mut sheet, change, Some("a tempo"), 0.0);
        let metronome = add_mte(&mut sheet, 0, Fraction::of(0.0, 1.0));
        add_inst(&mut sheet, metronome, None, 60.0);
        assert_eq!(TempoSorter::calc_sort_priority(&sheet, none), 9.0);
        assert_eq!(TempoSorter::calc_sort_priority(&sheet, change), 5.0);
        assert_eq!(TempoSorter::calc_sort_priority(&sheet, metronome), 1.0);
        assert_eq!(TempoSorter::compare(&sheet, metronome, change), Ordering::Less);
        assert_eq!(TempoSorter::compare_number(f64::NAN, 1.0), Ordering::Greater);
    }
}
