//! The library screen in the headless window (one test per process): import fixtures into a
//! temporary library, the list, choosing a piece, back to the library, removing one. Writes
//! `library-portrait.png` and `library-remove.png` (1080 x 1920) to `$PIANO_PRACTICE_PNG_DIR`, or
//! the cargo target tmp dir.

use std::path::PathBuf;
use std::rc::Rc;

use piano_practice::app::{App, MainWindow};
use piano_practice::clock::RealClock;
use piano_practice::controller::Controller;
use piano_practice::library::Library;
use piano_practice::midi::MidiSink;
use piano_practice::practice_session::{PracticeStatus, SessionOptions};
use pauta_viewer::headless::HeadlessWindow;
use slint::Model;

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

#[test]
fn import_choose_go_back_and_remove() {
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
    assert!(app.ui.get_library_visible(), "the window starts on the library");
    assert_eq!(app.ui.get_pieces().row_count(), 0);
    assert_eq!(app.ui.get_window_title(), "Library — Piano Practice");
    hw.frame();

    let mut files: Vec<PathBuf> = ["test-score", "chords-score", "ornaments-score", "ties-score", "pickup-score"].map(fixture).into();
    files.push(bad);
    files.push(fixture("test-score"));
    app.import_files(&files);
    let message = app.ui.get_library_message().to_string();
    assert!(message.starts_with("Imported 5."), "{message}");
    assert!(message.contains("Already in the library: test-score.musicxml."), "{message}");
    assert!(message.contains("Could not load broken.musicxml"), "{message}");
    assert!(app.ui.get_library_message_wrong());
    let pieces = app.ui.get_pieces();
    let rows: Vec<(String, String)> =
        (0..pieces.row_count()).map(|i| pieces.row_data(i).unwrap()).map(|p| (p.title.into(), p.composer.into())).collect();
    let titles: Vec<&str> = rows.iter().map(|r| r.0.as_str()).collect();
    assert_eq!(titles, ["chords-score", "ornaments-score", "test-score", "ties-score", "Pickup"]);
    assert_eq!(rows[4].1, "Test");
    let frame = hw.frame();
    std::fs::write(out_dir().join("library-portrait.png"), hw.png(&frame).unwrap()).unwrap();

    // choose a piece: the practice view
    app.ui.invoke_piece_clicked(2);
    assert!(!app.ui.get_library_visible());
    assert_eq!(app.ui.get_window_title(), "test-score.musicxml — Piano Practice");
    hw.press(" ");
    assert_eq!(app.controller.borrow().status(), Some(PracticeStatus::Waiting));

    // Library goes back and stops practising; keys do nothing there
    app.ui.invoke_library_clicked();
    assert!(app.ui.get_library_visible());
    assert_eq!(app.controller.borrow().status(), Some(PracticeStatus::Idle));
    hw.press(" ");
    assert_eq!(app.controller.borrow().status(), Some(PracticeStatus::Idle));

    // remove, after the confirm box
    app.ui.set_remove_index(4);
    app.ui.set_confirm_visible(true);
    let frame = hw.frame();
    std::fs::write(out_dir().join("library-remove.png"), hw.png(&frame).unwrap()).unwrap();
    let path = app.pieces()[4].path.clone();
    app.ui.set_confirm_visible(false);
    app.ui.invoke_remove_confirmed(4);
    assert!(!path.exists());
    assert_eq!(app.ui.get_pieces().row_count(), 4);
    assert_eq!(app.ui.get_library_message(), "Removed “Pickup”.");

    let _ = std::fs::remove_dir_all(&tmp);
}
