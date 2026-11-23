//! The debug log, `debug.log` in the platform config dir (`~/.config/piano-practice/` on Linux),
//! in the TS app's line format: `HH:MM:SS.mmm message`, UTC as the TS `toISOString()` gives it.
//! Every line except `[midi]` ones is echoed to stderr, as the TS main process did on stdout.
//!
//! DIVERGENCE: TS truncates the file at every launch, which lost the sessions where its bugs
//! happened. This log appends, with a session header, and rotates to `debug.log.1` past
//! [`ROTATE_BYTES`].

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

pub const ROTATE_BYTES: u64 = 5 * 1024 * 1024;

struct Log {
    path: PathBuf,
    file: File,
    bytes: u64,
    echo: bool,
}

static LOG: Mutex<Option<Log>> = Mutex::new(None);

/// `~/.config/piano-practice/debug.log` or the platform's equivalent.
pub fn default_path() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("piano-practice").join("debug.log"))
}

fn open(path: &Path) -> std::io::Result<(File, u64)> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let file = OpenOptions::new().create(true).append(true).open(path)?;
    let bytes = file.metadata()?.len();
    Ok((file, bytes))
}

fn rotated(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".1");
    PathBuf::from(name)
}

/// Opens the log for appending (rotating it first if it is too big) and writes the session
/// header. `echo` copies lines to stderr.
pub fn init(path: &Path, echo: bool) -> std::io::Result<()> {
    let (mut file, mut bytes) = open(path)?;
    if bytes > ROTATE_BYTES {
        drop(file);
        std::fs::rename(path, rotated(path))?;
        (file, bytes) = open(path)?;
    }
    *LOG.lock().unwrap_or_else(|e| e.into_inner()) = Some(Log { path: path.to_path_buf(), file, bytes, echo });
    line(&format!("--- Session {} (piano-practice {}) ---", iso_utc(SystemTime::now()), env!("CARGO_PKG_VERSION")));
    Ok(())
}

/// Writes one line, prefixed with the time. Does nothing before [`init`].
pub fn line(message: &str) {
    let mut guard = LOG.lock().unwrap_or_else(|e| e.into_inner());
    let Some(log) = guard.as_mut() else { return };
    let text = if message.starts_with("--- ") {
        format!("{message}\n")
    } else {
        format!("{} {message}\n", time_of_day(SystemTime::now()))
    };
    if log.echo && !message.starts_with("[midi]") {
        eprint!("{text}");
    }
    if log.file.write_all(text.as_bytes()).is_ok() {
        log.bytes += text.len() as u64;
    }
    if log.bytes > ROTATE_BYTES {
        let _ = log.file.flush();
        if std::fs::rename(&log.path, rotated(&log.path)).is_ok()
            && let Ok((file, bytes)) = open(&log.path)
        {
            log.file = file;
            log.bytes = bytes;
        }
    }
}

/// The log file, once [`init`] opened it.
pub fn path() -> Option<PathBuf> {
    LOG.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map(|l| l.path.clone())
}

fn split(t: SystemTime) -> (u64, u64) {
    let d = t.duration_since(UNIX_EPOCH).unwrap_or_default();
    (d.as_secs(), u64::from(d.subsec_millis()))
}

/// `HH:MM:SS.mmm`, UTC.
pub fn time_of_day(t: SystemTime) -> String {
    let (secs, ms) = split(t);
    let s = secs % 86400;
    format!("{:02}:{:02}:{:02}.{ms:03}", s / 3600, s / 60 % 60, s % 60)
}

/// `2026-11-22T13:05:09.042Z`.
pub fn iso_utc(t: SystemTime) -> String {
    let (secs, _) = split(t);
    // civil-from-days (Howard Hinnant)
    let z = (secs / 86400) as i64 + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}T{}Z", time_of_day(t))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn formats_utc_times() {
        let t = UNIX_EPOCH + Duration::from_millis(1_795_352_709_042);
        assert_eq!(iso_utc(t), "2026-11-22T13:05:09.042Z");
        assert_eq!(time_of_day(t), "13:05:09.042");
        assert_eq!(iso_utc(UNIX_EPOCH + Duration::from_secs(951_782_400)), "2000-02-29T00:00:00.000Z");
    }

    /// One test for the global log: appends across sessions, rotates past the limit.
    #[test]
    fn appends_with_a_header_and_rotates() {
        let dir = std::env::temp_dir().join(format!("piano-practice-log-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("sub").join("debug.log");
        init(&path, false).unwrap();
        line("[app] first");
        init(&path, false).unwrap();
        line("[midi] ON  C4 (60) vel=64");
        let text = std::fs::read_to_string(&path).unwrap();
        assert_eq!(text.matches("--- Session ").count(), 2, "{text}");
        assert!(text.contains(" [app] first\n") && text.contains(" [midi] ON  C4 (60) vel=64\n"), "{text}");

        let big = "x".repeat(1024);
        for _ in 0..(ROTATE_BYTES / 1024 + 2) {
            line(&big);
        }
        let old = std::fs::metadata(rotated(&path)).unwrap().len();
        assert!(old > ROTATE_BYTES, "{old}");
        assert!(std::fs::metadata(&path).unwrap().len() < 256 * 1024, "a fresh file after the rotation");
        assert!(std::fs::read_to_string(rotated(&path)).unwrap().contains("[app] first"));
        *LOG.lock().unwrap() = None;
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
