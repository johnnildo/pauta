//! Renders a golden case through the port to a PNG with the debug raster backend.
//!
//!   cargo run -p pauta-engrave --features raster --example render_golden -- \
//!       tests/golden/vexflow/<case>.json out.png [--scale 2] [--size 500x200]
//!
//! The case's ops run through the golden test's interpreter (`tests/support`) against a
//! RecordingContext; the recorded calls are then replayed into a `RasterContext`. `--size` is
//! the case's canvas in px (the harness default is 500x200; `tools/golden/compare-png.sh` reads
//! it from the SVG).

#[path = "../tests/support/mod.rs"]
mod support;

use pauta_engrave::raster_context::RasterContext;
use pauta_engrave::recording_context::replay;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut positional = Vec::new();
    let mut scale = 2.0;
    let (mut width, mut height) = (500.0, 200.0);
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--scale" => {
                i += 1;
                scale = args.get(i).and_then(|s| s.parse().ok()).expect("--scale <number>");
            }
            "--size" => {
                i += 1;
                let (w, h) = args.get(i).and_then(|s| s.split_once('x')).expect("--size <w>x<h>");
                width = w.parse().expect("width");
                height = h.parse().expect("height");
            }
            a => positional.push(a.to_string()),
        }
        i += 1;
    }
    let [json, png] = positional.as_slice() else {
        eprintln!("usage: render_golden <case.json> <out.png> [--scale s] [--size WxH]");
        std::process::exit(2);
    };

    let golden: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(json).expect("read the golden")).expect("golden json");
    let ops = golden["ops"].as_array().expect("ops");
    let run = support::run_ops(ops);
    match &run.error {
        Some(support::OpError::Unsupported(what)) => {
            eprintln!("warning: op {} is not supported by the interpreter ({what}); rendering up to it", run.stopped_at)
        }
        Some(support::OpError::Js(e)) => eprintln!("note: the port threw at op {}: {e}", run.stopped_at),
        None => {}
    }

    let mut ctx = RasterContext::new(width, height, scale);
    if let Err(e) = replay(&run.calls, &mut ctx) {
        eprintln!("warning: {e}");
    }
    ctx.save_png(png).expect("write the PNG");
}
