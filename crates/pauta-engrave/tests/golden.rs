//! Runs every golden case of `tests/golden/vexflow/` (from `tools/golden/vexflow.mjs`) against
//! the port and compares the render-context call streams and probes.
//!
//! Cases using ops the interpreter (tests/support) does not know yet count as unsupported; the
//! test fails only on mismatches in fully supported cases. See the summary with
//! `cargo test -p pauta-engrave --test golden -- --nocapture`; set `GOLDEN_FILTER` to run the
//! cases whose name contains it.

mod support;

use std::path::Path;

use support::Outcome;

#[test]
fn vexflow_goldens() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/golden/vexflow");
    let filter = std::env::var("GOLDEN_FILTER").unwrap_or_default();
    let mut files: Vec<_> = std::fs::read_dir(&dir)
        .expect("tests/golden/vexflow")
        .map(|e| e.expect("dir entry").path())
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .filter(|p| p.file_stem().is_some_and(|s| s.to_string_lossy().contains(&filter)))
        .collect();
    files.sort();

    let (mut matched, mut mismatched, mut unsupported) = (Vec::new(), Vec::new(), Vec::new());
    for path in &files {
        let golden: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(path).expect("read golden")).expect("golden json");
        let name = golden["name"].as_str().unwrap_or_default().to_string();
        match support::check_case(&golden) {
            Outcome::Matched => matched.push(name),
            Outcome::Mismatched(why) => mismatched.push(format!("{name}: {why}")),
            Outcome::Unsupported(why) => unsupported.push(format!("{name}: {why}")),
        }
    }

    println!("golden cases: {} matched, {} mismatched, {} unsupported", matched.len(), mismatched.len(), unsupported.len());
    for m in &mismatched {
        println!("  MISMATCH {m}");
    }
    for u in &unsupported {
        println!("  unsupported {u}");
    }
    assert!(mismatched.is_empty(), "{} golden case(s) mismatched:\n{}", mismatched.len(), mismatched.join("\n"));
}
