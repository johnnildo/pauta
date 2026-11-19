//! Port of `src/tables.js` (VexFlow 1.2.93 + OSMD VexFlowPatch): the `Flow.*` constants and
//! lookup tables.
//!
//! JS tables of objects become `static` slices searched by key (they are small); lookups that
//! return `undefined` return `None`. `getGlyphProps` returns one struct with the union of the
//! fields its JS objects can have, `None` where JS has no key.

use crate::fraction::Fraction;
use crate::glyph::Glyph;
use crate::vex::{self, RuntimeError};

pub const STEM_WIDTH: f64 = 1.5;
pub const STEM_HEIGHT: f64 = 35.0;
pub const STAVE_LINE_THICKNESS: f64 = 1.0;
pub const RESOLUTION: f64 = 16384.0;
pub const DEFAULT_NOTATION_FONT_SCALE: f64 = 39.0;
pub const DEFAULT_TABLATURE_FONT_SCALE: f64 = 39.0;
pub const SLASH_NOTEHEAD_WIDTH: f64 = 15.0;
pub const TEXT_HEIGHT_OFFSET_HACK: f64 = 1.0;
pub const IS_KERNED: bool = true;

// ---------------------------------------------------------------------------- clefs

/// `Flow.clefProperties.values`.
pub static CLEF_PROPERTIES: &[(&str, f64)] = &[
    ("treble", 0.0),
    ("bass", 6.0),
    ("tenor", 4.0),
    ("alto", 3.0),
    ("soprano", 1.0),
    ("percussion", 0.0),
    ("mezzo-soprano", 2.0),
    ("baritone-c", 5.0),
    ("baritone-f", 5.0),
    ("subbass", 7.0),
    ("french", -1.0),
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClefProps {
    pub line_shift: f64,
}

/// `Flow.clefProperties(clef)`.
pub fn clef_properties(clef: &str) -> vex::Result<ClefProps> {
    if clef.is_empty() {
        return Err(RuntimeError::new("BadArgument", format!("Invalid clef: {clef}")));
    }
    CLEF_PROPERTIES
        .iter()
        .find(|(c, _)| *c == clef)
        .map(|&(_, line_shift)| ClefProps { line_shift })
        .ok_or_else(|| RuntimeError::new("BadArgument", format!("Invalid clef: {clef}")))
}

// ---------------------------------------------------------------------------- keys

/// An entry of `Flow.keyProperties.note_values`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NoteValue {
    pub index: f64,
    pub int_val: Option<f64>,
    /// `None` for `undefined` (R), `Some(None)` for `null`.
    pub accidental: Option<Option<&'static str>>,
    pub rest: bool,
    pub octave: Option<f64>,
    pub code: Option<&'static str>,
    pub shift_right: Option<f64>,
}

const fn nv(index: f64, int_val: f64, accidental: Option<&'static str>) -> NoteValue {
    NoteValue { index, int_val: Some(int_val), accidental: Some(accidental), rest: false, octave: None, code: None, shift_right: None }
}

/// `Flow.keyProperties.note_values`.
pub static NOTE_VALUES: &[(&str, NoteValue)] = &[
    ("C", nv(0.0, 0.0, None)),
    ("CN", nv(0.0, 0.0, Some("n"))),
    ("C#", nv(0.0, 1.0, Some("#"))),
    ("C##", nv(0.0, 2.0, Some("##"))),
    ("CB", nv(0.0, -1.0, Some("b"))),
    ("CBB", nv(0.0, -2.0, Some("bb"))),
    ("D", nv(1.0, 2.0, None)),
    ("DN", nv(1.0, 2.0, Some("n"))),
    ("D#", nv(1.0, 3.0, Some("#"))),
    ("D##", nv(1.0, 4.0, Some("##"))),
    ("DB", nv(1.0, 1.0, Some("b"))),
    ("DBB", nv(1.0, 0.0, Some("bb"))),
    ("E", nv(2.0, 4.0, None)),
    ("EN", nv(2.0, 4.0, Some("n"))),
    ("E#", nv(2.0, 5.0, Some("#"))),
    ("E##", nv(2.0, 6.0, Some("##"))),
    ("EB", nv(2.0, 3.0, Some("b"))),
    ("EBB", nv(2.0, 2.0, Some("bb"))),
    ("F", nv(3.0, 5.0, None)),
    ("FN", nv(3.0, 5.0, Some("n"))),
    ("F#", nv(3.0, 6.0, Some("#"))),
    ("F##", nv(3.0, 7.0, Some("##"))),
    ("FB", nv(3.0, 4.0, Some("b"))),
    ("FBB", nv(3.0, 3.0, Some("bb"))),
    ("G", nv(4.0, 7.0, None)),
    ("GN", nv(4.0, 7.0, Some("n"))),
    ("G#", nv(4.0, 8.0, Some("#"))),
    ("G##", nv(4.0, 9.0, Some("##"))),
    ("GB", nv(4.0, 6.0, Some("b"))),
    ("GBB", nv(4.0, 5.0, Some("bb"))),
    ("A", nv(5.0, 9.0, None)),
    ("AN", nv(5.0, 9.0, Some("n"))),
    ("A#", nv(5.0, 10.0, Some("#"))),
    ("A##", nv(5.0, 11.0, Some("##"))),
    ("AB", nv(5.0, 8.0, Some("b"))),
    ("ABB", nv(5.0, 7.0, Some("bb"))),
    ("B", nv(6.0, 11.0, None)),
    ("BN", nv(6.0, 11.0, Some("n"))),
    ("B#", nv(6.0, 12.0, Some("#"))),
    ("B##", nv(6.0, 13.0, Some("##"))),
    ("BB", nv(6.0, 10.0, Some("b"))),
    ("BBB", nv(6.0, 9.0, Some("bb"))),
    ("R", NoteValue { index: 6.0, int_val: Some(9.0), accidental: None, rest: true, octave: None, code: None, shift_right: None }),
    (
        "X",
        NoteValue {
            index: 6.0,
            int_val: None,
            accidental: Some(Some("")),
            rest: false,
            octave: Some(4.0),
            code: Some("v3e"),
            shift_right: Some(5.5),
        },
    ),
];

/// An entry of `Flow.keyProperties.customNoteHeads`; `None` where the JS object has no key.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CustomNoteHead {
    pub code: &'static str,
    pub shift_right: Option<f64>,
    pub stem_up_x_offset: Option<f64>,
    pub stem_down_x_offset: Option<f64>,
    pub stem_up_y_offset: Option<f64>,
    pub stem_down_y_offset: Option<f64>,
    pub stem_up_y_shift: Option<f64>,
    pub stem_down_y_shift: Option<f64>,
}

const fn head(code: &'static str, shift_right: Option<f64>) -> CustomNoteHead {
    CustomNoteHead {
        code,
        shift_right,
        stem_up_x_offset: None,
        stem_down_x_offset: None,
        stem_up_y_offset: None,
        stem_down_y_offset: None,
        stem_up_y_shift: None,
        stem_down_y_shift: None,
    }
}

const fn head_y(code: &'static str, shift_right: f64, up_y: f64, down_y: f64) -> CustomNoteHead {
    CustomNoteHead { stem_up_y_offset: Some(up_y), stem_down_y_offset: Some(down_y), ..head(code, Some(shift_right)) }
}

/// `Flow.keyProperties.customNoteHeads`.
pub static CUSTOM_NOTE_HEADS: &[(&str, CustomNoteHead)] = &[
    (
        "D0",
        CustomNoteHead {
            stem_up_x_offset: Some(0.0),
            stem_down_x_offset: Some(0.0),
            stem_up_y_offset: Some(-1.0),
            stem_down_y_offset: Some(0.0),
            ..head("v27", Some(0.0))
        },
    ),
    ("D1", head("v2d", Some(-0.5))),
    ("D2", head("v22", Some(-0.5))),
    ("D3", head("v70", Some(-0.5))),
    ("T0", head_y("v49", -2.0, -4.0, 4.0)),
    ("T1", head_y("v93", 0.5, -4.0, 4.0)),
    ("T2", head_y("v40", 0.5, -4.0, 4.0)),
    ("T3", head_y("v7d", 0.5, -4.0, 4.0)),
    (
        "TI",
        CustomNoteHead {
            stem_up_y_shift: Some(5.0),
            stem_down_y_shift: Some(5.0),
            stem_up_x_offset: Some(6.0),
            stem_down_x_offset: Some(4.0),
            ..head("v11", Some(0.0))
        },
    ),
    (
        "X0",
        CustomNoteHead {
            stem_up_x_offset: Some(-2.0),
            stem_down_x_offset: Some(0.0),
            stem_up_y_offset: Some(4.0),
            stem_down_y_offset: Some(4.0),
            ..head("v92", None)
        },
    ),
    ("X1", head_y("v95", -0.5, 4.0, 4.0)),
    ("X2", head_y("v3e", 0.5, 4.0, 4.0)),
    (
        "X3",
        CustomNoteHead {
            stem_up_x_offset: Some(-1.2),
            stem_down_x_offset: Some(0.0),
            stem_up_y_offset: Some(-1.0),
            stem_down_y_offset: Some(2.0),
            ..head("v3b", Some(0.0))
        },
    ),
    ("S1", head("vd3", Some(0.0))),
    ("S2", head("vd2", Some(0.0))),
    ("R1", head("vd5", Some(0.0))),
    ("R2", head("vd4", Some(0.0))),
    ("rwl", head("rwl", Some(0.0))),
    ("rhl", head("rhl", Some(0.0))),
];

pub fn note_value(key: &str) -> Option<&'static NoteValue> {
    NOTE_VALUES.iter().find(|(k, _)| *k == key).map(|(_, v)| v)
}

pub fn custom_note_head(name: &str) -> Option<&'static CustomNoteHead> {
    CUSTOM_NOTE_HEADS.iter().find(|(k, _)| *k == name).map(|(_, v)| v)
}

/// What `Flow.keyProperties` returns. The custom-notehead keys spread over it (`...extraProps`)
/// are the `Option` fields after `displaced`.
#[derive(Clone, Debug, PartialEq)]
pub struct KeyProps {
    pub key: String,
    pub octave: f64,
    pub line: f64,
    pub int_value: Option<f64>,
    /// `None` for `undefined`, `Some(None)` for `null`.
    pub accidental: Option<Option<String>>,
    pub code: Option<String>,
    pub stroke: f64,
    pub shift_right: Option<f64>,
    pub displaced: bool,
    pub stem_up_x_offset: Option<f64>,
    pub stem_down_x_offset: Option<f64>,
    pub stem_up_y_offset: Option<f64>,
    pub stem_down_y_offset: Option<f64>,
    pub stem_up_y_shift: Option<f64>,
    pub stem_down_y_shift: Option<f64>,
}

/// `Flow.keyProperties(key, clef, { octave_shift })`. `clef` defaults to treble.
pub fn key_properties(key: &str, clef: Option<&str>, octave_shift: Option<f64>) -> vex::Result<KeyProps> {
    let clef = clef.unwrap_or("treble");
    let octave_shift = octave_shift.unwrap_or(0.0);

    let pieces: Vec<&str> = key.split('/').collect();
    if pieces.len() < 2 {
        return Err(RuntimeError::new(
            "BadArguments",
            format!("Key must have note + octave and an optional glyph: {key}"),
        ));
    }

    let k = pieces[0].to_uppercase();
    let value = note_value(&k).ok_or_else(|| RuntimeError::new("BadArguments", format!("Invalid key name: {k}")))?;
    let mut octave = match value.octave {
        Some(o) if vex::truthy(o) => o,
        _ => vex::js_parse_int(pieces[1]),
    };

    octave -= octave_shift;

    let base_index = (octave * 7.0) - (4.0 * 7.0);
    let mut line = (base_index + value.index) / 2.0;
    line += clef_properties(clef)?.line_shift;

    let mut stroke = 0.0;
    if line <= 0.0 && ((line * 2.0) % 2.0) == 0.0 {
        stroke = 1.0;
    }
    if line >= 6.0 && ((line * 2.0) % 2.0) == 0.0 {
        stroke = -1.0;
    }

    let int_value = value.int_val.map(|v| (octave * 12.0) + v);

    let mut props = KeyProps {
        key: k,
        octave,
        line,
        int_value,
        accidental: value.accidental.map(|a| a.map(str::to_string)),
        code: value.code.map(str::to_string),
        stroke,
        shift_right: value.shift_right,
        displaced: false,
        stem_up_x_offset: None,
        stem_down_x_offset: None,
        stem_up_y_offset: None,
        stem_down_y_offset: None,
        stem_up_y_shift: None,
        stem_down_y_shift: None,
    };
    if pieces.len() > 2
        && !pieces[2].is_empty()
        && let Some(extra) = custom_note_head(&pieces[2].to_uppercase())
    {
            props.code = Some(extra.code.to_string());
            if extra.shift_right.is_some() {
                props.shift_right = extra.shift_right;
            }
            props.stem_up_x_offset = extra.stem_up_x_offset;
            props.stem_down_x_offset = extra.stem_down_x_offset;
            props.stem_up_y_offset = extra.stem_up_y_offset;
            props.stem_down_y_offset = extra.stem_down_y_offset;
            props.stem_up_y_shift = extra.stem_up_y_shift;
            props.stem_down_y_shift = extra.stem_down_y_shift;
    }
    Ok(props)
}

/// `Flow.integerToNote.table`.
pub static INTEGER_TO_NOTE: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];

/// `Flow.integerToNote(integer)`.
pub fn integer_to_note(integer: f64) -> vex::Result<&'static str> {
    if integer < -2.0 {
        return Err(RuntimeError::new(
            "BadArguments",
            format!("integerToNote requires integer > -2: {}", vex::js_number_to_string(integer)),
        ));
    }
    if integer >= 0.0 && integer.fract() == 0.0 && integer < 12.0 {
        Ok(INTEGER_TO_NOTE[integer as usize])
    } else {
        Err(RuntimeError::new(
            "BadArguments",
            format!("Unknown note value for integer: {}", vex::js_number_to_string(integer)),
        ))
    }
}

/// What `Flow.tabToGlyph` returns (`getWidth()` is `width * scale`).
#[derive(Clone, Debug, PartialEq)]
pub struct TabGlyph {
    pub text: String,
    pub code: Option<&'static str>,
    pub width: f64,
    pub scale: f64,
    pub shift_y: f64,
}

impl TabGlyph {
    pub fn get_width(&self) -> f64 {
        self.width * self.scale
    }
}

/// `Flow.tabToGlyph(fret, scale, useAlternativeXGlyph)`.
pub fn tab_to_glyph(fret: &str, scale: f64, use_alternative_x_glyph: bool) -> TabGlyph {
    let mut glyph = None;
    let width;
    let mut shift_y = 0.0;

    if fret.to_uppercase() == "X" {
        let code = if use_alternative_x_glyph { "v3e" } else { "v7f" };
        glyph = Some(code);
        let glyph_metrics = Glyph::new(code, DEFAULT_TABLATURE_FONT_SCALE * scale).get_metrics();
        width = glyph_metrics.width;
        shift_y = -glyph_metrics.height / 2.0;
    } else {
        width = text_width(fret);
    }

    TabGlyph { text: fret.to_string(), code: glyph, width, scale, shift_y }
}

/// `Flow.textWidth(text)`: 7 per UTF-16 unit.
pub fn text_width(text: &str) -> f64 {
    7.0 * text.encode_utf16().count() as f64
}

// ---------------------------------------------------------------------------- symbol codes

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArticulationCode {
    pub code: &'static str,
    pub between_lines: bool,
}

/// `Flow.articulationCodes.articulations`.
pub static ARTICULATIONS: &[(&str, ArticulationCode)] = &[
    ("a.", ArticulationCode { code: "v23", between_lines: true }),
    ("av", ArticulationCode { code: "v28", between_lines: true }),
    ("a>", ArticulationCode { code: "v42", between_lines: true }),
    ("a-", ArticulationCode { code: "v25", between_lines: true }),
    ("a^", ArticulationCode { code: "va", between_lines: false }),
    ("a+", ArticulationCode { code: "v8b", between_lines: false }),
    ("ao", ArticulationCode { code: "v94", between_lines: false }),
    ("ah", ArticulationCode { code: "vb9", between_lines: false }),
    ("a@a", ArticulationCode { code: "v43", between_lines: false }),
    ("a@u", ArticulationCode { code: "v5b", between_lines: false }),
    ("a|", ArticulationCode { code: "v75", between_lines: false }),
    ("am", ArticulationCode { code: "v97", between_lines: false }),
    ("a,", ArticulationCode { code: "vb3", between_lines: false }),
];

/// `Flow.articulationCodes(artic)`.
pub fn articulation_codes(artic: &str) -> Option<&'static ArticulationCode> {
    ARTICULATIONS.iter().find(|(k, _)| *k == artic).map(|(_, v)| v)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AccidentalCode {
    pub code: &'static str,
    pub paren_right_padding_adjustment: f64,
}

const fn acc(code: &'static str, paren_right_padding_adjustment: f64) -> AccidentalCode {
    AccidentalCode { code, paren_right_padding_adjustment }
}

/// `Flow.accidentalCodes.accidentals` (`parenRightPaddingAdjustment` in JS).
pub static ACCIDENTALS: &[(&str, AccidentalCode)] = &[
    ("#", acc("v18", -1.0)),
    ("##", acc("v7f", -1.0)),
    ("b", acc("v44", -2.0)),
    ("bb", acc("v26", -2.0)),
    ("n", acc("v4e", -1.0)),
    ("{", acc("v9c", -1.0)),
    ("}", acc("v84", -1.0)),
    ("db", acc("v9e", -1.0)),
    ("d", acc("vab", 0.0)),
    ("bbs", acc("v90", -1.0)),
    ("++", acc("v51", -1.0)),
    ("+", acc("v78", -1.0)),
    ("+-", acc("v8d", -1.0)),
    ("++-", acc("v7a", -1.0)),
    ("bs", acc("vb7", -1.0)),
    ("bss", acc("v39", -1.0)),
    ("o", acc("vd0", -1.0)),
    ("k", acc("vd1", -1.0)),
    ("ashs", acc("vd6", -1.0)),
    ("afhf", acc("vd7", -1.0)),
];

/// `Flow.accidentalCodes(acc)`.
pub fn accidental_codes(acc: &str) -> Option<&'static AccidentalCode> {
    ACCIDENTALS.iter().find(|(k, _)| *k == acc).map(|(_, v)| v)
}

/// Layout name and columns.
pub type AccidentalColumns = (&'static str, &'static [f64]);

/// `Flow.accidentalColumnsTable`: group length, then layout name, then columns.
pub static ACCIDENTAL_COLUMNS_TABLE: &[(usize, &[AccidentalColumns])] = &[
    (1, &[("a", &[1.0]), ("b", &[1.0])]),
    (2, &[("a", &[1.0, 2.0])]),
    (3, &[("a", &[1.0, 3.0, 2.0]), ("b", &[1.0, 2.0, 1.0]), ("second_on_bottom", &[1.0, 2.0, 3.0])]),
    (
        4,
        &[("a", &[1.0, 3.0, 4.0, 2.0]), ("b", &[1.0, 2.0, 3.0, 1.0]), ("spaced_out_tetrachord", &[1.0, 2.0, 1.0, 2.0])],
    ),
    (
        5,
        &[
            ("a", &[1.0, 3.0, 5.0, 4.0, 2.0]),
            ("b", &[1.0, 2.0, 4.0, 3.0, 1.0]),
            ("spaced_out_pentachord", &[1.0, 2.0, 3.0, 2.0, 1.0]),
            ("very_spaced_out_pentachord", &[1.0, 2.0, 1.0, 2.0, 1.0]),
        ],
    ),
    (
        6,
        &[
            ("a", &[1.0, 3.0, 5.0, 6.0, 4.0, 2.0]),
            ("b", &[1.0, 2.0, 4.0, 5.0, 3.0, 1.0]),
            ("spaced_out_hexachord", &[1.0, 3.0, 2.0, 1.0, 3.0, 2.0]),
            ("very_spaced_out_hexachord", &[1.0, 2.0, 1.0, 2.0, 1.0, 2.0]),
        ],
    ),
];

/// `Flow.accidentalColumnsTable[group_length][layout]`.
pub fn accidental_columns_table(group_length: usize, layout: &str) -> Option<&'static [f64]> {
    ACCIDENTAL_COLUMNS_TABLE
        .iter()
        .find(|(n, _)| *n == group_length)
        .and_then(|(_, layouts)| layouts.iter().find(|(name, _)| *name == layout))
        .map(|(_, cols)| *cols)
}

/// `Flow.ornamentCodes.ornaments`.
pub static ORNAMENTS: &[(&str, &str)] = &[
    ("mordent", "v1e"),
    ("mordent_inverted", "v45"),
    ("turn", "v72"),
    ("turn_inverted", "v33"),
    ("tr", "v1f"),
    ("upprall", "v60"),
    ("downprall", "vb4"),
    ("prallup", "v6d"),
    ("pralldown", "v2c"),
    ("upmordent", "v29"),
    ("downmordent", "v68"),
    ("lineprall", "v20"),
    ("prallprall", "v86"),
];

/// `Flow.ornamentCodes(acc).code`.
pub fn ornament_codes(acc: &str) -> Option<&'static str> {
    ORNAMENTS.iter().find(|(k, _)| *k == acc).map(|(_, v)| *v)
}

// ---------------------------------------------------------------------------- key signatures

/// An entry of `Flow.keySignature.keySpecs`; `acc` is `None` for `null`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeySpec {
    pub acc: Option<&'static str>,
    pub num: usize,
}

const fn ks(acc: Option<&'static str>, num: usize) -> KeySpec {
    KeySpec { acc, num }
}

/// `Flow.keySignature.keySpecs`.
pub static KEY_SPECS: &[(&str, KeySpec)] = &[
    ("C", ks(None, 0)),
    ("Am", ks(None, 0)),
    ("F", ks(Some("b"), 1)),
    ("Dm", ks(Some("b"), 1)),
    ("Bb", ks(Some("b"), 2)),
    ("Gm", ks(Some("b"), 2)),
    ("Eb", ks(Some("b"), 3)),
    ("Cm", ks(Some("b"), 3)),
    ("Ab", ks(Some("b"), 4)),
    ("Fm", ks(Some("b"), 4)),
    ("Db", ks(Some("b"), 5)),
    ("Bbm", ks(Some("b"), 5)),
    ("Gb", ks(Some("b"), 6)),
    ("Ebm", ks(Some("b"), 6)),
    ("Cb", ks(Some("b"), 7)),
    ("Abm", ks(Some("b"), 7)),
    ("G", ks(Some("#"), 1)),
    ("Em", ks(Some("#"), 1)),
    ("D", ks(Some("#"), 2)),
    ("Bm", ks(Some("#"), 2)),
    ("A", ks(Some("#"), 3)),
    ("F#m", ks(Some("#"), 3)),
    ("E", ks(Some("#"), 4)),
    ("C#m", ks(Some("#"), 4)),
    ("B", ks(Some("#"), 5)),
    ("G#m", ks(Some("#"), 5)),
    ("F#", ks(Some("#"), 6)),
    ("D#m", ks(Some("#"), 6)),
    ("C#", ks(Some("#"), 7)),
    ("A#m", ks(Some("#"), 7)),
];

/// One accidental of a key signature: `{ type, line }`.
#[derive(Clone, Debug, PartialEq)]
pub struct KeyAccidental {
    pub type_: String,
    pub line: f64,
}

/// `Flow.keySignature(spec)`.
pub fn key_signature(spec: &str) -> vex::Result<Vec<KeyAccidental>> {
    let key_spec = KEY_SPECS
        .iter()
        .find(|(k, _)| *k == spec)
        .map(|(_, v)| v)
        .ok_or_else(|| RuntimeError::new("BadKeySignature", format!("Bad key signature spec: '{spec}'")))?;

    let Some(acc) = key_spec.acc else { return Ok(Vec::new()) };

    let notes = key_signature_accidental_list(acc).expect("keySpecs only use b and #");
    Ok((0..key_spec.num).map(|i| KeyAccidental { type_: acc.to_string(), line: notes[i] }).collect())
}

/// `Flow.keySignature.accidentalList(acc)`.
pub fn key_signature_accidental_list(acc: &str) -> Option<&'static [f64; 7]> {
    match acc {
        "b" => Some(&[2.0, 0.5, 2.5, 1.0, 3.0, 1.5, 3.5]),
        "#" => Some(&[0.0, 1.5, -0.5, 1.0, 2.5, 0.5, 2.0]),
        _ => None,
    }
}

/// `Flow.unicode`.
pub static UNICODE: &[(&str, &str)] = &[
    ("sharp", "\u{266F}"),
    ("flat", "\u{266D}"),
    ("natural", "\u{266E}"),
    ("triangle", "\u{25B3}"),
    ("o-with-slash", "\u{00F8}"),
    ("degrees", "\u{00B0}"),
    ("circle", "\u{25CB}"),
];

pub fn unicode(name: &str) -> Option<&'static str> {
    UNICODE.iter().find(|(k, _)| *k == name).map(|(_, v)| *v)
}

// ---------------------------------------------------------------------------- durations

/// What `Flow.parseNoteDurationString` returns.
#[derive(Clone, Debug, PartialEq)]
pub struct DurationString {
    pub duration: String,
    pub dots: usize,
    pub type_: String,
}

/// `Flow.parseNoteDurationString`: `/(\d*\/?\d+|[a-z])(d*)([nrhms]|$)/.exec(s)`, unanchored.
pub fn parse_note_duration_string(duration_string: &str) -> Option<DurationString> {
    let s = duration_string.as_bytes();
    let digits_from = |i: usize| i + s[i..].iter().take_while(|c| c.is_ascii_digit()).count();
    // Groups 2 and 3 after group 1 ended at `i`; no backtracking into group 1 can help, since
    // a shorter group 1 leaves a digit next, which neither `d` nor `[nrhms]|$` accepts.
    let tail = |i: usize| -> Option<(usize, String)> {
        let j = i + s[i..].iter().take_while(|&&c| c == b'd').count();
        match s.get(j) {
            None => Some((j - i, String::new())),
            Some(&c) if b"nrhms".contains(&c) => Some((j - i, (c as char).to_string())),
            _ => None,
        }
    };
    for p in 0..=s.len() {
        let mut group1_end = None;
        let a = digits_from(p);
        if s.get(a) == Some(&b'/') && s.get(a + 1).is_some_and(u8::is_ascii_digit) {
            group1_end = Some(digits_from(a + 1));
        } else if a > p {
            group1_end = Some(a);
        }
        if let Some(e) = group1_end
            && let Some((dots, t)) = tail(e)
        {
            return Some(DurationString {
                duration: duration_string[p..e].to_string(),
                dots,
                type_: if t.is_empty() { "n".to_string() } else { t },
            });
        }
        if s.get(p).is_some_and(u8::is_ascii_lowercase)
            && let Some((dots, t)) = tail(p + 1)
        {
            return Some(DurationString {
                duration: duration_string[p..p + 1].to_string(),
                dots,
                type_: if t.is_empty() { "n".to_string() } else { t },
            });
        }
    }
    None
}

/// What `Flow.parseNoteStruct` returns. `custom_types` is the sparse JS array.
#[derive(Clone, Debug, PartialEq)]
pub struct ParsedNoteStruct {
    pub duration: String,
    pub type_: String,
    pub custom_types: Vec<Option<String>>,
    pub dots: f64,
    pub ticks: f64,
}

/// `Flow.parseNoteStruct({ duration, type, keys, dots })`. `Ok(None)` where JS returns null;
/// `Err` where `durationToTicks` throws on an unknown duration.
pub fn parse_note_struct(
    duration: &str,
    type_: Option<&str>,
    keys: Option<&[String]>,
    dots: Option<f64>,
) -> vex::Result<Option<ParsedNoteStruct>> {
    let Some(duration_string_data) = parse_note_duration_string(duration) else { return Ok(None) };

    let Some(mut ticks) = duration_to_ticks(&duration_string_data.duration)? else { return Ok(None) };

    let mut custom_types: Vec<Option<String>> = Vec::new();
    let type_ = match type_.filter(|t| !t.is_empty()) {
        Some(t) => {
            if !GLYPH_PROPS_VALID_TYPES.iter().any(|(k, _)| *k == t) {
                return Ok(None);
            }
            t.to_string()
        }
        None => {
            if let Some(keys) = keys {
                for (i, k) in keys.iter().enumerate() {
                    let result: Vec<&str> = k.split('/').collect();
                    if result.len() == 3 {
                        if custom_types.len() <= i {
                            custom_types.resize(i + 1, None);
                        }
                        custom_types[i] = Some(result[2].to_string());
                    }
                }
            }
            duration_string_data.type_.clone()
        }
    };

    let dots = match dots {
        Some(d) if vex::truthy(d) => d,
        _ => duration_string_data.dots as f64,
    };

    let mut current_ticks = ticks;
    let mut i = 0.0;
    while i < dots {
        if current_ticks <= 1.0 {
            return Ok(None);
        }
        current_ticks /= 2.0;
        ticks += current_ticks;
        i += 1.0;
    }

    Ok(Some(ParsedNoteStruct { duration: duration_string_data.duration, type_, custom_types, dots, ticks }))
}

/// `Flow.durationAliases`.
pub static DURATION_ALIASES: &[(&str, &str)] = &[("w", "1"), ("h", "2"), ("q", "4"), ("b", "256")];

/// `Flow.durationToTicks.durations`.
pub static DURATIONS: &[(&str, f64)] = &[
    ("1/2", RESOLUTION * 2.0),
    ("1", RESOLUTION / 1.0),
    ("2", RESOLUTION / 2.0),
    ("4", RESOLUTION / 4.0),
    ("8", RESOLUTION / 8.0),
    ("16", RESOLUTION / 16.0),
    ("32", RESOLUTION / 32.0),
    ("64", RESOLUTION / 64.0),
    ("128", RESOLUTION / 128.0),
    ("256", RESOLUTION / 256.0),
];

/// `Flow.sanitizeDuration(duration)`: resolves aliases (`'q'` → `'4'`).
pub fn sanitize_duration(duration: &str) -> vex::Result<String> {
    let duration = DURATION_ALIASES.iter().find(|(k, _)| *k == duration).map_or(duration, |(_, v)| *v);
    if !DURATIONS.iter().any(|(k, _)| *k == duration) {
        return Err(RuntimeError::new("BadArguments", format!("The provided duration is not valid: {duration}")));
    }
    Ok(duration.to_string())
}

/// `Flow.durationToFraction(duration)`.
pub fn duration_to_fraction(duration: &str) -> vex::Result<Fraction> {
    let mut f = Fraction::default();
    f.parse(&sanitize_duration(duration)?);
    Ok(f)
}

/// `Flow.durationToNumber(duration)`.
pub fn duration_to_number(duration: &str) -> vex::Result<f64> {
    Ok(duration_to_fraction(duration)?.value())
}

/// `Flow.durationToTicks(duration)`.
pub fn duration_to_ticks(duration: &str) -> vex::Result<Option<f64>> {
    let duration = sanitize_duration(duration)?;
    Ok(DURATIONS.iter().find(|(k, _)| *k == duration).map(|(_, v)| *v))
}

// ---------------------------------------------------------------------------- glyph props

/// How a glyph-props object answers `getWidth(scale)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GlyphWidth {
    /// The common `getWidth`: width of `new Glyph(this.code_head || default, scale)`.
    Glyph(&'static str),
    /// The slash noteheads' `() => Flow.SLASH_NOTEHEAD_WIDTH`.
    Slash,
}

/// What `Flow.getGlyphProps` returns: `{ ...code.common, ...glyphTypeProperties }`.
#[derive(Clone, Debug, PartialEq)]
pub struct GlyphProps {
    pub get_width: GlyphWidth,
    pub stem: bool,
    pub stem_offset: f64,
    pub flag: bool,
    pub beam_count: Option<f64>,
    pub code_flag_upstem: Option<&'static str>,
    pub code_flag_downstem: Option<&'static str>,
    pub stem_up_extension: f64,
    pub stem_down_extension: f64,
    pub tabnote_stem_up_extension: f64,
    pub tabnote_stem_down_extension: f64,
    /// `dot_shiftY`.
    pub dot_shift_y: f64,
    pub line_above: f64,
    pub line_below: f64,
    pub code_head: Option<&'static str>,
    pub rest: bool,
    /// StaveNote overwrites it with the rest key (`this.glyph.position = key`).
    pub position: Option<String>,
    pub code: Option<&'static str>,
    pub shift_right: Option<f64>,
    pub stem_up_x_offset: Option<f64>,
    pub stem_down_x_offset: Option<f64>,
    pub stem_up_y_offset: Option<f64>,
    pub stem_down_y_offset: Option<f64>,
    pub stem_up_y_shift: Option<f64>,
    pub stem_down_y_shift: Option<f64>,
}

impl GlyphProps {
    /// `getWidth(scale = Flow.DEFAULT_NOTATION_FONT_SCALE)`. Builds a Glyph, so it bumps the
    /// Element id like JS.
    pub fn get_width(&self, scale: Option<f64>) -> f64 {
        match self.get_width {
            GlyphWidth::Glyph(default) => {
                let scale = scale.unwrap_or(DEFAULT_NOTATION_FONT_SCALE);
                Glyph::new(self.code_head.filter(|c| !c.is_empty()).unwrap_or(default), scale).get_metrics().width
            }
            GlyphWidth::Slash => SLASH_NOTEHEAD_WIDTH,
        }
    }
}

/// `Flow.getGlyphProps.validTypes`.
pub static GLYPH_PROPS_VALID_TYPES: &[(&str, &str)] =
    &[("n", "note"), ("r", "rest"), ("h", "harmonic"), ("m", "muted"), ("s", "slash")];

struct DurationCommon {
    width_glyph: &'static str,
    stem: bool,
    flag: bool,
    beam_count: Option<f64>,
    flags: Option<(&'static str, &'static str)>,
    stem_extension: f64,
    tabnote_stem_extension: (f64, f64),
}

/// The type-specific keys of `duration_codes[d].type[t]`.
#[derive(Clone, Copy, Default)]
struct TypeProps {
    code_head: Option<&'static str>,
    stem_offset: Option<f64>,
    stem: Option<bool>,
    flag: Option<bool>,
    rest: bool,
    position: Option<&'static str>,
    dot_shift_y: Option<f64>,
    line_above: Option<f64>,
    line_below: Option<f64>,
    slash: bool,
}

fn duration_common(duration: &str) -> Option<DurationCommon> {
    let c = |width_glyph, stem, flag, beam_count, flags, stem_extension, tab| DurationCommon {
        width_glyph,
        stem,
        flag,
        beam_count,
        flags,
        stem_extension,
        tabnote_stem_extension: tab,
    };
    Some(match duration {
        "1/2" => c("v53", false, false, None, None, -STEM_HEIGHT, (-STEM_HEIGHT, -STEM_HEIGHT)),
        "1" => c("v1d", false, false, None, None, -STEM_HEIGHT, (-STEM_HEIGHT, -STEM_HEIGHT)),
        "2" => c("v81", true, false, None, None, 0.0, (0.0, 0.0)),
        "4" => c("vb", true, false, None, None, 0.0, (0.0, 0.0)),
        "8" => c("vb", true, true, Some(1.0), Some(("v54", "v9a")), 0.0, (0.0, 0.0)),
        "16" => c("vb", true, true, Some(2.0), Some(("v3f", "v8f")), 0.0, (0.0, 0.0)),
        "32" => c("vb", true, true, Some(3.0), Some(("v47", "v2a")), 9.0, (8.0, 5.0)),
        "64" => c("vb", true, true, Some(4.0), Some(("va9", "v58")), 13.0, (12.0, 9.0)),
        "128" => c("vb", true, true, Some(5.0), Some(("v9b", "v30")), 22.0, (21.0, 18.0)),
        _ => return None,
    })
}

fn duration_type(duration: &str, type_: &str) -> Option<TypeProps> {
    let head = |code| TypeProps { code_head: Some(code), ..TypeProps::default() };
    let muted = |code, stem_offset: Option<f64>| TypeProps { code_head: Some(code), stem_offset, ..TypeProps::default() };
    let rest = |code, position, dot_shift_y, lines: Option<(f64, f64)>, stem: Option<bool>, flag: Option<bool>| TypeProps {
        code_head: Some(code),
        rest: true,
        position: Some(position),
        dot_shift_y: Some(dot_shift_y),
        line_above: lines.map(|l| l.0),
        line_below: lines.map(|l| l.1),
        stem,
        flag,
        ..TypeProps::default()
    };
    let slash = TypeProps { slash: true, position: Some("B/4"), ..TypeProps::default() };
    let (n, h, m, r) = match duration {
        "1/2" => (head("v53"), head("v59"), muted("vf", Some(0.0)), rest("v31", "B/5", 0.5, None, None, None)),
        "1" => (head("v1d"), head("v46"), muted("v92", Some(-3.0)), rest("v5c", "D/5", 0.5, None, None, None)),
        "2" => (head("v81"), head("v2d"), muted("v95", Some(-3.0)), rest("vc", "B/4", -0.5, None, Some(false), None)),
        "4" => (
            head("vb"),
            head("v22"),
            muted("v3e", Some(-3.0)),
            rest("v7c", "B/4", -0.5, Some((1.5, 1.5)), Some(false), None),
        ),
        "8" => (
            head("vb"),
            head("v22"),
            muted("v3e", None),
            rest("va5", "B/4", -0.5, Some((1.0, 1.0)), Some(false), Some(false)),
        ),
        "16" => (
            head("vb"),
            head("v22"),
            muted("v3e", None),
            rest("v3c", "B/4", -0.5, Some((1.0, 2.0)), Some(false), Some(false)),
        ),
        "32" => (
            head("vb"),
            head("v22"),
            muted("v3e", None),
            rest("v55", "B/4", -1.5, Some((2.0, 2.0)), Some(false), Some(false)),
        ),
        "64" => (
            head("vb"),
            head("v22"),
            muted("v3e", None),
            rest("v38", "B/4", -1.5, Some((2.0, 3.0)), Some(false), Some(false)),
        ),
        "128" => (
            head("vb"),
            head("v22"),
            muted("v3e", None),
            rest("vaa", "B/4", 1.5, Some((3.0, 3.0)), Some(false), Some(false)),
        ),
        _ => return None,
    };
    match type_ {
        "n" => Some(n),
        "h" => Some(h),
        "m" => Some(m),
        "r" => Some(r),
        "s" => Some(slash),
        _ => None,
    }
}

/// `Flow.getGlyphProps(duration, type)`. `Ok(None)` where JS returns null.
pub fn get_glyph_props(duration: &str, type_: Option<&str>) -> vex::Result<Option<GlyphProps>> {
    let duration = sanitize_duration(duration)?;
    let Some(common) = duration_common(&duration) else { return Ok(None) };
    let type_ = type_.filter(|t| !t.is_empty()).unwrap_or("n");

    let mut props = GlyphProps {
        get_width: GlyphWidth::Glyph(common.width_glyph),
        stem: common.stem,
        stem_offset: 0.0,
        flag: common.flag,
        beam_count: common.beam_count,
        code_flag_upstem: common.flags.map(|f| f.0),
        code_flag_downstem: common.flags.map(|f| f.1),
        stem_up_extension: common.stem_extension,
        stem_down_extension: common.stem_extension,
        tabnote_stem_up_extension: common.tabnote_stem_extension.0,
        tabnote_stem_down_extension: common.tabnote_stem_extension.1,
        dot_shift_y: 0.0,
        line_above: 0.0,
        line_below: 0.0,
        code_head: None,
        rest: false,
        position: None,
        code: None,
        shift_right: None,
        stem_up_x_offset: None,
        stem_down_x_offset: None,
        stem_up_y_offset: None,
        stem_down_y_offset: None,
        stem_up_y_shift: None,
        stem_down_y_shift: None,
    };

    if let Some(t) = duration_type(&duration, type_) {
        props.code_head = t.code_head;
        if let Some(v) = t.stem_offset {
            props.stem_offset = v;
        }
        if let Some(v) = t.stem {
            props.stem = v;
        }
        if let Some(v) = t.flag {
            props.flag = v;
        }
        props.rest = t.rest;
        props.position = t.position.map(str::to_string);
        if let Some(v) = t.dot_shift_y {
            props.dot_shift_y = v;
        }
        if let Some(v) = t.line_above {
            props.line_above = v;
        }
        if let Some(v) = t.line_below {
            props.line_below = v;
        }
        if t.slash {
            props.get_width = GlyphWidth::Slash;
        }
    } else {
        let Some(custom) = custom_note_head(&type_.to_uppercase()) else { return Ok(None) };
        props.code_head = Some(custom.code);
        props.code = Some(custom.code);
        props.shift_right = custom.shift_right;
        props.stem_up_x_offset = custom.stem_up_x_offset;
        props.stem_down_x_offset = custom.stem_down_x_offset;
        props.stem_up_y_offset = custom.stem_up_y_offset;
        props.stem_down_y_offset = custom.stem_down_y_offset;
        props.stem_up_y_shift = custom.stem_up_y_shift;
        props.stem_down_y_shift = custom.stem_down_y_shift;
    }
    Ok(Some(props))
}

// ---------------------------------------------------------------------------- SMuFL

/// `Flow.smufl.to_code_points`.
pub static SMUFL_TO_CODE_POINTS: &[(&str, &str)] = &[
    ("bracketTop", "v1b"),
    ("bracketBottom", "v10"),
    ("barlineTick", "v6f"),
    ("segno", "v8c"),
    ("coda", "v4d"),
    ("gClef", "v83"),
    ("cClef", "vad"),
    ("fClef", "v79"),
    ("unpitchedPercussionClef1", "v59"),
    ("6stringTabClef", "v2f"),
    ("timeSig0", "v0"),
    ("timeSig1", "v1"),
    ("timeSig2", "v2"),
    ("timeSig3", "v3"),
    ("timeSig4", "v4"),
    ("timeSig5", "v5"),
    ("timeSig6", "v6"),
    ("timeSig7", "v7"),
    ("timeSig8", "v8"),
    ("timeSig9", "v9"),
    ("timeSigCommon", "v41"),
    ("timeSigCutCommon", "vb6"),
    ("noteheadDoubleWhole", "v53"),
    ("noteheadWhole", "v1d"),
    ("noteheadHalf", "v81"),
    ("noteheadBlack", "vb"),
    ("noteheadXWhole", "v92"),
    ("noteheadXHalf", "v95"),
    ("noteheadXBlack", "v3e"),
    ("noteheadCircleX", "v3b"),
    ("noteheadTriangleUpWhole", "v49"),
    ("noteheadTriangleUpHalf", "v93"),
    ("noteheadTriangleUpBlack", "v40"),
    ("noteheadDiamondWhole", "v46"),
    ("noteheadDiamondHalf", "v2d"),
    ("noteheadDiamondBlack", "v22"),
    ("augmentationDot", "v23"),
    ("tremolo1", "v74"),
    ("flag8thUp", "v54"),
    ("flag8thDown", "v9a"),
    ("flag16thUp", "v3f"),
    ("flag16thDown", "v8f"),
    ("flag32ndUp", "v47"),
    ("flag32ndDown", "v2a"),
    ("flag64thUp", "va9"),
    ("flag64thDown", "v58"),
    ("flag128thUp", "v9b"),
    ("flag128thDown", "v30"),
    ("accidentalFlat", "v44"),
    ("accidentalNatural", "v4e"),
    ("accidentalSharp", "v18"),
    ("accidentalDoubleSharp", "v7f"),
    ("accidentalDoubleFlat", "v26"),
    ("accidentalParensLeft", "v9c"),
    ("accidentalParensRight", "v84"),
    ("accidentalQuarterToneFlatStein", "vab"),
    ("accidentalThreeQuarterTonesFlatZimmermann", "v9e"),
    ("accidentalQuarterToneSharpStein", "v78"),
    ("accidentalThreeQuarterTonesSharpStein", "v51"),
    ("accidentalBuyukMucennebFlat", "v39"),
    ("accidentalBakiyeFlat", "vb7"),
    ("accidentalKomaSharp", "v51"),
    ("accidentalKucukMucennebSharp", "v8d"),
    ("accidentalKoron", "vd1"),
    ("accidentalSori", "vd0"),
    ("articAccentAbove", "v42"),
    ("articAccentBelow", "v42"),
    ("articTenutoAbove", "v25"),
    ("articTenutoBelow", "v25"),
    ("articStaccatoAbove", "v23"),
    ("articStaccatoBelow", "v23"),
    ("articStaccatissimoAbove", "v28"),
    ("articMarcatoAbove", "va"),
    ("fermataAbove", "v43"),
    ("fermataBelow", "v5b"),
    ("breathMarkComma", "v6c"),
    ("breathMarkUpbow", "v8a"),
    ("caesura", "v34"),
    ("caesuraCurved", "v4b"),
    ("restMaxima", "v59"),
    ("restDoubleWhole", "v31"),
    ("restWhole", "v5c"),
    ("restHalf", "vc"),
    ("restQuarter", "v7c"),
    ("rest8th", "va5"),
    ("rest16th", "v3c"),
    ("rest32nd", "v55"),
    ("rest64th", "v38"),
    ("rest128th", "vaa"),
    ("dynamicPiano", "vbf"),
    ("dynamicMezzo", "v62"),
    ("dynamicForte", "vba"),
    ("dynamicRinforzando", "vba"),
    ("dynamicSforzando", "v4a"),
    ("dynamicZ", "v80"),
    ("ornamentTrill", "v1f"),
    ("ornamentTurn", "v72"),
    ("ornamentTurnSlash", "v33"),
    ("ornamentMordent", "v45"),
    ("ornamentMordentInverted", "v1e"),
    ("ornamentTremblement", "v86"),
    ("ornamentPrecompAppoggTrill", "v20"),
    ("ornamentPrecompSlideTrillDAnglebert", "v60"),
    ("ornamentPrecompSlideTrillBach", "v29"),
    ("ornamentPrecompTrillSuffixDandrieu", "v6d"),
    ("ornamentPrecompDoubleCadenceUpperPrefix", "vb4"),
    ("ornamentPrecompDoubleCadenceUpperPrefixTurn", "v68"),
    ("ornamentPrecompTrillLowerSuffix", "v2c"),
    ("stringsDownBow", "v94"),
    ("stringsUpBow", "v75"),
    ("stringsHarmonic", "vb9"),
    ("pluckedSnapPizzicatoAbove", "v94"),
    ("pluckedLeftHandPizzicato", "v8b"),
    ("keyboardPedalPed", "v36"),
    ("keyboardPedalUp", "v5d"),
    ("pictChokeCymbal", "vb3"),
    ("wiggleArpeggiatoUp", "va3"),
    ("arrowheadBlackUp", "vc3"),
    ("arrowheadBlackDown", "v52"),
];

/// `Flow.smufl.to_code_points[name]`.
pub fn smufl_to_code_point(name: &str) -> Option<&'static str> {
    SMUFL_TO_CODE_POINTS.iter().find(|(k, _)| *k == name).map(|(_, v)| *v)
}

/// A voice time, `{ num_beats, beat_value, resolution }`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VoiceTime {
    pub num_beats: f64,
    pub beat_value: f64,
    pub resolution: f64,
}

/// `Flow.TIME4_4`.
pub const TIME4_4: VoiceTime = VoiceTime { num_beats: 4.0, beat_value: 4.0, resolution: RESOLUTION };

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_properties_lines_and_values() {
        let p = key_properties("c/4", None, None).unwrap();
        assert_eq!((p.key.as_str(), p.octave, p.line, p.int_value, p.stroke), ("C", 4.0, 0.0, Some(48.0), 1.0));
        assert_eq!(p.accidental, Some(None));
        let p = key_properties("f#/5", Some("bass"), None).unwrap();
        assert_eq!((p.line, p.int_value, p.stroke), (11.0, Some(66.0), -1.0));
        assert_eq!(p.accidental, Some(Some("#".to_string())));
        let p = key_properties("a/5", None, None).unwrap();
        assert_eq!(p.stroke, -1.0);
        let p = key_properties("c/5", None, Some(1.0)).unwrap();
        assert_eq!(p.octave, 4.0);
        let p = key_properties("x/2", None, None).unwrap();
        assert_eq!((p.octave, p.int_value, p.code.as_deref(), p.shift_right), (4.0, None, Some("v3e"), Some(5.5)));
        let p = key_properties("g/4/x2", None, None).unwrap();
        assert_eq!((p.code.as_deref(), p.shift_right, p.stem_up_y_offset), (Some("v3e"), Some(0.5), Some(4.0)));
        assert_eq!(key_properties("c", None, None).unwrap_err().code, "BadArguments");
        assert_eq!(key_properties("h/4", None, None).unwrap_err().code, "BadArguments");
        assert_eq!(key_properties("c/4", Some("tab"), None).unwrap_err().code, "BadArgument");
    }

    #[test]
    fn duration_strings_follow_the_regex() {
        let p = |s| parse_note_duration_string(s).map(|d| (d.duration, d.dots, d.type_));
        assert_eq!(p("q"), Some(("q".into(), 0, "n".into())));
        assert_eq!(p("8dr"), Some(("8".into(), 1, "r".into())));
        assert_eq!(p("4dd"), Some(("4".into(), 2, "n".into())));
        assert_eq!(p("1/2"), Some(("1/2".into(), 0, "n".into())));
        assert_eq!(p("16s"), Some(("16".into(), 0, "s".into())));
        assert_eq!(p("4/x"), Some(("x".into(), 0, "n".into())));
        assert_eq!(p("12/"), None);
        assert_eq!(p(""), None);
    }

    #[test]
    fn note_structs_add_dot_ticks() {
        let n = parse_note_struct("4d", None, None, None).unwrap().unwrap();
        assert_eq!((n.ticks, n.dots, n.type_.as_str()), (6144.0, 1.0, "n"));
        let keys = vec!["c/4".to_string(), "e/4/x2".to_string()];
        let n = parse_note_struct("8", None, Some(&keys), None).unwrap().unwrap();
        assert_eq!(n.custom_types, vec![None, Some("x2".to_string())]);
        assert!(parse_note_struct("4", Some("z"), None, None).unwrap().is_none());
        assert!(parse_note_struct("x", None, None, None).is_err());
        assert_eq!(duration_to_ticks("h").unwrap(), Some(8192.0));
        assert_eq!(duration_to_number("1/2").unwrap(), 0.5);
    }

    #[test]
    fn glyph_props_merge_common_and_type() {
        let p = get_glyph_props("8", Some("r")).unwrap().unwrap();
        assert_eq!((p.code_head, p.stem, p.flag, p.rest, p.line_below), (Some("va5"), false, false, true, 1.0));
        assert_eq!(p.beam_count, Some(1.0));
        let p = get_glyph_props("q", None).unwrap().unwrap();
        assert_eq!((p.code_head, p.stem, p.position.as_deref()), (Some("vb"), true, None));
        let p = get_glyph_props("2", Some("s")).unwrap().unwrap();
        assert_eq!((p.code_head, p.get_width(None)), (None, SLASH_NOTEHEAD_WIDTH));
        let p = get_glyph_props("4", Some("x3")).unwrap().unwrap();
        assert_eq!((p.code_head, p.stem_up_x_offset), (Some("v3b"), Some(-1.2)));
        assert!(get_glyph_props("4", Some("zz")).unwrap().is_none());
    }

    /// From `tests/keysignature_tests.js` "Key Parser Test".
    #[test]
    fn key_signature_parser() {
        for bad in ["asdf", "D!", "E#", "D#", "#", "b", "Kb", "Fb", "Dbm", "B#m"] {
            assert_eq!(key_signature(bad).unwrap_err().code, "BadKeySignature", "{bad}");
        }
        for good in ["B", "C", "Fm", "Ab", "Abm", "F#", "G#m"] {
            key_signature(good).unwrap();
        }
        let a = key_signature("A").unwrap();
        assert_eq!(a.iter().map(|k| k.line).collect::<Vec<_>>(), vec![0.0, 1.5, -0.5]);
    }

    #[test]
    fn small_lookups() {
        assert_eq!(integer_to_note(1.0).unwrap(), "C#");
        assert!(integer_to_note(12.0).is_err());
        assert_eq!(accidental_columns_table(3, "second_on_bottom"), Some(&[1.0, 2.0, 3.0][..]));
        assert_eq!(ornament_codes("tr"), Some("v1f"));
        assert_eq!(accidental_codes("bb").unwrap().paren_right_padding_adjustment, -2.0);
        assert_eq!(unicode("flat"), Some("\u{266D}"));
        assert_eq!(smufl_to_code_point("gClef"), Some("v83"));
        assert_eq!(tab_to_glyph("12", 1.0, false).get_width(), 14.0);
    }
}
