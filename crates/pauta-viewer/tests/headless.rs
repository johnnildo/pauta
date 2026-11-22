//! The window rendered off-screen: keys go through Slint's event dispatch, and the frame shows
//! the cursor, the green notes and the wrong-note overlay. One test per process: the headless
//! platform can be installed only once.

use pauta::score::ScoreOptions;
use pauta_viewer::headless::Headless;
use pauta_viewer::viewer::Viewer;
use std::time::Duration;

use slint::Rgb8Pixel;

fn count(frame: &[Rgb8Pixel], f: impl Fn(&Rgb8Pixel) -> bool) -> usize {
    frame.iter().filter(|p| f(p)).count()
}

/// The cursor: #33e02f at half opacity over white.
fn cursor(p: &Rgb8Pixel) -> bool {
    p.r.abs_diff(153) <= 3 && p.g.abs_diff(239) <= 3 && p.b.abs_diff(151) <= 3
}

/// A note coloured #22c55e, seen through the cursor or not.
fn green_note(p: &Rgb8Pixel) -> bool {
    p.g > 150 && p.r < 60 && p.b < 120
}

#[test]
fn keys_drive_the_window() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fixtures/test-score.musicxml");
    let bytes = std::fs::read(path).expect("fixture");
    let h = Headless::new(1000, 600, 2.0, |width| {
        Viewer::new(&bytes, &ScoreOptions { container_width: width, ..ScoreOptions::default() }, 2.0)
    })
    .expect("headless window");
    assert_eq!((h.size().width, h.size().height), (2000, 1200));
    assert_eq!(h.app.viewer().scale(), 2.0);
    assert_eq!(h.app.viewer().container_width(), 1000.0 - 32.0);

    let first = h.frame();
    let frame = first.clone();
    let inked = count(&frame, |p| p.r < 80 && p.g < 80 && p.b < 80);
    assert!(inked > 10_000, "the score is drawn: {inked} dark pixels");
    let at_start = count(&frame, cursor);
    assert!(at_start > 1000, "the cursor is drawn: {at_start}");
    assert_eq!(count(&frame, green_note), 0);
    let x_of = |frame: &[Rgb8Pixel]| frame.iter().position(cursor).unwrap() % 2000;
    let x0 = x_of(&frame);

    h.press(char::from(slint::platform::Key::RightArrow));
    h.press(char::from(slint::platform::Key::RightArrow));
    assert_eq!(h.app.viewer().steps(), 2);
    let frame = h.frame();
    assert!(x_of(&frame) > x0, "the cursor moved right");

    h.press("g");
    let green = h.frame();
    assert!(count(&green, green_note) > 50, "green notes");
    h.press("r");
    let frame = h.frame();
    // The overlay lies under the cursor, as OSMD's cursor image lies over the SVG.
    let changed = frame.iter().zip(&green).filter(|(a, b)| a != b).count();
    assert!(changed > 50, "the overlay: {changed} pixels changed");

    h.press("c");
    h.press(char::from(slint::platform::Key::Home));
    let frame = h.frame();
    assert!(frame == first, "cleared and reset: the first frame again");
    assert!(h.app.viewer().status().starts_with("step 0"));

    // unbound keys are left alone
    h.press("x");
    assert_eq!(h.app.viewer().steps(), 0);

    // A new width lays the score out again once the resizing has settled; the cursor stays put.
    h.press(char::from(slint::platform::Key::RightArrow));
    let notes = h.app.viewer().score().notes_at_cursor();
    h.resize(700, 600, 2.0);
    h.frame();
    assert_eq!(h.app.viewer().container_width(), 1000.0 - 32.0, "debounced");
    h.advance(Duration::from_millis(400));
    h.frame();
    assert_eq!(h.app.viewer().container_width(), 700.0 - 32.0);
    assert_eq!(h.app.viewer().score().page_size(0).unwrap().0, 700.0 - 32.0);
    assert_eq!((h.app.viewer().steps(), h.app.viewer().score().notes_at_cursor()), (1, notes));

    // a new scale factor draws the tiles again at the new resolution
    h.resize(700, 600, 1.5);
    h.frame();
    assert_eq!(h.app.viewer().scale(), 1.5);
    let viewer = h.app.viewer();
    assert_eq!(viewer.tiles()[0].image.as_ref().map(|i| i.width()), Some((668.0f64 * 1.5).ceil() as u32));
}
