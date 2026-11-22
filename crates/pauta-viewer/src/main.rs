//! pauta-viewer: shows a MusicXML or MXL score with the practice cursor.
//!
//!     pauta-viewer [SCORE] [--headless OUT.png [--size WxH] [--scale S] [--keys "Right*4 G R"]]
//!
//! Keys: Right / Left move the cursor, Home resets it, G colours the notes at the cursor green,
//! R marks a wrong note a semitone above the top note at the cursor, C clears both.
//! `--headless` renders the window off-screen after the given keys, writes a PNG and prints
//! timings instead of opening a window.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use pauta::score::ScoreOptions;
use pauta_viewer::app::{App, MainWindow};
use pauta_viewer::headless::Headless;
use pauta_viewer::viewer::{Viewer, container_width_for};
use slint::ComponentHandle;

struct Args {
    score: PathBuf,
    headless: Option<PathBuf>,
    size: (u32, u32),
    scale: f32,
    /// Key texts with the names they were given.
    keys: Vec<(String, String)>,
}

const USAGE: &str =
    "usage: pauta-viewer [SCORE] [--headless OUT.png [--size WxH] [--scale S] [--keys \"Right*4 G R\"]]";

fn parse_args() -> Result<Args, String> {
    let mut args = Args {
        score: PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fixtures/test-score.musicxml")),
        headless: None,
        size: (1248, 900),
        scale: 1.0,
        keys: Vec::new(),
    };
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        let mut value = || it.next().ok_or(format!("{a} needs a value\n{USAGE}"));
        match a.as_str() {
            "--headless" => args.headless = Some(PathBuf::from(value()?)),
            "--size" => {
                let v = value()?;
                let (w, h) = v.split_once('x').ok_or(format!("--size {v}: want WxH"))?;
                args.size =
                    (w.parse().map_err(|_| format!("--size {v}"))?, h.parse().map_err(|_| format!("--size {v}"))?);
            }
            "--scale" => args.scale = value()?.parse().map_err(|_| "--scale: want a number".to_string())?,
            "--keys" => args.keys = parse_keys(&value()?)?,
            "-h" | "--help" => return Err(USAGE.to_string()),
            _ if a.starts_with("--") => return Err(format!("unknown option {a}\n{USAGE}")),
            _ => args.score = PathBuf::from(a),
        }
    }
    Ok(args)
}

/// `"Right*4 G R"` → the key texts Slint delivers, in order, each with its name.
fn parse_keys(spec: &str) -> Result<Vec<(String, String)>, String> {
    use slint::platform::Key as K;
    let mut keys = Vec::new();
    for token in spec.split_whitespace() {
        let (name, count) = match token.split_once('*') {
            Some((n, c)) => (n, c.parse::<usize>().map_err(|_| format!("bad repeat in {token}"))?),
            None => (token, 1),
        };
        let text = match name {
            "Right" => char::from(K::RightArrow).to_string(),
            "Left" => char::from(K::LeftArrow).to_string(),
            "Home" => char::from(K::Home).to_string(),
            "G" | "R" | "C" | "g" | "r" | "c" => name.to_string(),
            _ => return Err(format!("unknown key {name} (Right, Left, Home, G, R, C)")),
        };
        keys.extend(std::iter::repeat_n(
            (text, if name.len() == 1 { name.to_uppercase() } else { name.to_string() }),
            count,
        ));
    }
    Ok(keys)
}

fn load(path: &PathBuf, container_width: f64, scale: f64) -> Result<Viewer, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let options = ScoreOptions { container_width, ..ScoreOptions::default() };
    Viewer::new(&bytes, &options, scale).map_err(|e| format!("{}: {e}", path.display()))
}

fn run_window(args: &Args, start: Instant) -> Result<(), String> {
    let ui = MainWindow::new().map_err(|e| e.to_string())?;
    let scale = ui.window().scale_factor() as f64;
    let viewer = load(&args.score, container_width_for(ui.get_visible_width() as f64), scale)?;
    let app = App::new(ui, viewer);
    app.refresh_tiles();
    let mut first = true;
    // Not every renderer supports a notifier; the timing is only informative.
    let _ = app.ui.window().set_rendering_notifier(move |state, _| {
        if first && matches!(state, slint::RenderingState::AfterRendering) {
            first = false;
            eprintln!("first frame after {:.1?}", start.elapsed());
        }
    });
    app.ui.run().map_err(|e| e.to_string())
}

fn run_headless(args: &Args, out: &PathBuf, start: Instant) -> Result<(), String> {
    let (w, h) = args.size;
    let h = Headless::new(w, h, args.scale, |width| load(&args.score, width, args.scale as f64))?;
    let frame = h.frame();
    let first = start.elapsed();
    let mut redraws: Vec<(&str, Vec<Duration>)> = Vec::new();
    let mut frame = frame;
    for (key, label) in &args.keys {
        let t = Instant::now();
        h.press(key.as_str());
        frame = h.frame();
        let d = t.elapsed();
        match redraws.iter_mut().find(|(l, _)| *l == label.as_str()) {
            Some((_, ds)) => ds.push(d),
            None => redraws.push((label.as_str(), vec![d])),
        }
    }
    std::fs::write(out, h.png(&frame)?).map_err(|e| format!("{}: {e}", out.display()))?;
    let v = h.app.viewer();
    println!("{}", out.display());
    println!(
        "{}: {} page(s), {:.0}x{:.0} px, {} tiles at scale {}; first frame after {first:.1?}",
        args.score.display(),
        v.page_rects().len(),
        v.content_size().0,
        v.content_size().1,
        v.tiles().len(),
        v.scale()
    );
    for (label, ds) in &redraws {
        let total: Duration = ds.iter().sum();
        let max = ds.iter().max().copied().unwrap_or_default();
        println!("{label} x{}: mean {:.1?}, max {max:.1?} per key (event + frame)", ds.len(), total / ds.len() as u32);
    }
    println!("{}", v.status());
    Ok(())
}

fn main() {
    let start = Instant::now();
    let result = parse_args().and_then(|args| match &args.headless {
        Some(out) => run_headless(&args, out, start),
        None => run_window(&args, start),
    });
    if let Err(e) = result {
        eprintln!("pauta-viewer: {e}");
        std::process::exit(1);
    }
}
