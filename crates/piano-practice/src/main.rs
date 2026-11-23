//! piano-practice: practise MusicXML or MXL scores from a library on a MIDI piano.
//!
//!     piano-practice [--midi NAME] [--no-midi] [--windowed] [SCORE]
//!
//! The window is fullscreen without decorations (the piano PC's touchscreen cannot maximise a
//! window); `--windowed` gives an ordinary window, for development. It starts on the main menu;
//! the library (`~/.local/share/piano-practice/library/` on Linux) is where pieces are imported
//! and chosen. `SCORE` opens a file directly, for development.
//!
//! `--midi NAME` connects only to ports whose name contains NAME (default: the first port that
//! is not "Midi Through"). The debug log is `debug.log` in the config dir
//! (`~/.config/piano-practice/` on Linux).

use std::path::PathBuf;
use std::rc::Rc;

use piano_practice::app::{self, App, MainWindow};
use piano_practice::clock::RealClock;
use piano_practice::controller::Controller;
use piano_practice::debug_log;
use piano_practice::library::Library;
use piano_practice::midi::MidiSink;
use piano_practice::practice_session::SessionOptions;
use slint::ComponentHandle;

const USAGE: &str = "usage: piano-practice [--midi NAME] [--no-midi] [--windowed] [SCORE (development: open a file directly)]";

struct Args {
    score: Option<PathBuf>,
    midi: Option<String>,
    no_midi: bool,
    windowed: bool,
}

fn parse_args() -> Result<Args, String> {
    let mut args = Args { score: None, midi: None, no_midi: false, windowed: false };
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        match a.as_str() {
            "--midi" => args.midi = Some(it.next().ok_or(format!("--midi needs a name\n{USAGE}"))?),
            "--no-midi" => args.no_midi = true,
            "--windowed" => args.windowed = true,
            // the default now; still accepted
            "--fullscreen" => args.windowed = false,
            "-h" | "--help" => return Err(USAGE.to_string()),
            _ if a.starts_with("--") => return Err(format!("unknown option {a}\n{USAGE}")),
            _ => args.score = Some(PathBuf::from(a)),
        }
    }
    Ok(args)
}

fn run(args: Args) -> Result<(), String> {
    if let Some(path) = debug_log::default_path()
        && let Err(e) = debug_log::init(&path, true)
    {
        eprintln!("piano-practice: no debug log at {}: {e}", path.display());
    }
    debug_log::line(&format!("[app] Starting on {} ({})", std::env::consts::OS, std::env::consts::ARCH));
    let ui = MainWindow::new().map_err(|e| e.to_string())?;
    if !args.windowed {
        ui.set_frameless(true);
        ui.window().set_fullscreen(true);
    }
    let controller = Controller::new(Rc::new(RealClock::new()), SessionOptions::default());
    // midir's thread posts a drain to the UI thread for every message
    let sink = MidiSink::new(|| {
        let _ = slint::invoke_from_event_loop(|| {
            if let Some(app) = app::current() {
                app.pump();
            }
        });
    });
    let library = Library::new(Library::default_dir().ok_or("no data directory for the library")?);
    debug_log::line(&format!("[app] Library: {}", library.dir().display()));
    let app = App::new(ui, controller, sink, library);
    if !args.no_midi {
        app.start_midi(args.midi);
    }
    if let Some(score) = &args.score {
        app.open(score);
    }
    app.ui.run().map_err(|e| e.to_string())?;
    debug_log::line("[app] Window closed");
    Ok(())
}

fn main() {
    if let Err(e) = parse_args().and_then(run) {
        eprintln!("piano-practice: {e}");
        debug_log::line(&format!("[app] Error: {e}"));
        std::process::exit(1);
    }
}
