//! Where each piece was left: the printed number of the last bar reached, kept in a small JSON
//! file in the library folder (`progress.json`, which the library does not list), keyed by a hash
//! of the piece's file content, so a piece keeps its place when renamed or imported again.
//!
//! ```text
//! { "pieces": { "9f3c...": { "last_bar": 17 } } }
//! ```

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

#[derive(Clone, Debug)]
pub struct Progress {
    file: PathBuf,
    last_bars: BTreeMap<String, i64>,
}

impl Progress {
    /// The progress kept in `file`; empty when it does not exist or does not parse.
    pub fn load(file: PathBuf) -> Progress {
        let mut last_bars = BTreeMap::new();
        let value: Option<Value> = std::fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok());
        if let Some(pieces) = value.as_ref().and_then(|v| v.get("pieces")).and_then(Value::as_object) {
            for (key, piece) in pieces {
                if let Some(bar) = piece.get("last_bar").and_then(Value::as_i64) {
                    last_bars.insert(key.clone(), bar);
                }
            }
        }
        Progress { file, last_bars }
    }

    pub fn file(&self) -> &Path {
        &self.file
    }

    /// The last bar reached in the piece with this [`piece_key`].
    pub fn last_bar(&self, key: &str) -> Option<i64> {
        self.last_bars.get(key).copied()
    }

    /// Records the last bar reached in a piece and writes the file when it changed.
    pub fn set_last_bar(&mut self, key: &str, bar: i64) -> std::io::Result<()> {
        if self.last_bars.get(key) == Some(&bar) {
            return Ok(());
        }
        self.last_bars.insert(key.to_string(), bar);
        self.save()
    }

    fn save(&self) -> std::io::Result<()> {
        let pieces: Map<String, Value> =
            self.last_bars.iter().map(|(k, &bar)| (k.clone(), json!({ "last_bar": bar }))).collect();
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
