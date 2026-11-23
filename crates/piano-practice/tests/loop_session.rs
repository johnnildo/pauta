//! Bar looping in the session (not in TS, João 23-Nov-2026): wrap-around, passes, a one-bar
//! loop, clearing mid-practice, Start with a loop set, and what the jump back drops.

mod common;

use common::*;
use piano_practice::clock::{Clock, Timestamp};
use piano_practice::practice_session::{LoopPasses, LoopRange, PracticeStatus, SessionEvent};

// C4 D4 E4 F4 G4, one position each; the "bars" here are positions.
fn five_notes() -> Harness {
    setup_unstarted(vec![pos(&[note(60)]), pos(&[note(62)]), pos(&[note(64)]), pos(&[note(65)]), pos(&[note(67)])], 0, DEBOUNCE)
}

impl Harness {
    fn play(&mut self, pitch: i32) {
        self.note_on(pitch);
        self.flush();
        self.note_off(pitch);
    }

    fn passes(&self) -> LoopPasses {
        self.session.loop_passes().expect("a loop is set")
    }

    fn loop_events(&self) -> Vec<(u32, u32)> {
        self.session
            .events()
            .iter()
            .filter_map(|e| match e {
                SessionEvent::LoopPassed { pass, wrong } => Some((*pass, *wrong)),
                _ => None,
            })
            .collect()
    }
}

#[test]
fn completing_the_last_looped_position_goes_back_to_the_first() {
    let mut h = five_notes();
    h.session.set_loop(LoopRange { start: 1, end: Some(3) });
    h.session.start();
    assert_eq!(h.session.current_position, 1, "Start begins at the loop");
    h.play(62);
    assert_eq!(h.session.current_position, 2);
    h.session.score_mut().scroll_count = 0;
    let renders = h.score().render_count;
    h.play(64);
    assert_eq!(h.session.current_position, 1, "back to the loop's first position");
    assert_eq!(h.score().render_count, renders + 1, "the last pass's colours are dropped");
    assert_eq!(h.expected(), [62]);
    assert_eq!(h.last_status(), PracticeStatus::Waiting);
    assert!(h.score().scroll_count > 0, "the view follows the cursor back");
    assert_eq!(h.loop_events(), [(1, 0)]);
    // round again
    h.play(62);
    h.play(64);
    assert_eq!(h.session.current_position, 1);
    assert_eq!(h.passes(), LoopPasses { pass: 3, wrong: 0, finished: vec![0, 0] });
}

#[test]
fn wrong_attempts_are_counted_per_pass() {
    let mut h = five_notes();
    h.session.set_loop(LoopRange { start: 1, end: Some(3) });
    h.session.start();
    h.play(61);
    h.play(62);
    h.play(66);
    assert_eq!(h.passes(), LoopPasses { pass: 1, wrong: 2, finished: vec![] });
    h.play(64);
    assert_eq!(h.passes(), LoopPasses { pass: 2, wrong: 0, finished: vec![2] });
    h.play(62);
    h.play(63);
    h.play(64);
    assert_eq!(h.passes(), LoopPasses { pass: 3, wrong: 0, finished: vec![2, 1] });
    assert_eq!(h.loop_events(), [(1, 2), (2, 1)]);
    assert_eq!(h.session.incorrect_count, 3, "the session's own count runs on");
}

#[test]
fn a_one_bar_loop_repeats_that_bar() {
    let mut h = five_notes();
    h.session.set_loop(LoopRange { start: 2, end: Some(3) });
    h.session.start();
    for pass in 1..=3 {
        assert_eq!(h.session.current_position, 2);
        h.play(64);
        assert_eq!(h.passes().pass, pass + 1);
    }
    assert_eq!(h.session.current_position, 2);
}

#[test]
fn a_loop_to_the_end_wraps_instead_of_completing() {
    let mut h = five_notes();
    h.session.set_loop(LoopRange { start: 3, end: None });
    h.session.start();
    h.play(65);
    h.play(67);
    assert_eq!(h.session.current_position, 3);
    assert_eq!(h.last_status(), PracticeStatus::Waiting);
    assert_eq!(h.passes().finished, [0]);
}

#[test]
fn clearing_the_loop_mid_practice_carries_on_from_there() {
    let mut h = five_notes();
    h.session.set_loop(LoopRange { start: 1, end: Some(3) });
    h.session.start();
    h.play(62);
    h.session.clear_loop();
    assert_eq!(h.session.loop_passes(), None);
    assert_eq!(h.session.current_position, 2, "clearing does not move the cursor");
    h.play(64);
    h.play(65);
    assert_eq!(h.session.current_position, 4, "no jump back at the old loop's end");
    h.play(67);
    assert_eq!(h.last_status(), PracticeStatus::Complete);
}

#[test]
fn start_and_restart_with_a_loop_begin_at_the_loop() {
    let mut h = five_notes();
    h.session.jump_to(4);
    h.session.set_loop(LoopRange { start: 1, end: Some(3) });
    assert_eq!(h.session.current_position, 1, "a cursor outside the loop goes to its start");
    h.session.jump_to(2);
    h.session.set_loop(LoopRange { start: 1, end: Some(4) });
    assert_eq!(h.session.current_position, 2, "a cursor inside the loop stays");
    h.session.start_at_cursor();
    assert_eq!(h.session.current_position, 1, "Start begins at the loop's first position");
    h.play(62);
    h.session.start();
    assert_eq!((h.session.current_position, h.passes().pass), (1, 1), "so does Restart, at pass 1");
}

#[test]
fn rests_at_the_loop_end_still_wrap() {
    let mut h = setup_unstarted(vec![pos(&[note(60)]), pos(&[note(62)]), pos(&[rest()]), pos(&[note(65)])], 0, DEBOUNCE);
    h.session.set_loop(LoopRange { start: 1, end: Some(3) });
    h.session.start();
    h.play(62);
    assert_eq!(h.session.current_position, 1, "the rest passes by itself, then back");
    assert_eq!(h.passes().pass, 2);
}

#[test]
fn the_jump_back_drops_the_notes_handed_on() {
    let mut h = five_notes();
    h.session.set_loop(LoopRange { start: 1, end: Some(3) });
    h.session.start();
    h.play(62);
    // E4 completes the loop; D4 50 ms later, handled in the same batch (both played while the
    // UI thread was busy), would be handed on to the next position, but that is the loop's start
    // after a jump, as with j/k
    h.tick(100.0);
    let now = h.clock.now().as_ms();
    h.session.note_on(64, Timestamp::from_ms(now - 60.0));
    h.session.note_on(62, Timestamp::from_ms(now - 10.0));
    h.flush();
    assert_eq!(h.session.current_position, 1, "D4 is not credited at the loop's start");
    assert_eq!(h.session.correct_count, 2);
    assert!(h.session.note_on_buffer.is_empty());
}
