//! Shared by the layout-parity tests: rendering a score as `tools/golden/dump.mjs` does, the
//! box tree in the dump's JSON shape, and the call-stream comparison of M2's golden harness
//! (`crates/pauta-engrave/tests/support/mod.rs`, test-only there, so the comparator is copied:
//! `to_arg`, `same`, `normalize`, `show`).

#![allow(dead_code)]

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};

use pauta::common::data_objects::Fraction;
use pauta::common::js::js_number_to_string;
use pauta::musical_score::graphical::GraphicalMusicSheet;
use pauta::musical_score::graphical::ix::BoundingBoxIx;
use pauta::open_sheet_music_display::osmd_options::{IOSMDOptions, SkyBottomLineBatchCalculatorBackendType};
use pauta::open_sheet_music_display::{LoadContent, OpenSheetMusicDisplay};
use pauta_engrave::recording_context::{Arg, RecordingContext};
use serde_json::{Value, json};

pub fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

pub fn osmd_test_data() -> PathBuf {
    std::env::var("OSMD_TEST_DATA").map(PathBuf::from).unwrap_or_else(|_| {
        PathBuf::from(std::env::var("HOME").unwrap_or_default()).join("repos/reference/osmd-1.9.7/test/data")
    })
}

/// Loads and renders like dump.mjs: container 1200 px, `drawTitle`, `drawComposer`, the Plain
/// skyline backend.
pub fn render(path: &Path) -> Result<OpenSheetMusicDisplay, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    // each dump runs in a fresh page, where `VF.Element.ID` starts at 1000
    pauta_engrave::element::Element::set_next_id(1000);
    let mut osmd = OpenSheetMusicDisplay::new();
    let options = IOSMDOptions {
        draw_title: Some(true),
        draw_composer: Some(true),
        preferred_sky_bottom_line_batch_calculator_backend: Some(SkyBottomLineBatchCalculatorBackendType::Plain),
        ..IOSMDOptions::default()
    };
    osmd.set_options(&options)?;
    osmd.container_width = 1200.0;
    let content = if path.extension().is_some_and(|e| e == "mxl") {
        LoadContent::Bytes(&bytes)
    } else {
        LoadContent::Str(std::str::from_utf8(&bytes).map_err(|e| e.to_string())?)
    };
    osmd.load(content, "Untitled Score")?;
    osmd.render()?;
    Ok(osmd)
}

/// `f()`, with a panic turned into an `Err` carrying its message.
pub fn catching<T>(f: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(r) => r,
        Err(p) => Err(format!(
            "panic: {}",
            p.downcast_ref::<String>()
                .cloned()
                .or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string()))
                .unwrap_or_default()
        )),
    }
}

/// `Math.round(v * 1e4) / 1e4`.
fn r4(v: f64) -> f64 {
    (v * 1e4 + 0.5).floor() / 1e4
}

fn frac(f: Option<Fraction>) -> Value {
    match f {
        Some(f) => json!({ "s": f.to_string(), "real": r4(f.real_value()) }),
        None => Value::Null,
    }
}

fn bx(g: &GraphicalMusicSheet, bb: BoundingBoxIx) -> Value {
    let b = &g.boxes[bb];
    let p = b.absolute_position();
    json!({
        "x": r4(p.x), "y": r4(p.y),
        "l": r4(b.border_left()), "r": r4(b.border_right()), "t": r4(b.border_top()), "b": r4(b.border_bottom()),
    })
}

/// The `pages` array of dump.mjs (default mode).
pub fn pages_json(g: &GraphicalMusicSheet) -> Value {
    let pages: Vec<Value> = g
        .music_pages
        .iter()
        .map(|&page| {
            let systems: Vec<Value> = g[page]
                .music_systems
                .iter()
                .map(|&system| {
                    let lines: Vec<Value> = g[system]
                        .staff_lines
                        .iter()
                        .map(|&line| {
                            let measures: Vec<Value> = g[line]
                                .measures
                                .iter()
                                .map(|&m| {
                                    let entries: Vec<Value> = g[m]
                                        .staff_entries
                                        .iter()
                                        .map(|&se| {
                                            let notes: Vec<Value> = g[se]
                                                .graphical_voice_entries
                                                .iter()
                                                .flat_map(|&gve| g[gve].notes.iter())
                                                .map(|&gn| {
                                                    let note = g.sheet.note(g[gn].source_note);
                                                    json!({
                                                        "halfTone": note.half_tone,
                                                        "rest": note.is_rest(),
                                                        "box": bx(g, g[gn].position_and_shape),
                                                    })
                                                })
                                                .collect();
                                            json!({
                                                "timestamp": frac(g[se].rel_in_measure_timestamp),
                                                "box": bx(g, g[se].position_and_shape),
                                                "notes": notes,
                                            })
                                        })
                                        .collect();
                                    json!({
                                        "number": g[m].measure_number,
                                        "box": bx(g, g[m].position_and_shape),
                                        "staffEntries": entries,
                                    })
                                })
                                .collect();
                            json!({ "box": bx(g, g[line].position_and_shape), "measures": measures })
                        })
                        .collect();
                    json!({ "box": bx(g, g[system].position_and_shape), "staffLines": lines })
                })
                .collect();
            json!({ "box": bx(g, g[page].position_and_shape), "systems": systems })
        })
        .collect();
    Value::Array(pages)
}

pub const BOX_TOLERANCE: f64 = 1e-3;

/// The first difference between the golden `want` and `got` (keys of `want` only, so the
/// `--layout` extras of the sample goldens are ignored where `got` lacks them), as
/// `path: want … got …`. An object's `box` is compared after its children, so the first
/// difference is the innermost one (a page box differs whenever anything inside it does).
pub fn first_json_difference(want: &Value, got: &Value, path: &str) -> Option<String> {
    match (want, got) {
        (Value::Number(w), Value::Number(g)) => {
            let (w, g) = (w.as_f64().unwrap(), g.as_f64().unwrap());
            ((w - g).abs() > BOX_TOLERANCE).then(|| format!("{path}: want {w} got {g}"))
        }
        (Value::Array(w), Value::Array(g)) => {
            for (i, (a, b)) in w.iter().zip(g).enumerate() {
                if let Some(d) = first_json_difference(a, b, &format!("{path}[{i}]")) {
                    return Some(d);
                }
            }
            (w.len() != g.len()).then(|| format!("{path}: want {} entries got {}", w.len(), g.len()))
        }
        (Value::Object(w), Value::Object(g)) => {
            let mut keys: Vec<(&String, &Value)> = w.iter().collect();
            keys.sort_by_key(|(k, _)| k.as_str() == "box");
            for (k, a) in keys {
                match g.get(k) {
                    Some(b) => {
                        if let Some(d) = first_json_difference(a, b, &format!("{path}.{k}")) {
                            return Some(d);
                        }
                    }
                    None if LAYOUT_EXTRAS.contains(&k.as_str()) => {}
                    None => return Some(format!("{path}.{k}: missing")),
                }
            }
            None
        }
        _ => (want != got).then(|| format!("{path}: want {want} got {got}")),
    }
}

/// Keys dump.mjs adds with `--layout`; compared once the port's JSON has them.
const LAYOUT_EXTRAS: &[&str] =
    &["labels", "systemLines", "measureNumberLabels", "skyLine", "bottomLine", "expressions", "widths", "accidental"];

/// How many of the golden's boxes (every `box` object) the port matches, of how many; boxes
/// past the end of a shorter list count as mismatches.
pub fn count_box_matches(want: &Value, got: &Value) -> (usize, usize) {
    match (want, got) {
        (Value::Object(w), _) => {
            let mut r = (0, 0);
            for (k, a) in w {
                let b = got.get(k).unwrap_or(&Value::Null);
                let (m, t) = if k == "box" {
                    (usize::from(first_json_difference(a, b, "").is_none()), 1)
                } else {
                    count_box_matches(a, b)
                };
                r = (r.0 + m, r.1 + t);
            }
            r
        }
        (Value::Array(w), _) => w.iter().enumerate().fold((0, 0), |r, (i, a)| {
            let (m, t) = count_box_matches(a, got.get(i).unwrap_or(&Value::Null));
            (r.0 + m, r.1 + t)
        }),
        _ => (0, 0),
    }
}

/// The first box difference between a golden (`pages`) and the rendered sheet.
pub fn compare_boxes(golden: &Value, g: &GraphicalMusicSheet) -> Option<String> {
    first_json_difference(&golden["pages"], &pages_json(g), "pages")
}

/// The recording contexts `render()` drew the pages into (one backend per page; the default
/// `page_context_factory` records). Takes them out of the drawer.
pub fn record_pages(osmd: &mut OpenSheetMusicDisplay) -> Option<Vec<RecordingContext>> {
    let drawer = osmd.drawer_mut()?;
    let mut pages = Vec::new();
    for backend in &mut drawer.backends {
        let rc = backend.context_mut().as_any_mut().downcast_mut::<RecordingContext>()?;
        pages.push(std::mem::take(rc));
    }
    Some(pages)
}

// ------------------------------------------------------------ call streams (M2's comparator)

pub fn to_arg(v: &Value) -> Arg {
    match v {
        Value::Null => Arg::Null,
        Value::Bool(b) => Arg::Bool(*b),
        Value::Number(n) => Arg::Num(n.as_f64().expect("finite")),
        Value::String(s) => Arg::Str(s.clone()),
        Value::Array(a) => Arg::Arr(a.iter().map(to_arg).collect()),
        Value::Object(o) => Arg::Obj(o.iter().map(|(k, v)| (k.clone(), to_arg(v))).collect()),
    }
}

pub const CALL_TOLERANCE: f64 = 1e-2;

pub fn same(a: &Arg, b: &Arg) -> bool {
    match (a, b) {
        (Arg::Num(x), Arg::Num(y)) => (x - y).abs() <= CALL_TOLERANCE,
        (Arg::Arr(x), Arg::Arr(y)) => x.len() == y.len() && x.iter().zip(y).all(|(a, b)| same(a, b)),
        (Arg::Obj(x), Arg::Obj(y)) => {
            let keys: Vec<&String> = x.iter().map(|(k, _)| k).chain(y.iter().map(|(k, _)| k)).collect();
            keys.into_iter().all(|k| {
                let get =
                    |o: &Vec<(String, Arg)>| o.iter().find(|(kk, _)| kk == k).map_or(Arg::Null, |(_, v)| v.clone());
                same(&get(x), &get(y))
            })
        }
        _ => a == b,
    }
}

/// Trailing `null` arguments trimmed; `closeGroup` arguments dropped; a number given to
/// `fillText` as its string (as in M2's harness).
pub fn normalize(name: &str, args: &[Arg]) -> (String, Vec<Arg>) {
    let mut args = if name == "closeGroup" { Vec::new() } else { args.to_vec() };
    if name == "fillText"
        && let Some(Arg::Num(n)) = args.first()
    {
        args[0] = Arg::Str(js_number_to_string(*n));
    }
    while args.last() == Some(&Arg::Null) {
        args.pop();
    }
    (name.to_string(), args)
}

pub fn show(c: &(String, Vec<Arg>)) -> String {
    let args: Vec<String> = c.1.iter().map(show_arg).collect();
    format!("[{:?}, {}]", c.0, args.join(", "))
}

pub fn show_arg(a: &Arg) -> String {
    match a {
        Arg::Null => "null".into(),
        Arg::Bool(b) => b.to_string(),
        Arg::Num(n) => n.to_string(),
        Arg::Str(s) => format!("{s:?}"),
        Arg::Arr(a) => format!("[{}]", a.iter().map(show_arg).collect::<Vec<_>>().join(", ")),
        Arg::Obj(o) => {
            format!("{{{}}}", o.iter().map(|(k, v)| format!("{k}: {}", show_arg(v))).collect::<Vec<_>>().join(", "))
        }
    }
}

/// The first difference between OSMD's per-page call streams (`golden["calls"]`) and the
/// port's recordings: strings and order exact, numbers within 1e-2 px.
pub fn compare_calls(golden: &Value, pages: &[RecordingContext]) -> Option<String> {
    let want_pages = golden["calls"].as_array().expect("calls");
    if want_pages.len() != pages.len() {
        return Some(format!("want {} page(s) got {}", want_pages.len(), pages.len()));
    }
    for (p, (want, ctx)) in want_pages.iter().zip(pages).enumerate() {
        let want: Vec<(String, Vec<Arg>)> = want
            .as_array()
            .expect("page calls")
            .iter()
            .map(|c| {
                let c = c.as_array().expect("call");
                let args: Vec<Arg> = c[1..].iter().map(to_arg).collect();
                normalize(c[0].as_str().expect("name"), &args)
            })
            .collect();
        let got: Vec<(String, Vec<Arg>)> = ctx.calls.iter().map(|c| normalize(&c.name, &c.args)).collect();
        for i in 0..want.len().max(got.len()) {
            match (want.get(i), got.get(i)) {
                (Some(w), Some(g))
                    if w.0 == g.0 && w.1.len() == g.1.len() && w.1.iter().zip(&g.1).all(|(a, b)| same(a, b)) => {}
                (w, g) => {
                    return Some(format!(
                        "page {p} call {i} of {}/{}: want {} got {}",
                        want.len(),
                        got.len(),
                        w.map_or("(none)".into(), show),
                        g.map_or("(none)".into(), show)
                    ));
                }
            }
        }
    }
    None
}

/// File names listed in backticks under `## <section>` in PORT-PLAN.md.
pub fn known_in_port_plan(section: &str) -> String {
    let plan = std::fs::read_to_string(workspace_root().join("PORT-PLAN.md")).unwrap_or_default();
    plan.split(&format!("## {section}")).nth(1).and_then(|s| s.split("\n## ").next()).unwrap_or("").to_string()
}
