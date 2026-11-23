//! The app's window rendered off-screen (one test per process: the headless platform is
//! installed once). Keys go through Slint's event dispatch, MIDI messages through the `MidiSink`
//! from another thread. Writes PNGs (portrait 1080 x 1920, landscape 1920 x 1080) to
//! `$PIANO_PRACTICE_PNG_DIR`, or the cargo target tmp dir.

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
use slint::Rgb8Pixel;
use slint::platform::{Key, WindowEvent};

fn count(frame: &[Rgb8Pixel], f: impl Fn(&Rgb8Pixel) -> bool) -> usize {
    frame.iter().filter(|p| f(p)).count()
}

/// A note coloured #22c55e, through the cursor or not.
fn green_note(p: &Rgb8Pixel) -> bool {
    p.g > 150 && p.r < 60 && p.b < 120
}

/// The wrong-note overlay, #ef4444 at 0.85 over white.
fn red_overlay(p: &Rgb8Pixel) -> bool {
    p.r > 220 && p.g < 120 && p.b < 120
}

fn out_dir() -> PathBuf {
    let dir = std::env::var_os("PIANO_PRACTICE_PNG_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_TARGET_TMPDIR")));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn send(sink: &MidiSink, messages: Vec<[u8; 3]>) {
    let sink = sink.clone();
    std::thread::spawn(move || {
        for m in messages {
            sink.push(&m, Instant::now());
        }
    })
    .join()
    .unwrap();
}

#[test]
fn the_window_follows_the_playing() {
    let hw = HeadlessWindow::install().expect("headless platform");
    let ui = MainWindow::new().unwrap();
    hw.show(&ui, 1080, 1920, 1.0).unwrap();
    let options = SessionOptions { chord_debounce_ms: 30.0, ..SessionOptions::default() };
    let controller = Controller::new(Rc::new(RealClock::new()), options);
    let sink = MidiSink::new(|| {});
    let library = Library::new(std::env::temp_dir().join("piano-practice-tests-no-library"));
    let app = App::new(ui, controller, sink.clone(), library);
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/test-score.musicxml");
    app.open(&path);
    assert_eq!(app.ui.get_window_title(), "test-score.musicxml — Piano practice");
    let page_width = |app: &App| app.controller.borrow().loaded.as_ref().unwrap().score().page_size(0).unwrap().0;
    assert_eq!(page_width(&app), 1080.0 - 32.0, "the score fits the window's width");
    let empty = hw.frame();
    // the light theme has no dark surfaces: the dark pixels are the score's
    let dark = count(&empty, |p| p.r < 80 && p.g < 80 && p.b < 80);
    assert!(dark > 3_000, "the score is drawn: {dark}");

    // Space starts; three positions played right, then a wrong note held
    hw.press(" ");
    let status = || app.controller.borrow().status();
    assert_eq!(status(), Some(PracticeStatus::Waiting));
    assert_eq!(app.ui.get_start_label(), "Stop");
    let cursor_x = |app: &App| app.ui.get_cursor_x();
    let x0 = cursor_x(&app);
    let expected = |app: &App| -> Vec<i32> {
        app.controller.borrow().loaded.as_ref().unwrap().session.expected_pitches.iter().copied().collect()
    };
    for _ in 0..3 {
        let notes = expected(&app);
        send(&sink, notes.iter().map(|&p| [0x90, p as u8, 70]).collect());
        app.pump();
        std::thread::sleep(Duration::from_millis(45));
        app.pump();
        send(&sink, notes.iter().map(|&p| [0x80, p as u8, 0]).collect());
        app.pump();
    }
    let position = app.controller.borrow().loaded.as_ref().unwrap().session.current_position;
    assert!(position >= 3, "{position}");
    assert!(cursor_x(&app) > x0, "the cursor moved on");
    let wrong = expected(&app).iter().max().unwrap() + 1;
    send(&sink, vec![[0x90, wrong as u8, 70]]);
    app.pump();
    std::thread::sleep(Duration::from_millis(45));
    app.pump();
    assert!(app.ui.get_result_text().starts_with("wrong: "), "{}", app.ui.get_result_text());

    let portrait = hw.frame();
    assert!(count(&portrait, green_note) > 50, "green notes");
    assert!(count(&portrait, red_overlay) > 20, "the red overlay: {}", count(&portrait, red_overlay));
    let out = out_dir();
    std::fs::write(out.join("portrait-1080x1920.png"), hw.png(&portrait).unwrap()).unwrap();

    // K: next measure; Ctrl+G 1 Return: back to measure 1
    send(&sink, vec![[0x80, wrong as u8, 0]]);
    app.pump();
    hw.press("K");
    assert!(app.ui.get_position_text().starts_with("Bar 2 / "), "{}", app.ui.get_position_text());
    let w = hw.window();
    w.dispatch_event(WindowEvent::KeyPressed { text: Key::Control.into() });
    hw.press("g");
    w.dispatch_event(WindowEvent::KeyReleased { text: Key::Control.into() });
    assert!(app.ui.get_goto_visible(), "Ctrl+G opens the go-to box");
    hw.frame();
    hw.press("1");
    hw.press(Key::Return);
    assert!(!app.ui.get_goto_visible());
    assert!(app.ui.get_position_text().starts_with("Bar 1 / "), "{}", app.ui.get_position_text());
    hw.press("k");
    hw.press("j");
    assert!(app.ui.get_position_text().starts_with("Bar 1 / "));

    // landscape: laid out again once the resizing settles; the cursor stays
    let position = app.controller.borrow().loaded.as_ref().unwrap().session.current_position;
    hw.resize(1920, 1080, 1.0);
    hw.frame();
    hw.advance(Duration::from_millis(400));
    assert_eq!(page_width(&app), 1920.0 - 32.0);
    assert_eq!(app.controller.borrow().loaded.as_ref().unwrap().session.current_position, position);
    let notes = expected(&app);
    send(&sink, notes.iter().map(|&p| [0x90, p as u8, 70]).collect());
    app.pump();
    std::thread::sleep(Duration::from_millis(45));
    app.pump();
    let landscape = hw.frame();
    assert!(count(&landscape, green_note) > 20, "green after the new layout");
    std::fs::write(out.join("landscape-1920x1080.png"), hw.png(&landscape).unwrap()).unwrap();
}
