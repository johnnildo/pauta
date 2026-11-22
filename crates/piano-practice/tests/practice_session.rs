//! Port of `test/practice-session.test.ts`, one test per TS `it`, grouped by `describe`.
//!
//! The sight-reading groups (`auto-advance`, `timing window`) are ported but ignored: slice 3
//! replaces that timing logic (APP-PLAN.md, "Known timing bugs").

mod common;

use common::*;
use piano_practice::clock::Clock;
use piano_practice::practice_session::{PracticeStatus, TimingOptions, TimingRating};
use piano_practice::score_adapter::GREEN;

// ===================== Basic notes and chords =====================

mod single_notes {
    use super::*;

    #[test]
    fn advances_cursor_when_correct_note_is_played() {
        let mut h = setup(vec![pos(&[note(70)]), pos(&[note(72)])], 0);
        h.note_on(70);
        h.flush();
        assert_eq!(h.session.correct_count, 1);
        assert_eq!(h.session.current_position, 1);
    }

    #[test]
    fn counts_error_for_wrong_note() {
        let mut h = setup(vec![pos(&[note(70)]), pos(&[note(72)])], 0);
        h.note_on(71);
        h.flush();
        assert_eq!(h.session.incorrect_count, 1);
        assert_eq!(h.session.current_position, 0);
        assert!(h.score().wrong_overlays.contains(&71));
    }

    #[test]
    fn clears_wrong_note_overlay_on_key_release() {
        let mut h = setup(vec![pos(&[note(70)])], 0);
        h.note_on(71);
        h.flush();
        h.note_off(71);
        assert!(!h.score().wrong_overlays.contains(&71));
    }
}

mod chords {
    use super::*;

    #[test]
    fn advances_when_all_chord_notes_played_within_window() {
        let mut h = setup(vec![pos(&[note(79), note(39)]), pos(&[note(55)])], 0);
        h.note_on(79);
        h.note_on(39);
        h.flush();
        assert_eq!(h.session.correct_count, 1);
        assert_eq!(h.session.current_position, 1);
    }

    #[test]
    fn partial_chord_does_not_advance_notes_stay_green_while_held() {
        let mut h = setup(vec![pos(&[note(79), note(39)])], 0);
        h.note_on(79);
        h.flush();
        assert_eq!(h.session.correct_count, 0);
        assert_eq!(h.session.current_position, 0);
        assert!(h.session.green_pitches.contains(&79));
        assert!(h.score().was_note_colored(79, GREEN));
    }

    #[test]
    fn partial_chord_green_reverts_on_key_release() {
        let mut h = setup(vec![pos(&[note(79), note(39)])], 0);
        h.note_on(79);
        h.flush();
        h.note_off(79);
        assert!(!h.session.green_pitches.contains(&79));
        assert_eq!(h.score().last_color_for_pitch(79), Some(""));
    }

    #[test]
    fn correct_wrong_in_same_window_correct_stays_green_wrong_shows_red() {
        let mut h = setup(vec![pos(&[note(79), note(59), note(62), note(68)])], 0);
        h.note_on(62);
        h.note_on(57);
        h.flush();
        assert_eq!(h.session.incorrect_count, 1);
        assert!(h.session.green_pitches.contains(&62));
        assert!(h.score().wrong_overlays.contains(&57));
        assert!(h.score().was_note_colored(62, GREEN));
    }

    #[test]
    fn partial_chord_only_played_notes_colored_green_others_stay_uncolored() {
        let mut h = setup(vec![pos(&[note(79), note(59), note(62), note(68)])], 0);
        h.note_on(62);
        h.flush();
        assert!(h.score().was_note_colored(62, GREEN));
        assert!(!h.score().was_note_colored(79, GREEN));
        assert!(!h.score().was_note_colored(59, GREEN));
        assert!(!h.score().was_note_colored(68, GREEN));
    }

    #[test]
    fn notes_played_in_separate_windows_do_not_advance_cursor_released() {
        let mut h = setup(vec![pos(&[note(79), note(39)]), pos(&[note(55)])], 0);
        h.note_on(79);
        h.flush();
        h.note_off(79);
        h.note_on(39);
        h.flush();
        assert_eq!(h.session.correct_count, 0);
        assert_eq!(h.session.current_position, 0);
    }

    #[test]
    fn notes_played_in_separate_windows_do_not_advance_cursor_held() {
        let mut h = setup(vec![pos(&[note(79), note(39)]), pos(&[note(55)])], 0);
        h.note_on(79);
        h.flush();
        h.note_on(39);
        h.flush();
        assert_eq!(h.session.correct_count, 0);
        assert_eq!(h.session.current_position, 0);
    }

    #[test]
    fn after_incorrect_must_replay_all_notes_to_advance() {
        let mut h = setup(vec![pos(&[note(79), note(39)]), pos(&[note(55)])], 0);
        h.note_on(79);
        h.note_on(50);
        h.flush();
        assert_eq!(h.session.incorrect_count, 1);
        h.note_off(50);
        h.note_off(79);
        h.note_on(39);
        h.flush();
        assert_eq!(h.session.correct_count, 0);
        h.note_on(79);
        h.note_on(39);
        h.flush();
        assert_eq!(h.session.correct_count, 1);
        assert_eq!(h.session.current_position, 1);
    }
}

mod tied_notes {
    use super::*;

    #[test]
    fn skips_tied_continuation_notes() {
        let mut h = setup(vec![pos(&[note(70)]), pos(&[tied_note(70)]), pos(&[note(72)])], 0);
        h.note_on(70);
        h.flush();
        assert_eq!(h.session.current_position, 2);
        assert!(h.session.expected_pitches.contains(&72));
    }
}

// ===================== Ornament sequences =====================

// Inverted mordent on F5 in Eb major: F5 (77) → G5 (79) → F5.
mod inverted_mordent {
    use super::*;

    #[test]
    fn requires_3_note_sequence_f5_g5_f5() {
        let mut h = setup(vec![pos(&[note(77).ornament(InvertedMordent), note(39)]), pos(&[note(55)])], -3);

        h.note_on(77);
        h.note_on(39);
        h.flush();
        assert_eq!(h.session.correct_count, 0);
        assert!(h.session.ornament_state.is_some());
        assert_eq!(h.step(), 1);

        h.note_on(79);
        h.flush();
        assert_eq!(h.session.correct_count, 0);
        assert_eq!(h.step(), 2);

        h.note_on(77);
        h.flush();
        assert_eq!(h.session.correct_count, 1);
        assert_eq!(h.session.current_position, 1);
        assert_eq!(h.session.ornament_state, None);
    }

    #[test]
    fn accepts_1_semitone_for_neighbor_note_g5_or_f_5() {
        let mut h = setup(vec![pos(&[note(77).ornament(InvertedMordent)]), pos(&[note(55)])], -3);
        h.note_on(77);
        h.flush();
        // F#5 instead of G5
        h.note_on(78);
        h.flush();
        assert_eq!(h.session.incorrect_count, 0);
        h.note_on(77);
        h.flush();
        assert_eq!(h.session.correct_count, 1);
    }

    #[test]
    fn wrong_note_during_mordent_counts_error_but_does_not_reset_sequence() {
        let mut h = setup(vec![pos(&[note(77).ornament(InvertedMordent)]), pos(&[note(55)])], -3);
        h.note_on(77);
        h.flush();

        h.note_on(60);
        h.flush();
        assert_eq!(h.session.incorrect_count, 1);
        assert!(h.session.ornament_state.is_some());
        assert_eq!(h.step(), 1);

        h.note_off(60);
        h.note_on(79);
        h.flush();
        h.note_on(77);
        h.flush();
        assert_eq!(h.session.correct_count, 1);
    }

    #[test]
    fn left_hand_chord_notes_are_tolerated_during_ornament_steps_1() {
        let mut h =
            setup(vec![pos(&[note(77).ornament(InvertedMordent), note(58), note(64), note(67)]), pos(&[note(55)])], -3);
        for p in [77, 58, 64, 67] {
            h.note_on(p);
        }
        h.flush();

        // G5 while still holding the chord
        h.note_on(79);
        h.flush();
        assert_eq!(h.session.incorrect_count, 0);

        h.note_on(77);
        h.flush();
        assert_eq!(h.session.correct_count, 1);
    }

    #[test]
    fn multiple_ornament_steps_in_one_chord_window_fast_playing() {
        let mut h = setup(vec![pos(&[note(77).ornament(InvertedMordent)]), pos(&[note(55)])], -3);
        h.note_on(77);
        h.flush();

        h.note_on(79);
        h.note_on(77);
        h.flush();

        assert_eq!(h.session.correct_count, 1);
        assert_eq!(h.session.current_position, 1);
        assert_eq!(h.session.incorrect_count, 0);
    }

    #[test]
    fn mordent_does_not_tolerate_extra_notes_after_completion_unlike_trill() {
        let mut h = setup(vec![pos(&[note(77).ornament(InvertedMordent)]), pos(&[note(84)])], -3);
        for p in [77, 79, 77] {
            h.note_on(p);
            h.flush();
        }
        assert_eq!(h.session.correct_count, 1);
        assert_eq!(h.session.current_position, 1);

        h.note_on(79);
        h.flush();
        assert_eq!(h.session.incorrect_count, 1);
    }
}

// Mordent on C5 in Eb major: C5 (72) → Bb4 (70) → C5.
mod mordent {
    use super::*;

    #[test]
    fn requires_3_note_sequence_c5_bb4_c5() {
        let mut h = setup(vec![pos(&[note(72).ornament(Mordent)]), pos(&[note(55)])], -3);
        for p in [72, 70, 72] {
            h.note_on(p);
            h.flush();
        }
        assert_eq!(h.session.correct_count, 1);
        assert_eq!(h.session.current_position, 1);
    }

    #[test]
    fn mordent_with_chord_and_fast_play_all_3_notes_in_2_windows() {
        let mut h = setup(vec![pos(&[note(72).ornament(Mordent), note(39)]), pos(&[note(55)])], -3);
        h.note_on(72);
        h.note_on(39);
        h.flush();

        h.note_on(70);
        h.note_on(72);
        h.flush();
        assert_eq!(h.session.correct_count, 1);
        assert_eq!(h.session.incorrect_count, 0);
    }

    #[test]
    fn mordent_with_b4_1_tolerance_for_bb4() {
        let mut h = setup(vec![pos(&[note(72).ornament(Mordent)]), pos(&[note(55)])], -3);
        for p in [72, 71, 72] {
            h.note_on(p);
            h.flush();
        }
        assert_eq!(h.session.correct_count, 1);
        assert_eq!(h.session.incorrect_count, 0);
    }
}

// Turn on C5 in Eb major: C5 (72) → D5 (74) → C5 → Bb4 (70).
mod turn {
    use super::*;

    #[test]
    fn requires_4_note_sequence_c5_d5_c5_bb4() {
        let mut h = setup(vec![pos(&[note(72).ornament(Turn), note(58), note(64), note(67)]), pos(&[note(84)])], -3);
        for p in [72, 58, 64, 67] {
            h.note_on(p);
        }
        h.flush();
        assert_eq!(h.step(), 1);

        h.note_on(73); // Db5, ±1 for D5
        h.flush();
        assert_eq!(h.step(), 2);
        assert_eq!(h.session.incorrect_count, 0);

        h.note_on(72);
        h.flush();
        assert_eq!(h.step(), 3);

        h.note_on(71); // B4, ±1 for Bb4
        h.flush();
        assert_eq!(h.session.correct_count, 1);
        assert_eq!(h.session.current_position, 1);
    }

    #[test]
    fn turn_does_not_tolerate_extra_notes_after_completion() {
        let mut h = setup(vec![pos(&[note(72).ornament(Turn)]), pos(&[note(84)])], -3);
        for p in [72, 74, 72, 70] {
            h.note_on(p);
            h.flush();
        }
        assert_eq!(h.session.correct_count, 1);

        h.note_on(72);
        h.flush();
        assert_eq!(h.session.incorrect_count, 1);
    }
}

// Inverted turn on C5 in Eb major: C5 (72) → Bb4 (70) → C5 → D5 (74).
mod inverted_turn {
    use super::*;

    #[test]
    fn requires_4_note_sequence_c5_bb4_c5_d5() {
        let mut h = setup(vec![pos(&[note(72).ornament(InvertedTurn)]), pos(&[note(55)])], -3);
        for p in [72, 70, 72, 74] {
            h.note_on(p);
            h.flush();
        }
        assert_eq!(h.session.correct_count, 1);
        assert_eq!(h.session.incorrect_count, 0);
    }

    #[test]
    fn inverted_turn_with_1_tolerance_and_fast_play() {
        let mut h = setup(vec![pos(&[note(72).ornament(InvertedTurn), note(58)]), pos(&[note(55)])], -3);
        h.note_on(72);
        h.note_on(58);
        h.flush();

        h.note_on(71); // B4 for Bb4
        h.note_on(72);
        h.flush();

        h.note_on(73); // Db5 for D5
        h.flush();

        assert_eq!(h.session.correct_count, 1);
        assert_eq!(h.session.incorrect_count, 0);
    }
}

// Trill on Eb5 in Eb major: Eb5 (75) → F5 (77) → Eb5 at least.
mod trill {
    use super::*;

    #[test]
    fn requires_minimum_3_note_sequence_eb5_f5_eb5() {
        let mut h = setup(vec![pos(&[note(75).ornament(Trill)]), pos(&[note(84)])], -3);
        for p in [75, 77, 75] {
            h.note_on(p);
            h.flush();
        }
        assert_eq!(h.session.correct_count, 1);
        assert_eq!(h.session.current_position, 1);
    }

    #[test]
    fn tolerates_extra_alternation_after_trill_completion() {
        let mut h = setup(vec![pos(&[note(75).ornament(Trill)]), pos(&[note(84)])], -3);
        for p in [75, 77, 75] {
            h.note_on(p);
            h.flush();
        }
        assert_eq!(h.session.correct_count, 1);

        h.note_on(77);
        h.flush();
        assert_eq!(h.session.incorrect_count, 0);

        h.note_on(75);
        h.flush();
        assert_eq!(h.session.incorrect_count, 0);

        h.note_on(84);
        h.flush();
        assert_eq!(h.session.correct_count, 2);
    }

    #[test]
    fn trill_with_fast_alternation_all_3_steps_in_2_windows() {
        let mut h = setup(vec![pos(&[note(75).ornament(Trill)]), pos(&[note(84)])], -3);
        h.note_on(75);
        h.flush();

        h.note_on(77);
        h.note_on(75);
        h.flush();
        assert_eq!(h.session.correct_count, 1);
        assert_eq!(h.session.incorrect_count, 0);
    }

    #[test]
    fn trill_starting_in_same_window_as_chord_eb5_f5_with_bass() {
        let mut h = setup(vec![pos(&[note(75).ornament(Trill), note(39)]), pos(&[note(84)])], -3);
        h.note_on(75);
        h.note_on(39);
        h.note_on(77); // step 1
        h.flush();
        assert_eq!(h.session.incorrect_count, 0);
        assert!(h.session.ornament_state.is_some());

        h.note_on(75);
        h.flush();
        assert_eq!(h.session.correct_count, 1);
    }

    #[test]
    fn trill_with_chord_left_hand_plays_on_step_0() {
        let mut h = setup(vec![pos(&[note(75).ornament(Trill), note(39)]), pos(&[note(84)])], -3);
        h.note_on(75);
        h.note_on(39);
        h.flush();

        h.note_on(77);
        h.flush();

        h.note_on(75);
        h.flush();
        assert_eq!(h.session.correct_count, 1);
    }
}

// ===================== Existing scenario tests =====================

mod matched_notes_cleared_on_incorrect {
    use super::*;

    #[test]
    fn incorrect_result_clears_matchednotes_so_partial_matches_do_not_carry_over() {
        let mut h = setup(vec![pos(&[note(84), note(48)]), pos(&[note(55)])], 0);
        h.note_on(48);
        h.note_on(84);
        h.note_on(86);
        h.flush();
        assert_eq!(h.session.incorrect_count, 1);
        h.note_off(86);
        h.note_off(48);
        h.note_off(84);
        h.note_on(84);
        h.flush();
        assert_eq!(h.session.correct_count, 0);
        assert_eq!(h.session.current_position, 0);
    }
}

mod instant_green_feedback {
    use super::*;

    #[test]
    fn colors_note_green_on_note_on_before_chord_window_closes() {
        let mut h = setup(vec![pos(&[note(79), note(39)])], 0);
        h.note_on(79);
        assert!(h.score().was_note_colored(79, GREEN));
    }

    #[test]
    fn does_not_color_wrong_notes_green() {
        let mut h = setup(vec![pos(&[note(79)])], 0);
        h.note_on(50);
        assert!(!h.score().was_note_colored(50, GREEN));
    }
}

mod completion {
    use super::*;

    #[test]
    fn marks_complete_when_cursor_reaches_end() {
        let mut h = setup(vec![pos(&[note(70)])], 0);
        h.note_on(70);
        h.flush();
        assert_eq!(h.last_status(), PracticeStatus::Complete);
    }
}

mod rests {
    use super::*;

    /// The TS test asserts nothing; `ts_bugs::rest_only_last_position_completes_the_session`
    /// covers what it meant to.
    #[test]
    fn auto_advances_through_rest_only_positions() {
        let _h = setup(vec![pos(&[note(70)]), pos(&[rest()]), pos(&[note(72)])], 0);
    }
}

// ===================== Full replay scenarios =====================

mod ornament_notes_arriving_with_chord_step_0 {
    use super::*;

    #[test]
    fn turn_notes_starting_in_same_window_as_chord_are_consumed_not_flagged_wrong() {
        let mut h = setup(vec![pos(&[note(72).ornament(Turn), note(58), note(64), note(67)]), pos(&[note(84)])], -3);
        // chord + C5 + Db5 (turn step 1, ±1 of D5) in one window
        for p in [72, 64, 58, 67, 73] {
            h.note_on(p);
        }
        h.flush();

        assert_eq!(h.session.incorrect_count, 0);
        assert!(h.session.ornament_state.is_some());
        assert!(h.step() >= 2);
    }
}

mod ornament_chord_realistic_variations {
    use super::*;

    #[test]
    fn mordent_grace_note_style_in_2_windows_step_0_then_steps_1_2_together() {
        let mut h = setup(vec![pos(&[note(77).ornament(InvertedMordent), note(39)]), pos(&[note(55)])], -3);
        h.note_on(77);
        h.note_on(39);
        h.flush();

        h.note_on(79);
        h.note_on(77);
        h.flush();
        assert_eq!(h.session.correct_count, 1);
        assert_eq!(h.session.incorrect_count, 0);
    }

    #[test]
    fn turn_fast_play_in_2_windows_step_0_1_then_steps_2_3() {
        let mut h = setup(vec![pos(&[note(72).ornament(Turn), note(58)]), pos(&[note(55)])], -3);
        h.note_on(72);
        h.note_on(58);
        h.note_on(73); // Db5 for D5
        h.flush();

        h.note_on(72);
        h.note_on(71); // B4 for Bb4
        h.flush();
        assert_eq!(h.session.correct_count, 1);
        assert_eq!(h.session.incorrect_count, 0);
    }

    #[test]
    fn partial_chord_at_step_0_does_not_advance_must_replay_all_notes() {
        let mut h =
            setup(vec![pos(&[note(77).ornament(InvertedMordent), note(58), note(64), note(67)]), pos(&[note(55)])], -3);
        // missing Bb3 (58)
        for p in [77, 64, 67] {
            h.note_on(p);
        }
        h.flush();
        assert_eq!(h.session.correct_count, 0);

        // late Bb3 alone: still partial
        h.note_on(58);
        h.flush();
        assert_eq!(h.session.correct_count, 0);

        for p in [77, 58, 64, 67] {
            h.note_on(p);
        }
        h.flush();
        h.note_on(79);
        h.flush();
        h.note_on(77);
        h.flush();
        assert_eq!(h.session.correct_count, 1);
    }

    #[test]
    fn ornament_played_without_chord_right_hand_only_no_left_hand_notes() {
        let mut h = setup(vec![pos(&[note(77).ornament(InvertedMordent)]), pos(&[note(55)])], -3);
        for p in [77, 79, 77] {
            h.note_on(p);
            h.flush();
        }
        assert_eq!(h.session.correct_count, 1);
        assert_eq!(h.session.incorrect_count, 0);
    }

    #[test]
    fn chord_notes_still_held_during_entire_ornament_execution() {
        let mut h = setup(vec![pos(&[note(72).ornament(Turn), note(58), note(64)]), pos(&[note(55)])], -3);
        h.note_on(72);
        h.note_on(58);
        h.note_on(64);
        h.flush();

        h.note_on(74);
        h.flush();
        assert_eq!(h.session.incorrect_count, 0, "chord notes should be tolerated");

        h.note_on(72);
        h.flush();
        h.note_on(70);
        h.flush();
        assert_eq!(h.session.correct_count, 1);
        assert_eq!(h.session.incorrect_count, 0);
    }

    #[test]
    fn trill_long_alternation_6_notes_all_accepted() {
        let mut h = setup(vec![pos(&[note(75).ornament(Trill), note(39)]), pos(&[note(84)])], -3);
        h.note_on(75);
        h.note_on(39);
        h.flush();

        h.note_on(77);
        h.flush();
        h.note_on(75);
        h.flush();
        assert_eq!(h.session.correct_count, 1);

        for p in [77, 75, 77] {
            h.note_on(p);
            h.flush();
        }
        assert_eq!(h.session.incorrect_count, 0);

        h.note_on(84);
        h.flush();
        assert_eq!(h.session.correct_count, 2);
    }

    #[test]
    fn wrong_note_mid_ornament_error_counted_but_ornament_continues() {
        let mut h = setup(vec![pos(&[note(72).ornament(Turn), note(58)]), pos(&[note(55)])], -3);
        h.note_on(72);
        h.note_on(58);
        h.flush();

        h.note_on(60); // C4, wrong
        h.flush();
        assert_eq!(h.session.incorrect_count, 1);
        assert!(h.session.ornament_state.is_some(), "ornament should not be reset");
        assert_eq!(h.step(), 1, "still on step 1");

        h.note_off(60);
        h.note_on(74);
        h.flush();
        assert_eq!(h.step(), 2);

        h.note_on(72);
        h.flush();
        h.note_on(70);
        h.flush();
        assert_eq!(h.session.correct_count, 1);
    }

    #[test]
    fn trill_played_as_mordent_only_3_notes_still_completes() {
        let mut h = setup(vec![pos(&[note(75).ornament(Trill)]), pos(&[note(55)])], -3);
        for p in [75, 77, 75] {
            h.note_on(p);
            h.flush();
        }
        assert_eq!(h.session.correct_count, 1);
    }

    #[test]
    fn mordent_played_as_trill_extra_notes_after_mordent_are_errors() {
        let mut h = setup(vec![pos(&[note(77).ornament(InvertedMordent)]), pos(&[note(84)])], -3);
        for p in [77, 79, 77] {
            h.note_on(p);
            h.flush();
        }
        assert_eq!(h.session.correct_count, 1);

        h.note_on(79);
        h.flush();
        assert_eq!(h.session.incorrect_count, 1, "extra notes after mordent should be wrong");
    }
}

mod mordent_with_duplicate_pitch_in_one_window {
    use super::*;

    #[test]
    fn f5_chord_g5_f5_all_in_one_window_both_f5_presses_consumed() {
        // MIDI buffer [77, 56, 62, 79, 77]: the second F5 must survive deduplication
        let mut h = setup(vec![pos(&[note(77).ornament(InvertedMordent), note(56), note(62)]), pos(&[note(76)])], -3);
        for p in [77, 56, 62, 79, 77] {
            h.note_on(p);
        }
        h.flush();

        assert_eq!(h.session.correct_count, 1, "mordent should complete in one window");
        assert_eq!(h.session.incorrect_count, 0);
        assert_eq!(h.session.current_position, 1);
    }
}

mod base_pitch_requires_exact_match_on_ornament_return {
    use super::*;

    #[test]
    fn mordent_return_e5_76_is_not_accepted_for_f5_77_on_step_2() {
        let mut h = setup(vec![pos(&[note(77).ornament(InvertedMordent), note(56), note(62)]), pos(&[note(76)])], -3);
        for p in [77, 56, 62, 79] {
            h.note_on(p);
        }
        h.flush();
        assert_eq!(h.step(), 2);

        h.note_on(76);
        h.flush();
        assert_eq!(h.session.correct_count, 0);
        assert_eq!(h.session.incorrect_count, 1);

        h.note_off(76);
        h.note_on(77);
        h.flush();
        assert_eq!(h.session.correct_count, 1);
    }
}

mod grace_notes_sequential_no_tolerance {
    use super::*;

    #[test]
    fn grace_notes_played_one_at_a_time_then_main_chord() {
        let mut h =
            setup(vec![pos(&[note(76).grace(), note(77).grace(), note(79), note(47).staff(1)]), pos(&[note(55)])], 0);

        h.note_on(76);
        h.flush();
        assert_eq!(h.session.correct_count, 0);

        h.note_on(77);
        h.flush();
        assert_eq!(h.session.correct_count, 0);

        h.note_on(79);
        h.note_on(47);
        h.flush();
        assert_eq!(h.session.correct_count, 1);
        assert_eq!(h.session.current_position, 1);
    }

    #[test]
    fn grace_notes_must_be_exact_no_1_tolerance() {
        let mut h = setup(vec![pos(&[note(76).grace(), note(79)]), pos(&[note(55)])], 0);
        h.note_on(75);
        h.flush();
        assert_eq!(h.session.incorrect_count, 1);
    }

    #[test]
    fn grace_pitches_tolerated_after_sequence_completes() {
        let mut h = setup(vec![pos(&[note(76).grace(), note(79)]), pos(&[note(55)])], 0);
        h.note_on(76);
        h.flush();

        // main note while still holding the grace note
        h.note_on(79);
        h.flush();
        assert_eq!(h.session.correct_count, 1);
        assert_eq!(h.session.incorrect_count, 0);
    }
}

mod grace_note_main_notes_in_one_fast_window {
    use super::*;

    #[test]
    fn grace_g5_main_bb5_f2_all_in_one_window() {
        let mut h = setup(vec![pos(&[note(79).grace(), note(82), note(41).staff(1)]), pos(&[note(55)])], 0);
        h.note_on(79);
        h.note_on(82);
        h.note_on(41);
        h.flush();
        h.flush();

        assert_eq!(h.session.correct_count, 1);
        assert_eq!(h.session.incorrect_count, 0);
        assert_eq!(h.session.current_position, 1);
    }
}

mod chord_can_arrive_at_any_ornament_step {
    use super::*;

    #[test]
    fn turn_chord_played_after_ornament_starts_step_2() {
        // turn on Eb5: Eb5 → F5 → Eb5 → D5
        let mut h = setup(
            vec![
                pos(&[note(75).ornament(Turn), note(58).staff(1), note(63).staff(1), note(67).staff(1)]),
                pos(&[note(72)]),
            ],
            -3,
        );
        h.note_on(75);
        h.flush();
        assert!(h.session.ornament_state.is_some());

        h.note_on(77);
        h.flush();

        // step 2 with the chord
        for p in [75, 58, 63, 67] {
            h.note_on(p);
        }
        h.flush();

        h.note_on(74);
        h.flush();

        assert_eq!(h.session.correct_count, 1);
        assert_eq!(h.session.incorrect_count, 0);
    }

    #[test]
    fn mordent_chord_played_with_step_1_middle_of_ornament() {
        let mut h = setup(vec![pos(&[note(77).ornament(InvertedMordent), note(39).staff(1)]), pos(&[note(72)])], -3);
        h.note_on(77);
        h.flush();

        h.note_on(79);
        h.note_on(39);
        h.flush();

        h.note_on(77);
        h.flush();

        assert_eq!(h.session.correct_count, 1);
        assert_eq!(h.session.incorrect_count, 0);
    }

    #[test]
    fn trill_chord_played_after_ornament_sequence_completes() {
        let mut h = setup(vec![pos(&[note(75).ornament(Trill), note(39).staff(1)]), pos(&[note(72)])], -3);
        for p in [75, 77, 75] {
            h.note_on(p);
            h.flush();
        }
        // sequence done, chord missing: no advance yet
        assert_eq!(h.session.correct_count, 0);

        h.note_on(39);
        h.flush();

        assert_eq!(h.session.correct_count, 1);
        assert_eq!(h.session.incorrect_count, 0);
    }
}

mod left_hand_chord_during_trill_final_step {
    use super::*;

    #[test]
    fn chord_notes_arriving_with_trill_final_note_are_forwarded_to_next_position() {
        let mut h = setup(
            vec![
                pos(&[note(77).ornament(Trill), note(58).staff(1)]),
                pos(&[note(53).staff(1), note(62).staff(1)]),
                pos(&[note(72)]),
            ],
            -3,
        );
        h.note_on(77);
        h.note_on(58);
        h.flush();

        h.note_on(79);
        h.flush();

        // trill's last F5 with the next position's F3 + D4
        h.note_on(77);
        h.note_on(53);
        h.note_on(62);
        h.flush();
        h.flush();

        assert_eq!(h.session.correct_count, 2);
        assert_eq!(h.session.incorrect_count, 0);
        assert_eq!(h.session.current_position, 2);
    }
}

mod timing_enforcement {
    use super::*;

    fn timing(bpm: f64, auto_advance: bool) -> TimingOptions {
        TimingOptions { bpm, beats_per_measure: 4, tolerance_ms: 200.0, auto_advance, ..TimingOptions::default() }
    }

    #[test]
    fn reports_perfect_timing_when_played_on_the_beat() {
        let mut h = setup(vec![pos(&[note(72)]), pos(&[note(74)])], 0);
        h.session.enable_timing(timing(120.0, false));

        h.advance_to(0.0);
        h.session.mark_practice_start(h.clock.now());

        h.note_on(72);
        h.flush();
        let (rating, offset) = *h.timing_feedback().last().expect("feedback");
        assert_eq!(rating, TimingRating::Perfect);
        assert!(offset.abs() <= 50.0);
    }

    #[test]
    fn reports_late_timing_when_played_after_the_beat() {
        let mut h = setup(vec![pos(&[note(72)]), pos(&[note(74)])], 0);
        h.session.enable_timing(timing(120.0, false));

        h.advance_to(0.0);
        h.session.mark_practice_start(h.clock.now());

        h.advance_to(300.0);
        h.note_on(72);
        h.flush();
        let (rating, offset) = *h.timing_feedback().last().expect("feedback");
        assert_eq!(rating, TimingRating::Late);
        assert!(offset > 200.0);
    }

    /// In TS this passes only by accident: it runs with auto-advance, `flush` runs the beats to
    /// the end of the score, and each beat compares the stale first-note timestamp (0) with a later
    /// beat (`early`); the note at 200 ms comes after completion and is ignored. Without
    /// auto-advance it checks what it says: position 1 played at 200 ms, its beat at 500 ms.
    #[test]
    fn reports_early_timing_when_played_before_the_beat() {
        let mut h = setup(vec![pos(&[note(72)]), pos(&[note(74)]), pos(&[note(76)])], 0);
        h.session.enable_timing(TimingOptions { bpm: 120.0, ..TimingOptions::default() });

        h.advance_to(0.0);
        h.session.mark_practice_start(h.clock.now());

        h.note_on(72);
        h.flush();

        h.advance_to(200.0);
        h.note_on(74);
        h.flush();
        assert_eq!(h.timing_feedback().last().expect("feedback").0, TimingRating::Early);
    }

    #[test]
    fn no_timing_feedback_when_timing_is_disabled() {
        let mut h = setup(vec![pos(&[note(72)]), pos(&[note(74)])], 0);
        h.note_on(72);
        h.flush();
        assert!(h.timing_feedback().is_empty());
    }
}

mod exact_turn_replay_from_user_log_bar_3_c5_turn {
    use super::*;

    #[test]
    fn chord_turn_notes_arriving_fast_72_64_58_67_73_then_72_71_then_70() {
        // Eb major turn: C → D → C → Bb = [72, 74, 72, 70]
        let mut h =
            setup(vec![pos(&[note(72).ornament(Turn), note(58), note(64), note(67)]), pos(&[note(84), note(48)])], -3);
        for p in [72, 64, 58, 67, 73] {
            h.note_on(p);
        }
        h.flush();
        assert_eq!(h.session.incorrect_count, 0, "Db5 should not be wrong");

        h.note_on(72);
        h.note_on(71);
        h.flush();
        assert_eq!(h.session.incorrect_count, 0, "C5+B4 should complete turn");
        assert_eq!(h.session.correct_count, 1);
        assert_eq!(h.session.current_position, 1);

        h.note_on(84);
        h.note_on(48);
        h.flush();
        assert_eq!(h.session.correct_count, 2);
    }
}

mod chopin_nocturne_turn_replay {
    use super::*;

    #[test]
    fn turn_on_c5_with_db_and_b_as_neighbor_tolerance() {
        let mut h = setup(
            vec![
                pos(&[note(72).ornament(Turn), note(58), note(64), note(67)]),
                pos(&[note(84), note(48)]),
                pos(&[note(55), note(64)]),
            ],
            -3,
        );
        for p in [72, 67, 64, 58] {
            h.note_on(p);
        }
        h.flush();
        assert_eq!(h.session.correct_count, 0);

        h.note_on(73);
        h.flush();
        assert_eq!(h.session.incorrect_count, 0);

        h.note_on(72);
        h.flush();

        h.note_on(71);
        h.flush();

        assert_eq!(h.session.correct_count, 1);
        assert_eq!(h.session.current_position, 1);
        assert_eq!(h.session.incorrect_count, 0);

        h.note_on(84);
        h.note_on(48);
        h.flush();
        assert_eq!(h.session.correct_count, 2);
    }
}

mod chopin_mordent_replay {
    use super::*;

    #[test]
    fn inverted_mordent_on_f5_f5_g5_f5() {
        let mut h = setup(vec![pos(&[note(77).ornament(InvertedMordent), note(39)]), pos(&[note(55)])], -3);
        h.note_on(77);
        h.note_on(39);
        h.flush();
        h.note_on(79);
        h.flush();
        h.note_on(77);
        h.flush();

        assert_eq!(h.session.correct_count, 1);
        assert_eq!(h.session.incorrect_count, 0);
        assert_eq!(h.session.current_position, 1);
    }
}

// =====================================================================
// Auto-advance (sight-reading mode: the cursor moves with the beats)
// =====================================================================

mod auto_advance_sight_reading_timing {
    use super::*;
    use piano_practice::mock_score_adapter::MockPosition;

    fn setup_sr(positions: Vec<MockPosition>, bpm: f64) -> Harness {
        let mut h = setup_unstarted(positions, 0, 50.0);
        h.session.enable_timing(TimingOptions { bpm, auto_advance: true, ..TimingOptions::default() });
        h.session.start();
        h.session.mark_practice_start(h.clock.now());
        h
    }

    fn three() -> Vec<MockPosition> {
        vec![pos(&[note(60)]), pos(&[note(62)]), pos(&[note(64)])]
    }

    fn two() -> Vec<MockPosition> {
        vec![pos(&[note(60)]), pos(&[note(62)])]
    }

    /// TS `flush` here: `clock.tick(60)`.
    fn flush(h: &mut Harness) {
        h.tick(60.0);
    }

    #[test]
    #[ignore = "slice 3: sight-reading timing is not ported"]
    fn auto_advances_cursor_when_note_not_played_in_time() {
        let mut h = setup_sr(three(), 60.0);
        assert_eq!(h.session.current_position, 0);
        assert_eq!(h.expected(), [60]);

        h.tick(1001.0);

        assert_eq!(h.session.current_position, 1);
        assert_eq!(h.session.incorrect_count, 1);
        assert_eq!(h.expected(), [62]);
    }

    #[test]
    #[ignore = "slice 3: sight-reading timing is not ported"]
    fn auto_advances_multiple_positions_when_time_passes() {
        let mut h = setup_sr(three(), 60.0);
        h.tick(2001.0);
        assert_eq!(h.session.current_position, 2);
        assert_eq!(h.session.incorrect_count, 2);
    }

    #[test]
    #[ignore = "slice 3: sight-reading timing is not ported"]
    fn correct_note_does_not_advance_cursor_waits_for_beat() {
        let mut h = setup_sr(three(), 60.0);
        h.note_on(60);
        flush(&mut h);

        assert_eq!(h.session.current_position, 0);
        assert_eq!(h.session.correct_count, 0);

        h.tick(1001.0);
        assert_eq!(h.session.current_position, 1);
        assert_eq!(h.session.correct_count, 1);
        assert_eq!(h.session.incorrect_count, 0);
    }

    #[test]
    #[ignore = "slice 3: sight-reading timing is not ported"]
    fn correct_note_beat_correct_no_note_beat_miss() {
        let mut h = setup_sr(three(), 60.0);
        h.note_on(60);
        flush(&mut h);

        h.tick(1001.0);
        assert_eq!(h.session.correct_count, 1);
        assert_eq!(h.session.incorrect_count, 0);

        h.tick(1000.0);
        assert_eq!(h.session.correct_count, 1);
        assert_eq!(h.session.incorrect_count, 1);
        assert_eq!(h.session.current_position, 2);
    }

    #[test]
    #[ignore = "slice 3: sight-reading timing is not ported"]
    fn wrong_note_is_ignored_in_sight_reading_only_miss_counted_at_beat() {
        let mut h = setup_sr(two(), 60.0);
        h.note_on(65);
        flush(&mut h);
        assert_eq!(h.session.incorrect_count, 0);

        h.tick(1001.0);
        assert_eq!(h.session.current_position, 1);
        assert_eq!(h.session.incorrect_count, 1);
    }

    /// As in TS this never checks that position 1 gets its note (APP-PLAN.md, bug 1).
    #[test]
    #[ignore = "slice 3: sight-reading timing is not ported"]
    fn playing_next_beat_note_early_does_not_count_as_wrong() {
        let mut h = setup_sr(three(), 60.0);
        h.note_on(60);
        flush(&mut h);

        // position 1's note 100 ms before its beat
        h.tick(850.0);
        h.note_on(62);
        flush(&mut h);

        h.tick(150.0);
        assert_eq!(h.session.correct_count, 1);
        assert_eq!(h.session.incorrect_count, 0);
        assert_eq!(h.session.current_position, 1);
    }

    #[test]
    #[ignore = "slice 3: sight-reading timing is not ported"]
    fn auto_advance_uses_note_duration_half_note_2_beats() {
        let mut h = setup_sr(vec![pos(&[note(60).beats(2.0)]), pos(&[note(62)])], 60.0);
        h.tick(1001.0);
        assert_eq!(h.session.current_position, 0);

        h.tick(1000.0);
        assert_eq!(h.session.current_position, 1);
        assert_eq!(h.session.incorrect_count, 1);
    }

    #[test]
    #[ignore = "slice 3: sight-reading timing is not ported"]
    fn auto_advance_uses_note_duration_eighth_note_0_5_beats() {
        let mut h = setup_sr(vec![pos(&[note(60).beats(0.5)]), pos(&[note(62)])], 60.0);
        h.tick(501.0);
        assert_eq!(h.session.current_position, 1);
        assert_eq!(h.session.incorrect_count, 1);
    }

    #[test]
    #[ignore = "slice 3: sight-reading timing is not ported"]
    fn faster_bpm_shortens_auto_advance_time() {
        let mut h = setup_sr(two(), 120.0);
        h.tick(300.0);
        assert_eq!(h.session.current_position, 0);

        h.tick(201.0);
        assert_eq!(h.session.current_position, 1);
        assert_eq!(h.session.incorrect_count, 1);
    }

    #[test]
    #[ignore = "slice 3: sight-reading timing is not ported"]
    fn sends_miss_timing_feedback_on_auto_advance() {
        let mut h = setup_sr(two(), 60.0);
        h.tick(1001.0);
        let feedback = h.timing_feedback();
        assert!(!feedback.is_empty());
        assert!(feedback.iter().any(|(r, _)| *r == TimingRating::Miss));
    }

    #[test]
    #[ignore = "slice 3: sight-reading timing is not ported"]
    fn stop_cancels_auto_advance_timer() {
        let mut h = setup_sr(two(), 60.0);
        h.session.stop();
        h.tick(2000.0);
        assert_eq!(h.session.current_position, 0);
        assert_eq!(h.session.incorrect_count, 0);
    }

    #[test]
    #[ignore = "slice 3: sight-reading timing is not ported"]
    fn completes_practice_when_auto_advance_reaches_end() {
        let mut h = setup_sr(two(), 60.0);
        h.tick(1001.0);
        h.tick(1001.0);
        assert_eq!(h.session.status, PracticeStatus::Complete);
        assert_eq!(h.session.incorrect_count, 2);
    }

    #[test]
    #[ignore = "slice 3: sight-reading timing is not ported"]
    fn partial_chord_match_still_counts_as_miss_on_auto_advance() {
        let mut h = setup_sr(vec![pos(&[note(60), note(64)]), pos(&[note(62)])], 60.0);
        h.note_on(60);
        flush(&mut h);
        assert_eq!(h.session.current_position, 0);

        h.tick(1001.0);
        assert_eq!(h.session.current_position, 1);
        assert_eq!(h.session.incorrect_count, 1);
    }
}

// =====================================================================
// Timing window (notes only accepted within ±windowMs of the beat)
// =====================================================================

mod timing_window {
    use super::*;
    use piano_practice::mock_score_adapter::MockPosition;

    // 60 BPM = 1000 ms per beat
    fn setup_window(positions: Vec<MockPosition>, window_ms: f64, start: bool) -> Harness {
        let mut h = setup_unstarted(positions, 0, 50.0);
        h.session.enable_timing(TimingOptions {
            bpm: 60.0,
            auto_advance: true,
            timing_window_ms: window_ms,
            ..TimingOptions::default()
        });
        h.session.start();
        if start {
            h.session.mark_practice_start(h.clock.now());
        }
        h
    }

    fn flush(h: &mut Harness) {
        h.tick(60.0);
    }

    #[test]
    #[ignore = "slice 3: sight-reading timing is not ported"]
    fn note_within_window_is_accepted() {
        let mut h = setup_window(vec![pos(&[note(60)]), pos(&[note(62)])], 100.0, true);
        h.note_on(60);
        flush(&mut h);
        assert!(h.session.matched_notes.contains(&60));
    }

    #[test]
    #[ignore = "slice 3: sight-reading timing is not ported"]
    fn note_50ms_before_beat_is_accepted() {
        let mut h = setup_window(vec![pos(&[note(60)]), pos(&[note(62)])], 100.0, true);
        // as in TS, played at the beat (offset 0), not 50 ms before it
        h.note_on(60);
        flush(&mut h);
        assert!(h.session.matched_notes.contains(&60));
    }

    #[test]
    #[ignore = "slice 3: sight-reading timing is not ported"]
    fn note_played_too_early_before_window_is_rejected() {
        let mut h = setup_window(vec![pos(&[note(60)]), pos(&[note(62)]), pos(&[note(64)])], 100.0, true);
        h.note_on(60);
        flush(&mut h);

        h.tick(1001.0);
        assert_eq!(h.session.current_position, 1);

        // as in TS, played 61 ms after beat 1: this checks acceptance, not rejection
        h.note_on(62);
        flush(&mut h);
        assert!(h.session.matched_notes.contains(&62));
    }

    #[test]
    #[ignore = "slice 3: sight-reading timing is not ported"]
    fn note_played_200ms_before_next_beat_is_rejected_too_early() {
        let mut h = setup_window(vec![pos(&[note(60)]), pos(&[note(62)]), pos(&[note(64)])], 100.0, true);
        h.tick(1001.0);
        assert_eq!(h.session.current_position, 1);

        h.tick(999.0);
        assert_eq!(h.session.current_position, 2);

        // as in TS, played on beat 2 (offset 0)
        h.note_on(64);
        flush(&mut h);
        assert!(h.session.matched_notes.contains(&64));
    }

    /// As in TS the note is played on the beat, which a ±100 ms window accepts too.
    #[test]
    #[ignore = "slice 3: sight-reading timing is not ported"]
    fn wider_window_accepts_more_notes() {
        let mut h = setup_window(vec![pos(&[note(60)]), pos(&[note(62)])], 500.0, true);
        h.note_on(60);
        flush(&mut h);
        assert!(h.session.matched_notes.contains(&60));
    }

    /// As in TS nothing is played during the countdown.
    #[test]
    #[ignore = "slice 3: sight-reading timing is not ported"]
    fn note_during_countdown_is_rejected_before_beat_0_window() {
        let mut h = setup_window(vec![pos(&[note(60)]), pos(&[note(62)])], 100.0, false);

        // countdown: 4 beats at 60 BPM
        h.tick(4000.0);
        h.session.mark_practice_start(h.clock.now());

        h.note_on(60);
        flush(&mut h);
        assert!(h.session.matched_notes.contains(&60));
    }
}
