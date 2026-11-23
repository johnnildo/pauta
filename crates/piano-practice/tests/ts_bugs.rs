//! Suspected bugs of the TS app (APP-PLAN.md, "Suspected bugs"). Each test asserts the correct
//! behaviour: ignored where the Rust port still reproduces the TS behaviour, active where the
//! port fixes it.

mod common;

use std::rc::Rc;

use common::*;
use piano_practice::clock::{Clock, MockClock, Timestamp, millis};
use piano_practice::metronome::{Metronome, MetronomeEvent};
use piano_practice::midi_input::{NoteEvent, NoteInput};
use piano_practice::practice_session::{PracticeStatus, TimingOptions, TimingRating};

// ----------------------------------------------------------------- fixed in the port

/// TS: the rest (or tied continuation) at the end is skipped by `updateExpectedNotes`, the cursor
/// ends up at the end with nothing expected, and the status stays `waiting` for ever.
#[test]
fn score_ending_in_a_rest_or_tie_completes() {
    for last in [rest(), tied_note(70)] {
        let mut h = setup(vec![pos(&[note(70)]), pos(&[last])], 0);
        h.note_on(70);
        h.flush();
        assert_eq!(h.session.correct_count, 1);
        assert_eq!(h.session.status, PracticeStatus::Complete);
        assert_eq!(h.last_status(), PracticeStatus::Complete);
    }
}

/// TS chains `setTimeout(tick, msPerBeat)` from each tick, so a timer that fires late delays every
/// later beat: with 5 ms of event-loop latency the 40th beat sounds 200 ms late.
#[test]
fn metronome_stays_on_the_grid_when_timers_fire_late() {
    let clock = Rc::new(MockClock::with_latency(millis(5.0)));
    let mut m = Metronome::new(120.0, 4, clock.clone());
    m.start_countdown();
    let mut beats = Vec::new();
    clock.advance(millis(25000.0), |id| {
        if m.on_timer(id) {
            for e in m.take_events() {
                if let MetronomeEvent::Beat { at, .. } = e {
                    beats.push((at, clock.now()));
                }
            }
        }
    });
    assert!(beats.len() >= 40);
    for (k, &(at, fired)) in beats.iter().enumerate() {
        // beat 1 comes after the 4-beat countdown
        assert_eq!(at, Timestamp::from_ms(2000.0 + k as f64 * 500.0));
        assert!(fired.ms_since(at) <= 5.0, "beat {} fired {} ms late", k + 1, fired.ms_since(at));
    }
}

/// TS hands every note-on to the session whatever its velocity; a key grazed inside a chord
/// (velocity 8-13 on João's piano) is a wrong note, and the whole chord has to be played again.
#[test]
fn grazed_key_inside_a_chord_is_not_a_wrong_note() {
    let mut h = setup(vec![pos(&[note(60), note(64), note(67)]), pos(&[note(72)])], 0);
    let mut input = NoteInput::default();
    for (pitch, velocity) in [(60, 70), (62, 11), (64, 66), (67, 72)] {
        if let Some(NoteEvent::On { pitch, velocity, at }) = input.message(&[0x90, pitch, velocity], h.clock.now()) {
            h.session.note_on_with_velocity(pitch, velocity, at);
        }
    }
    h.flush();
    assert_eq!((h.session.correct_count, h.session.incorrect_count), (1, 0));
    // the grazed key's release is ignored too
    h.session.note_off(62, h.clock.now());
}

/// A flat velocity floor drops notes João means (19-Apr log: C5 at 17 inside a five-note chord):
/// an expected note counts at any velocity, and completes its chord.
#[test]
fn a_soft_expected_chord_note_completes_the_chord() {
    let mut h = setup(vec![pos(&[note(53), note(60), note(65), note(69), note(72)]), pos(&[note(74)])], 0);
    for (pitch, velocity) in [(53, 48), (60, 15), (65, 40), (69, 8), (72, 17)] {
        let at = h.clock.now();
        h.session.note_on_with_velocity(pitch, velocity, at);
    }
    h.flush();
    assert_eq!((h.session.correct_count, h.session.incorrect_count, h.session.current_position), (1, 0, 1));
}

/// A soft wrong note alone makes no wrong attempt, and leaves no overlay.
#[test]
fn a_soft_wrong_note_makes_no_wrong_attempt() {
    let mut h = setup(vec![pos(&[note(66)]), pos(&[note(74)])], 0);
    let at = h.clock.now();
    h.session.note_on_with_velocity(67, 13, at);
    h.flush();
    assert_eq!((h.session.correct_count, h.session.incorrect_count, h.session.current_position), (0, 0, 0));
    assert!(h.session.wrong_notes.is_empty());
    // at the floor it is a wrong note again
    let at = h.clock.now();
    h.session.note_on_with_velocity(67, 20, at);
    h.flush();
    assert_eq!(h.session.incorrect_count, 1);
}

/// TS judges a chord window against the current position only. Two positions played less than
/// the debounce apart (fast passages; the debounce restarts on every note, so the window grows
/// while notes keep coming) land in one window and count as a wrong chord. The ornament code
/// forwards what follows the last step to the next position; plain positions do not.
#[test]
fn consecutive_positions_inside_one_chord_window() {
    let mut h = setup(vec![pos(&[note(60)]), pos(&[note(62)]), pos(&[note(64)])], 0);
    h.note_on(60);
    h.tick(80.0);
    h.note_on(62);
    h.flush();
    assert_eq!(h.session.incorrect_count, 0);
    assert_eq!(h.session.correct_count, 2);
    assert_eq!(h.session.current_position, 2);
}

/// `jumpTo` neither closes nor drops an open chord window, so notes played just before j/k are
/// judged against the position jumped to.
#[test]
fn open_chord_window_is_dropped_on_jump() {
    let mut h = setup(vec![pos(&[note(60)]), pos(&[note(62)])], 0);
    h.note_on(60);
    h.session.jump_to(1);
    h.flush();
    assert_eq!(h.session.incorrect_count, 0);
    assert_eq!(h.session.current_position, 1);
}

/// The other half of bug 11: TS restarts the debounce on every note, so a steady stream (here
/// a scale at 80 ms per note, under the 100 ms debounce) keeps one window open until it stops.
/// Each position is now judged as soon as a note comes after the ones completing it, so the
/// scale is credited as it is played, not all at once at the end.
#[test]
fn a_steady_stream_of_notes_does_not_keep_the_window_open() {
    let scale = [60, 62, 64, 65, 67, 69, 71, 72, 74, 76];
    let mut h = setup(scale.iter().map(|&p| pos(&[note(p)])).chain([pos(&[note(77)])]).collect(), 0);
    let mut position_at = Vec::new();
    for &p in &scale {
        h.note_on(p);
        h.tick(80.0);
        position_at.push(h.session.current_position);
    }
    assert_eq!(position_at, [0, 1, 2, 3, 4, 5, 6, 7, 8, 9], "credited while playing");
    h.flush();
    assert_eq!((h.session.correct_count, h.session.incorrect_count), (10, 0));
    assert_eq!(h.session.current_position, 10);
}

/// A note repeated faster than the debounce (two positions on the same pitch) is two strikes,
/// not one.
#[test]
fn a_fast_repeated_note_counts_for_both_positions() {
    let mut h = setup(vec![pos(&[note(67)]), pos(&[note(67)]), pos(&[note(72)])], 0);
    h.note_on(67);
    h.tick(40.0);
    h.note_off(67);
    h.tick(20.0);
    h.note_on(67);
    h.flush();
    assert_eq!((h.session.correct_count, h.session.incorrect_count), (2, 0));
    assert_eq!(h.session.current_position, 2);
}

/// Handing on keeps wrong notes wrong: a wrong note before the position is complete, or less
/// than 40 ms after its last note, still makes the window wrong there (TS
/// `incorrect result clears matchedNotes...` plays an extra key with the chord), and a key
/// bouncing within 40 ms is not a wrong note at the next position.
#[test]
fn handing_on_keeps_wrong_notes_and_drops_bounces() {
    let mut h = setup(vec![pos(&[note(60)]), pos(&[note(62)]), pos(&[note(64)])], 0);
    h.note_on(61);
    h.note_on(60);
    h.flush();
    assert_eq!((h.session.correct_count, h.session.incorrect_count, h.session.current_position), (0, 1, 0));

    h.note_on(60);
    h.tick(30.0);
    h.note_on(60);
    h.flush();
    assert_eq!((h.session.correct_count, h.session.incorrect_count, h.session.current_position), (1, 1, 1));

    h.note_on(62);
    h.tick(20.0);
    h.note_on(63);
    h.flush();
    assert_eq!((h.session.correct_count, h.session.incorrect_count, h.session.current_position), (1, 2, 1));

    // the next position's chord, split by the window: its first note is handed on and the
    // second joins it in the same window
    let mut h = setup(vec![pos(&[note(60)]), pos(&[note(64), note(67)]), pos(&[note(72)])], 0);
    h.note_on(60);
    h.tick(60.0);
    h.note_on(64);
    h.tick(60.0);
    h.note_on(67);
    h.flush();
    assert_eq!((h.session.correct_count, h.session.incorrect_count, h.session.current_position), (2, 0, 2));
}

/// A rolled chord (up to 800 ms on João's piano, the notes closer than the debounce) stays one
/// window.
#[test]
fn a_slowly_rolled_chord_is_one_window() {
    let chord = [41, 45, 48, 53, 57, 60, 65, 69, 72];
    let mut h = setup(vec![pos(&chord.map(note)), pos(&[note(77)])], 0);
    for p in chord {
        h.note_on(p);
        h.tick(95.0);
    }
    assert_eq!(h.session.current_position, 0, "760 ms later the window is still open");
    h.flush();
    assert_eq!((h.session.correct_count, h.session.incorrect_count, h.session.current_position), (1, 0, 1));
}

// ----------------------------------------------------------------- still as in TS

/// `evaluateTiming` puts beat n at `start + (n - 1) · msPerBeat`, n counting cursor advances: it
/// assumes every position lasts one beat, and positions skipped as rests or ties do not count.
#[test]
#[ignore = "TS bug: timing feedback assumes one beat per position"]
fn timing_feedback_follows_note_durations() {
    let mut h = setup(vec![pos(&[note(72).beats(2.0)]), pos(&[note(74)]), pos(&[note(76)])], 0);
    h.session.enable_timing(TimingOptions { bpm: 120.0, auto_advance: false, ..TimingOptions::default() });
    h.session.mark_practice_start(h.clock.now());

    h.note_on(72);
    h.flush();
    // the half note lasts 1000 ms at 120 BPM
    h.advance_to(1000.0);
    h.note_on(74);
    h.flush();
    let (rating, offset) = *h.timing_feedback().last().expect("feedback");
    assert_eq!(rating, TimingRating::Perfect, "offset {offset} ms");
}

/// `processOrnamentWindow` returns as soon as the last step matches, before counting the wrong
/// notes it collected from the same window.
#[test]
#[ignore = "TS bug: a wrong note in the window that completes an ornament is not counted"]
fn wrong_note_in_the_window_completing_an_ornament_counts() {
    let mut h = setup(vec![pos(&[note(77).ornament(InvertedMordent)]), pos(&[note(84)])], -3);
    h.note_on(77);
    h.flush();
    for p in [60, 79, 77] {
        h.note_on(p);
    }
    h.flush();
    assert_eq!(h.session.correct_count, 1);
    assert_eq!(h.session.incorrect_count, 1);
}

/// What follows the last ornament step is cut at `pitchArray.indexOf(pitch)`, the first
/// occurrence of the last step's pitch. With F5 held over from step 0 at the front of the
/// window, the wrong C4 played mid-ornament is forwarded to the next position and credited there.
#[test]
#[ignore = "TS bug: ornament leftovers are cut at the first occurrence of the last pitch"]
fn notes_before_the_last_ornament_step_are_not_forwarded() {
    let mut h = setup(vec![pos(&[note(77).ornament(InvertedMordent)]), pos(&[note(60)]), pos(&[note(84)])], -3);
    h.note_on(77);
    h.flush();
    for p in [77, 60, 79, 77] {
        h.note_on(p);
    }
    h.flush();
    assert_eq!(h.session.correct_count, 1);
    assert_eq!(h.session.current_position, 1);
}

// ----------------------------------------------------------------- suspected, but holds

/// Legato (the next key down before the last one is up) needs no tolerance in practice mode:
/// matching looks at note-ons only, and a held key is not struck again. It breaks only when the
/// next note comes inside the same chord window (bug 11).
#[test]
fn legato_playing_is_not_penalised() {
    let mut h = setup(vec![pos(&[note(60)]), pos(&[note(62)]), pos(&[note(64)]), pos(&[note(65)])], 0);
    h.note_on(60);
    h.flush();
    for (next, prev) in [(62, 60), (64, 62), (65, 64)] {
        h.note_on(next);
        h.flush();
        h.note_off(prev);
    }
    assert_eq!((h.session.correct_count, h.session.incorrect_count), (4, 0));
    assert_eq!(h.session.status, PracticeStatus::Complete);
}
