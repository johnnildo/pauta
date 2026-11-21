//! The `Score` API end to end: renders a score, moves the cursor, colours notes, places a
//! wrong-note overlay and draws page 1 through the raster backend with the cursor on top. Prints
//! how long a full render takes against a redraw from the current layout.
//!
//!     cargo run --release -p pauta --features raster --example score_demo -- [score] [out.png]
//!
//! Defaults: `tests/fixtures/test-score.musicxml`, `~/tmp/pauta-m5/test-score.png`.

use std::time::{Duration, Instant};

use pauta::score::{Score, ScoreOptions};
use pauta_engrave::raster_context::RasterContext;
use pauta_engrave::recording_context::RecordingContext;
use pauta_engrave::render_context::RenderContext;

fn time(runs: u32, mut f: impl FnMut()) -> Duration {
    let start = Instant::now();
    for _ in 0..runs {
        f();
    }
    start.elapsed() / runs
}

fn main() {
    let mut args = std::env::args().skip(1);
    let score_path = args.next().unwrap_or_else(|| "tests/fixtures/test-score.musicxml".to_string());
    let png = args.next().unwrap_or_else(|| {
        let dir = std::path::PathBuf::from(std::env::var("HOME").expect("HOME")).join("tmp/pauta-m5");
        std::fs::create_dir_all(&dir).expect("output folder");
        dir.join("test-score.png").to_string_lossy().to_string()
    });
    let bytes = std::fs::read(&score_path).expect("read the score");
    let mut score = Score::load(&bytes, &ScoreOptions::default()).expect("load");

    score.cursor_show();
    score.cursor_reset();
    for _ in 0..4 {
        score.cursor_next();
    }
    score.color_notes_at_cursor("#22c55e");
    score.cursor_next();
    let pitch = score.notes_at_cursor().iter().find(|n| !n.is_rest).expect("a note").midi_pitch;
    score.color_note_by_pitch(pitch, "#22c55e");
    score.show_wrong_note_overlay(pitch + 2);

    let (width, height) = score.page_size(0).expect("a page");
    let mut ctx = RasterContext::new(width, height, 2.0);
    score.draw_page(0, &mut ctx).expect("draw");
    if let Some((0, r)) = score.cursor_rect() {
        ctx.set_fill_style("rgba(51, 224, 47, 0.5)");
        ctx.begin_path();
        ctx.move_to(r.x, r.y);
        ctx.line_to(r.x + r.width, r.y);
        ctx.line_to(r.x + r.width, r.y + r.height);
        ctx.line_to(r.x, r.y + r.height);
        ctx.close_path();
        ctx.fill();
    }
    ctx.save_png(&png).expect("write the PNG");
    println!("{png}");

    let render = time(5, || score.render().expect("render"));
    // a redraw after a colour change: the note groups are drawn again, the rest is replayed
    score.cursor_reset();
    let redraw = time(50, || {
        score.color_notes_at_cursor("#22c55e");
        let mut rc = RecordingContext::new();
        score.draw_page(0, &mut rc).expect("draw");
        score.clear_colors();
    });
    let raster = time(5, || {
        let mut ctx = RasterContext::new(width, height, 1.0);
        score.draw_page(0, &mut ctx).expect("draw");
    });
    println!("full render {render:?}, colour + redraw into a recording {redraw:?}, redraw into the raster {raster:?}");
}
