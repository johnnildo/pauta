//! Renders the first page of a score through the raster backend, for comparing by eye with
//! OSMD's rendering (`tools/golden/compare-pages.sh`):
//!
//!     cargo run -p pauta --features raster --example render_page -- score.musicxml out.png [--scale 1]
//!
//! Same options as `tools/golden/dump.mjs`: container 1200 px, title and composer drawn, Plain
//! skyline backend. The page size is the size OSMD gives the page's backend.

use pauta::open_sheet_music_display::osmd_options::{IOSMDOptions, SkyBottomLineBatchCalculatorBackendType};
use pauta::open_sheet_music_display::{LoadContent, OpenSheetMusicDisplay};
use pauta_engrave::raster_context::RasterContext;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut scale = 1.0;
    let mut positional = Vec::new();
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--scale" {
            i += 1;
            scale = args.get(i).and_then(|s| s.parse().ok()).expect("--scale <number>");
        } else {
            positional.push(args[i].clone());
        }
        i += 1;
    }
    let [score, png] = positional.as_slice() else {
        eprintln!("usage: render_page <score> <out.png> [--scale s]");
        std::process::exit(2);
    };

    let bytes = std::fs::read(score).expect("read the score");
    let mut osmd = OpenSheetMusicDisplay::new();
    let options = IOSMDOptions {
        draw_title: Some(true),
        draw_composer: Some(true),
        preferred_sky_bottom_line_batch_calculator_backend: Some(SkyBottomLineBatchCalculatorBackendType::Plain),
        ..IOSMDOptions::default()
    };
    osmd.set_options(&options).expect("options");
    osmd.container_width = 1200.0;
    let content = if score.ends_with(".mxl") {
        LoadContent::Bytes(&bytes)
    } else {
        LoadContent::Str(std::str::from_utf8(&bytes).expect("UTF-8 score"))
    };
    osmd.load(content, "Untitled Score").expect("load");
    osmd.render().expect("render");
    let size = osmd.page_backend_sizes.first().expect("a page");
    let mut ctx = RasterContext::new(size.width, size.height, scale);
    draw_first_page(&mut osmd, &mut ctx);
    ctx.save_png(png).expect("write the PNG");
}

/// TODO(phase B drawer): draw page 1 through the drawer's entry point (VexFlowMusicSheetDrawer);
/// until it exists the PNG stays blank.
fn draw_first_page(_osmd: &mut OpenSheetMusicDisplay, _ctx: &mut RasterContext) {}
