//! The menu and the library in the headless window (one test per process): import fixtures into a
//! temporary library, the list, choosing a piece, the last bar reached, back to the library,
//! holding a piece to remove it. Writes `library-portrait.png` and `library-remove.png`
//! (1080 x 1920) to `$PIANO_PRACTICE_PNG_DIR`, or the cargo target tmp dir.

use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use piano_practice::app::{App, MainWindow, Screen};
use piano_practice::clock::RealClock;
use piano_practice::controller::{Action, Controller};
use piano_practice::library::Library;
use piano_practice::midi::MidiSink;
use piano_practice::practice_session::{PracticeStatus, SessionOptions};
use pauta_viewer::headless::HeadlessWindow;
use slint::Model;
use slint::platform::{PointerEventButton, WindowEvent};

fn fixture(name: &str) -> PathBuf {
    let own = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("tests/fixtures/{name}.musicxml"));
    if own.exists() {
        return own;
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("../../tests/fixtures/{name}.musicxml"))
}

fn out_dir() -> PathBuf {
    let dir = std::env::var_os("PIANO_PRACTICE_PNG_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_TARGET_TMPDIR")));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Presses at (`x`, `y`), keeps the finger down for `hold`, lifts it.
fn touch(hw: &HeadlessWindow, x: f32, y: f32, hold: Duration) {
    let w = hw.window();
    let position = slint::LogicalPosition::new(x, y);
    w.dispatch_event(WindowEvent::PointerMoved { position });
    w.dispatch_event(WindowEvent::PointerPressed { position, button: PointerEventButton::Left });
    hw.advance(hold);
    w.dispatch_event(WindowEvent::PointerReleased { position, button: PointerEventButton::Left });
    w.dispatch_event(WindowEvent::PointerExited);
}

/// The middle of the library's row `i` (header 112 px, rows 140 px with the card 16 px down).
fn row_y(i: usize) -> f32 {
    112.0 + 140.0 * i as f32 + 16.0 + 62.0
}

#[test]
fn menu_library_last_bar_and_hold_to_remove() {
    let tmp = std::env::temp_dir().join(format!("piano-practice-library-window-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();
    let bad = tmp.join("broken.musicxml");
    std::fs::write(&bad, "this is not MusicXML").unwrap();

    let hw = HeadlessWindow::install().expect("headless platform");
    let ui = MainWindow::new().unwrap();
    hw.show(&ui, 1080, 1920, 1.0).unwrap();
    let controller = Controller::new(Rc::new(RealClock::new()), SessionOptions::default());
    let app = App::new(ui, controller, MidiSink::new(|| {}), Library::new(tmp.join("library")));
    assert_eq!(app.screen(), Screen::Menu, "the window starts on the menu");
    assert_eq!(app.ui.get_window_title(), "Piano practice");
    assert_eq!(app.ui.get_library_count(), "0 in your library");
    hw.frame();

    // Practice a piece: the library
    app.ui.invoke_practice_clicked();
    assert_eq!(app.screen(), Screen::Library);
    assert_eq!(app.ui.get_pieces().row_count(), 0);
    assert_eq!(app.ui.get_window_title(), "Library — Piano practice");

    let mut files: Vec<PathBuf> = ["test-score", "chords-score", "ornaments-score", "ties-score", "pickup-score"].map(fixture).into();
    files.push(bad);
    files.push(fixture("test-score"));
    app.import_files(&files);
    let message = app.ui.get_library_message().to_string();
    assert!(message.starts_with("Imported 5."), "{message}");
    assert!(message.contains("Already in the library: test-score.musicxml."), "{message}");
    assert!(message.contains("Could not load broken.musicxml"), "{message}");
    assert!(app.ui.get_library_message_wrong());
    assert_eq!(app.ui.get_library_count(), "5 in your library");
    let pieces = app.ui.get_pieces();
    let rows: Vec<(String, String)> =
        (0..pieces.row_count()).map(|i| pieces.row_data(i).unwrap()).map(|p| (p.title.into(), p.composer.into())).collect();
    let titles: Vec<&str> = rows.iter().map(|r| r.0.as_str()).collect();
    assert_eq!(titles, ["chords-score", "ornaments-score", "test-score", "ties-score", "Pickup"]);
    assert_eq!(rows[4].1, "Test");
    let frame = hw.frame();
    std::fs::write(out_dir().join("library-portrait.png"), hw.png(&frame).unwrap()).unwrap();

    // a tap on a row opens the piece: the practice view
    touch(&hw, 540.0, row_y(0), Duration::from_millis(30));
    assert_eq!(app.screen(), Screen::Practice);
    assert_eq!(app.ui.get_window_title(), "chords-score.musicxml — Piano practice");
    hw.press(" ");
    assert_eq!(app.controller.borrow().status(), Some(PracticeStatus::Waiting));
    app.action(Action::NextMeasure);
    app.action(Action::NextMeasure);
    assert_eq!(app.controller.borrow().current_bar(), Some(3));

    // ◀ goes back to the library and stops practising; keys do nothing there
    app.ui.invoke_library_clicked();
    assert_eq!(app.screen(), Screen::Library);
    assert_eq!(app.controller.borrow().status(), Some(PracticeStatus::Idle));
    hw.press(" ");
    assert_eq!(app.controller.borrow().status(), Some(PracticeStatus::Idle));
    assert_eq!(app.ui.get_pieces().row_data(0).unwrap().last, "practised today, bar 3");
    assert_eq!(app.ui.get_pieces().row_data(1).unwrap().last, "");

    // the last bar is kept in the library folder, and the piece reopens there
    assert!(app.library().progress_file().exists());
    app.ui.invoke_piece_clicked(0);
    assert_eq!(app.controller.borrow().current_bar(), Some(3));
    app.ui.invoke_library_clicked();

    // the piece practised last goes to the top
    app.ui.invoke_piece_clicked(2);
    assert_eq!(app.ui.get_window_title(), "test-score.musicxml — Piano practice");
    app.ui.invoke_library_clicked();
    let pieces = app.ui.get_pieces();
    let titles: Vec<String> = (0..pieces.row_count()).map(|i| pieces.row_data(i).unwrap().title.into()).collect();
    assert_eq!(titles, ["test-score", "chords-score", "ornaments-score", "ties-score", "Pickup"]);
    assert_eq!(pieces.row_data(0).unwrap().last, "practised today, bar 1");
    assert_eq!(app.pieces()[0].title, "test-score", "a tap opens the row it shows");

    // holding a row asks to remove it; it does not open
    touch(&hw, 540.0, row_y(4), Duration::from_millis(800));
    assert_eq!(app.screen(), Screen::Library, "a hold does not open the piece");
    assert!(app.ui.get_confirm_visible());
    assert_eq!(app.ui.get_remove_index(), 4);
    let frame = hw.frame();
    std::fs::write(out_dir().join("library-remove.png"), hw.png(&frame).unwrap()).unwrap();
    let path = app.pieces()[4].path.clone();
    app.ui.set_confirm_visible(false);
    app.ui.invoke_remove_confirmed(4);
    assert!(!path.exists());
    assert_eq!(app.ui.get_pieces().row_count(), 4);
    assert_eq!(app.ui.get_library_message(), "Removed “Pickup”.");

    // ◀ Menu
    app.ui.invoke_menu_clicked();
    assert_eq!(app.screen(), Screen::Menu);
    assert_eq!(app.ui.get_library_count(), "4 in your library");

    let _ = std::fs::remove_dir_all(&tmp);
}
