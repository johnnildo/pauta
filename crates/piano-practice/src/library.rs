//! The piece library: MusicXML and MXL files copied into one folder
//! (`~/.local/share/piano-practice/library/` on Linux), listed by composer and title as the
//! files give them. Import checks that pauta can load a file and skips one already there (same
//! content).

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

use pauta::score::{Score, ScoreOptions};

const EXTENSIONS: [&str; 3] = ["musicxml", "xml", "mxl"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Piece {
    /// The file in the library folder.
    pub path: PathBuf,
    /// `work-title`, else `movement-title`, else the file name.
    pub title: String,
    /// The `creator type="composer"`; empty when the file has none.
    pub composer: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Imported {
    Added(Piece),
    /// The library has a file with the same content already.
    Duplicate { file: PathBuf, existing: PathBuf },
    Failed { file: PathBuf, error: String },
}

#[derive(Clone, Debug)]
pub struct Library {
    dir: PathBuf,
}

impl Library {
    /// A library in `dir`, created when the first piece is imported.
    pub fn new(dir: PathBuf) -> Library {
        Library { dir }
    }

    /// `dirs::data_dir()/piano-practice/library`.
    pub fn default_dir() -> Option<PathBuf> {
        dirs::data_dir().map(|d| d.join("piano-practice").join("library"))
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Where the last bar reached in each piece is kept (`progress::Progress`).
    pub fn progress_file(&self) -> PathBuf {
        self.dir.join("progress.json")
    }

    /// Whether `path` is a piece in this library.
    pub fn contains(&self, path: &Path) -> bool {
        path.parent() == Some(self.dir.as_path())
    }

    fn files(&self) -> Vec<PathBuf> {
        let Ok(entries) = std::fs::read_dir(&self.dir) else { return Vec::new() };
        let mut files: Vec<PathBuf> = entries.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| is_score_file(p)).collect();
        files.sort();
        files
    }

    /// The pieces, by composer then title (ignoring case).
    pub fn pieces(&self) -> Vec<Piece> {
        let mut pieces: Vec<Piece> = self.files().into_iter().map(|path| piece_of(&path)).collect();
        pieces.sort_by_cached_key(|p| (p.composer.to_lowercase(), p.title.to_lowercase(), p.path.clone()));
        pieces
    }

    /// Copies the files into the library, each if pauta loads it and the library does not have
    /// it already (also among `files`).
    pub fn import(&self, files: &[PathBuf]) -> Vec<Imported> {
        let mut known: Vec<(u64, PathBuf)> =
            self.files().into_iter().filter_map(|p| Some((content_hash(&std::fs::read(&p).ok()?), p))).collect();
        files
            .iter()
            .map(|file| {
                let failed = |error: String| Imported::Failed { file: file.clone(), error };
                let bytes = match std::fs::read(file) {
                    Ok(b) => b,
                    Err(e) => return failed(e.to_string()),
                };
                let hash = content_hash(&bytes);
                if let Some((_, existing)) = known.iter().find(|(h, _)| *h == hash) {
                    return Imported::Duplicate { file: file.clone(), existing: existing.clone() };
                }
                if !is_score_file(file) {
                    return failed("not a .musicxml, .xml or .mxl file".to_string());
                }
                if let Err(e) = Score::load(&bytes, &ScoreOptions::default()) {
                    return failed(e);
                }
                if let Err(e) = std::fs::create_dir_all(&self.dir) {
                    return failed(format!("{}: {e}", self.dir.display()));
                }
                let target = self.free_name(file);
                if let Err(e) = std::fs::write(&target, &bytes) {
                    return failed(format!("{}: {e}", target.display()));
                }
                known.push((hash, target.clone()));
                Imported::Added(piece_of(&target))
            })
            .collect()
    }

    /// Deletes a piece's file from the library folder (only from there).
    pub fn remove(&self, path: &Path) -> std::io::Result<()> {
        if path.parent() != Some(self.dir.as_path()) {
            return Err(std::io::Error::other(format!("{} is not in the library", path.display())));
        }
        std::fs::remove_file(path)
    }

    /// The file's name in the library, numbered when another file has it.
    fn free_name(&self, file: &Path) -> PathBuf {
        let stem = file.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "piece".to_string());
        let ext = file.extension().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default();
        let mut n = 1;
        loop {
            let name = if n == 1 { format!("{stem}.{ext}") } else { format!("{stem}-{n}.{ext}") };
            let target = self.dir.join(name);
            if !target.exists() {
                return target;
            }
            n += 1;
        }
    }
}

fn is_score_file(path: &Path) -> bool {
    path.is_file()
        && path.extension().is_some_and(|e| EXTENSIONS.iter().any(|x| e.eq_ignore_ascii_case(x)))
}

fn content_hash(bytes: &[u8]) -> u64 {
    let mut h = DefaultHasher::new();
    bytes.hash(&mut h);
    h.finish()
}

/// Title and composer from the file's MusicXML, the file name for a missing title.
pub fn piece_of(path: &Path) -> Piece {
    let xml = std::fs::read(path).ok().and_then(|bytes| {
        if bytes.starts_with(b"PK") {
            pauta::common::file_io::mxl::mxl_to_xml_string(&bytes).ok()
        } else {
            String::from_utf8(bytes).ok()
        }
    });
    let xml = xml.as_deref().unwrap_or("");
    let title = element_text(xml, "<work-title")
        .or_else(|| element_text(xml, "<movement-title"))
        .unwrap_or_else(|| path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default());
    let composer = creator(xml, "composer").unwrap_or_default();
    Piece { path: path.to_path_buf(), title, composer }
}

/// The text of the first element starting with `open` (`<work-title`), whitespace collapsed.
fn element_text(xml: &str, open: &str) -> Option<String> {
    let start = xml.find(open)?;
    let rest = &xml[start..];
    let gt = rest.find('>')?;
    if rest[..gt].ends_with('/') {
        return None;
    }
    let body = &rest[gt + 1..];
    let text = unescape(&body[..body.find('<')?]);
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    (!text.is_empty()).then_some(text)
}

/// The text of the `<creator type="...">` of this type.
fn creator(xml: &str, kind: &str) -> Option<String> {
    let mut from = 0;
    while let Some(i) = xml[from..].find("<creator") {
        let start = from + i;
        let tag_end = start + xml[start..].find('>')?;
        let tag = &xml[start..tag_end];
        if tag.contains(&format!("type=\"{kind}\"")) || tag.contains(&format!("type='{kind}'")) {
            return element_text(&xml[start..], "<creator");
        }
        from = tag_end;
    }
    None
}

/// The five XML entities and numeric character references.
fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let Some(end) = rest.find(';') else { break };
        let entity = &rest[1..end];
        let decoded = match entity {
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "amp" => Some('&'),
            _ => entity
                .strip_prefix("#x")
                .map(|h| u32::from_str_radix(h, 16))
                .or_else(|| entity.strip_prefix('#').map(str::parse::<u32>))
                .and_then(Result::ok)
                .and_then(char::from_u32),
        };
        match decoded {
            Some(c) => {
                out.push(c);
                rest = &rest[end + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}
