//! Port of `test/practice-engine.test.ts`, one test per TS `it`, grouped by `describe`.

use indexmap::{IndexMap, IndexSet};
use piano_practice::practice_engine::*;
use piano_practice::score_adapter::OrnamentEnum;

fn set(pitches: &[i32]) -> IndexSet<i32> {
    pitches.iter().copied().collect()
}

/// The owned sets behind a `PracticeState` (TS `makeState`).
#[derive(Default)]
struct State {
    expected: IndexSet<i32>,
    matched: IndexSet<i32>,
    trill: IndexMap<i32, i32>,
    tolerated: IndexSet<i32>,
}

impl State {
    fn expected(pitches: &[i32]) -> State {
        State { expected: set(pitches), ..State::default() }
    }

    fn tolerated(mut self, pitches: &[i32]) -> State {
        self.tolerated = set(pitches);
        self
    }

    fn eval(&self, played: &[i32]) -> EvalResult {
        let state = PracticeState {
            expected_pitches: &self.expected,
            matched_notes: &self.matched,
            trill_upper_to_base: &self.trill,
            tolerated_pitches: &self.tolerated,
        };
        evaluate_chord_window(&set(played), state)
    }
}

fn alternatives(base: i32) -> IndexMap<i32, i32> {
    let mut map = IndexMap::new();
    add_ornament_alternatives(&mut map, base);
    map
}

mod evaluate_chord_window {
    use super::*;

    #[test]
    fn matches_all_expected_pitches_in_a_chord() {
        assert_eq!(State::expected(&[58, 63, 67]).eval(&[67, 63, 58]), EvalResult::Matched);
    }

    #[test]
    fn detects_wrong_pitches() {
        let EvalResult::Incorrect { mut wrong_pitches } = State::expected(&[55, 64]).eval(&[62, 56]) else {
            panic!("not incorrect");
        };
        wrong_pitches.sort();
        assert_eq!(wrong_pitches, [56, 62]);
    }

    #[test]
    fn reports_partial_match() {
        assert!(matches!(State::expected(&[72, 58, 64, 67]).eval(&[72]), EvalResult::Partial { .. }));
    }
}

mod ornament_alternatives_2_semitones {
    use super::*;

    #[test]
    fn adds_2_semitone_neighbors_for_ornament_base_pitch() {
        let map = alternatives(72);
        assert_eq!(map.get(&70), Some(&72));
        assert_eq!(map.get(&71), Some(&72));
        assert_eq!(map.get(&73), Some(&72));
        assert_eq!(map.get(&74), Some(&72));
        assert!(!map.contains_key(&72));
    }

    #[test]
    fn ornament_alternative_counts_as_matching_the_base() {
        let state = State { trill: alternatives(72), ..State::expected(&[72, 58, 64, 67]) };
        // Db5 instead of C5, plus the chord
        assert_eq!(state.eval(&[73, 67, 64, 58]), EvalResult::Matched);
    }

    #[test]
    fn ornament_alternative_b4_71_also_counts_as_matching_c5() {
        let state = State { trill: alternatives(72), ..State::expected(&[72, 58, 64, 67]) };
        assert_eq!(state.eval(&[71, 67, 64, 58]), EvalResult::Matched);
    }
}

// Replay of a MIDI session from the Chopin Nocturne Op. 9 No. 2: position 15 is a turn on C5
// with the chord [72, 58, 64, 67]; position 16 expects [84, 48].
mod chopin_nocturne_trill_replay {
    use super::*;

    fn position_16() -> State {
        State::expected(&[84, 48]).tolerated(&[70, 71, 72, 73, 74])
    }

    #[test]
    fn position_15_chord_with_ornament_note_matches() {
        let state = State { trill: alternatives(72), ..State::expected(&[72, 58, 64, 67]) };
        assert_eq!(state.eval(&[72, 67, 64, 58]), EvalResult::Matched);
    }

    #[test]
    fn position_16_lingering_trill_c5_72_is_tolerated() {
        assert_eq!(position_16().eval(&[72]), EvalResult::Ignored);
    }

    #[test]
    fn position_16_lingering_db5_73_is_tolerated() {
        assert_eq!(position_16().eval(&[73]), EvalResult::Ignored);
    }

    #[test]
    fn position_16_lingering_b4_71_is_tolerated() {
        assert_eq!(position_16().eval(&[71]), EvalResult::Ignored);
    }

    #[test]
    fn position_16_actual_notes_84_48_match_even_with_tolerated_pitches_set() {
        assert_eq!(position_16().eval(&[84, 48]), EvalResult::Matched);
    }

    #[test]
    fn position_16_actual_notes_mixed_with_tolerated_still_match() {
        // C6 + C3 while still holding C5 from the trill
        assert_eq!(position_16().eval(&[84, 48, 72]), EvalResult::Matched);
    }

    #[test]
    fn position_16_genuinely_wrong_note_not_ornament_related_is_still_incorrect() {
        assert_eq!(position_16().eval(&[53]), EvalResult::Incorrect { wrong_pitches: vec![53] });
    }
}

mod set_tolerated_from_ornament {
    use super::*;

    #[test]
    fn populates_tolerated_set_with_both_upper_alternatives_and_base() {
        let mut tolerated = IndexSet::new();
        set_tolerated_from_ornament(&mut tolerated, &alternatives(72));
        for p in [72, 70, 71, 73, 74] {
            assert!(tolerated.contains(&p), "{p}");
        }
    }
}

mod tolerated_pitch_does_not_shadow_expected_pitch {
    use super::*;

    #[test]
    fn tolerated_pitch_that_is_also_expected_counts_as_expected() {
        let state = State::expected(&[72, 58]).tolerated(&[72, 73, 74]);
        assert_eq!(state.eval(&[72, 58]), EvalResult::Matched);
    }
}

mod get_upper_trill_pitch_key_signature_based {
    use super::*;

    #[test]
    fn c_in_eb_major_3_flats_d() {
        assert_eq!(get_upper_trill_pitch(72, -3), 74);
    }

    #[test]
    fn e_in_c_major_f() {
        assert_eq!(get_upper_trill_pitch(64, 0), 65);
    }

    #[test]
    fn b_in_c_major_c() {
        assert_eq!(get_upper_trill_pitch(71, 0), 72);
    }

    #[test]
    fn f_in_g_major_1_sharp_g() {
        assert_eq!(get_upper_trill_pitch(66, 1), 67);
    }

    #[test]
    fn ab_in_eb_major_3_flats_bb() {
        assert_eq!(get_upper_trill_pitch(68, -3), 70);
    }
}

mod get_lower_diatonic_pitch {
    use super::*;

    #[test]
    fn c_in_eb_major_bb() {
        assert_eq!(get_lower_diatonic_pitch(72, -3), 70);
    }

    #[test]
    fn f_in_c_major_e() {
        assert_eq!(get_lower_diatonic_pitch(65, 0), 64);
    }

    #[test]
    fn c_in_c_major_b() {
        assert_eq!(get_lower_diatonic_pitch(60, 0), 59);
    }

    #[test]
    fn eb_in_eb_major_d() {
        assert_eq!(get_lower_diatonic_pitch(75, -3), 74);
    }
}

mod get_ornament_sequence {
    use super::*;

    fn seq(o: OrnamentEnum, base: i32) -> OrnamentSequence {
        get_ornament_sequence(o, base, -3).expect("a sequence")
    }

    #[test]
    fn trill_on_eb5_in_eb_major_eb_f_eb() {
        let s = seq(OrnamentEnum::Trill, 75);
        assert_eq!(s.sequence, [75, 77, 75]);
        assert!(s.is_trill);
    }

    #[test]
    fn turn_on_c5_in_eb_major_c_d_c_bb() {
        let s = seq(OrnamentEnum::Turn, 72);
        assert_eq!(s.sequence, [72, 74, 72, 70]);
        assert!(!s.is_trill);
    }

    #[test]
    fn inverted_mordent_on_f5_in_eb_major_f_g_f() {
        let s = seq(OrnamentEnum::InvertedMordent, 77);
        assert_eq!(s.sequence, [77, 79, 77]);
        assert!(!s.is_trill);
    }

    #[test]
    fn mordent_on_c5_in_eb_major_c_bb_c() {
        let s = seq(OrnamentEnum::Mordent, 72);
        assert_eq!(s.sequence, [72, 70, 72]);
        assert!(!s.is_trill);
    }

    #[test]
    fn inverted_turn_on_c5_in_eb_major_c_bb_c_d() {
        let s = seq(OrnamentEnum::InvertedTurn, 72);
        assert_eq!(s.sequence, [72, 70, 72, 74]);
        assert!(!s.is_trill);
    }
}
