//! Walks each score the way OSMD's cursor does and compares the walk with the golden
//! dump of the original OSMD (`tools/golden/dump.mjs`): the fixtures in `tests/fixtures`
//! against `tests/golden/<score>.json`, and every walk-only golden in
//! `tests/golden/samples/<file>.json` against OSMD's sample score of that name (in
//! `$OSMD_TEST_DATA`, default `~/repos/reference/osmd-1.9.7/test/data`).

use std::path::{Path, PathBuf};

use pauta::common::data_objects::Fraction;
use pauta::musical_score::MusicSheet;
use pauta::open_sheet_music_display::{LoadContent, OpenSheetMusicDisplay};
use serde_json::{Value, json};

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// `Math.round(v * 1e4) / 1e4`.
fn r4(v: f64) -> f64 {
    (v * 1e4 + 0.5).floor() / 1e4
}

fn num(v: f64) -> Value {
    if v.is_finite() && v.fract() == 0.0 && v.abs() < 1e15 { json!(v as i64) } else { json!(v) }
}

fn frac(f: Fraction) -> Value {
    json!({ "s": f.to_string(), "real": num(r4(f.real_value())) })
}

/// The `walk` array of dump.mjs.
fn walk(osmd: &mut OpenSheetMusicDisplay) -> Vec<Value> {
    let (cursor, sheet) = osmd.cursor().expect("loaded");
    cursor.reset(sheet);
    let mut steps = Vec::new();
    let mut step = 0;
    while !cursor.iterator().end_reached() {
        let it = cursor.iterator();
        let notes: Vec<Value> =
            cursor.notes_under_cursor(sheet, None).into_iter().map(|n| note_json(sheet, n)).collect();
        steps.push(json!({
            "step": step,
            "measure": it.current_measure_index(),
            "enrolled": frac(it.current_enrolled_timestamp()),
            "source": frac(it.current_source_timestamp()),
            "notes": notes,
        }));
        cursor.next(sheet);
        step += 1;
    }
    steps
}

fn note_json(sheet: &MusicSheet, n: pauta::musical_score::ix::NoteIx) -> Value {
    let note = sheet.note(n);
    let ve = sheet.voice_entry(note.voice_entry);
    let tie = note.tie.map(|t| if sheet.tie(t).start_note() == n { "start" } else { "continue" });
    let slurs: Vec<&str> = note
        .slurs
        .iter()
        .map(|&s| {
            let slur = sheet.slur(s);
            if slur.start_note == Some(n) {
                "start"
            } else if slur.end_note == Some(n) {
                "end"
            } else {
                "mid"
            }
        })
        .collect();
    let staff = note.parent_staff(sheet).and_then(|s| sheet.staff(s).id_in_music_sheet);
    json!({
        "halfTone": num(note.half_tone),
        "pitch": if note.is_rest() { Value::Null } else { json!(note.pitch.as_ref().map(|p| p.to_string_short(0))) },
        "rest": note.is_rest(),
        "length": frac(note.length),
        "tie": tie,
        "slurs": slurs,
        "grace": ve.is_grace || note.is_grace_note,
        "ornament": ve.ornament_container.as_ref().map(|o| o.get_ornament() as i32),
        "staff": staff,
        "voice": num(sheet.voice(ve.parent_voice).voice_id()),
        "timestamp": frac(ve.timestamp),
    })
}

/// JSON equality with numbers compared as f64.
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => x.as_f64() == y.as_f64(),
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(p, q)| same(p, q)),
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| same(v, w)))
        }
        _ => a == b,
    }
}

/// `None` if equal, else a description of the first differing step.
fn compare(expected: &[Value], actual: &[Value]) -> Option<String> {
    for (i, (e, a)) in expected.iter().zip(actual).enumerate() {
        if !same(e, a) {
            return Some(format!("first difference at step {i}:\n  osmd:  {e}\n  pauta: {a}"));
        }
    }
    if expected.len() != actual.len() {
        return Some(format!("osmd has {} steps, pauta {}", expected.len(), actual.len()));
    }
    None
}

fn load(path: &Path) -> Result<OpenSheetMusicDisplay, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let mut osmd = OpenSheetMusicDisplay::new();
    if path.extension().is_some_and(|e| e == "mxl") {
        osmd.load(LoadContent::Bytes(&bytes), "Untitled Score")?;
    } else {
        osmd.load(LoadContent::Str(&String::from_utf8_lossy(&bytes)), "Untitled Score")?;
    }
    Ok(osmd)
}

/// Loads and walks, turning a panic into an error message.
fn walk_file(path: &Path) -> Result<Vec<Value>, String> {
    let path = path.to_path_buf();
    std::panic::catch_unwind(move || load(&path).map(|mut osmd| walk(&mut osmd))).unwrap_or_else(|p| {
        Err(format!(
            "panic: {}",
            p.downcast_ref::<String>()
                .cloned()
                .or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string()))
                .unwrap_or_default()
        ))
    })
}

fn golden_walk(golden: &Path) -> Vec<Value> {
    let g: Value = serde_json::from_str(&std::fs::read_to_string(golden).unwrap()).unwrap();
    g["walk"].as_array().cloned().unwrap_or_default()
}

#[test]
fn fixtures_walk_like_osmd() {
    let root = workspace_root();
    let mut failures = Vec::new();
    for entry in std::fs::read_dir(root.join("tests/fixtures")).unwrap() {
        let path = entry.unwrap().path();
        let stem = path.file_stem().unwrap().to_string_lossy().to_string();
        let golden = root.join("tests/golden").join(format!("{stem}.json"));
        let actual = walk_file(&path);
        match actual {
            Err(e) => failures.push(format!("{stem}: {e}")),
            Ok(actual) => {
                println!("{stem}: {} steps", actual.len());
                if let Some(d) = compare(&golden_walk(&golden), &actual) {
                    failures.push(format!("{stem}: {d}"));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Runs over whatever walk-only goldens exist. Prints the result per score; fails only
/// for scores not listed as known mismatches in PORT-PLAN.md.
#[test]
fn samples_walk_like_osmd() {
    let root = workspace_root();
    let dir = root.join("tests/golden/samples");
    let Ok(entries) = std::fs::read_dir(&dir) else { return };
    let data = std::env::var("OSMD_TEST_DATA").map(PathBuf::from).unwrap_or_else(|_| {
        PathBuf::from(std::env::var("HOME").unwrap_or_default()).join("repos/reference/osmd-1.9.7/test/data")
    });
    let plan = std::fs::read_to_string(root.join("PORT-PLAN.md")).unwrap_or_default();
    let known =
        plan.split("## Known walk mismatches").nth(1).unwrap_or("").split("\n## ").next().unwrap_or("").to_string();
    let mut goldens: Vec<PathBuf> =
        entries.map(|e| e.unwrap().path()).filter(|p| p.extension().is_some_and(|e| e == "json")).collect();
    goldens.sort();
    let (mut matched, mut total) = (0, 0);
    let mut unexpected = Vec::new();
    for golden in goldens {
        let score = golden.file_stem().unwrap().to_string_lossy().to_string();
        total += 1;
        let result = walk_file(&data.join(&score));
        let diff = match result {
            Err(e) => Some(format!("error: {e}")),
            Ok(actual) => compare(&golden_walk(&golden), &actual),
        };
        match diff {
            None => matched += 1,
            Some(d) => {
                println!("MISMATCH {score}: {d}");
                if !known.contains(&format!("`{score}`")) {
                    unexpected.push(score);
                }
            }
        }
    }
    println!("samples matching: {matched}/{total}");
    assert!(unexpected.is_empty(), "unexpected walk mismatches: {unexpected:?}");
}
