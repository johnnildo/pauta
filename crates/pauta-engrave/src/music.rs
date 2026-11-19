//! Port of `src/music.js` (VexFlow 1.2.93 + OSMD VexFlowPatch): music theory helpers.
//!
//! The static tables are associated consts; lookups that return `undefined` return `None`.
//! Note and interval values are `f64` like the JS numbers.

use crate::vex::{self, RuntimeError};

/// `getNoteParts` result; `accidental` is `None` for `undefined`.
#[derive(Clone, Debug, PartialEq)]
pub struct NoteParts {
    pub root: String,
    pub accidental: Option<String>,
}

/// `getKeyParts` result.
#[derive(Clone, Debug, PartialEq)]
pub struct KeyParts {
    pub root: String,
    pub accidental: Option<String>,
    pub type_: String,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DiatonicAccidental {
    pub note: f64,
    pub accidental: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MusicNoteValue {
    pub root_index: f64,
    pub int_val: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Music;

const fn mnv(root_index: f64, int_val: f64) -> MusicNoteValue {
    MusicNoteValue { root_index, int_val }
}

impl Music {
    pub const NUM_TONES: f64 = 12.0;

    pub const ROOTS: [&'static str; 7] = ["c", "d", "e", "f", "g", "a", "b"];

    pub const ROOT_VALUES: [f64; 7] = [0.0, 2.0, 4.0, 5.0, 7.0, 9.0, 11.0];

    pub const ROOT_INDICES: [(&'static str, f64); 7] =
        [("c", 0.0), ("d", 1.0), ("e", 2.0), ("f", 3.0), ("g", 4.0), ("a", 5.0), ("b", 6.0)];

    pub const CANONICAL_NOTES: [&'static str; 12] = ["c", "c#", "d", "d#", "e", "f", "f#", "g", "g#", "a", "a#", "b"];

    pub const DIATONIC_INTERVALS: [&'static str; 13] =
        ["unison", "m2", "M2", "m3", "M3", "p4", "dim5", "p5", "m6", "M6", "b7", "M7", "octave"];

    pub const DIATONIC_ACCIDENTALS: [(&'static str, DiatonicAccidental); 13] = [
        ("unison", DiatonicAccidental { note: 0.0, accidental: 0.0 }),
        ("m2", DiatonicAccidental { note: 1.0, accidental: -1.0 }),
        ("M2", DiatonicAccidental { note: 1.0, accidental: 0.0 }),
        ("m3", DiatonicAccidental { note: 2.0, accidental: -1.0 }),
        ("M3", DiatonicAccidental { note: 2.0, accidental: 0.0 }),
        ("p4", DiatonicAccidental { note: 3.0, accidental: 0.0 }),
        ("dim5", DiatonicAccidental { note: 4.0, accidental: -1.0 }),
        ("p5", DiatonicAccidental { note: 4.0, accidental: 0.0 }),
        ("m6", DiatonicAccidental { note: 5.0, accidental: -1.0 }),
        ("M6", DiatonicAccidental { note: 5.0, accidental: 0.0 }),
        ("b7", DiatonicAccidental { note: 6.0, accidental: -1.0 }),
        ("M7", DiatonicAccidental { note: 6.0, accidental: 0.0 }),
        ("octave", DiatonicAccidental { note: 7.0, accidental: 0.0 }),
    ];

    pub const INTERVALS: [(&'static str, f64); 40] = [
        ("u", 0.0),
        ("unison", 0.0),
        ("m2", 1.0),
        ("b2", 1.0),
        ("min2", 1.0),
        ("S", 1.0),
        ("H", 1.0),
        ("2", 2.0),
        ("M2", 2.0),
        ("maj2", 2.0),
        ("T", 2.0),
        ("W", 2.0),
        ("m3", 3.0),
        ("b3", 3.0),
        ("min3", 3.0),
        ("M3", 4.0),
        ("3", 4.0),
        ("maj3", 4.0),
        ("4", 5.0),
        ("p4", 5.0),
        ("#4", 6.0),
        ("b5", 6.0),
        ("aug4", 6.0),
        ("dim5", 6.0),
        ("5", 7.0),
        ("p5", 7.0),
        ("#5", 8.0),
        ("b6", 8.0),
        ("aug5", 8.0),
        ("6", 9.0),
        ("M6", 9.0),
        ("maj6", 9.0),
        ("b7", 10.0),
        ("m7", 10.0),
        ("min7", 10.0),
        ("dom7", 10.0),
        ("M7", 11.0),
        ("maj7", 11.0),
        ("8", 12.0),
        ("octave", 12.0),
    ];

    pub const SCALES: [(&'static str, [f64; 7]); 4] = [
        ("major", [2.0, 2.0, 1.0, 2.0, 2.0, 2.0, 1.0]),
        ("dorian", [2.0, 1.0, 2.0, 2.0, 2.0, 1.0, 2.0]),
        ("mixolydian", [2.0, 2.0, 1.0, 2.0, 2.0, 1.0, 2.0]),
        ("minor", [2.0, 1.0, 2.0, 2.0, 1.0, 2.0, 2.0]),
    ];

    pub const ACCIDENTALS: [&'static str; 5] = ["bb", "b", "n", "#", "##"];

    pub const NOTE_VALUES: [(&'static str, MusicNoteValue); 42] = [
        ("c", mnv(0.0, 0.0)),
        ("cn", mnv(0.0, 0.0)),
        ("c#", mnv(0.0, 1.0)),
        ("c##", mnv(0.0, 2.0)),
        ("cb", mnv(0.0, 11.0)),
        ("cbb", mnv(0.0, 10.0)),
        ("d", mnv(1.0, 2.0)),
        ("dn", mnv(1.0, 2.0)),
        ("d#", mnv(1.0, 3.0)),
        ("d##", mnv(1.0, 4.0)),
        ("db", mnv(1.0, 1.0)),
        ("dbb", mnv(1.0, 0.0)),
        ("e", mnv(2.0, 4.0)),
        ("en", mnv(2.0, 4.0)),
        ("e#", mnv(2.0, 5.0)),
        ("e##", mnv(2.0, 6.0)),
        ("eb", mnv(2.0, 3.0)),
        ("ebb", mnv(2.0, 2.0)),
        ("f", mnv(3.0, 5.0)),
        ("fn", mnv(3.0, 5.0)),
        ("f#", mnv(3.0, 6.0)),
        ("f##", mnv(3.0, 7.0)),
        ("fb", mnv(3.0, 4.0)),
        ("fbb", mnv(3.0, 3.0)),
        ("g", mnv(4.0, 7.0)),
        ("gn", mnv(4.0, 7.0)),
        ("g#", mnv(4.0, 8.0)),
        ("g##", mnv(4.0, 9.0)),
        ("gb", mnv(4.0, 6.0)),
        ("gbb", mnv(4.0, 5.0)),
        ("a", mnv(5.0, 9.0)),
        ("an", mnv(5.0, 9.0)),
        ("a#", mnv(5.0, 10.0)),
        ("a##", mnv(5.0, 11.0)),
        ("ab", mnv(5.0, 8.0)),
        ("abb", mnv(5.0, 7.0)),
        ("b", mnv(6.0, 11.0)),
        ("bn", mnv(6.0, 11.0)),
        ("b#", mnv(6.0, 0.0)),
        ("b##", mnv(6.0, 1.0)),
        ("bb", mnv(6.0, 10.0)),
        ("bbb", mnv(6.0, 9.0)),
    ];

    /// `Music.scales[name]`.
    pub fn scales(name: &str) -> Option<&'static [f64; 7]> {
        Music::SCALES.iter().find(|(k, _)| *k == name).map(|(_, v)| v)
    }

    /// `Music.scaleTypes[type]`: `M` is major, `m` minor.
    pub fn scale_types(type_: &str) -> Option<&'static [f64; 7]> {
        match type_ {
            "M" => Music::scales("major"),
            "m" => Music::scales("minor"),
            _ => None,
        }
    }

    pub fn root_indices(root: &str) -> Option<f64> {
        Music::ROOT_INDICES.iter().find(|(k, _)| *k == root).map(|(_, v)| *v)
    }

    pub fn note_values(note: &str) -> Option<MusicNoteValue> {
        Music::NOTE_VALUES.iter().find(|(k, _)| *k == note).map(|(_, v)| *v)
    }

    pub fn diatonic_accidentals(interval: &str) -> Option<DiatonicAccidental> {
        Music::DIATONIC_ACCIDENTALS.iter().find(|(k, _)| *k == interval).map(|(_, v)| *v)
    }

    pub fn is_valid_note_value(&self, note: f64) -> bool {
        !(note.is_nan() || note < 0.0 || note >= Music::NUM_TONES)
    }

    pub fn is_valid_interval_value(&self, interval: f64) -> bool {
        self.is_valid_note_value(interval)
    }

    /// `/^([cdefgab])(b|bb|n|#|##)?$/` on the lower-cased name.
    pub fn get_note_parts(&self, note_string: &str) -> vex::Result<NoteParts> {
        let invalid = || RuntimeError::new("BadArguments", format!("Invalid note name: {note_string}"));
        if note_string.is_empty() || note_string.encode_utf16().count() > 3 {
            return Err(invalid());
        }
        let note = note_string.to_lowercase();
        let mut chars = note.chars();
        let root = chars.next().filter(|c| "cdefgab".contains(*c)).ok_or_else(invalid)?;
        let rest = chars.as_str();
        let accidental = match rest {
            "" => None,
            "b" | "bb" | "n" | "#" | "##" => Some(rest.to_string()),
            _ => return Err(invalid()),
        };
        Ok(NoteParts { root: root.to_string(), accidental })
    }

    /// `/^([cdefgab])(b|#)?(mel|harm|m|M)?$/` on the lower-cased key; no type means major.
    pub fn get_key_parts(&self, key_string: &str) -> vex::Result<KeyParts> {
        let invalid = || RuntimeError::new("BadArguments", format!("Invalid key: {key_string}"));
        if key_string.is_empty() {
            return Err(invalid());
        }
        let key = key_string.to_lowercase();
        let mut chars = key.chars();
        let root = chars.next().filter(|c| "cdefgab".contains(*c)).ok_or_else(invalid)?;
        let mut rest = chars.as_str();
        let mut accidental = None;
        if let Some(r) = rest.strip_prefix('b').or_else(|| rest.strip_prefix('#')) {
            accidental = Some(rest[..1].to_string());
            rest = r;
        }
        let type_ = match rest {
            "" => "M",
            "mel" | "harm" | "m" => rest,
            _ => return Err(invalid()),
        };
        Ok(KeyParts { root: root.to_string(), accidental, type_: type_.to_string() })
    }

    pub fn get_note_value(&self, note_string: &str) -> vex::Result<f64> {
        Music::note_values(note_string)
            .map(|v| v.int_val)
            .ok_or_else(|| RuntimeError::new("BadArguments", format!("Invalid note name: {note_string}")))
    }

    pub fn get_interval_value(&self, interval_string: &str) -> vex::Result<f64> {
        Music::INTERVALS
            .iter()
            .find(|(k, _)| *k == interval_string)
            .map(|(_, v)| *v)
            .ok_or_else(|| RuntimeError::new("BadArguments", format!("Invalid interval name: {interval_string}")))
    }

    pub fn get_canonical_note_name(&self, note_value: f64) -> vex::Result<&'static str> {
        if !self.is_valid_note_value(note_value) {
            return Err(RuntimeError::new(
                "BadArguments",
                format!("Invalid note value: {}", vex::js_number_to_string(note_value)),
            ));
        }
        Ok(Music::CANONICAL_NOTES[note_value as usize])
    }

    pub fn get_canonical_interval_name(&self, interval_value: f64) -> vex::Result<&'static str> {
        if !self.is_valid_interval_value(interval_value) {
            return Err(RuntimeError::new(
                "BadArguments",
                format!("Invalid interval value: {}", vex::js_number_to_string(interval_value)),
            ));
        }
        Ok(Music::DIATONIC_INTERVALS[interval_value as usize])
    }

    /// The note `interval_value` half tones above (`direction` 1, the default) or below (-1).
    pub fn get_relative_note_value(&self, note_value: f64, interval_value: f64, direction: Option<f64>) -> vex::Result<f64> {
        let direction = direction.unwrap_or(1.0);
        if direction != 1.0 && direction != -1.0 {
            return Err(RuntimeError::new(
                "BadArguments",
                format!("Invalid direction: {}", vex::js_number_to_string(direction)),
            ));
        }

        let mut sum = (note_value + (direction * interval_value)) % Music::NUM_TONES;
        if sum < 0.0 {
            sum += Music::NUM_TONES;
        }
        Ok(sum)
    }

    pub fn get_relative_note_name(&self, root: &str, note_value: f64) -> vex::Result<String> {
        let parts = self.get_note_parts(root)?;
        let root_value = self.get_note_value(&parts.root)?;
        let mut interval = note_value - root_value;
        let unrelated = || {
            RuntimeError::new("BadArguments", format!("Notes not related: {root}, {})", vex::js_number_to_string(note_value)))
        };

        if interval.abs() > Music::NUM_TONES - 3.0 {
            let mut multiplier = 1.0;
            if interval > 0.0 {
                multiplier = -1.0;
            }

            let reverse_interval = (((note_value + 1.0) + (root_value + 1.0)) % Music::NUM_TONES) * multiplier;

            if reverse_interval.abs() > 2.0 {
                return Err(unrelated());
            }
            interval = reverse_interval;
        }

        if interval.abs() > 2.0 {
            return Err(unrelated());
        }

        let mut relative_note_name = parts.root;
        if interval > 0.0 {
            let mut i = 1.0;
            while i <= interval {
                relative_note_name.push('#');
                i += 1.0;
            }
        } else if interval < 0.0 {
            let mut i = -1.0;
            while i >= interval {
                relative_note_name.push('b');
                i -= 1.0;
            }
        }
        Ok(relative_note_name)
    }

    /// Scale tones from `key`, each interval relative to the previous tone.
    pub fn get_scale_tones(&self, key: f64, intervals: &[f64]) -> Vec<f64> {
        let mut tones = vec![key];
        let mut next_note = key;
        for &interval in intervals {
            next_note = self.get_relative_note_value(next_note, interval, None).expect("direction is 1");
            if next_note != key {
                tones.push(next_note);
            }
        }
        tones
    }

    pub fn get_interval_between(&self, note1: f64, note2: f64, direction: Option<f64>) -> vex::Result<f64> {
        let direction = direction.unwrap_or(1.0);
        if direction != 1.0 && direction != -1.0 {
            return Err(RuntimeError::new(
                "BadArguments",
                format!("Invalid direction: {}", vex::js_number_to_string(direction)),
            ));
        }

        if !self.is_valid_note_value(note1) || !self.is_valid_note_value(note2) {
            return Err(RuntimeError::new(
                "BadArguments",
                format!("Invalid notes: {}, {}", vex::js_number_to_string(note1), vex::js_number_to_string(note2)),
            ));
        }

        let mut difference = if direction == 1.0 { note2 - note1 } else { note1 - note2 };
        if difference < 0.0 {
            difference += Music::NUM_TONES;
        }
        Ok(difference)
    }

    /// The pitch state of each root in `key_signature`, e.g. `G` gives `f` → `f#` and every other
    /// root natural (`cn`, ...). Pairs in JS insertion order, starting at the key's root.
    pub fn create_scale_map(&self, key_signature: &str) -> vex::Result<Vec<(String, String)>> {
        let key_sig_parts = self.get_key_parts(key_signature)?;
        let scale_name = Music::scale_types(&key_sig_parts.type_);

        let mut key_sig_string = key_sig_parts.root.clone();
        if let Some(a) = &key_sig_parts.accidental {
            key_sig_string += a;
        }

        let scale_name = scale_name
            .ok_or_else(|| RuntimeError::new("BadArguments", format!("Unsupported key type: {key_signature}")))?;

        let scale = self.get_scale_tones(self.get_note_value(&key_sig_string)?, scale_name);
        let note_location = Music::root_indices(&key_sig_parts.root).expect("root matched [cdefgab]") as usize;

        let mut scale_map = Vec::new();
        for (i, &tone) in scale.iter().enumerate().take(Music::ROOTS.len()) {
            let index = (note_location + i) % Music::ROOTS.len();
            let root_name = Music::ROOTS[index];
            let mut note_name = self.get_relative_note_name(root_name, tone)?;
            if note_name.len() == 1 {
                note_name.push('n');
            }
            scale_map.push((root_name.to_string(), note_name));
        }
        Ok(scale_map)
    }
}

/// Ported from `tests/music_tests.js`. `scaleTones` checks dorian and mixolydian through
/// `KeyManager`, which is not ported; those parts compare canonical names instead.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_notes() {
        let music = Music;
        let parts = music.get_note_parts("c").unwrap();
        assert_eq!((parts.root.as_str(), parts.accidental), ("c", None));
        let parts = music.get_note_parts("C").unwrap();
        assert_eq!((parts.root.as_str(), parts.accidental), ("c", None));
        let parts = music.get_note_parts("c#").unwrap();
        assert_eq!((parts.root.as_str(), parts.accidental.as_deref()), ("c", Some("#")));
        let parts = music.get_note_parts("c##").unwrap();
        assert_eq!((parts.root.as_str(), parts.accidental.as_deref()), ("c", Some("##")));
        assert_eq!(music.get_note_parts("r").unwrap_err().code, "BadArguments");
        assert_eq!(music.get_note_parts("").unwrap_err().code, "BadArguments");
    }

    #[test]
    fn valid_keys() {
        let music = Music;
        let k = |s| {
            let p = music.get_key_parts(s).unwrap();
            (p.root, p.accidental, p.type_)
        };
        assert_eq!(k("c"), ("c".into(), None, "M".into()));
        assert_eq!(k("d#"), ("d".into(), Some("#".into()), "M".into()));
        assert_eq!(k("fbm"), ("f".into(), Some("b".into()), "m".into()));
        assert_eq!(k("c#mel"), ("c".into(), Some("#".into()), "mel".into()));
        assert_eq!(k("g#harm"), ("g".into(), Some("#".into()), "harm".into()));
        for bad in ["r", "", "#m"] {
            assert_eq!(music.get_key_parts(bad).unwrap_err().code, "BadArguments", "{bad}");
        }
    }

    #[test]
    fn note_value() {
        let music = Music;
        assert_eq!(music.get_note_value("c").unwrap(), 0.0);
        assert!(music.get_note_value("r").is_err());
        assert_eq!(music.get_note_value("f#").unwrap(), 6.0);
    }

    #[test]
    fn interval_value() {
        let music = Music;
        assert_eq!(music.get_interval_value("b2").unwrap(), 1.0);
        assert!(music.get_interval_value("7").is_err());
    }

    #[test]
    fn relative_notes() {
        let music = Music;
        let nv = |s| music.get_note_value(s).unwrap();
        let iv = |s| music.get_interval_value(s).unwrap();
        assert_eq!(music.get_relative_note_value(nv("c"), iv("b5"), None).unwrap(), 6.0);
        assert!(music.get_note_value("bc").is_err());
        assert!(music.get_interval_value("p3").is_err());
        assert_eq!(music.get_relative_note_value(nv("d"), iv("2"), Some(-1.0)).unwrap(), 0.0);
        assert!(music.get_relative_note_value(nv("b"), iv("p4"), Some(0.0)).is_err());
        assert_eq!(music.get_relative_note_value(nv("b"), iv("b5"), None).unwrap(), 5.0);
        assert_eq!(music.get_relative_note_value(nv("c"), iv("b2"), Some(-1.0)).unwrap(), 11.0);
        assert_eq!(music.get_relative_note_value(nv("g"), iv("p5"), None).unwrap(), 2.0);
    }

    #[test]
    fn relative_note_names() {
        let music = Music;
        let name = |root, note| music.get_relative_note_name(root, music.get_note_value(note).unwrap());
        assert_eq!(name("c", "c").unwrap(), "c");
        assert_eq!(name("c", "db").unwrap(), "c#");
        assert_eq!(name("c#", "db").unwrap(), "c#");
        assert_eq!(name("e", "f#").unwrap(), "e##");
        assert_eq!(name("e", "d#").unwrap(), "eb");
        assert_eq!(name("e", "fb").unwrap(), "e");
        assert!(name("e", "g#").is_err());
        assert_eq!(name("b", "c#").unwrap(), "b##");
        assert_eq!(name("c", "b").unwrap(), "cb");
    }

    #[test]
    fn canonical_notes_and_intervals() {
        let music = Music;
        assert_eq!(music.get_canonical_note_name(0.0).unwrap(), "c");
        assert_eq!(music.get_canonical_note_name(2.0).unwrap(), "d");
        assert!(music.get_canonical_note_name(-1.0).is_err());
        assert_eq!(music.get_canonical_interval_name(0.0).unwrap(), "unison");
        assert_eq!(music.get_canonical_interval_name(2.0).unwrap(), "M2");
        assert!(music.get_canonical_interval_name(-1.0).is_err());
    }

    #[test]
    fn scale_tones() {
        let music = Music;
        let names = |scale: &str| {
            music
                .get_scale_tones(music.get_note_value("c").unwrap(), Music::scales(scale).unwrap())
                .into_iter()
                .map(|t| music.get_canonical_note_name(t).unwrap())
                .collect::<Vec<_>>()
        };
        assert_eq!(names("major"), ["c", "d", "e", "f", "g", "a", "b"]);
        assert_eq!(names("dorian"), ["c", "d", "d#", "f", "g", "a", "a#"]);
        assert_eq!(names("mixolydian"), ["c", "d", "e", "f", "g", "a", "a#"]);
    }

    #[test]
    fn scale_intervals() {
        let music = Music;
        let between = |a, b, dir| {
            let v = music
                .get_interval_between(music.get_note_value(a).unwrap(), music.get_note_value(b).unwrap(), dir)
                .unwrap();
            music.get_canonical_interval_name(v).unwrap()
        };
        assert_eq!(between("c", "d", None), "M2");
        assert_eq!(between("g", "c", None), "p4");
        assert_eq!(between("c", "c", None), "unison");
        assert_eq!(between("f", "cb", None), "dim5");
        assert_eq!(between("d", "c", Some(1.0)), "b7");
        assert_eq!(between("d", "c", Some(-1.0)), "M2");
    }

    #[test]
    fn scale_map_of_g_major() {
        let map = Music.create_scale_map("G").unwrap();
        assert_eq!(map[0], ("g".to_string(), "gn".to_string()));
        assert_eq!(map[6], ("f".to_string(), "f#".to_string()));
        assert_eq!(map.len(), 7);
    }
}
