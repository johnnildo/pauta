//! The app end to end without its window: a fixture score, MIDI messages pushed into the
//! `MidiSink` from another thread exactly as midir's callback pushes them (minus the device),
//! the real clock, the controller. Checks cursor movement, colouring and overlays (as the pages
//! the window has to draw again), status texts and completion.

use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

use piano_practice::clock::{Clock, RealClock};
use piano_practice::controller::{Action, Controller};
use piano_practice::midi::MidiSink;
use piano_practice::practice_session::{PracticeStatus, SessionOptions};

const DEBOUNCE_MS: f64 = 30.0;

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("../../tests/fixtures/{name}.musicxml"))
}

struct Rig {
    c: Controller,
    sink: MidiSink,
}

fn rig(name: &str) -> Rig {
    let options = SessionOptions { chord_debounce_ms: DEBOUNCE_MS, ..SessionOptions::default() };
    let mut c = Controller::new(Rc::new(RealClock::new()), options);
    c.load(&fixture(name), 1200.0).expect("load");
    Rig { c, sink: MidiSink::new(|| {}) }
}

impl Rig {
    /// Sends raw messages from another thread, as midir's callback does, each stamped `ago`
    /// before it is pushed.
    fn send(&self, messages: Vec<[u8; 3]>, ago: Duration) {
        let sink = self.sink.clone();
        std::thread::spawn(move || {
            for m in messages {
                sink.push(&m, Instant::now() - ago);
            }
        })
        .join()
        .unwrap();
    }

    /// What the UI thread does when woken: drain the sink, fire due timers.
    fn pump(&mut self) {
        for m in self.sink.drain() {
            self.c.midi(&m);
        }
        self.c.fire_timers();
    }

    /// Lets the chord window close.
    fn settle(&mut self) {
        std::thread::sleep(Duration::from_millis(DEBOUNCE_MS as u64 + 15));
        self.pump();
    }

    fn chord(&mut self, pitches: &[i32]) {
        self.send(pitches.iter().map(|&p| [0x90, p as u8, 64]).collect(), Duration::ZERO);
        self.pump();
    }

    fn release(&mut self, pitches: &[i32]) {
        self.send(pitches.iter().map(|&p| [0x80, p as u8, 0]).collect(), Duration::ZERO);
        self.pump();
    }

    fn session(&self) -> &piano_practice::practice_session::PracticeSession<piano_practice::pauta_score_adapter::PautaScoreAdapter> {
        &self.c.loaded.as_ref().unwrap().session
    }

    fn expected(&self) -> Vec<i32> {
        self.session().expected_pitches.iter().copied().collect()
    }
}

/// Plays whatever each position expects, one chord window per step (ornament and grace steps
/// included), to the end of the score.
fn play_through(r: &mut Rig) -> Vec<usize> {
    let mut positions = Vec::new();
    for _ in 0..500 {
        if r.c.status() != Some(PracticeStatus::Waiting) {
            break;
        }
        let expected = r.expected();
        assert!(!expected.is_empty(), "waiting with nothing expected at {}", r.session().current_position);
        r.chord(&expected);
        r.settle();
        r.release(&expected);
        positions.push(r.session().current_position);
    }
    positions
}

#[test]
fn plays_each_fixture_to_the_end() {
    for name in ["test-score", "chords-score", "ornaments-score", "ties-score"] {
        let mut r = rig(name);
        assert!(r.c.view().state.contains("Press Start"), "{name}: {:?}", r.c.view());
        r.c.action(Action::StartStop);
        assert_eq!(r.c.status(), Some(PracticeStatus::Waiting));
        assert_eq!(r.c.view().start_label, "Stop");
        assert!(r.c.view().position.starts_with("Measure 1 / "), "{:?}", r.c.view());
        r.c.take_changes();

        let first = r.expected();
        r.chord(&first[..1]);
        assert!(!r.c.take_changes().dirty_pages.is_empty(), "{name}: the note turns green at once");
        r.release(&first[..1]);
        r.settle();

        let positions = play_through(&mut r);
        assert_eq!(r.c.status(), Some(PracticeStatus::Complete), "{name}");
        assert!(positions.windows(2).all(|w| w[0] <= w[1]), "{name}: the cursor only moves on: {positions:?}");
        let s = r.session();
        assert_eq!(s.incorrect_count, 0, "{name}");
        assert!(s.correct_count >= 3, "{name}: {}", s.correct_count);
        let v = r.c.view();
        assert!(v.result.starts_with("Complete! Correct: "), "{name}: {v:?}");
        assert_eq!(v.start_label, "Start");
        let total = r.c.loaded.as_ref().unwrap().measure_starts.len();
        assert_eq!(v.position, format!("Measure {total} / {total}"), "{name}");
    }
}

#[test]
fn a_wrong_note_is_flagged_until_released() {
    let mut r = rig("test-score");
    r.c.action(Action::StartStop);
    r.c.take_changes();
    let wrong = r.expected().iter().max().unwrap() + 1;
    r.chord(&[wrong]);
    r.settle();
    let s = r.session();
    assert_eq!((s.correct_count, s.incorrect_count, s.current_position), (0, 1, 0));
    let score = r.c.loaded.as_ref().unwrap().score();
    let pages: Vec<usize> = score.wrong_note_overlays().filter(|o| o.midi_pitch == wrong).map(|o| o.page).collect();
    assert_eq!(pages.len(), 1, "a red overlay");
    let changes = r.c.take_changes();
    assert!(changes.dirty_pages.contains(&pages[0]));
    assert!(r.c.view().result.starts_with("wrong: "), "{:?}", r.c.view());
    assert!(r.c.view().result_is_wrong);

    r.release(&[wrong]);
    assert_eq!(r.c.loaded.as_ref().unwrap().score().wrong_note_overlays().count(), 0, "cleared on release");
    assert!(r.c.take_changes().dirty_pages.contains(&pages[0]));

    // as TS: after a wrong attempt the whole position is played again
    let expected = r.expected();
    r.chord(&expected);
    r.settle();
    assert_eq!(r.session().correct_count, 1);
    assert_eq!(r.c.view().result, "correct");
}

#[test]
fn notes_carry_the_time_they_were_played() {
    let mut r = rig("test-score");
    r.c.action(Action::StartStop);
    let p = r.expected()[0];
    // The clock must be older than the 50 ms we backdate by, or timestamp_of saturates to its origin.
    std::thread::sleep(Duration::from_millis(100));
    let played = Instant::now() - Duration::from_millis(50);
    r.sink.push(&[0x90, p as u8, 64], played);
    r.pump();
    let clock = r.c.clock().clone();
    assert_eq!(r.session().note_on_timestamp, clock.timestamp_of(played));
    assert!(clock.now().ms_since(r.session().note_on_timestamp) >= 50.0);
}

#[test]
fn navigation_by_position_and_measure() {
    let mut r = rig("chords-score");
    r.c.action(Action::NextMeasure);
    assert_eq!(r.session().current_position, 0, "as TS, no navigation before Start");
    r.c.action(Action::StartStop);
    let starts = r.c.loaded.as_ref().unwrap().measure_starts.clone();
    assert!(starts.len() >= 3);
    r.c.action(Action::NextMeasure);
    assert_eq!(r.session().current_position, starts[1]);
    assert_eq!(r.c.view().position, format!("Measure 2 / {}", starts.len()));
    assert!(r.c.take_changes().scroll, "a jump scrolls the cursor into view");
    r.c.action(Action::NextPosition);
    r.c.action(Action::PreviousPosition);
    assert_eq!(r.session().current_position, starts[1]);
    r.c.action(Action::PreviousMeasure);
    assert_eq!(r.session().current_position, 0);
    r.c.action(Action::GoToMeasure(3));
    assert_eq!(r.session().current_position, starts[2]);
    r.c.action(Action::GoToMeasure(99));
    assert_eq!(r.session().current_position, *starts.last().unwrap());
    r.c.action(Action::Restart);
    assert_eq!((r.session().current_position, r.session().correct_count), (0, 0));
    r.c.action(Action::StartStop);
    assert_eq!(r.c.status(), Some(PracticeStatus::Idle));
    assert_eq!(r.c.view().start_label, "Start");
}

#[test]
fn a_new_layout_keeps_the_position_and_the_green_notes() {
    let mut r = rig("chords-score");
    r.c.action(Action::StartStop);
    let starts = r.c.loaded.as_ref().unwrap().measure_starts.clone();
    r.c.action(Action::GoToMeasure(2));
    let expected = r.expected();
    assert!(expected.len() >= 2, "a chord: {expected:?}");
    r.chord(&expected[..1]);
    let notes = r.c.loaded.as_ref().unwrap().score().notes_at_cursor();
    r.c.relayout(700.0).unwrap();
    let l = r.c.loaded.as_ref().unwrap();
    assert_eq!(l.score().page_size(0).unwrap().0, 700.0);
    assert_eq!(l.score().notes_at_cursor(), notes);
    assert_eq!(l.session.current_position, starts[1]);
    assert!(l.session.green_pitches.contains(&expected[0]));
    // the rest of the chord still completes it
    r.chord(&expected[1..]);
    r.settle();
    assert_eq!(r.session().correct_count, 1);
}

#[test]
fn a_bad_file_keeps_the_score_and_says_why() {
    let mut r = rig("test-score");
    assert!(r.c.load(&fixture("no-such-score"), 1200.0).is_err());
    assert!(r.c.loaded.as_ref().unwrap().path.ends_with("test-score.musicxml"));
    assert!(r.c.view().result.starts_with("Error: "), "{:?}", r.c.view());
}
