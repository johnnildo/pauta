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
use piano_practice::pauta_score_adapter::MarkKind;
use piano_practice::practice_session::{PracticeStatus, SessionOptions};

const DEBOUNCE_MS: f64 = 30.0;

fn fixture(name: &str) -> PathBuf {
    let own = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("tests/fixtures/{name}.musicxml"));
    if own.exists() {
        return own;
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("../../tests/fixtures/{name}.musicxml"))
}

/// João's nocturne (a MuseScore user's score, not in the repo): `$PIANO_PRACTICE_NOCTURNE` or
/// `~/Documents/piano-scores/library/chopin-nocturne-op9-no2.musicxml`. `None` when missing.
fn nocturne() -> Option<PathBuf> {
    let path = std::env::var_os("PIANO_PRACTICE_NOCTURNE").map(PathBuf::from).or_else(|| {
        dirs_home().map(|h| h.join("Documents/piano-scores/library/chopin-nocturne-op9-no2.musicxml"))
    })?;
    if path.exists() {
        Some(path)
    } else {
        eprintln!("skipped: no nocturne at {}", path.display());
        None
    }
}

fn dirs_home() -> Option<PathBuf> {
    std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from)
}

struct Rig {
    c: Controller,
    sink: MidiSink,
}

fn rig(name: &str) -> Rig {
    rig_at(&fixture(name))
}

fn rig_at(path: &std::path::Path) -> Rig {
    let options = SessionOptions { chord_debounce_ms: DEBOUNCE_MS, ..SessionOptions::default() };
    let mut c = Controller::new(Rc::new(RealClock::new()), options);
    c.load(path, 1200.0).expect("load");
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

    fn loaded(&self) -> &piano_practice::controller::Loaded {
        self.c.loaded.as_ref().unwrap()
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
        let first = r.loaded().measure_numbers[0];
        assert!(r.c.view().position.starts_with(&format!("Bar {first} / ")), "{:?}", r.c.view());
        r.c.take_changes();

        let first = r.expected();
        r.chord(&first[..1]);
        assert!(r.c.take_changes().marks, "{name}: the note turns green at once");
        assert!(r.c.marks().iter().any(|m| m.kind == MarkKind::Green), "{name}");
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
        let total = r.loaded().last_measure();
        assert_eq!(v.position, format!("Bar {total} / {total}"), "{name}");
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
    let adapter = r.session().score();
    assert_eq!(adapter.wrong_note_overlays().filter(|o| o.midi_pitch == wrong).count(), 1, "a red overlay");
    assert_eq!(adapter.score().wrong_note_overlays().count(), 0, "drawn over the page, not into it");
    assert!(r.c.take_changes().marks);
    assert_eq!(r.c.marks().iter().filter(|m| m.kind == MarkKind::Wrong).count(), 1);
    assert!(r.c.view().result.starts_with("wrong: "), "{:?}", r.c.view());
    assert!(r.c.view().result_is_wrong);

    r.release(&[wrong]);
    assert_eq!(r.session().score().wrong_note_overlays().count(), 0, "cleared on release");
    assert!(r.c.take_changes().marks);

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
    let starts = r.loaded().measure_starts.clone();
    assert!(starts.len() >= 3);
    assert_eq!(r.loaded().measure_numbers[..3], [1, 2, 3]);
    assert!(r.c.view().can_navigate, "the measure buttons work before Start");

    // stopped: the cursor moves, nothing is judged
    r.c.action(Action::NextMeasure);
    assert_eq!(r.session().current_position, starts[1]);
    assert_eq!(r.c.status(), Some(PracticeStatus::Idle));
    assert_eq!(r.c.view().position, format!("Bar 2 / {}", r.loaded().last_measure()));
    assert!(r.c.take_changes().scroll, "a jump scrolls the cursor into view");
    let expected = r.expected();
    r.chord(&expected);
    r.settle();
    r.release(&expected);
    assert_eq!((r.session().current_position, r.session().correct_count), (starts[1], 0));

    // Start from the cursor
    r.c.action(Action::StartStop);
    assert_eq!(r.c.status(), Some(PracticeStatus::Waiting));
    assert_eq!(r.session().current_position, starts[1]);
    assert!(r.c.view().can_navigate);
    r.c.action(Action::NextPosition);
    r.c.action(Action::PreviousPosition);
    assert_eq!(r.session().current_position, starts[1]);
    r.c.action(Action::PreviousMeasure);
    assert_eq!(r.session().current_position, 0);
    r.c.action(Action::GoToMeasure(3));
    assert_eq!(r.session().current_position, starts[2]);
    r.c.action(Action::GoToMeasure(99));
    assert_eq!(r.session().current_position, *starts.last().unwrap());

    // play a position, stop: the cursor stays and Start resumes there with the counts reset
    r.c.action(Action::GoToMeasure(2));
    let expected = r.expected();
    r.chord(&expected);
    r.settle();
    r.release(&expected);
    let resume = r.session().current_position;
    assert!(resume > starts[1] && r.session().correct_count == 1);
    r.c.action(Action::StartStop);
    assert_eq!((r.c.status(), r.session().current_position), (Some(PracticeStatus::Idle), resume));
    assert_eq!(r.c.view().start_label, "Start");
    r.c.action(Action::NextPosition);
    r.c.action(Action::PreviousPosition);
    r.c.action(Action::StartStop);
    assert_eq!(r.c.status(), Some(PracticeStatus::Waiting));
    assert_eq!((r.session().current_position, r.session().correct_count), (resume, 0));

    // Restart goes back to the beginning
    r.c.action(Action::Restart);
    assert_eq!((r.session().current_position, r.session().correct_count), (0, 0));
    assert_eq!(r.c.status(), Some(PracticeStatus::Waiting));

    // after completing, Start begins again from the beginning
    r.c.action(Action::GoToMeasure(99));
    play_through(&mut r);
    assert_eq!(r.c.status(), Some(PracticeStatus::Complete));
    r.c.action(Action::StartStop);
    assert_eq!((r.c.status(), r.session().current_position), (Some(PracticeStatus::Waiting), 0));
    r.c.action(Action::StartStop);
    assert_eq!(r.c.status(), Some(PracticeStatus::Idle));
}

#[test]
fn measures_are_numbered_as_printed_with_a_pickup() {
    let mut r = rig("pickup-score");
    assert_eq!(r.loaded().measure_starts, [0, 1, 5, 6]);
    assert_eq!(r.loaded().measure_numbers, [0, 1, 2, 3]);
    assert_eq!(r.c.view().position, "Bar 0 / 3", "the pickup is measure 0, the total the last number");
    r.c.action(Action::GoToMeasure(2));
    assert_eq!(r.session().current_position, 5);
    assert_eq!(r.c.view().position, "Bar 2 / 3");
    r.c.action(Action::GoToMeasure(0));
    assert_eq!(r.session().current_position, 0);
    r.c.action(Action::GoToMeasure(7));
    assert_eq!(r.session().current_position, 6, "past the last measure: the last");
    r.c.action(Action::PreviousPosition);
    assert_eq!(r.c.view().position, "Bar 2 / 3");
}

#[test]
fn the_nocturne_is_numbered_from_its_pickup() {
    let Some(path) = nocturne() else { return };
    let mut r = rig_at(&path);
    let l = r.loaded();
    assert_eq!(l.measure_numbers[0], 0, "the Bb4 pickup");
    let last = l.last_measure();
    assert_eq!(last, *l.measure_numbers.iter().max().unwrap());
    let first: Vec<i32> = r.loaded().score().notes_at_cursor().iter().filter(|n| !n.is_rest).map(|n| n.midi_pitch).collect();
    assert_eq!(first, [70], "Bb4");
    assert_eq!(r.c.view().position, format!("Bar 0 / {last}"));
    r.c.action(Action::GoToMeasure(7));
    assert_eq!(r.c.view().position, format!("Bar 7 / {last}"));
    let notes = r.loaded().score().notes_at_cursor();
    assert!(notes.iter().any(|n| n.midi_pitch == 77 && !n.is_grace), "measure 7 starts with the F5: {notes:?}");
}

#[test]
fn a_new_layout_keeps_the_position_and_the_green_notes() {
    let mut r = rig("chords-score");
    r.c.action(Action::StartStop);
    let starts = r.loaded().measure_starts.clone();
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

// ---------------------------------------------------------------------- loop and taps

#[test]
fn a_tap_on_the_score_picks_the_bar_under_it() {
    for name in ["test-score", "chords-score", "ornaments-score", "ties-score", "pickup-score"] {
        let mut r = rig(name);
        let numbers = r.loaded().measure_numbers.clone();
        assert!(!r.loaded().bar_boxes().is_empty(), "{name}: bars drawn");
        for (bar, &number) in numbers.iter().enumerate() {
            r.c.action(Action::GoToMeasure(number));
            // the cursor's own geometry, not the bar boxes, says where the bar is
            let (page, cursor) = r.loaded().score().cursor_rect().expect("cursor shown");
            let (x, y) = (cursor.x + cursor.width / 2.0, cursor.y + cursor.height / 2.0);
            assert_eq!(r.loaded().bar_at(page, x, y), Some(bar), "{name}: bar {number} at the cursor");
            // a little above the top staff still counts (ledger lines)
            assert_eq!(r.loaded().bar_at(page, x, cursor.y - 30.0), Some(bar), "{name}: above bar {number}");
        }
        let (page, cursor) = r.loaded().score().cursor_rect().unwrap();
        assert_eq!(r.loaded().bar_at(page, cursor.x, -500.0), None, "{name}: off the score");
        assert_eq!(r.loaded().bar_at(page, -50.0, cursor.y), None, "{name}: left of the margin");
    }
}

#[test]
fn a_loop_is_chosen_by_tapping_two_bars_and_played_in_passes() {
    let mut r = rig("chords-score");
    let starts = r.loaded().measure_starts.clone();
    assert_eq!(starts.len(), 3);
    r.c.action(Action::Loop);
    assert_eq!(r.c.view().state, "Tap the first bar");
    assert!(r.c.view().loop_active);
    r.c.action(Action::TapBar(2));
    assert_eq!(r.c.view().state, "Tap the last bar");
    // the second tap may be the earlier bar
    r.c.action(Action::TapBar(1));
    assert_eq!(r.loaded().loop_bars, Some((1, 2)));
    assert_eq!(r.c.view().state, "Loop bars 2–3");
    assert_eq!(r.session().current_position, starts[1], "the cursor goes into the loop");
    assert_eq!(r.loaded().loop_boxes().len(), 2, "one band per looped bar");

    r.c.action(Action::StartStop);
    assert_eq!(r.c.view().state, "Loop bars 2–3 · Pass 1: 0 wrong");
    // pass 1 with one wrong attempt, then right to the end of bar 3, the last: round again
    let wrong = r.expected().iter().max().unwrap() + 1;
    r.chord(&[wrong]);
    r.settle();
    r.release(&[wrong]);
    let mut visited = Vec::new();
    for _ in 0..100 {
        let expected = r.expected();
        r.chord(&expected);
        r.settle();
        r.release(&expected);
        visited.push(r.session().current_position);
        if r.session().current_position == starts[1] {
            break;
        }
    }
    assert_eq!(visited.last(), Some(&starts[1]), "back at the loop's start: {visited:?}");
    assert!(visited.iter().all(|&p| p >= starts[1]), "{visited:?}");
    assert_eq!(r.c.view().state, "Loop bars 2–3 · Pass 2: 0 wrong (last 1: 1)");
    assert_eq!(r.c.status(), Some(PracticeStatus::Waiting));

    // Loop again clears it; practice carries on from where it is
    r.c.action(Action::Loop);
    assert_eq!(r.loaded().loop_bars, None);
    assert!(!r.c.view().loop_active);
    assert!(r.c.view().state.starts_with("Practising"), "{}", r.c.view().state);
    assert_eq!((r.c.status(), r.session().current_position), (Some(PracticeStatus::Waiting), starts[1]));

    // a one-bar loop: the same bar twice
    r.c.action(Action::Loop);
    r.c.action(Action::TapBar(0));
    r.c.action(Action::TapBar(0));
    assert_eq!(r.c.view().state, "Loop bar 1 · Pass 1: 0 wrong");
    assert_eq!(r.session().current_position, 0, "the cursor was outside the loop");
    // Loop clears the loop, Loop asks again, and Loop while choosing gives up
    r.c.action(Action::Loop);
    r.c.action(Action::Loop);
    assert_eq!((r.loaded().loop_bars, r.loaded().loop_choice), (None, Some(piano_practice::controller::LoopChoice::First)));
    r.c.action(Action::Loop);
    assert_eq!(r.loaded().loop_choice, None);
}

#[test]
fn note_recognition_takes_the_notes_and_counts() {
    use piano_practice::letter_practice::midi_to_letter;
    let mut r = rig("test-score");
    r.c.action(Action::StartStop);
    r.c.start_letters(Some(42));
    assert_eq!(r.c.status(), Some(PracticeStatus::Idle), "practice stops");
    let view = |r: &Rig| r.c.letters.as_ref().unwrap().view.clone();
    let letter = |r: &Rig| r.c.letters.as_ref().unwrap().practice.current_letter().unwrap();
    let pitch_of = |l: char| (60..72).find(|&p| midi_to_letter(p) == l && ![61, 63, 66, 68, 70].contains(&p)).unwrap();
    assert_eq!(view(&r).progress, "1 / 20");
    assert_eq!(view(&r).status, "Note recognition (seed: 42)");
    assert_eq!(view(&r).letter, letter(&r).to_string());

    // a wrong note: what was played and what was expected
    let expected = letter(&r);
    let wrong = (60..72).find(|&p| midi_to_letter(p) != expected).unwrap();
    r.chord(&[wrong]);
    r.release(&[wrong]);
    let v = view(&r);
    assert_eq!(v.feedback, format!("✗ You played {}, expected {expected}", midi_to_letter(wrong)));
    assert!(v.feedback_wrong);
    assert_eq!(v.stats, "Correct: 0 | Incorrect: 1");
    assert_eq!(r.session().incorrect_count, 0, "the notes go to note recognition, not the score");

    // right, in any octave: the next letter, with the ✓ still shown
    r.chord(&[pitch_of(expected) + 24]);
    r.release(&[pitch_of(expected) + 24]);
    let v = view(&r);
    assert_eq!((v.progress.as_str(), v.feedback.as_str(), v.feedback_wrong), ("2 / 20", "✓", false));
    assert_eq!(v.stats, "Correct: 1 | Incorrect: 1");
    for _ in 1..20 {
        let p = pitch_of(letter(&r));
        r.chord(&[p]);
        r.release(&[p]);
    }
    let v = view(&r);
    assert_eq!((v.letter.as_str(), v.letter_green, v.done), ("✓", true, true));
    assert_eq!(v.progress, "Done! 20/20 correct, 1 mistakes");

    r.c.stop_letters();
    assert!(r.c.letters.is_none());
}

#[test]
fn tapping_a_bar_moves_the_cursor_there_stopped_or_practising() {
    let mut r = rig("chords-score");
    let starts = r.loaded().measure_starts.clone();
    r.c.action(Action::TapBar(2));
    assert_eq!(r.session().current_position, starts[2]);
    assert_eq!(r.c.status(), Some(PracticeStatus::Idle));
    r.c.action(Action::StartStop);
    r.c.action(Action::TapBar(1));
    assert_eq!((r.c.status(), r.session().current_position), (Some(PracticeStatus::Waiting), starts[1]));
    r.c.action(Action::TapBar(99));
    assert_eq!(r.session().current_position, starts[1], "a bar that is not there is ignored");
}

#[test]
fn going_back_wipes_the_marks_from_the_new_position_on() {
    let mut r = rig("chords-score");
    let starts = r.loaded().measure_starts.clone();
    r.c.action(Action::StartStop);
    while r.session().current_position < starts[1] + 1 {
        let expected = r.expected();
        r.chord(&expected);
        r.settle();
        r.release(&expected);
    }
    let wrong = r.expected().iter().max().unwrap() + 1;
    r.chord(&[wrong]);
    r.settle();
    assert!(r.c.marks().iter().any(|m| m.kind == MarkKind::Green));
    // forward keeps the marks of the bars played
    r.c.action(Action::NextMeasure);
    assert!(r.c.marks().iter().any(|m| m.kind == MarkKind::Green));
    let greens = |r: &Rig| r.c.marks().iter().filter(|m| m.kind == MarkKind::Green).count();
    let all = greens(&r);
    // back to the second bar: its notes go black, the first bar's stay green
    r.c.action(Action::PreviousMeasure);
    let kept = greens(&r);
    assert!(kept > 0 && kept < all, "{kept} of {all} kept");
    assert!(r.c.marks().iter().all(|m| m.kind == MarkKind::Green), "no red left");
    r.c.action(Action::TapBar(0));
    assert_eq!(r.c.marks(), Vec::new(), "back to the first bar: all black");
}

#[test]
fn a_full_run_is_timed_and_counted_and_a_skipped_bar_is_not() {
    use piano_practice::run::RunOutcome;
    let mut r = rig("chords-score");
    r.c.action(Action::StartStop);
    assert_eq!(r.c.run_clock(), None, "the clock starts on the first note");
    play_through(&mut r);
    assert_eq!(r.c.status(), Some(PracticeStatus::Complete));
    let outcomes = r.c.take_run_outcomes();
    assert!(matches!(outcomes.last(), Some(RunOutcome::Full { wrong: 0, .. })), "{outcomes:?}");
    assert!(outcomes.contains(&RunOutcome::Furthest(100)), "{outcomes:?}");
    let clock = r.c.run_clock().unwrap();
    assert!(clock.full && !clock.running, "{clock:?}");

    // again from the start, skipping a bar: not a full run
    r.c.action(Action::StartStop);
    assert_eq!(r.session().current_position, 0);
    let first = r.expected();
    r.chord(&first);
    r.settle();
    r.release(&first);
    assert!(r.c.run_clock().unwrap().running);
    r.c.action(Action::NextMeasure);
    play_through(&mut r);
    assert_eq!(r.c.status(), Some(PracticeStatus::Complete));
    let outcomes = r.c.take_run_outcomes();
    assert!(!outcomes.iter().any(|o| matches!(o, RunOutcome::Full { .. })), "{outcomes:?}");
    assert!(!r.c.run_clock().unwrap().full);
}

#[test]
fn green_marks_are_one_size_whatever_the_note() {
    // Moonlight bar 9 opens with whole notes in the left hand, whose heads are wider
    let Some(path) = dirs_home()
        .map(|h| h.join("Documents/piano-scores/library/beethoven-sonata-op27-no2-mvt1-moonlight.musicxml"))
        .filter(|p| p.exists())
    else {
        eprintln!("skipped: no Moonlight sonata in the library");
        return;
    };
    let mut r = rig_at(&path);
    r.c.action(Action::GoToMeasure(9));
    r.c.action(Action::StartStop);
    for _ in 0..3 {
        let expected = r.expected();
        r.chord(&expected);
        r.settle();
        r.release(&expected);
    }
    let greens: Vec<_> = r.c.marks().into_iter().filter(|m| m.kind == MarkKind::Green).collect();
    assert!(greens.len() >= 4, "{greens:?}");
    let widths: Vec<f64> = greens.iter().map(|m| m.rect.width).collect();
    assert!(widths.iter().all(|w| (w - widths[0]).abs() < 0.5), "one width: {widths:?}");
}
