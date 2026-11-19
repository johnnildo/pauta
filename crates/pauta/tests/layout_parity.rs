//! Layout parity with the original OSMD (`tools/golden/dump.mjs`):
//!
//! - the fixtures in `tests/fixtures`: boxes of pages, systems, staff lines, measures, staff
//!   entries and notes against `tests/golden/<fixture>.json` (1e-3 units), and the per-page
//!   drawing-call streams against `tests/golden/calls/<fixture>.musicxml.json` (strings and order
//!   exact, numbers within 1e-2 px);
//! - every OSMD sample with a gitignored golden in `tests/golden/samples-full/<file>.json`
//!   (boxes) and `tests/golden/samples-calls/<file>.json` (calls), the scores read from
//!   `$OSMD_TEST_DATA` (default `~/repos/reference/osmd-1.9.7/test/data`). A sample that differs
//!   fails the test unless its file name is listed (in backticks) under "Known layout
//!   mismatches" in PORT-PLAN.md. Regenerate the sample goldens with the commands there.

mod support;

use std::path::PathBuf;

use serde_json::Value;
use support::*;

const FIXTURES: &[&str] = &["chords-score", "ornaments-score", "test-score", "ties-score"];

fn read_json(path: &std::path::Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display())))
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn fixture(name: &str) -> PathBuf {
    workspace_root().join(format!("tests/fixtures/{name}.musicxml"))
}

#[test]
#[ignore = "phase B: the VexFlow layer (measure widths, formatting) is not ported yet"]
fn fixture_boxes_match_osmd() {
    let mut failures = Vec::new();
    for &name in FIXTURES {
        let golden = read_json(&workspace_root().join(format!("tests/golden/{name}.json")));
        let r = catching(|| {
            let osmd = render(&fixture(name))?;
            let g = osmd.graphic_sheet().expect("rendered");
            let (m, t) = count_box_matches(&golden["pages"], &pages_json(g));
            eprintln!("{name}: {m}/{t} boxes match");
            Ok(compare_boxes(&golden, g))
        });
        match r {
            Ok(None) => {}
            Ok(Some(d)) => failures.push(format!("{name}: {d}")),
            Err(e) => failures.push(format!("{name}: {e}")),
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
#[ignore = "phase B: needs the drawer entry point (support::record_pages)"]
fn fixture_calls_match_osmd() {
    let mut failures = Vec::new();
    for &name in FIXTURES {
        let golden = read_json(&workspace_root().join(format!("tests/golden/calls/{name}.musicxml.json")));
        let r = catching(|| {
            let mut osmd = render(&fixture(name))?;
            let pages = record_pages(&mut osmd).ok_or("no drawer entry point")?;
            Ok(compare_calls(&golden, &pages))
        });
        match r {
            Ok(None) => {}
            Ok(Some(d)) => failures.push(format!("{name}: {d}")),
            Err(e) => failures.push(format!("{name}: {e}")),
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// Per sample: `Ok(())` or the first difference (boxes first, then calls).
fn check_sample(file: &str, full: &Value, calls: Option<&Value>) -> Result<(), String> {
    let mut osmd = render(&osmd_test_data().join(file))?;
    if let Some(d) = compare_boxes(full, osmd.graphic_sheet().expect("rendered")) {
        return Err(format!("boxes: {d}"));
    }
    if let Some(calls) = calls {
        let pages = record_pages(&mut osmd).ok_or("calls: no drawer entry point")?;
        if let Some(d) = compare_calls(calls, &pages) {
            return Err(format!("calls: {d}"));
        }
    }
    Ok(())
}

#[test]
#[ignore = "phase B: the VexFlow layer is not ported yet; run with --ignored for the numbers"]
fn samples_match_osmd() {
    let full_dir = workspace_root().join("tests/golden/samples-full");
    let calls_dir = workspace_root().join("tests/golden/samples-calls");
    let Ok(entries) = std::fs::read_dir(&full_dir) else { return };
    let mut files: Vec<String> = entries
        .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
        .filter_map(|n| n.strip_suffix(".json").map(str::to_string))
        .collect();
    files.sort();
    let known = known_in_port_plan("Known layout mismatches");
    std::panic::set_hook(Box::new(|_| {}));
    let (mut boxes_ok, mut calls_ok, mut failures, mut unexpected) = (0, 0, Vec::new(), Vec::new());
    for file in &files {
        let full = read_json(&full_dir.join(format!("{file}.json")));
        let calls_path = calls_dir.join(format!("{file}.json"));
        let calls = calls_path.exists().then(|| read_json(&calls_path));
        let r = catching(|| check_sample(file, &full, calls.as_ref()));
        match &r {
            Ok(()) => {
                boxes_ok += 1;
                calls_ok += 1;
            }
            Err(e) if e.starts_with("calls:") => boxes_ok += 1,
            Err(_) => {}
        }
        if let Err(e) = r {
            if !known.contains(&format!("`{file}`")) {
                unexpected.push(file.clone());
            }
            failures.push(format!("{file}: {e}"));
        }
    }
    let _ = std::panic::take_hook();
    eprintln!("{} samples: boxes match {boxes_ok}, calls match {calls_ok}\n{}", files.len(), failures.join("\n"));
    assert!(unexpected.is_empty(), "unexpected mismatches: {unexpected:#?}");
}
