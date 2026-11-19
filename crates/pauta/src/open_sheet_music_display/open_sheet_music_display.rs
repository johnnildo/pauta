//! Port of `src/OpenSheetMusicDisplay/OpenSheetMusicDisplay.ts` (OSMD 1.9.7): the
//! model-level part of `load()`.
//!
//! Left out: the DOM container, URL/AJAX loading, options handling, rendering, backends,
//! zoom and export (layout stream). `load` takes the string or bytes OSMD would get as a
//! string or a `Blob`; a string that is not XML (OSMD treats short ones as URLs) is an
//! error here.

use crate::common::file_io::IXmlElement;
use crate::common::file_io::mxl::mxl_to_xml_string;
use crate::musical_score::graphical::engraving_rules::EngravingRules;
use crate::musical_score::music_sheet::MusicSheet;
use crate::musical_score::score_io::music_sheet_reader::MusicSheetReader;
use crate::musical_score::score_io::music_symbol_modules::tempos_calculator::TemposCalculator;
use crate::open_sheet_music_display::cursor::Cursor;

/// What `load` accepts: a string, or raw file bytes (OSMD's `Blob`).
#[derive(Clone, Copy, Debug)]
pub enum LoadContent<'a> {
    Str(&'a str),
    Bytes(&'a [u8]),
}

pub struct OpenSheetMusicDisplay {
    version: &'static str,
    pub rules: EngravingRules,
    sheet: Option<MusicSheet>,
    pub cursors: Vec<Cursor>,
}

impl Default for OpenSheetMusicDisplay {
    fn default() -> Self {
        OpenSheetMusicDisplay::new()
    }
}

impl OpenSheetMusicDisplay {
    pub fn new() -> Self {
        OpenSheetMusicDisplay {
            version: "1.9.7-release",
            rules: EngravingRules::default(),
            sheet: None,
            cursors: vec![Cursor::new()],
        }
    }

    pub fn version(&self) -> &'static str {
        self.version
    }

    pub fn sheet(&self) -> Option<&MusicSheet> {
        self.sheet.as_ref()
    }

    pub fn sheet_mut(&mut self) -> Option<&mut MusicSheet> {
        self.sheet.as_mut()
    }

    /// The first cursor, with the sheet it walks.
    pub fn cursor(&mut self) -> Option<(&mut Cursor, &mut MusicSheet)> {
        let sheet = self.sheet.as_mut()?;
        Some((&mut self.cursors[0], sheet))
    }

    /// Loads a MusicXML document (or .mxl archive) into the sheet; `temp_title` is the
    /// title when the score has none (OSMD's default: "Untitled Score").
    pub fn load(&mut self, content: LoadContent, temp_title: &str) -> Result<(), String> {
        self.sheet = None;
        match content {
            LoadContent::Bytes(bytes) => match mxl_to_xml_string(bytes) {
                Ok(xml) => self.load(LoadContent::Str(&xml), temp_title),
                // not a zip: read the blob as text
                Err(_) => self.load(LoadContent::Str(&String::from_utf8_lossy(bytes)), temp_title),
            },
            LoadContent::Str(s) => {
                if s.starts_with("PK\u{3}\u{4}") {
                    // a zip in a string: OSMD reads each char as a byte
                    let bytes: Vec<u8> = s.chars().map(|c| c as u32 as u8).collect();
                    let xml =
                        mxl_to_xml_string(&bytes).map_err(|_| "OpenSheetMusicDisplay: Invalid MXL file".to_string())?;
                    return self.load(LoadContent::Str(&xml), temp_title);
                }
                if let Some(rest) = s.strip_prefix("\u{f7ef}\u{f7bb}\u{f7bf}") {
                    return self.load(LoadContent::Str(rest), temp_title);
                }
                // JS `\s` and trim() both include the BOM
                let trimmed = crate::common::js::js_trim(s);
                if !trimmed.starts_with("<?xml") {
                    return Err(if trimmed.len() < 2083 {
                        "OpenSheetMusicDisplay: loading from a URL is not supported".to_string()
                    } else {
                        "[OSMD] osmd.load(string): Could not process string. Did not find <?xml at beginning."
                            .to_string()
                    });
                }
                let root = IXmlElement::parse_document(trimmed)
                    .map_err(|_| "OpenSheetMusicDisplay: Document is not a valid 'partwise' MusicXML".to_string())?;
                if root.name != "score-partwise" {
                    return Err("OpenSheetMusicDisplay: Document is not a valid 'partwise' MusicXML".to_string());
                }
                let mut reader = MusicSheetReader::new(vec![Box::new(TemposCalculator)], self.rules.clone());
                let sheet = reader
                    .create_music_sheet(&root, temp_title)
                    .ok_or_else(|| "given music sheet was incomplete or could not be loaded.".to_string())?;
                self.sheet = Some(sheet);
                self.update_graphic();
                Ok(())
            }
        }
    }

    /// The model part of `updateGraphic`: (re)initialises the cursors.
    pub fn update_graphic(&mut self) {
        if let Some(sheet) = self.sheet.as_mut() {
            for cursor in &mut self.cursors {
                cursor.init(sheet);
            }
        }
    }
}
