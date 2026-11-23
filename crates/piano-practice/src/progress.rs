//! Where each piece was left, when, and how far it has been played ([`PieceStats`]), kept in a
//! small JSON file in the library folder (`progress.json`, which the library does not list),
//! keyed by a hash of the piece's file content, so a piece keeps its place when renamed or
//! imported again.
//!
//! ```text
//! { "pieces": { "9f3c...": { "last_bar": 17, "last_practised": 1795466186000, "full_runs": 3,
//!                            "best_ms": 252900, "best_wrong": 2, "furthest_pct": 100 } } }
//! ```

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Datelike, Local};
use serde_json::{Map, Value, json};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PieceStats {
    /// The printed number of the last bar reached.
    pub last_bar: Option<i64>,
    /// When it was last opened from the library, Unix milliseconds.
    pub last_practised: Option<i64>,
    /// Runs from the first bar to the end without jumping forward (`run::RunTracker`).
    pub full_runs: u32,
    /// The fastest full run, and its wrong attempts.
    pub best_ms: Option<u64>,
    pub best_wrong: Option<u32>,
    /// The furthest point played, in percent of the bars.
    pub furthest_pct: Option<u32>,
}

#[derive(Clone, Debug)]
pub struct Progress {
    file: PathBuf,
    pieces: BTreeMap<String, PieceStats>,
}

impl Progress {
    /// The progress kept in `file`; empty when it does not exist or does not parse.
    pub fn load(file: PathBuf) -> Progress {
        let mut entries = BTreeMap::new();
        let value: Option<Value> = std::fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok());
        if let Some(pieces) = value.as_ref().and_then(|v| v.get("pieces")).and_then(Value::as_object) {
            for (key, piece) in pieces {
                let u32_of = |name: &str| piece.get(name).and_then(Value::as_u64).and_then(|n| u32::try_from(n).ok());
                let entry = PieceStats {
                    last_bar: piece.get("last_bar").and_then(Value::as_i64),
                    last_practised: piece.get("last_practised").and_then(Value::as_i64),
                    full_runs: u32_of("full_runs").unwrap_or(0),
                    best_ms: piece.get("best_ms").and_then(Value::as_u64),
                    best_wrong: u32_of("best_wrong"),
                    furthest_pct: u32_of("furthest_pct"),
                };
                if entry != PieceStats::default() {
                    entries.insert(key.clone(), entry);
                }
            }
        }
        Progress { file, pieces: entries }
    }

    pub fn file(&self) -> &Path {
        &self.file
    }

    /// The last bar reached in the piece with this [`piece_key`].
    pub fn last_bar(&self, key: &str) -> Option<i64> {
        self.pieces.get(key).and_then(|e| e.last_bar)
    }

    /// When the piece with this [`piece_key`] was last practised, in Unix milliseconds.
    pub fn last_practised(&self, key: &str) -> Option<i64> {
        self.pieces.get(key).and_then(|e| e.last_practised)
    }

    /// Records the last bar reached in a piece and writes the file when it changed.
    pub fn set_last_bar(&mut self, key: &str, bar: i64) -> std::io::Result<()> {
        self.update(key, |e| e.last_bar = Some(bar))
    }

    /// Records when a piece was practised (Unix milliseconds) and writes the file.
    pub fn set_last_practised(&mut self, key: &str, at: i64) -> std::io::Result<()> {
        self.update(key, |e| e.last_practised = Some(at))
    }

    /// Everything kept about the piece with this [`piece_key`].
    pub fn stats(&self, key: &str) -> PieceStats {
        self.pieces.get(key).copied().unwrap_or_default()
    }

    /// Counts a full run of `ms` with `wrong` wrong attempts, the best when it is the fastest.
    pub fn record_full_run(&mut self, key: &str, ms: u64, wrong: u32) -> std::io::Result<()> {
        self.update(key, |e| {
            e.full_runs += 1;
            if e.best_ms.is_none_or(|best| ms < best) {
                e.best_ms = Some(ms);
                e.best_wrong = Some(wrong);
            }
        })
    }

    /// Records that playing got to `percent` of the piece, when further than before.
    pub fn record_furthest(&mut self, key: &str, percent: u32) -> std::io::Result<()> {
        self.update(key, |e| e.furthest_pct = e.furthest_pct.max(Some(percent)))
    }

    fn update(&mut self, key: &str, change: impl FnOnce(&mut PieceStats)) -> std::io::Result<()> {
        let entry = self.pieces.entry(key.to_string()).or_default();
        let before = *entry;
        change(entry);
        if *entry == before {
            return Ok(());
        }
        self.save()
    }

    fn save(&self) -> std::io::Result<()> {
        let pieces: Map<String, Value> = self
            .pieces
            .iter()
            .map(|(k, e)| {
                let mut o = Map::new();
                if let Some(bar) = e.last_bar {
                    o.insert("last_bar".into(), json!(bar));
                }
                if let Some(at) = e.last_practised {
                    o.insert("last_practised".into(), json!(at));
                }
                if e.full_runs > 0 {
                    o.insert("full_runs".into(), json!(e.full_runs));
                }
                if let Some(ms) = e.best_ms {
                    o.insert("best_ms".into(), json!(ms));
                }
                if let Some(wrong) = e.best_wrong {
                    o.insert("best_wrong".into(), json!(wrong));
                }
                if let Some(pct) = e.furthest_pct {
                    o.insert("furthest_pct".into(), json!(pct));
                }
                (k.clone(), Value::Object(o))
            })
            .collect();
        let text = serde_json::to_string_pretty(&json!({ "pieces": pieces })).map_err(std::io::Error::other)?;
        if let Some(dir) = self.file.parent() {
            std::fs::create_dir_all(dir)?;
        }
        // write, then rename over the old file, so a power cut leaves one of the two whole
        let tmp = self.file.with_extension("json.tmp");
        std::fs::write(&tmp, text)?;
        std::fs::rename(&tmp, &self.file)
    }
}

/// When a piece was practised, from `now`'s side: "today", "yesterday", "3 days ago", then the
/// date ("12 Nov", with the year when it is not this one).
pub fn when_label(then: DateTime<Local>, now: DateTime<Local>) -> String {
    let days = (now.date_naive() - then.date_naive()).num_days();
    match days {
        ..=0 => "today".to_string(),
        1 => "yesterday".to_string(),
        2..=6 => format!("{days} days ago"),
        _ if then.year() == now.year() => then.format("%-d %b").to_string(),
        _ => then.format("%-d %b %Y").to_string(),
    }
}

/// FNV-1a over the file's bytes, as hex: stable across Rust versions, unlike `DefaultHasher`.
pub fn piece_key(path: &Path) -> Option<String> {
    let bytes = std::fs::read(path).ok()?;
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    Some(format!("{h:016x}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn at(y: i32, m: u32, d: u32, h: u32) -> DateTime<Local> {
        Local.with_ymd_and_hms(y, m, d, h, 0, 0).unwrap()
    }

    #[test]
    fn when_labels() {
        let now = at(2026, 11, 23, 9);
        assert_eq!(when_label(at(2026, 11, 23, 1), now), "today");
        assert_eq!(when_label(at(2026, 11, 22, 23), now), "yesterday");
        assert_eq!(when_label(at(2026, 11, 20, 12), now), "3 days ago");
        assert_eq!(when_label(at(2026, 11, 2, 12), now), "2 Nov");
        assert_eq!(when_label(at(2025, 12, 30, 12), now), "30 Dec 2025");
    }

    #[test]
    fn keeps_bar_and_time_and_reads_old_files() {
        let dir = std::env::temp_dir().join(format!("piano-practice-progress-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("progress.json");
        std::fs::write(&file, r#"{ "pieces": { "old": { "last_bar": 26 } } }"#).unwrap();
        let mut p = Progress::load(file.clone());
        assert_eq!((p.last_bar("old"), p.last_practised("old")), (Some(26), None));
        p.set_last_practised("new", 100).unwrap();
        p.set_last_bar("old", 27).unwrap();
        let p = Progress::load(file);
        assert_eq!((p.last_bar("old"), p.last_practised("old")), (Some(27), None));
        assert_eq!((p.last_bar("new"), p.last_practised("new")), (None, Some(100)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn full_runs_keep_the_fastest_and_furthest_only_grows() {
        let dir = std::env::temp_dir().join(format!("piano-practice-runs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let file = dir.join("progress.json");
        let mut p = Progress::load(file.clone());
        p.record_furthest("k", 40).unwrap();
        p.record_furthest("k", 20).unwrap();
        p.record_full_run("k", 300_000, 5).unwrap();
        p.record_full_run("k", 250_000, 2).unwrap();
        p.record_full_run("k", 280_000, 0).unwrap();
        let s = Progress::load(file).stats("k");
        assert_eq!((s.full_runs, s.best_ms, s.best_wrong, s.furthest_pct), (3, Some(250_000), Some(2), Some(40)));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
