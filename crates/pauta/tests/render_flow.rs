//! Runs OSMD's `load` + `render` flow (calculator, system builder, drawer) on the fixtures and,
//! when present, on OSMD's sample scores (`$OSMD_TEST_DATA`, default
//! `~/repos/reference/osmd-1.9.7/test/data`). Phase A has no VexFlow: measure widths,
//! formatting, skylines and drawing are stand-ins, so this only checks that the ported layout
//! code runs through without panicking. Layout parity is checked in phase B.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};

use pauta::open_sheet_music_display::{LoadContent, OpenSheetMusicDisplay};

fn render(path: &Path) -> Result<(), String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let mut osmd = OpenSheetMusicDisplay::new();
    osmd.container_width = 1200.0;
    let content = match path.extension().and_then(|e| e.to_str()) {
        Some("mxl") => LoadContent::Bytes(&bytes),
        _ => LoadContent::Str(std::str::from_utf8(&bytes).map_err(|e| e.to_string())?),
    };
    osmd.load(content, "Untitled Score")?;
    osmd.render()?;
    let g = osmd.graphic_sheet().expect("rendered");
    if g.music_pages.is_empty() {
        return Err("no pages".to_string());
    }
    Ok(())
}

fn run(paths: &[PathBuf]) -> Vec<String> {
    let mut failures = Vec::new();
    for path in paths {
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        match catch_unwind(AssertUnwindSafe(|| render(path))) {
            Ok(Ok(())) => {}
            Ok(Err(e)) => failures.push(format!("{name}: {e}")),
            Err(p) => {
                let msg = p
                    .downcast_ref::<String>()
                    .cloned()
                    .or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string()))
                    .unwrap_or_default();
                failures.push(format!("{name}: panic: {msg}"));
            }
        }
    }
    failures
}

#[test]
fn fixtures_render_without_vexflow() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures");
    let mut paths: Vec<PathBuf> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).collect();
    paths.sort();
    let failures = run(&paths);
    assert!(failures.is_empty(), "{failures:#?}");
}

/// Samples that do not get through yet (file name, in backticks, in PORT-PLAN.md under
/// "Known render-flow failures") are reported, not failed.
#[test]
fn samples_render_without_vexflow() {
    let dir = std::env::var("OSMD_TEST_DATA").map(PathBuf::from).unwrap_or_else(|_| {
        PathBuf::from(std::env::var("HOME").unwrap_or_default()).join("repos/reference/osmd-1.9.7/test/data")
    });
    let Ok(entries) = std::fs::read_dir(&dir) else { return };
    let mut paths: Vec<PathBuf> = entries
        .map(|e| e.unwrap().path())
        .filter(|p| matches!(p.extension().and_then(|e| e.to_str()), Some("xml" | "musicxml" | "mxl")))
        .collect();
    paths.sort();
    let plan = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../PORT-PLAN.md")).unwrap();
    let known = plan.split("## Known render-flow failures").nth(1).and_then(|s| s.split("\n## ").next()).unwrap_or("");
    std::panic::set_hook(Box::new(|_| {}));
    let failures = run(&paths);
    let _ = std::panic::take_hook();
    let unexpected: Vec<&String> =
        failures.iter().filter(|f| !known.contains(&format!("`{}`", f.split(':').next().unwrap()))).collect();
    eprintln!("{} of {} samples fail the render flow:\n{}", failures.len(), paths.len(), failures.join("\n"));
    assert!(unexpected.is_empty(), "{unexpected:#?}");
}
