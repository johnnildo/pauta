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
        if let Some(NoteEvent::On { pitch, at, .. }) = input.message(&[0x90, pitch, velocity], h.clock.now()) {
            h.session.note_on(pitch, at);
        }
    }
    h.flush();
    assert_eq!((h.session.correct_count, h.session.incorrect_count), (1, 0));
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

/// A chord window is judged against the current position only. Two positions played less than
/// the debounce apart (fast passages; the debounce restarts on every note, so the window grows
/// while notes keep coming) land in one window and count as a wrong chord. The ornament code
/// forwards what follows the last step to the next position; plain positions do not.
#[test]
#[ignore = "TS bug: notes of the next position in the same chord window make it wrong"]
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

/// `jumpTo` neither closes nor drops an open chord window, so notes played just before j/k are
/// judged against the position jumped to.
#[test]
#[ignore = "TS bug: an open chord window survives jumpTo"]
fn open_chord_window_is_dropped_on_jump() {
    let mut h = setup(vec![pos(&[note(60)]), pos(&[note(62)])], 0);
    h.note_on(60);
    h.session.jump_to(1);
    h.flush();
    assert_eq!(h.session.incorrect_count, 0);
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
