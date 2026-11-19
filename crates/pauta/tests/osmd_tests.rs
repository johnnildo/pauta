//! OSMD's unit tests that cover the reader and the cursor, ported from
//! `test/Common/FileIO/{Xml,Mxl}_Test.ts`, `test/MusicalScore/ScoreIO/{MusicSheetReader,Key}_Test.ts`
//! and the model-level cursor tests of `test/Common/OSMD/OSMD_Test.ts`. Tests that need
//! OSMD's sample scores read them from `$OSMD_TEST_DATA` (default
//! `~/repos/reference/osmd-1.9.7/test/data`) and are skipped when it is missing.

use std::path::PathBuf;

use pauta::common::file_io::IXmlElement;
use pauta::common::file_io::mxl::mxl_to_xml_string;
use pauta::musical_score::MusicSheet;
use pauta::musical_score::graphical::EngravingRules;
use pauta::musical_score::instrument::Instrument;
use pauta::musical_score::ix::InstrumentIx;
use pauta::musical_score::score_io::MusicSheetReader;
use pauta::musical_score::voice_data::NoteHeadShape;
use pauta::musical_score::voice_data::instructions::{InstructionKind, KeyEnum, RhythmSymbolEnum};
use pauta::open_sheet_music_display::{LoadContent, OpenSheetMusicDisplay};

fn data_dir() -> Option<PathBuf> {
    let dir = std::env::var("OSMD_TEST_DATA").map(PathBuf::from).unwrap_or_else(|_| {
        PathBuf::from(std::env::var("HOME").unwrap_or_default()).join("repos/reference/osmd-1.9.7/test/data")
    });
    dir.is_dir().then_some(dir)
}

fn read_sheet(xml: &str, path: &str) -> MusicSheet {
    let root = IXmlElement::parse_document(xml).unwrap();
    MusicSheetReader::new(Vec::new(), EngravingRules::default()).create_music_sheet(&root, path).unwrap()
}

fn load_sample(name: &str) -> Option<OpenSheetMusicDisplay> {
    let bytes = std::fs::read(data_dir()?.join(name)).unwrap();
    let mut osmd = OpenSheetMusicDisplay::new();
    let content = String::from_utf8_lossy(&bytes);
    osmd.load(LoadContent::Str(&content), "Untitled Score").unwrap();
    Some(osmd)
}

// --- Xml_Test.ts ---

const XML_TEST_DATA: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
<!DOCTYPE score-partwise PUBLIC \"-//Recordare//DTD MusicXML 2.0 Partwise//EN\" \"http://www.musicxml.org/dtds/partwise.dtd\">\
<score-partwise>  <identification>    <encoding>      <software>Example Software name</software>      \
<encoding-date>2016-04-04</encoding-date>      </encoding>    </identification>   <credit page=\"1\"> \
<credit-words justify=\"center\" valign=\"top\">Example Credit Words</credit-words> </credit>  </score-partwise>";

#[test]
fn xml_element() {
    let doc = IXmlElement::parse_document(XML_TEST_DATA).unwrap();
    assert_eq!(doc.name, "score-partwise");
    assert!(doc.element("identification").is_some());
    let software = doc.element("identification").unwrap().element("encoding").unwrap().element("software").unwrap();
    assert_eq!(software.value, "Example Software name");
}

#[test]
fn xml_attribute() {
    let doc = IXmlElement::parse_document(XML_TEST_DATA).unwrap();
    assert_eq!(doc.element("credit").unwrap().attributes()[0].name, "page");
    let credit_words = doc.element("credit").unwrap().element("credit-words").unwrap();
    assert_eq!(credit_words.attributes().len(), 2);
    assert_eq!(credit_words.attribute("justify"), Some("center"));
}

#[test]
fn xml_test_set_loads() {
    let Some(dir) = data_dir() else { return };
    for score in [
        "ActorPreludeSample.xml",
        "Beethoven_AnDieFerneGeliebte.xml",
        "CharlesGounod_Meditation.xml",
        "Debussy_Mandoline.xml",
        "Dichterliebe01.xml",
        "JohannSebastianBach_Air.xml",
        "JohannSebastianBach_PraeludiumInCDur_BWV846_1.xml",
        "JosephHaydn_ConcertanteCello.xml",
        "Mozart_AnChloe.xml",
        "Mozart_DasVeilchen.xml",
        "MuzioClementi_SonatinaOpus36No1_Part1.xml",
        "MuzioClementi_SonatinaOpus36No1_Part2.xml",
        "MuzioClementi_SonatinaOpus36No3_Part1.xml",
        "MuzioClementi_SonatinaOpus36No3_Part2.xml",
        "Saltarello.xml",
        "ScottJoplin_EliteSyncopations.xml",
        "ScottJoplin_The_Entertainer.xml",
        "TelemannWV40.102_Sonate-Nr.1.1-Dolce.xml",
        "TelemannWV40.102_Sonate-Nr.1.2-Allegro-F-Dur.xml",
        "VariousChordTests.musicxml",
    ] {
        // VariousChordTests.musicxml is not in 1.9.7's test/data
        if dir.join(score).exists() {
            assert!(load_sample(score).is_some(), "{score}");
        }
    }
}

// --- Mxl_Test.ts ---

#[test]
fn mxl_files_read() {
    let Some(dir) = data_dir() else { return };
    for score in ["Mozart_Clarinet_Quintet_Excerpt.mxl", "test_mxl_with_utf-16_xml.mxl"] {
        let xml = mxl_to_xml_string(&std::fs::read(dir.join(score)).unwrap()).unwrap();
        let root = IXmlElement::parse_document(&xml).unwrap();
        assert_eq!(root.name, "score-partwise", "{score}");
    }
}

#[test]
fn mxl_corrupted_file() {
    assert!(mxl_to_xml_string(b"").is_err());
}

// --- MusicSheetReader_Test.ts ---

#[test]
fn music_sheet_reader_clementi() {
    let Some(dir) = data_dir() else { return };
    let path = "test/data/MuzioClementi_SonatinaOpus36No1_Part1.xml";
    let xml = std::fs::read_to_string(dir.join("MuzioClementi_SonatinaOpus36No1_Part1.xml")).unwrap();
    let root = IXmlElement::parse_document(&xml).unwrap();
    let mut reader = MusicSheetReader::new(Vec::new(), EngravingRules::default());
    let sheet = reader.create_music_sheet(&root, path).unwrap();
    assert_eq!(sheet.title_string(), "Sonatina Op.36 No 1 Teil 1 Allegro");
    assert_eq!(sheet.composer_string(), "Muzio Clementi");
    assert_eq!(sheet.source_measures.len(), 38);
    assert_eq!(reader.complete_number_of_staves(), 2);
    assert_eq!(sheet.instruments.len(), 2);
    assert_eq!(sheet.instrumental_groups.len(), 2);
    assert_eq!(sheet.instruments[0].name(), "Piano (right)");
    assert_eq!(sheet.instruments[1].name(), "Piano (left)");
}

#[test]
fn music_sheet_reader_notehead_none() {
    let Some(dir) = data_dir() else { return };
    let xml = std::fs::read_to_string(dir.join("test_notehead_none_hidden.musicxml")).unwrap();
    let sheet = read_sheet(&xml, "test/data/test_notehead_none_hidden.musicxml");
    assert!(!sheet.source_measures.is_empty());
    let measure = &sheet.source_measures[0];
    let first_note = |container: usize| {
        let c = sheet.vertical_container(measure.vertical_source_staff_entry_containers[container]);
        let sse = sheet.source_staff_entry(c.staff_entries[0].unwrap());
        let ve = sheet.voice_entry(sse.voice_entries[0]);
        sheet.note(ve.notes[0])
    };
    let note = first_note(0);
    assert_eq!(note.notehead.as_ref().unwrap().shape(), NoteHeadShape::None);
    // hidden through the notehead, not through print-object
    assert!(note.print_object);
    if let Some(h) = &first_note(1).notehead {
        assert_ne!(h.shape(), NoteHeadShape::None);
    }
}

// --- Key_Test.ts ---

fn music_xml_with_key(fifths: Option<i32>, mode: Option<&str>, time_symbol: &str) -> String {
    let mode_element = mode.map(|m| format!("<mode>{m}</mode>")).unwrap_or_default();
    // `fifths ? … : ""`: 0 gives no element
    let fifths_element = fifths.filter(|&f| f != 0).map(|f| format!("<fifths>{f}</fifths>")).unwrap_or_default();
    let time_symbol_attribute = if time_symbol.is_empty() { String::new() } else { format!("symbol=\"{time_symbol}\"") };
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="no"?>
<!DOCTYPE score-partwise PUBLIC "-//Recordare//DTD MusicXML 3.0 Partwise//EN" "http://www.musicxml.org/dtds/partwise.dtd">
<score-partwise version="3.0">
  <part-list><score-part id="P1"><part-name>Music</part-name></score-part></part-list>
  <part id="P1">
    <measure number="1">
      <attributes>
        <divisions>1</divisions>
        <key>{fifths_element}{mode_element}</key>
        <time {time_symbol_attribute}><beats>4</beats><beat-type>4</beat-type></time>
        <clef><sign>G</sign><line>2</line></clef>
      </attributes>
      <note><pitch><step>C</step><octave>4</octave></pitch><duration>4</duration><type>whole</type></note>
    </measure>
  </part>
</score-partwise>"#
    )
}

fn first_key(sheet: &MusicSheet) -> (i32, Option<KeyEnum>) {
    let m = &sheet.source_measures[0];
    let k = m.get_key_instruction(sheet, 0).expect("key instruction");
    let key = sheet.instruction(k).key().unwrap();
    (key.key(), key.mode())
}

#[test]
fn key_two_fifths_elements() {
    let xml = music_xml_with_key(None, None, "").replace("<key></key>", "<key><fifths>1</fifths><fifths>2</fifths><fifths>3</fifths></key>");
    let (_, mode) = first_key(&read_sheet(&xml, "template.xml"));
    assert_eq!(mode, Some(KeyEnum::None));
}

#[test]
fn key_without_mode() {
    assert_eq!(first_key(&read_sheet(&music_xml_with_key(Some(0), None, ""), "template.xml")), (0, Some(KeyEnum::None)));
}

#[test]
fn major_and_minor_keys() {
    for (mode, key_enum) in [("major", KeyEnum::Major), ("minor", KeyEnum::Minor)] {
        for fifths in -7..=8 {
            let sheet = read_sheet(&music_xml_with_key(Some(fifths), Some(mode), ""), "template.xml");
            assert_eq!(first_key(&sheet), (fifths, Some(key_enum)), "{fifths} {mode}");
        }
    }
}

#[test]
fn time_symbols() {
    for (symbol, expected) in [("common", RhythmSymbolEnum::Common), ("cut", RhythmSymbolEnum::Cut)] {
        let sheet = read_sheet(&music_xml_with_key(Some(1), Some("major"), symbol), "template.xml");
        let sse = sheet.source_measures[0].first_instructions_staff_entries[0].unwrap();
        for &i in &sheet.source_staff_entry(sse).instructions {
            if let InstructionKind::Rhythm(r) = &sheet.instruction(i).kind {
                assert_eq!(r.symbol_enum, expected);
            }
        }
    }
}

// --- OSMD_Test.ts (cursor) ---

#[test]
fn cursor_with_hidden_instrument() {
    let Some(mut osmd) = load_sample("MuzioClementi_SonatinaOpus36No1_Part1.xml") else { return };
    let (cursor, sheet) = osmd.cursor().unwrap();
    Instrument::set_visible(sheet, InstrumentIx::new(1), false);
    cursor.reset(sheet);
    for _ in 0..100 {
        cursor.next(sheet);
    }
    // after 100 steps in the visible part: the 3rd note of measure 17, a C
    let notes = cursor.notes_under_cursor(sheet, None);
    assert_eq!(sheet.note(notes[0]).half_tone, 60.0);
}

#[test]
fn cursor_past_end_and_beginning() {
    let Some(mut osmd) = load_sample("MuzioClementi_SonatinaOpus36No1_Part1.xml") else { return };
    let (cursor, sheet) = osmd.cursor().unwrap();
    assert!(!cursor.notes_under_cursor(sheet, None).is_empty());
    cursor.previous(sheet); // before the first timestamp
    assert!(cursor.notes_under_cursor(sheet, None).is_empty());
    cursor.next(sheet);
    assert!(!cursor.notes_under_cursor(sheet, None).is_empty());
    assert_eq!(cursor.iterator().current_time_stamp.real_value(), 0.0);
    // the repeat makes the walk longer than 260 steps
    for _ in 0..260 {
        cursor.next(sheet);
    }
    assert!(!cursor.iterator().end_reached());
    for _ in 0..260 {
        cursor.next(sheet);
    }
    assert!(cursor.iterator().end_reached());
    cursor.previous(sheet);
    cursor.previous(sheet);
    assert!(!cursor.iterator().end_reached());
}

#[test]
fn voices_and_notes_under_cursor() {
    let Some(mut osmd) = load_sample("MuzioClementi_SonatinaOpus36No1_Part1.xml") else { return };
    let (cursor, sheet) = osmd.cursor().unwrap();
    assert_eq!(cursor.voices_under_cursor(sheet, None).len(), 2);
    assert_eq!(cursor.voices_under_cursor(sheet, Some(InstrumentIx::new(1))).len(), 1);
    assert_eq!(cursor.notes_under_cursor(sheet, Some(InstrumentIx::new(0))).len(), 1);
    assert_eq!(cursor.notes_under_cursor(sheet, None).len(), 2);
}

#[test]
fn cursor_skips_notehead_none() {
    let Some(mut osmd) = load_sample("test_cursor_skip_notehead_none.musicxml") else { return };
    let (cursor, sheet) = osmd.cursor().unwrap();
    cursor.set_skip_invisible_notes(true);
    assert_eq!(cursor.iterator().current_time_stamp.real_value(), 0.0);
    let half_tone = |cursor: &pauta::open_sheet_music_display::Cursor, sheet: &MusicSheet| {
        let notes = cursor.notes_under_cursor(sheet, None);
        assert!(!notes.is_empty());
        sheet.note(notes[0]).half_tone
    };
    let first = half_tone(cursor, sheet);
    cursor.next(sheet);
    let second = half_tone(cursor, sheet);
    assert_ne!(second, first);
    cursor.next(sheet);
    let third = half_tone(cursor, sheet);
    assert_ne!(third, second);
}

#[test]
fn cursor_keeps_notehead_none_when_not_skipping() {
    let Some(mut osmd) = load_sample("test_cursor_skip_notehead_none.musicxml") else { return };
    let (cursor, sheet) = osmd.cursor().unwrap();
    cursor.set_skip_invisible_notes(false);
    assert_eq!(cursor.iterator().current_time_stamp.real_value(), 0.0);
    assert!(!cursor.notes_under_cursor(sheet, None).is_empty());
    for _ in 0..4 {
        cursor.next(sheet);
        assert!(!cursor.notes_under_cursor(sheet, None).is_empty());
    }
    assert!(cursor.iterator().current_time_stamp.real_value() > 0.0);
}
