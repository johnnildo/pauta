//! The piece library in a temporary folder: import (load check, duplicates), the list and its
//! order, titles and composers from the MusicXML, removal.

use std::path::PathBuf;

use piano_practice::library::{Imported, Library, piece_of};

fn fixture(name: &str) -> PathBuf {
    let own = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("tests/fixtures/{name}.musicxml"));
    if own.exists() {
        return own;
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("../../tests/fixtures/{name}.musicxml"))
}

/// A fresh folder under the system temp dir, removed when dropped.
struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("piano-practice-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }

    fn write(&self, name: &str, text: &str) -> PathBuf {
        let path = self.0.join(name);
        std::fs::write(&path, text).unwrap();
        path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn names(paths: impl IntoIterator<Item = PathBuf>) -> Vec<String> {
    paths.into_iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect()
}

#[test]
fn import_list_and_remove() {
    let tmp = TempDir::new("library");
    let library = Library::new(tmp.0.join("library"));
    assert!(library.pieces().is_empty(), "a missing folder is an empty library");

    let bad = tmp.write("bad.musicxml", "this is not MusicXML");
    let text = tmp.write("notes.txt", "not a score");
    let results = library.import(&[
        fixture("test-score"),
        fixture("pickup-score"),
        fixture("chords-score"),
        bad.clone(),
        fixture("test-score"),
        text.clone(),
    ]);
    assert!(matches!(&results[0], Imported::Added(p) if p.title == "test-score"), "{:?}", results[0]);
    assert!(matches!(&results[1], Imported::Added(p) if p.title == "Pickup" && p.composer == "Test"), "{:?}", results[1]);
    assert!(matches!(&results[2], Imported::Added(_)));
    assert!(matches!(&results[3], Imported::Failed { file, .. } if *file == bad), "{:?}", results[3]);
    assert!(
        matches!(&results[4], Imported::Duplicate { existing, .. } if existing.ends_with("test-score.musicxml")),
        "{:?}",
        results[4]
    );
    assert!(matches!(&results[5], Imported::Failed { file, .. } if *file == text), "{:?}", results[5]);

    // by composer, then title: no composer first
    let pieces = library.pieces();
    let titles: Vec<&str> = pieces.iter().map(|p| p.title.as_str()).collect();
    assert_eq!(titles, ["chords-score", "test-score", "Pickup"]);
    assert!(pieces.iter().all(|p| p.path.parent() == Some(library.dir())), "copied into the library");

    // the same content under another name is a duplicate; another file with a taken name is numbered
    let renamed = tmp.write("copy.musicxml", &std::fs::read_to_string(fixture("pickup-score")).unwrap());
    assert!(matches!(&library.import(&[renamed])[0], Imported::Duplicate { .. }));
    let other = tmp.0.join("other");
    std::fs::create_dir_all(&other).unwrap();
    let same_name = other.join("test-score.musicxml");
    std::fs::copy(fixture("ties-score"), &same_name).unwrap();
    assert!(matches!(&library.import(&[same_name])[0], Imported::Added(p) if p.path.ends_with("test-score-2.musicxml")));

    let removed = pieces.iter().find(|p| p.title == "Pickup").unwrap();
    library.remove(&removed.path).unwrap();
    assert_eq!(names(library.pieces().into_iter().map(|p| p.path)), ["chords-score.musicxml", "test-score.musicxml", "test-score-2.musicxml"]);
    assert!(library.remove(&fixture("test-score")).is_err(), "only files in the library");
    assert!(fixture("test-score").exists());
}

#[test]
fn titles_and_composers_from_the_musicxml() {
    let tmp = TempDir::new("titles");
    let xml = |head: &str| format!("<?xml version=\"1.0\"?>\n<score-partwise>{head}<part-list/></score-partwise>");
    let p = tmp.write(
        "a.musicxml",
        &xml("<work><work-title>Nocturne  Op.9\n No.2</work-title></work><identification><creator type=\"lyricist\">X</creator><creator type=\"composer\">Fr&#233;d&amp;ric Chopin</creator></identification>"),
    );
    let piece = piece_of(&p);
    assert_eq!(piece.title, "Nocturne Op.9 No.2");
    assert_eq!(piece.composer, "Fréd&ric Chopin");

    let p = tmp.write("b.musicxml", &xml("<movement-title>Prelude</movement-title>"));
    assert_eq!((piece_of(&p).title.as_str(), piece_of(&p).composer.as_str()), ("Prelude", ""));

    let p = tmp.write("c.musicxml", &xml("<work><work-title/></work>"));
    assert_eq!(piece_of(&p).title, "c", "the file name without a title");
}
