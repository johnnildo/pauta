//! Where each piece was left and when: the printed number of the last bar reached and the time
//! it was last opened from the library (Unix milliseconds), kept in a small JSON file in the library
//! folder (`progress.json`, which the library does not list), keyed by a hash of the piece's file
//! content, so a piece keeps its place when renamed or imported again.
//!
//! ```text
//! { "pieces": { "9f3c...": { "last_bar": 17, "last_practised": 1795466186000 } } }
//! ```

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Datelike, Local};
use serde_json::{Map, Value, json};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Entry {
    last_bar: Option<i64>,
    last_practised: Option<i64>,
}

#[derive(Clone, Debug)]
pub struct Progress {
    file: PathBuf,
    pieces: BTreeMap<String, Entry>,
}

impl Progress {
    /// The progress kept in `file`; empty when it does not exist or does not parse.
    pub fn load(file: PathBuf) -> Progress {
        let mut entries = BTreeMap::new();
        let value: Option<Value> = std::fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok());
        if let Some(pieces) = value.as_ref().and_then(|v| v.get("pieces")).and_then(Value::as_object) {
            for (key, piece) in pieces {
                let entry = Entry {
                    last_bar: piece.get("last_bar").and_then(Value::as_i64),
                    last_practised: piece.get("last_practised").and_then(Value::as_i64),
                };
                if entry != Entry::default() {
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

    fn update(&mut self, key: &str, change: impl FnOnce(&mut Entry)) -> std::io::Result<()> {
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
}
