//! How long the UI thread works per note and from the last key of a position to the cursor
//! moving, in the headless window (portrait 1080 x 1920) on a long one-page score: João's
//! nocturne when it is there (`$PIANO_PRACTICE_NOCTURNE` or
//! `~/Documents/piano-scores/library/chopin-nocturne-op9-no2.musicxml`), else the fixtures' test
//! score. Prints the numbers (`cargo test --release --test latency -- --nocapture`); the
//! assertions only catch gross regressions, since timing depends on the machine.

use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

use piano_practice::app::{App, MainWindow};
use piano_practice::clock::RealClock;
use piano_practice::controller::Controller;
use piano_practice::library::Library;
use piano_practice::midi::MidiSink;
use piano_practice::practice_session::{PracticeStatus, SessionOptions};
use pauta_viewer::headless::HeadlessWindow;

fn score() -> PathBuf {
    let nocturne = std::env::var_os("PIANO_PRACTICE_NOCTURNE").map(PathBuf::from).or_else(|| {
        std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Documents/piano-scores/library/chopin-nocturne-op9-no2.musicxml"))
    });
    match nocturne {
        Some(p) if p.exists() => p,
        _ => PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/test-score.musicxml"),
    }
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

fn summary(name: &str, mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    let median = v[v.len() / 2];
    let max = v[v.len() - 1];
    println!("{name}: median {median:.1} ms, max {max:.1} ms (n = {})", v.len());
    median
}

#[test]
fn ui_work_per_note_and_lag_to_the_cursor() {
    let hw = HeadlessWindow::install().expect("headless platform");
    let ui = MainWindow::new().unwrap();
    hw.show(&ui, 1080, 1920, 1.0).unwrap();
    let controller = Controller::new(Rc::new(RealClock::new()), SessionOptions::default());
    let sink = MidiSink::new(|| {});
    let library = Library::new(std::env::temp_dir().join("piano-practice-tests-no-library"));
    let app = App::new(ui, controller, sink.clone(), library);
    let path = score();
    println!("score: {}", path.display());
    app.open(&path);
    hw.frame();
    hw.press(" ");
    hw.frame();
    let t = Instant::now();
    hw.frame();
    println!("headless frame before playing: {:.1} ms", ms(t.elapsed()));
    let session = |app: &App| -> (usize, Vec<i32>, PracticeStatus) {
        let c = app.controller.borrow();
        let s = &c.loaded.as_ref().unwrap().session;
        (s.current_position, s.expected_pitches.iter().copied().collect(), s.status)
    };

    let (mut per_note, mut advance, mut lag, mut frames) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let mut idle_frames = Vec::new();
    for _ in 0..24 {
        let (position, expected, status) = session(&app);
        if status != PracticeStatus::Waiting {
            break;
        }
        let mut last_key = Instant::now();
        for &p in &expected {
            last_key = Instant::now();
            sink.push(&[0x90, p as u8, 70], last_key);
            let t = Instant::now();
            app.pump();
            per_note.push(ms(t.elapsed()));
        }
        // what the event loop does until the cursor moves: timers fire into pump
        loop {
            std::thread::sleep(Duration::from_millis(1));
            let t = Instant::now();
            app.pump();
            let (now_at, now_expected, _) = session(&app);
            if now_at != position {
                advance.push(ms(t.elapsed()));
                lag.push(ms(last_key.elapsed()));
                break;
            }
            // an ornament or grace step: the next step is expected at the same position
            if now_expected != expected {
                break;
            }
            assert!(last_key.elapsed() < Duration::from_secs(3), "the cursor never moved from {position}");
        }
        let t = Instant::now();
        hw.frame();
        frames.push(ms(t.elapsed()));
        let t = Instant::now();
        hw.frame();
        idle_frames.push(ms(t.elapsed()));
        for &p in &expected {
            sink.push(&[0x80, p as u8, 0], Instant::now());
        }
        app.pump();
    }
    assert!(lag.len() >= 3, "{} positions played", lag.len());
    summary("UI work per note-on (pump)", per_note);
    summary("UI work for the advance (pump)", advance);
    summary("headless frame after the advance", frames);
    summary("headless frame with nothing changed", idle_frames);
    println!("marks: {}", app.controller.borrow().marks().len());
    let t = Instant::now();
    hw.frame();
    println!("same frame with marks: {:.1} ms", ms(t.elapsed()));
    app.ui.set_marks(slint::ModelRc::default());
    hw.frame();
    let t = Instant::now();
    hw.frame();
    println!("same frame without marks: {:.1} ms", ms(t.elapsed()));
    let lag = summary("last key to cursor moved", lag);
    // the hand-on gap (40 ms) plus the UI work; ornament steps still wait out the debounce
    assert!(lag < 90.0, "{lag} ms");
}
