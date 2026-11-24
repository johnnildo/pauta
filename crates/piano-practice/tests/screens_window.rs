//! Every screen in the headless window at 1080 x 1920 (one test per process), driven by touch
//! where it matters: the menu, the library, holding a piece (the remove box), choosing a loop by
//! tapping two bars, practising the loop, and note recognition. Uses João's library
//! (`~/Documents/piano-scores/library`, read only: imported into a temporary library) when it is
//! there, else the fixtures. Writes `menu.png`, `library.png`, `remove-confirm.png`,
//! `loop-tap-first.png`, `practice-loop.png` and `note-recognition.png` to
//! `$PIANO_PRACTICE_PNG_DIR`, or the cargo target tmp dir.

use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

use piano_practice::app::{App, MainWindow, Screen};
use piano_practice::clock::RealClock;
use piano_practice::controller::{Controller, LoopChoice};
use piano_practice::library::Library;
use piano_practice::midi::MidiSink;
use piano_practice::practice_session::{PracticeStatus, SessionOptions};
use i_slint_core::input::{TouchHistory, TouchPhase};
use i_slint_core::lengths::LogicalPoint;
use i_slint_core::platform::InternalEvent;
use pauta_viewer::headless::HeadlessWindow;
use slint::{Model, Rgb8Pixel};
use slint::platform::{PointerEventButton, WindowEvent};

fn out_dir() -> PathBuf {
    let dir = std::env::var_os("PIANO_PRACTICE_PNG_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_TARGET_TMPDIR")));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn fixtures() -> Vec<PathBuf> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures");
    ["chords-score", "test-score", "ornaments-score", "ties-score"].iter().map(|n| dir.join(format!("{n}.musicxml"))).collect()
}

/// João's library files, if this machine has them.
fn real_library() -> Vec<PathBuf> {
    let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else { return Vec::new() };
    let Ok(entries) = std::fs::read_dir(home.join("Documents/piano-scores/library")) else { return Vec::new() };
    let mut files: Vec<PathBuf> =
        entries.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "musicxml")).collect();
    files.sort();
    files
}

fn touch(hw: &HeadlessWindow, x: f32, y: f32, hold: Duration) {
    let w = hw.window();
    let position = slint::LogicalPosition::new(x, y);
    w.dispatch_event(WindowEvent::PointerMoved { position });
    w.dispatch_event(WindowEvent::PointerPressed { position, button: PointerEventButton::Left });
    hw.advance(hold);
    w.dispatch_event(WindowEvent::PointerReleased { position, button: PointerEventButton::Left });
    w.dispatch_event(WindowEvent::PointerExited);
}

/// A finger on the touchscreen at (`x`, `y`), as the Wayland backend reports it: Slint scrolls a
/// ScrollView by dragging only for touch, not for a mouse.
fn finger(hw: &HeadlessWindow, phase: TouchPhase, x: f32, y: f32) {
    let event = InternalEvent::Touch {
        id: 0,
        position: LogicalPoint::new(x, y),
        phase,
        event_time: None,
        history: TouchHistory::default(),
    };
    hw.window().dispatch_event(WindowEvent::internal(event));
}

fn save(hw: &HeadlessWindow, name: &str) -> Vec<Rgb8Pixel> {
    let frame = hw.frame();
    std::fs::write(out_dir().join(name), hw.png(&frame).unwrap()).unwrap();
    frame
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

/// The middle of the menu's card `i`.
fn card_y(i: usize) -> f32 {
    283.0 + 212.0 * i as f32 + 92.0
}

/// The loop band's tint over white: a light blue.
fn band_tint(p: &Rgb8Pixel) -> bool {
    p.b > 240 && p.r > 210 && p.r < 245 && p.g > 220 && p.g < 250 && p.b > p.r + 8
}

#[test]
fn every_screen_at_1080_by_1920() {
    let tmp = std::env::temp_dir().join(format!("piano-practice-screens-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let hw = HeadlessWindow::install().expect("headless platform");
    let ui = MainWindow::new().unwrap();
    hw.show(&ui, 1080, 1920, 1.0).unwrap();
    let options = SessionOptions { chord_debounce_ms: 30.0, ..SessionOptions::default() };
    let controller = Controller::new(Rc::new(RealClock::new()), options);
    let sink = MidiSink::new(|| {});
    let app = App::new(ui, controller, sink.clone(), Library::new(tmp.join("library")));

    let real = real_library();
    let files = if real.is_empty() { fixtures() } else { real };
    app.import_files(&files);
    app.show_menu();
    assert_eq!(app.ui.get_library_count(), format!("{} in your library", files.len()));

    // the menu: Practice a piece, Note recognition; Chord training and Sight-reading do nothing
    save(&hw, "menu.png");
    touch(&hw, 540.0, card_y(3), Duration::from_millis(30));
    assert_eq!(app.screen(), Screen::Menu, "Sight-reading is not tappable");
    touch(&hw, 540.0, card_y(2), Duration::from_millis(30));
    assert_eq!(app.screen(), Screen::Menu, "Chord training is not tappable");
    touch(&hw, 540.0, card_y(0), Duration::from_millis(30));
    assert_eq!(app.screen(), Screen::Library, "Practice a piece opens the library");

    // hold a piece: the remove box
    touch(&hw, 540.0, 190.0 + 140.0, Duration::from_millis(800));
    assert!(app.ui.get_confirm_visible());
    save(&hw, "remove-confirm.png");
    app.ui.set_confirm_visible(false);

    // a drag on a long score scrolls it and moves no cursor (the score takes taps too)
    if let Some(index) = app.pieces().iter().position(|p| p.path.to_string_lossy().contains("arabesque")) {
        app.open_piece(index);
        hw.frame();
        finger(&hw, TouchPhase::Started, 540.0, 1400.0);
        for i in 1..=20 {
            hw.advance(Duration::from_millis(16));
            finger(&hw, TouchPhase::Moved, 540.0, 1400.0 - 30.0 * i as f32);
        }
        finger(&hw, TouchPhase::Ended, 540.0, 800.0);
        hw.advance(Duration::from_millis(1000));
        assert!(app.ui.get_viewport_y() < -100.0, "the drag scrolled: {}", app.ui.get_viewport_y());
        let position = app.controller.borrow().loaded.as_ref().unwrap().session.current_position;
        assert_eq!(position, 0, "the drag moved no cursor");
        app.ui.invoke_library_clicked();
    }

    // the practice view: a piece with more than three bars (Chopin's prelude 20 when there)
    let pieces = app.pieces();
    let index = pieces
        .iter()
        .position(|p| p.path.file_name().is_some_and(|n| n.to_string_lossy().contains("prelude-op28-no20")))
        .unwrap_or(0);
    app.open_piece(index);
    assert_eq!(app.screen(), Screen::Practice);
    hw.frame();

    // a tap on a bar moves the cursor to it; ⏮ goes back to the first
    let bar_centre = |bar: usize| -> (f32, f32) {
        let r = app.bar_rects().into_iter().find(|b| b.0 == bar).expect("bar drawn").1;
        // in the window: below the 112 px toolbar, the pages centred, the view scrolled
        let left = ((app.ui.get_visible_width() - app.ui.get_content_width()) / 2.0).max(0.0);
        (left + r.x + r.width / 2.0, 112.0 + r.y + r.height / 2.0 + app.ui.get_viewport_y())
    };
    let position = |app: &App| app.controller.borrow().loaded.as_ref().unwrap().session.current_position;
    let bar_start = |bar: usize| app.controller.borrow().loaded.as_ref().unwrap().measure_starts[bar];
    let (x, y) = bar_centre(3);
    touch(&hw, x, y, Duration::from_millis(30));
    assert_eq!(position(&app), bar_start(3), "the tap moved the cursor to bar 4");
    app.ui.invoke_to_start_clicked();
    assert_eq!(position(&app), 0, "⏮ is back at the start");
    // Loop: the score greys out and a banner says what to do
    let bars = app.bar_rects().len();
    app.ui.invoke_loop_clicked();
    assert_eq!(app.ui.get_state_text(), "Tap the first bar");
    assert!(app.ui.get_choosing_loop());
    assert_eq!(app.greys().len(), bars, "every bar greyed");
    assert!(app.ui.get_loop_hint().starts_with("Tap the loop's first bar"));
    save(&hw, "loop-choose.png");
    // hold bar 1 for a moment, then drag to bar 4 and lift
    let (x0, y0) = bar_centre(0);
    let (x3, y3) = bar_centre(3);
    finger(&hw, TouchPhase::Started, x0, y0);
    hw.advance(Duration::from_millis(600));
    for i in 1..=10 {
        let t = i as f32 / 10.0;
        finger(&hw, TouchPhase::Moved, x0 + (x3 - x0) * t, y0 + (y3 - y0) * t);
        hw.advance(Duration::from_millis(16));
    }
    assert_eq!(app.loop_choice(), Some(LoopChoice::Last(0)));
    assert_eq!(app.ui.get_loop_hint(), "Bars 1–4: lift your finger to loop them.");
    assert_eq!((app.bands().len(), app.greys().len()), (4, bars - 4), "bars 1-4 shown, the rest grey");
    save(&hw, "loop-drag.png");
    finger(&hw, TouchPhase::Ended, x3, y3);
    assert_eq!(app.controller.borrow().loaded.as_ref().unwrap().loop_bars, Some((0, 3)), "the drag set bars 1-4");
    assert_eq!(app.ui.get_loop_hint(), "");
    assert_eq!(app.greys().len(), bars - 4, "the rest stays grey while the loop is set");
    save(&hw, "loop-set.png");
    app.ui.invoke_loop_clicked();
    assert!(app.greys().is_empty(), "Loop again clears it");

    // hold one bar and lift: that bar alone
    app.ui.invoke_loop_clicked();
    let (x, y) = bar_centre(4);
    finger(&hw, TouchPhase::Started, x, y);
    hw.advance(Duration::from_millis(700));
    finger(&hw, TouchPhase::Ended, x, y);
    assert_eq!(app.controller.borrow().loaded.as_ref().unwrap().loop_bars, Some((4, 4)), "held bar 5 loops alone");
    assert_eq!(app.ui.get_state_text(), "Loop bar 5");
    save(&hw, "loop-one-bar.png");
    app.ui.invoke_loop_clicked();

    // or tap the first bar, then the last
    app.ui.invoke_loop_clicked();
    save(&hw, "loop-tap-first.png");
    let (x, y) = bar_centre(1);
    touch(&hw, x, y, Duration::from_millis(30));
    assert_eq!(app.loop_choice(), Some(LoopChoice::Last(1)), "the tap picked bar 2");
    assert_eq!(app.ui.get_state_text(), "Tap the last bar");
    assert!(app.ui.get_loop_hint().starts_with("Bar 2 is the first."));
    assert_eq!((app.bands().len(), app.greys().len()), (1, bars - 1));
    save(&hw, "loop-tap-last.png");
    let (x, y) = bar_centre(2);
    touch(&hw, x, y, Duration::from_millis(30));
    assert_eq!(app.controller.borrow().loaded.as_ref().unwrap().loop_bars, Some((1, 2)));
    assert_eq!(app.bands().len(), 2, "two bars shaded");

    // practise the loop: one wrong attempt, then once round and a little into pass 2
    app.ui.invoke_start_clicked();
    let expected = |app: &App| -> Vec<i32> {
        app.controller.borrow().loaded.as_ref().unwrap().session.expected_pitches.iter().copied().collect()
    };
    let play = |notes: &[i32]| {
        send(&sink, notes.iter().map(|&p| [0x90, p as u8, 70]).collect());
        app.pump();
        std::thread::sleep(Duration::from_millis(45));
        app.pump();
        send(&sink, notes.iter().map(|&p| [0x80, p as u8, 0]).collect());
        app.pump();
    };
    let start = app.controller.borrow().loaded.as_ref().unwrap().session.current_position;
    play(&[expected(&app).iter().max().unwrap() + 1]);
    for _ in 0..100 {
        play(&expected(&app));
        if app.controller.borrow().loaded.as_ref().unwrap().session.current_position == start {
            break;
        }
    }
    play(&expected(&app));
    assert_eq!(app.controller.borrow().status(), Some(PracticeStatus::Waiting));
    let state = app.ui.get_state_text().to_string();
    assert!(state.starts_with("Loop bars ") && state.ends_with("Pass 2: 0 wrong (last 1: 1)"), "{state}");
    let frame = save(&hw, "practice-loop.png");
    assert!(frame.iter().filter(|p| band_tint(p)).count() > 20_000, "the band is drawn");

    // ◀ to the library, where the piece is on top and says when and where it was left; Menu;
    // note recognition
    app.ui.invoke_library_clicked();
    let row = app.ui.get_pieces().row_data(0).unwrap();
    assert_eq!(row.title, pieces[index].title);
    assert!(row.last.starts_with("practised today, bar "), "{:?}", row.last);
    save(&hw, "library.png");
    app.ui.invoke_menu_clicked();
    touch(&hw, 540.0, card_y(1), Duration::from_millis(30));
    assert_eq!(app.screen(), Screen::Letters);
    let letter = app.ui.get_letter().to_string();
    assert_eq!(letter.len(), 1);
    assert_eq!(app.ui.get_letter_progress(), "1 / 20");
    // a wrong key, for the feedback line
    let wrong = (60..72).find(|&p| piano_practice::letter_practice::midi_to_letter(p).to_string() != letter).unwrap();
    send(&sink, vec![[0x90, wrong as u8, 70]]);
    app.pump();
    assert!(app.ui.get_letter_feedback().starts_with("✗ You played "));
    save(&hw, "note-recognition.png");
    app.ui.invoke_menu_clicked();
    assert!(app.controller.borrow().letters.is_none());

    let _ = std::fs::remove_dir_all(&tmp);
}
