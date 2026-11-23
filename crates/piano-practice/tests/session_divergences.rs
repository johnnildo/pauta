//! Session behaviour João asked for after his first session at the piano (22-Nov-2026), which
//! diverges from TS: navigation and Start from the cursor while stopped, printed measure numbers
//! in the log, and a trill tolerated while its note sounds.

mod common;

use common::*;
use piano_practice::practice_session::PracticeStatus;

// Eb major. RH F5 (77) dotted quarter with a trill over three LH eighths, as in the nocturne's
// measure 7: Bb2 (46), F3 + D4 (53, 62), Bb3 + D4 + Ab4 (58, 62, 68); then G5 (79).
fn trill_over_three_chords() -> Harness {
    setup(
        vec![
            pos_at(0.0, &[note(77).ornament(Trill).beats(1.5), note(46).beats(0.5)]),
            pos_at(0.5, &[note(53).beats(0.5), note(62).beats(0.5)]),
            pos_at(1.0, &[note(58).beats(0.5), note(62).beats(0.5), note(68).beats(0.5)]),
            pos_at(1.5, &[note(79)]),
        ],
        -3,
    )
}

impl Harness {
    fn play(&mut self, pitches: &[i32]) {
        for &p in pitches {
            self.note_on(p);
        }
        self.flush();
        for &p in pitches {
            self.note_off(p);
        }
    }

    fn play_each(&mut self, pitches: &[i32]) {
        for &p in pitches {
            self.play(&[p]);
        }
    }

    fn counts(&self) -> (u32, u32, usize) {
        (self.session.correct_count, self.session.incorrect_count, self.session.current_position)
    }
}

mod sustained_trill {
    use super::*;

    #[test]
    fn trilling_on_under_the_next_chords_is_tolerated() {
        let mut h = trill_over_three_chords();
        h.play(&[46, 77]);
        h.play_each(&[79, 77]);
        assert_eq!(h.counts(), (1, 0, 1), "the trill is complete");

        // still trilling while the left hand plays its chords, in their windows and between them
        h.play_each(&[79, 77, 79, 78]);
        assert_eq!(h.counts(), (1, 0, 1), "never wrong, never completing");
        h.play(&[53, 79, 62]);
        assert_eq!(h.counts(), (2, 0, 2), "a trill note in the chord's window does not block it");
        h.play_each(&[77, 79, 77]);
        h.play(&[58, 62, 77, 68]);
        assert_eq!(h.counts(), (3, 0, 3));
    }

    #[test]
    fn the_tolerance_ends_where_the_trilled_note_ends() {
        let mut h = trill_over_three_chords();
        h.play(&[46, 77]);
        h.play_each(&[79, 77]);
        h.play(&[53, 62]);
        h.play(&[58, 62, 68]);
        assert_eq!(h.counts(), (3, 0, 3));
        // G5 at beat 1.5 is where the dotted quarter ends: F5 is a wrong note again
        h.play(&[77]);
        assert_eq!(h.counts(), (3, 1, 3));
        h.play(&[79]);
        assert_eq!(h.session.status, PracticeStatus::Complete);
    }

    #[test]
    fn grace_notes_after_the_trill_still_work() {
        let mut h = setup(
            vec![
                pos_at(0.0, &[note(77).ornament(Trill).beats(1.5), note(46).beats(0.5)]),
                pos_at(0.5, &[note(53).beats(0.5), note(62).beats(0.5)]),
                pos_at(1.5, &[note(76).grace(), note(77).grace(), note(79), note(46)]),
                pos_at(2.0, &[note(75)]),
            ],
            -3,
        );
        h.play(&[46, 77]);
        h.play_each(&[79, 77]);
        h.play(&[53, 62, 79]);
        assert_eq!(h.counts(), (2, 0, 2));
        assert_eq!(h.expected(), [76], "the first grace note");
        // a last trill note before the grace notes, then the grace notes and the main notes
        h.play_each(&[79, 76, 77]);
        h.play(&[79, 46]);
        assert_eq!(h.counts(), (3, 0, 3));
    }

    #[test]
    fn without_score_times_the_trill_stays_tolerated_as_in_ts() {
        // the TS mock's positions have no time: all at 0, inside the trilled note
        let mut h = setup(vec![pos(&[note(75).ornament(Trill)]), pos(&[note(80)]), pos(&[note(84)])], -3);
        h.play_each(&[75, 77, 75]);
        h.play(&[80]);
        h.play_each(&[77, 75]);
        assert_eq!(h.counts(), (2, 0, 2));
    }
}

mod navigation_while_stopped {
    use super::*;

    fn five() -> Vec<piano_practice::mock_score_adapter::MockPosition> {
        [60, 62, 64, 65, 67].iter().map(|&p| pos(&[note(p)])).collect()
    }

    #[test]
    fn jumping_while_stopped_moves_the_cursor_without_judging() {
        let mut h = setup_unstarted(five(), 0, DEBOUNCE);
        h.session.jump_to(2);
        assert_eq!((h.session.current_position, h.score().cursor_pos), (2, 2));
        assert_eq!(h.session.status, PracticeStatus::Idle);
        h.note_on(64);
        h.flush();
        assert_eq!(h.counts(), (0, 0, 2), "nothing is judged while stopped");
    }

    #[test]
    fn start_at_cursor_starts_there_with_counts_reset() {
        let mut h = setup(five(), 0);
        h.play(&[61]);
        h.play(&[60]);
        assert_eq!(h.counts(), (1, 1, 1));
        h.session.stop();
        assert_eq!(h.session.current_position, 1, "stop leaves the cursor");
        h.session.jump_to(3);
        h.session.start_at_cursor();
        assert_eq!(h.session.status, PracticeStatus::Waiting);
        assert_eq!(h.counts(), (0, 0, 3));
        assert_eq!(h.score().cursor_pos, 3);
        assert_eq!(h.expected(), [65]);
        h.play(&[65]);
        assert_eq!(h.counts(), (1, 0, 4));
        // start (Restart) goes back to the beginning
        h.session.start();
        assert_eq!((h.counts(), h.score().cursor_pos), ((0, 0, 0), 0));
    }

    #[test]
    fn start_at_cursor_after_completion_starts_from_the_beginning() {
        let mut h = setup(five(), 0);
        h.session.jump_to(4);
        h.play(&[67]);
        assert_eq!(h.session.status, PracticeStatus::Complete);
        h.session.start_at_cursor();
        assert_eq!((h.session.status, h.counts()), (PracticeStatus::Waiting, (0, 0, 0)));
    }

    #[test]
    fn jumping_after_completion_makes_the_session_idle_at_the_cursor() {
        let mut h = setup(five(), 0);
        h.session.jump_to(4);
        h.play(&[67]);
        h.session.jump_to(2);
        assert_eq!((h.session.status, h.session.current_position), (PracticeStatus::Idle, 2));
        h.session.start_at_cursor();
        assert_eq!((h.session.status, h.session.current_position), (PracticeStatus::Waiting, 2));
    }
}

#[test]
fn the_log_names_the_printed_measure_number() {
    // a pickup (measure 0) at position 0, measure 1 at 1-2, measure 2 at 3-4
    let positions = [67, 60, 62, 64, 65].iter().map(|&p| pos(&[note(p)])).collect();
    let mut h = setup_unstarted(positions, 0, DEBOUNCE);
    h.session.set_measures(vec![0, 1, 3], vec![0, 1, 2]);
    h.session.start();
    h.session.take_log();
    h.play(&[67]);
    h.session.jump_to(3);
    let log = h.session.take_log();
    assert!(log.iter().any(|l| l.starts_with("[P1 M0] ")), "{log:?}");
    assert!(log.iter().any(|l| l.starts_with("[P4 M2] ")), "{log:?}");
}

/// Notes reach the session late when the UI thread is busy (colouring redraws the page): the
/// chord window runs on the notes' own times.
mod judging_from_event_times {
    use super::*;
    use piano_practice::clock::{Clock, millis};

    #[test]
    fn a_complete_chord_is_judged_the_gap_after_its_completing_note() {
        let mut h = setup(vec![pos(&[note(60), note(64)]), pos(&[note(67)])], 0);
        let t0 = h.clock.now();
        h.session.note_on(60, t0);
        // E4 is played 25 ms after C4 and handled 30 ms after that
        h.tick(55.0);
        h.session.note_on(64, t0 + millis(25.0));
        // judged 40 ms (the hand-on gap) after E4 was played: 65 ms after t0, not 155
        h.tick(9.0);
        assert_eq!(h.session.current_position, 0, "64 ms");
        h.tick(2.0);
        assert_eq!(h.counts(), (1, 0, 1), "66 ms");
    }

    #[test]
    fn an_incomplete_window_closes_a_debounce_after_its_last_note_was_played() {
        let mut h = setup(vec![pos(&[note(60), note(64)]), pos(&[note(67)])], 0);
        let t0 = h.clock.now();
        h.tick(30.0);
        h.session.note_on(60, t0);
        h.tick(69.0);
        assert_eq!(h.session.note_on_buffer, [60], "99 ms: still open");
        h.tick(2.0);
        assert!(h.session.note_on_buffer.is_empty(), "101 ms: closed, 100 ms after C4 was played");
        assert_eq!(h.counts(), (0, 0, 0));
    }

    #[test]
    fn an_extra_key_within_the_gap_still_makes_the_chord_wrong() {
        let mut h = setup(vec![pos(&[note(60), note(64)]), pos(&[note(67)])], 0);
        let t0 = h.clock.now();
        h.session.note_on(60, t0);
        h.session.note_on(64, t0);
        h.tick(20.0);
        h.session.note_on(61, t0 + millis(20.0));
        h.flush();
        assert_eq!(h.counts(), (0, 1, 0));
    }
}
