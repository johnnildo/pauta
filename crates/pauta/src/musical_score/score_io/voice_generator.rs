//! Port of `src/MusicalScore/ScoreIO/VoiceGenerator.ts` (OSMD 1.9.7).
//!
//! The generator does not hold the sheet or the instrument's `SlurReader`; both are passed
//! in. JS exceptions inside `read` become `Err(String)` and end in `read`'s catch, which
//! records the note as erroneous and keeps going, as OSMD does.

use std::collections::BTreeMap;

use crate::common::data_objects::{AccidentalEnum, Fraction, NoteEnum, Pitch};
use crate::common::enums::TieTypes;
use crate::common::file_io::IXmlElement;
use crate::common::js::{js_parse_float, js_parse_int};
use crate::musical_score::ix::*;
use crate::musical_score::music_sheet::MusicSheet;
use crate::musical_score::score_io::music_symbol_modules::articulation_reader::ArticulationReader;
use crate::musical_score::score_io::music_symbol_modules::lyrics_reader::LyricsReader;
use crate::musical_score::score_io::music_symbol_modules::slur_reader::SlurReader;
use crate::musical_score::voice_data::expressions::PlacementEnum;
use crate::musical_score::voice_data::tab_note::{Bend, TabNote};
use crate::musical_score::voice_data::{
    Arpeggio, ArpeggioType, Beam, LinkedVoice, Note, NoteType, NoteTypeHandler, Notehead, SourceStaffEntry,
    StaffEntryLink, StemDirectionType, Tie, TremoloInfo, Tuplet, Voice, VoiceEntry,
};

/// Everything `read` gets besides the XML node, in OSMD's parameter order.
#[derive(Clone, Debug)]
pub struct NoteReadParams {
    pub note_duration: Fraction,
    pub type_duration: Option<Fraction>,
    pub note_type_xml: NoteType,
    pub normal_notes: f64,
    pub rest_note: bool,
    pub parent_staff_entry: SourceStaffEntryIx,
    pub parent_measure: SourceMeasureIx,
    pub measure_start_absolute_timestamp: Fraction,
    pub max_tie_note_fraction: Fraction,
    pub chord: bool,
    pub octave_plus_one: bool,
    pub print_object: bool,
    pub is_cue_note: bool,
    pub is_grace_note: bool,
    pub stem_direction_xml: StemDirectionType,
    pub tremolo_info: Option<TremoloInfo>,
    pub stem_color_xml: Option<String>,
    pub notehead_color_xml: Option<String>,
    pub vibrato_strokes: bool,
    pub dots_xml: usize,
}

/// A JS object key from `parseInt`: NaN is stored as the key "NaN".
fn number_key(n: f64) -> i64 {
    if n.is_nan() { i64::MIN } else { n as i64 }
}

#[derive(Clone, Debug)]
pub struct VoiceGenerator {
    lyrics_reader: LyricsReader,
    articulation_reader: ArticulationReader,
    voice: VoiceIx,
    current_voice_entry: Option<VoiceEntryIx>,
    current_note: Option<NoteIx>,
    current_measure: Option<SourceMeasureIx>,
    current_staff_entry: Option<SourceStaffEntryIx>,
    staff: StaffIx,
    instrument: InstrumentIx,
    /// A stack.
    open_beams: Vec<BeamIx>,
    beam_number_offset: f64,
    current_octave_shift: f64,
    /// By tuplet number (integer keys, so ascending).
    tuplet_dict: BTreeMap<i64, TupletIx>,
    open_tuplet_number: f64,
}

impl VoiceGenerator {
    /// Creates the voice (linked to `main_voice` if given) and registers it with the
    /// instrument and the staff.
    pub fn new(sheet: &mut MusicSheet, staff: StaffIx, voice_id: f64, main_voice: Option<VoiceIx>) -> VoiceGenerator {
        let instrument = sheet.staff(staff).parent_instrument;
        let voice = match main_voice {
            Some(m) => LinkedVoice::create(instrument, voice_id, m),
            None => Voice::new(instrument, voice_id),
        };
        let voice = sheet.push_voice(voice);
        // apparently necessary for cursor.next(), see OSMD's "cursor with hidden instrument" test
        sheet.instrument_mut(instrument).voices.push(voice);
        sheet.staff_mut(staff).voices.push(voice);
        VoiceGenerator {
            lyrics_reader: LyricsReader::new(),
            articulation_reader: ArticulationReader::new(),
            voice,
            current_voice_entry: None,
            current_note: None,
            current_measure: None,
            current_staff_entry: None,
            staff,
            instrument,
            open_beams: Vec::new(),
            beam_number_offset: 0.0,
            current_octave_shift: 0.0,
            tuplet_dict: BTreeMap::new(),
            open_tuplet_number: 0.0,
        }
    }

    pub fn get_voice(&self) -> VoiceIx {
        self.voice
    }

    pub fn octave_shift(&self) -> f64 {
        self.current_octave_shift
    }

    pub fn set_octave_shift(&mut self, value: f64) {
        self.current_octave_shift = value;
    }

    /// Creates a voice entry in `parent_staff_entry`, and in the voice if `add_to_voice`.
    #[allow(clippy::too_many_arguments)]
    pub fn create_voice_entry(
        &mut self,
        sheet: &mut MusicSheet,
        music_timestamp: Fraction,
        parent_staff_entry: SourceStaffEntryIx,
        add_to_voice: bool,
        is_grace: bool,
        grace_note_slash: bool,
        grace_slur: bool,
    ) {
        let ve = VoiceEntry::create(
            sheet,
            Fraction::create_from_fraction(&music_timestamp),
            self.voice,
            Some(parent_staff_entry),
            is_grace,
            grace_note_slash,
            grace_slur,
        );
        self.current_voice_entry = Some(ve);
        if add_to_voice {
            sheet.voice_mut(self.voice).voice_entries.push(ve);
        }
    }

    /// Creates the note and reads lyrics, articulations, beams, ties, slurs, tuplets.
    /// Returns the current note (the previous one if this note failed, like OSMD).
    pub fn read(
        &mut self,
        sheet: &mut MusicSheet,
        slur_reader: &mut SlurReader,
        note_node: &IXmlElement,
        p: &NoteReadParams,
    ) -> Option<NoteIx> {
        self.current_staff_entry = Some(p.parent_staff_entry);
        self.current_measure = Some(p.parent_measure);
        if let Err(err) = self.try_read(sheet, slur_reader, note_node, p) {
            sheet.sheet_errors().push_measure_error("Ignored erroneous Note.");
            sheet.sheet_errors().push_measure_error(err);
        }
        self.current_note
    }

    fn try_read(
        &mut self,
        sheet: &mut MusicSheet,
        slur_reader: &mut SlurReader,
        note_node: &IXmlElement,
        p: &NoteReadParams,
    ) -> Result<(), String> {
        let note = if p.rest_note {
            let rest = note_node.element("rest").ok_or("TypeError: rest node")?;
            self.add_rest_note(sheet, &rest, p)?
        } else {
            self.add_single_note(sheet, note_node, p)?
        };
        self.current_note = Some(note);
        sheet.note_mut(note).dots_xml = Some(p.dots_xml);
        let ve = self.current_voice_entry.ok_or("TypeError: no voice entry")?;
        // `elements()` is always truthy, so every note marks the instrument as having lyrics
        let lyric_elements = note_node.elements("lyric");
        self.lyrics_reader.add_lyric_entry(sheet, &lyric_elements, ve);
        sheet.instrument_mut(sheet.voice(self.voice).parent).has_lyrics = true;
        let mut has_tuplet_command = false;
        if let Some(notation_node) = note_node.element("notations") {
            self.read_articulations(sheet, &notation_node, ve, note);
            let slur_elements = notation_node.elements("slur");
            let slide_elements = notation_node.elements("slide");
            let gliss_elements = notation_node.elements("glissando");
            let note_ve = sheet.note(note).voice_entry;
            if (!slur_elements.is_empty() || !slide_elements.is_empty()) && !sheet.voice_entry(note_ve).is_grace {
                slur_reader.add_slur(sheet, &slur_elements, note);
                if !slide_elements.is_empty() {
                    slur_reader.add_slur(sheet, &slide_elements, note);
                }
                if !gliss_elements.is_empty() {
                    slur_reader.add_slur(sheet, &gliss_elements, note);
                }
            }
            let tuplet_elements = notation_node.elements("tuplet");
            if !tuplet_elements.is_empty() {
                self.open_tuplet_number = self.add_tuplet(sheet, note_node, &tuplet_elements)?;
                has_tuplet_command = true;
            }
            if let Some(arpeggio_node) = notation_node.element("arpeggiate") {
                let current_arpeggio = match sheet.voice_entry(ve).arpeggio {
                    Some(a) => a,
                    None => {
                        let sse = self.current_staff_entry.expect("staff entry");
                        let existing = sheet
                            .source_staff_entry(sse)
                            .voice_entries
                            .iter()
                            .find_map(|&v| sheet.voice_entry(v).arpeggio);
                        match existing {
                            // an arpeggio in another voice at this timestamp: add the notes there
                            Some(a) => a,
                            None => {
                                let arpeggio_type = match arpeggio_node.attribute("direction") {
                                    Some("up") => ArpeggioType::RollUp,
                                    Some("down") => ArpeggioType::RollDown,
                                    _ => ArpeggioType::ArpeggioDirectionless,
                                };
                                let a = sheet.push_arpeggio(Arpeggio::new(ve, arpeggio_type));
                                sheet.voice_entry_mut(ve).arpeggio = Some(a);
                                a
                            }
                        }
                    }
                };
                Arpeggio::add_note(sheet, current_arpeggio, note);
            }
            // ties must be the last check
            let tied_node_list = notation_node.elements("tied");
            if !tied_node_list.is_empty() {
                self.add_tie(sheet, &tied_node_list, TieTypes::Simple)?;
            }
            if let Some(technical_node) = notation_node.element("technical") {
                let hammer = technical_node.elements("hammer-on");
                if !hammer.is_empty() {
                    self.add_tie(sheet, &hammer, TieTypes::Hammeron)?;
                }
                let pulloff = technical_node.elements("pull-off");
                if !pulloff.is_empty() {
                    self.add_tie(sheet, &pulloff, TieTypes::Pulloff)?;
                }
            }
        }
        // a time-modification puts the note into the open tuplet, unless this note opened it
        if note_node.element("time-modification").is_some() && !has_tuplet_command {
            self.handle_time_modification_node(sheet, note_node)?;
        }
        Ok(())
    }

    /// Creates a [`StaffEntryLink`] and returns the staff entry on `index` it links to.
    pub fn check_for_staff_entry_link(
        &mut self,
        sheet: &mut MusicSheet,
        index: usize,
        current_staff: StaffIx,
        current_staff_entry: SourceStaffEntryIx,
        current_measure: SourceMeasureIx,
    ) -> Result<SourceStaffEntryIx, String> {
        let ve = self.current_voice_entry.ok_or("TypeError: no voice entry")?;
        let link = sheet.push_staff_entry_link(StaffEntryLink::new(ve));
        sheet.staff_entry_link_mut(link).link_staff_entries.push(current_staff_entry);
        sheet.source_staff_entry_mut(current_staff_entry).staff_entry_link = Some(link);
        let link_music_timestamp = Fraction::create_from_fraction(&sheet.voice_entry(ve).timestamp);
        let container = sheet
            .source_measure(current_measure)
            .get_vertical_container_by_timestamp(sheet, &link_music_timestamp)
            .ok_or("TypeError: no vertical container")?;
        let sse = match sheet.vertical_container(container).get(index) {
            Some(s) => s,
            None => {
                let s = sheet.push_source_staff_entry(SourceStaffEntry::new(Some(container), Some(current_staff)));
                sheet.vertical_container_mut(container).set(index, Some(s));
                s
            }
        };
        sheet.source_staff_entry_mut(sse).voice_entries.push(ve);
        sheet.staff_entry_link_mut(link).link_staff_entries.push(sse);
        sheet.source_staff_entry_mut(sse).staff_entry_link = Some(link);
        Ok(sse)
    }

    pub fn check_for_open_beam(&mut self, sheet: &mut MusicSheet) {
        if !self.open_beams.is_empty() && self.current_note.is_some() {
            self.handle_open_beam(sheet);
        }
    }

    /// Deletes open ties that end within their measure. Unused by OSMD (it deletes valid
    /// ties, osmd #1530).
    pub fn check_open_ties(&mut self, sheet: &mut MusicSheet) {
        let dict = sheet.staff(self.staff).open_tie_dict.clone();
        for (key, tie) in dict {
            let start = sheet.note(sheet.tie(tie).start_note());
            let ts = start.parent_staff_entry.and_then(|s| sheet.source_staff_entry(s).timestamp(sheet));
            let Some(ts) = ts else { continue };
            if Fraction::plus(ts, sheet.tie(tie).duration(sheet))
                .lt(&sheet.source_measure(start.source_measure).duration)
            {
                sheet.staff_mut(self.staff).open_tie_dict.remove(&key);
            }
        }
    }

    pub fn has_voice_entry(&self) -> bool {
        self.current_voice_entry.is_some()
    }

    fn read_articulations(&self, sheet: &mut MusicSheet, notation_node: &IXmlElement, ve: VoiceEntryIx, note: NoteIx) {
        if let Some(n) = notation_node.element("articulations") {
            self.articulation_reader.add_articulation_expression(sheet, &n, ve);
        }
        if let Some(n) = notation_node.element("fermata") {
            self.articulation_reader.add_fermata(sheet, &n, ve);
        }
        if let Some(n) = notation_node.element("technical") {
            self.articulation_reader.add_technical_articulations(sheet, &n, ve, note);
        }
        if let Some(n) = notation_node.element("ornaments") {
            // tremolo is read per note in add_single_note
            self.articulation_reader.add_ornament(sheet, &n, ve);
        }
    }

    fn add_single_note(
        &mut self,
        sheet: &mut MusicSheet,
        node: &IXmlElement,
        p: &NoteReadParams,
    ) -> Result<NoteIx, String> {
        let mut note_alter;
        let mut accidental_value: Option<String> = None;
        let mut note_accidental = AccidentalEnum::None;
        let mut note_step = NoteEnum::C;
        let mut display_step_unpitched = Some(NoteEnum::C);
        let mut note_octave = 0.0;
        let mut display_octave_unpitched = 0.0;
        let mut playback_instrument_id = None;
        let mut notehead_shape_xml: Option<String> = None;
        let mut notehead_filled_xml: Option<bool> = None;
        for note_element in node.elements_all() {
            match note_element.name.as_str() {
                "pitch" => {
                    for pitch_element in note_element.elements_all() {
                        notehead_shape_xml = None;
                        notehead_filled_xml = None;
                        match pitch_element.name.as_str() {
                            "step" => match note_enum_from_name(&pitch_element.value) {
                                Some(step) => note_step = step,
                                None => sheet.sheet_errors().push_measure_error("Invalid pitch while reading note."),
                            },
                            "alter" => {
                                note_alter = js_parse_float(&pitch_element.value);
                                if note_alter.is_nan() {
                                    sheet.sheet_errors().push_measure_error("Invalid alteration while reading note.");
                                } else {
                                    // may be overwritten by an <accidental>
                                    note_accidental = Pitch::accidental_from_half_tones(note_alter);
                                }
                            }
                            "octave" => {
                                note_octave = js_parse_int(&pitch_element.value);
                                if note_octave.is_nan() {
                                    sheet.sheet_errors().push_measure_error("Invalid octave value while reading note.");
                                }
                            }
                            _ => {}
                        }
                    }
                }
                "accidental" => {
                    let value = note_element.value.clone();
                    match value.as_str() {
                        "natural" => note_accidental = AccidentalEnum::Natural,
                        // ambiguous in the alter value
                        "slash-flat" => note_accidental = AccidentalEnum::SlashFlat,
                        "slash-quarter-sharp" => note_accidental = AccidentalEnum::SlashQuarterSharp,
                        "slash-sharp" => note_accidental = AccidentalEnum::SlashSharp,
                        "double-slash-flat" => note_accidental = AccidentalEnum::DoubleSlashFlat,
                        "sori" => note_accidental = AccidentalEnum::Sori,
                        "koron" => note_accidental = AccidentalEnum::Koron,
                        _ => {}
                    }
                    accidental_value = Some(value);
                }
                "unpitched" => {
                    let staffline_count = {
                        let first_staff = sheet.instrument(self.instrument).staves[0];
                        sheet.staff(first_staff).staffline_count
                    };
                    if let Some(octave) = note_element.element("display-octave") {
                        note_octave = js_parse_int(&octave.value);
                        display_octave_unpitched = note_octave - 3.0;
                        if p.octave_plus_one {
                            note_octave += 1.0;
                        }
                        if staffline_count == 1.0 {
                            display_octave_unpitched += 1.0;
                        }
                    }
                    if let Some(step) = note_element.element("display-step") {
                        // an invalid step leaves noteStep undefined in OSMD; it keeps C here
                        let maybe_step = note_enum_from_name(&step.value.to_uppercase());
                        if let Some(s) = maybe_step {
                            note_step = s;
                        }
                        let mut note_value_shift = sheet.rules.percussion_xml_display_step_note_value_shift;
                        if staffline_count == 1.0 {
                            // one-line percussion scores: three lines lower
                            note_value_shift -= 3;
                        }
                        let (shifted, octave_shift) = Pitch::line_shift_from_note_enum(note_step, note_value_shift);
                        display_step_unpitched = maybe_step.map(|_| shifted);
                        display_octave_unpitched += f64::from(octave_shift);
                    }
                }
                "instrument" => {
                    if let Some(a) = &note_element.first_attribute {
                        playback_instrument_id = Some(a.value.clone());
                    }
                }
                "notehead" => {
                    notehead_shape_xml = Some(note_element.value.clone());
                    if let Some(filled) = note_element.attribute("filled") {
                        notehead_filled_xml = Some(filled == "yes");
                    }
                }
                _ => {}
            }
        }
        note_octave -= f64::from(Pitch::octave_xml_difference());
        // DIVERGENCE: a NaN octave (unparsable XML) becomes 0; OSMD carries NaN through Pitch.
        let octave = if note_octave.is_nan() { 0 } else { note_octave as i32 };
        let pitch = Pitch::with_details(note_step, octave, note_accidental, accidental_value, false, None);
        let note_length = Fraction::create_from_fraction(&p.note_duration);
        let mut string_number = -1.0;
        let mut fret_number = -1.0;
        let mut bends = Vec::new();
        if let Some(technical_node) = node.element("notations").and_then(|n| n.element("technical")) {
            if let Some(s) = technical_node.element("string") {
                string_number = js_parse_int(&s.value);
            }
            if let Some(f) = technical_node.element("fret") {
                fret_number = js_parse_int(&f.value);
            }
            for bend in technical_node.elements("bend") {
                let alter = bend.element("bend-alter").ok_or("TypeError: bend without bend-alter")?;
                let direction = if bend.element("release").is_some() { "down" } else { "up" };
                bends.push(Bend { bendalter: js_parse_int(&alter.value), direction: direction.to_string() });
            }
        }
        let ve = self.current_voice_entry.ok_or("TypeError: no voice entry")?;
        let mut note = Note::new(
            ve,
            self.current_staff_entry,
            note_length,
            Some(pitch),
            self.current_measure.expect("measure"),
            false,
        );
        if !(string_number < 0.0 || fret_number < 0.0) {
            note.tab = Some(TabNote::new(string_number, fret_number, bends, p.vibrato_strokes));
        }
        Self::add_note_info(&mut note, p, display_step_unpitched, Some(display_octave_unpitched));
        note.type_length = p.type_duration;
        note.is_grace_note = p.is_grace_note;
        note.stem_direction_xml = p.stem_direction_xml;
        note.tremolo_info = p.tremolo_info;
        note.playback_instrument_id = playback_instrument_id;
        if notehead_shape_xml.as_deref().is_some_and(|s| s != "normal") || notehead_filled_xml.is_some() {
            // OSMD calls `shapeTypeXml.toLowerCase()`, which throws for an undefined shape
            let shape = notehead_shape_xml.as_deref().ok_or("TypeError: notehead shape undefined")?;
            note.notehead = Some(Notehead::new(Some(note.length), shape, notehead_filled_xml));
        }
        let mut stem_color_xml = p.stem_color_xml.clone();
        if p.stem_direction_xml == StemDirectionType::None {
            stem_color_xml = Some("#00000000".to_string()); // transparent
        }
        let note = sheet.push_note(note);
        let entry = sheet.voice_entry_mut(ve);
        entry.notes.push(note);
        entry.stem_direction_xml = p.stem_direction_xml;
        if let Some(c) = stem_color_xml.filter(|c| !c.is_empty()) {
            entry.stem_color_xml = Some(c.clone());
            entry.stem_color = Some(c.clone());
            sheet.note_mut(note).stem_color_xml = Some(c);
        }
        // `node.elements("beam")` is an array, always truthy
        if !p.chord {
            self.create_beam(sheet, node, note)?;
        }
        Ok(note)
    }

    fn add_rest_note(
        &mut self,
        sheet: &mut MusicSheet,
        node: &IXmlElement,
        p: &NoteReadParams,
    ) -> Result<NoteIx, String> {
        let rest_fraction = Fraction::create_from_fraction(&p.note_duration);
        let mut display_step = None;
        let mut display_octave = None;
        let mut pitch = None;
        if let (Some(step), Some(octave)) = (node.element("display-step"), node.element("display-octave")) {
            display_step = note_enum_from_name(&step.value.to_uppercase());
            let o = js_parse_int(&octave.value);
            display_octave = (!o.is_nan()).then_some(o as i32);
            // DIVERGENCE: OSMD builds a Pitch even from an invalid step/octave (NaN half tone).
            if let (Some(s), Some(o)) = (display_step, display_octave) {
                pitch = Some(Pitch::with_details(s, o, AccidentalEnum::None, None, true, None));
            }
        }
        let ve = self.current_voice_entry.ok_or("TypeError: no voice entry")?;
        let mut rest =
            Note::new(ve, self.current_staff_entry, rest_fraction, pitch, self.current_measure.expect("measure"), true);
        Self::add_note_info(&mut rest, p, display_step, display_octave.map(f64::from));
        // needed for the tuplet note type, see MusicSheetCalculator.calculateTupletNumbers()
        rest.type_length = p.type_duration;
        let rest = sheet.push_note(rest);
        sheet.voice_entry_mut(ve).notes.push(rest);
        if let Some(&beam) = self.open_beams.last() {
            sheet.beam_mut(beam).extended_note_list.push(rest);
        }
        Ok(rest)
    }

    /// Shared by notes and rests.
    fn add_note_info(note: &mut Note, p: &NoteReadParams, display_step: Option<NoteEnum>, display_octave: Option<f64>) {
        note.note_type_xml = p.note_type_xml;
        note.print_object = p.print_object;
        note.is_cue_note = p.is_cue_note;
        // how many rhythmical notes the notes replace (tuplets: actual/normal notes)
        note.normal_notes = Some(p.normal_notes);
        note.display_step_unpitched = display_step;
        note.display_octave_unpitched = display_octave.map(|o| o as i32);
        note.notehead_color_xml = p.notehead_color_xml.clone();
        note.notehead_color = p.notehead_color_xml.clone();
    }

    fn create_beam(&mut self, sheet: &mut MusicSheet, node: &IXmlElement, note: NoteIx) -> Result<(), String> {
        let result = self.try_create_beam(sheet, node, note);
        if result.is_err() {
            sheet.sheet_errors().push_measure_error("Error while reading beam.");
        }
        result
    }

    fn try_create_beam(&mut self, sheet: &mut MusicSheet, node: &IXmlElement, note: NoteIx) -> Result<(), String> {
        let Some(beam_node) = node.element("beam") else { return Ok(()) };
        if !beam_node.has_attributes {
            return Ok(());
        }
        let Some(beam_attr) = beam_node.attribute("number") else { return Ok(()) };
        let mut beam_number = js_parse_int(beam_attr);
        let main_beam_node = node.elements("beam");
        let current_beam_tag = main_beam_node[0].value.clone();
        if current_beam_tag == "begin" {
            let last_number = self.open_beams.last().map(|&b| sheet.beam(b).beam_number);
            if Some(beam_number) == last_number {
                // a beam with this number is open (error in the XML): bump the number
                self.beam_number_offset += 1.0;
                beam_number += self.beam_number_offset;
            } else if !self.open_beams.is_empty() {
                self.handle_open_beam(sheet);
            }
            let beam = sheet.push_beam(Beam::new(beam_number, self.beam_number_offset));
            self.open_beams.push(beam);
        } else {
            beam_number += self.beam_number_offset;
        }
        if !(beam_number > 0.0 && beam_number <= self.open_beams.len() as f64) {
            return Ok(()); // invalid beam number
        }
        let open_beam = self.open_beams[beam_number as usize - 1];
        let current_ve = self.current_voice_entry;
        let same_voice_entry =
            sheet.beam(open_beam).notes.iter().any(|&n| Some(sheet.note(n).voice_entry) == current_ve);
        if !same_voice_entry {
            Beam::add_note_to_beam(sheet, open_beam, Some(note));
            // a secondary beam ends while beam 1 continues: VexFlow breaks after this note
            if current_beam_tag == "continue"
                && main_beam_node.len() > 1
                && main_beam_node[1..].iter().any(|b| b.value == "end")
            {
                let note_index = sheet.beam(open_beam).notes.len() - 1;
                if note_index > 0 {
                    sheet.beam_mut(open_beam).secondary_break_indices.push(note_index);
                }
            }
            if current_beam_tag == "end" {
                self.end_beam();
            }
        }
        Ok(())
    }

    fn end_beam(&mut self) {
        self.open_beams.pop();
        self.beam_number_offset = f64::max(0.0, self.beam_number_offset - 1.0);
    }

    /// Closes the last open beam at the end of a measure (or before a new one begins).
    fn handle_open_beam(&mut self, sheet: &mut MusicSheet) {
        let open_beam = *self.open_beams.last().expect("an open beam");
        let notes = sheet.beam(open_beam).notes.clone();
        if notes.is_empty() {
            self.end_beam();
            return;
        }
        if notes.len() == 1 {
            sheet.note_mut(notes[0]).beam = None;
            self.end_beam();
            return;
        }
        let beam_last_note = *notes.last().unwrap();
        if self.current_note == Some(beam_last_note) {
            self.end_beam();
            return;
        }
        let measure = self.current_measure.expect("measure");
        let sse = sheet.note(beam_last_note).parent_staff_entry.expect("beam note staff entry");
        let ts = sheet.source_staff_entry(sse).timestamp(sheet).expect("timestamp");
        // getVerticalContainerIndexByTimestamp returns -1 when missing
        let horizontal_index = sheet
            .source_measure(measure)
            .get_vertical_container_index_by_timestamp(sheet, &ts)
            .map_or(-1, |i| i as i64);
        let container = sheet.source_staff_entry(sse).vertical_container_parent.expect("container");
        let vertical_index = sheet.vertical_container(container).staff_entries.iter().position(|&s| s == Some(sse));
        let containers = sheet.source_measure(measure).vertical_source_staff_entry_containers.clone();
        if horizontal_index < containers.len() as i64 - 1 {
            let next_container = containers[(horizontal_index + 1) as usize];
            let next = vertical_index.and_then(|v| sheet.vertical_container(next_container).get(v));
            if let Some(next) = next {
                for ve in sheet.source_staff_entry(next).voice_entries.clone() {
                    if sheet.voice_entry(ve).parent_voice == self.voice {
                        let candidate = sheet.voice_entry(ve).notes[0];
                        if sheet.note(candidate).length.lte(&Fraction::of(1.0, 8.0)) {
                            let last = *self.open_beams.last().expect("an open beam");
                            Beam::add_note_to_beam(sheet, last, Some(candidate));
                        }
                        self.end_beam();
                    }
                }
            }
        } else {
            self.end_beam();
        }
    }

    fn add_tuplet(
        &mut self,
        sheet: &mut MusicSheet,
        node: &IXmlElement,
        tuplet_node_list: &[IXmlElement],
    ) -> Result<f64, String> {
        let mut bracketed = false;
        let mut bracketed_xml_value = None;
        let rules_ratioed = sheet.rules.tuplets_ratioed;
        let ratioed_use_xml = sheet.rules.tuplets_ratioed_use_xml_value;
        let note = self.current_note.expect("current note");
        if tuplet_node_list.len() > 1 {
            let time_mod_node = node.element("time-modification").and_then(|t| t.element("actual-notes"));
            for tuplet_node in tuplet_node_list {
                match tuplet_node.attribute("bracket") {
                    Some("yes") => {
                        bracketed = true;
                        bracketed_xml_value = Some(true);
                    }
                    Some("no") => bracketed_xml_value = Some(false),
                    _ => {}
                }
                let mut ratioed = rules_ratioed;
                if tuplet_node.attribute("show-number") == Some("both") && ratioed_use_xml {
                    ratioed = true;
                }
                let show_number_none_given = Self::read_show_number_none_given(tuplet_node);
                let type_ = tuplet_node.attribute("type");
                if type_ == Some("start") {
                    let mut tuplet_number = 1.0;
                    if let Some(n) = tuplet_node.attribute("number") {
                        tuplet_number = js_parse_int(n);
                    }
                    let mut tuplet_label_number = 0.0;
                    if let Some(t) = &time_mod_node {
                        tuplet_label_number = js_parse_int(&t.value);
                        if tuplet_label_number.is_nan() {
                            sheet.sheet_errors().push_measure_error("Invalid tuplet note duration.");
                            return Err("Invalid tuplet note duration.".into());
                        }
                    }
                    let mut tuplet = Tuplet::new(tuplet_label_number, bracketed);
                    tuplet.ratioed = ratioed;
                    tuplet.bracketed_xml_value = bracketed_xml_value;
                    tuplet.show_number_none_given_in_xml = show_number_none_given;
                    tuplet.tuplet_label_number_placement = Some(PlacementEnum::Above);
                    if let Some(placement) = tuplet_node.attribute("placement") {
                        if placement == "below" {
                            tuplet.tuplet_label_number_placement = Some(PlacementEnum::Below);
                        }
                        tuplet.placement_from_xml = true;
                    }
                    let key = number_key(tuplet_number);
                    if self.tuplet_dict.remove(&key).is_some() {
                        if self.tuplet_dict.is_empty() {
                            self.open_tuplet_number = 0.0;
                        } else if self.tuplet_dict.len() > 1 {
                            self.open_tuplet_number -= 1.0;
                        }
                    }
                    let fraction = self.get_tuplet_note_duration_from_type(sheet, node)?;
                    tuplet.notes.push(vec![note]);
                    tuplet.fractions.push(fraction);
                    let t = sheet.push_tuplet(tuplet);
                    self.tuplet_dict.insert(key, t);
                    sheet.note_mut(note).tuplet = Some(t);
                    self.open_tuplet_number = tuplet_number;
                } else if type_.ok_or("TypeError: tuplet without type")? == "stop" {
                    let mut tuplet_number = 1.0;
                    if let Some(n) = tuplet_node.attribute("number") {
                        tuplet_number = js_parse_int(n);
                    }
                    let key = number_key(tuplet_number);
                    if let Some(&t) = self.tuplet_dict.get(&key) {
                        if let Some(placement) = tuplet_node.attribute("placement") {
                            let tuplet = sheet.tuplet_mut(t);
                            tuplet.tuplet_label_number_placement =
                                Some(if placement == "below" { PlacementEnum::Below } else { PlacementEnum::Above });
                            tuplet.placement_from_xml = true;
                        }
                        sheet.tuplet_mut(t).notes.push(vec![note]);
                        Self::placement_from_first_non_rest(sheet, t);
                        let fraction = self.get_tuplet_note_duration_from_type(sheet, node)?;
                        sheet.tuplet_mut(t).fractions.push(fraction);
                        sheet.note_mut(note).tuplet = Some(t);
                        self.tuplet_dict.remove(&key);
                        if self.tuplet_dict.is_empty() {
                            self.open_tuplet_number = 0.0;
                        } else if self.tuplet_dict.len() > 1 {
                            self.open_tuplet_number -= 1.0;
                        }
                    }
                }
            }
        } else if let Some(n) = tuplet_node_list.first()
            && n.has_attributes
        {
            let type_ = n.attribute("type").ok_or("TypeError: tuplet without type")?;
            let mut tuplet_number = 1.0;
            if let Some(num) = n.attribute("number") {
                tuplet_number = js_parse_int(num);
            }
            let no_tuplet_numbering = tuplet_number.is_nan();
            let show_number_none_given = Self::read_show_number_none_given(n);
            match n.attribute("bracket") {
                Some("yes") => {
                    bracketed = true;
                    bracketed_xml_value = Some(true);
                }
                Some("no") => bracketed_xml_value = Some(false),
                _ => {}
            }
            let mut ratioed = rules_ratioed;
            if n.attribute("show-number") == Some("both") && ratioed_use_xml {
                ratioed = true;
            }
            if type_ == "start" {
                let mut tuplet_label_number = 0.0;
                if let Some(t) = node.element("time-modification").and_then(|t| t.element("actual-notes")) {
                    tuplet_label_number = js_parse_int(&t.value);
                    if tuplet_label_number.is_nan() {
                        sheet.sheet_errors().push_measure_error("Invalid tuplet note duration.");
                        return Err("Invalid tuplet note duration.".into());
                    }
                }
                if no_tuplet_numbering {
                    self.open_tuplet_number += 1.0;
                    tuplet_number = self.open_tuplet_number;
                }
                let key = number_key(tuplet_number);
                let t = match self.tuplet_dict.get(&key) {
                    Some(&t) => t,
                    None => {
                        let mut tuplet = Tuplet::new(tuplet_label_number, bracketed);
                        tuplet.ratioed = ratioed;
                        tuplet.bracketed_xml_value = bracketed_xml_value;
                        tuplet.show_number_none_given_in_xml = show_number_none_given;
                        tuplet.tuplet_label_number_placement = Some(PlacementEnum::Above);
                        let t = sheet.push_tuplet(tuplet);
                        self.tuplet_dict.insert(key, t);
                        t
                    }
                };
                if let Some(placement) = n.attribute("placement") {
                    let tuplet = sheet.tuplet_mut(t);
                    tuplet.tuplet_label_number_placement =
                        Some(if placement == "below" { PlacementEnum::Below } else { PlacementEnum::Above });
                    tuplet.placement_from_xml = true;
                }
                sheet.tuplet_mut(t).notes.push(vec![note]);
                let fraction = self.get_tuplet_note_duration_from_type(sheet, node)?;
                sheet.tuplet_mut(t).fractions.push(fraction);
                sheet.note_mut(note).tuplet = Some(t);
                self.open_tuplet_number = tuplet_number;
            } else if type_ == "stop" {
                if no_tuplet_numbering {
                    tuplet_number = self.open_tuplet_number;
                }
                if let Some(&t) = self.tuplet_dict.get(&number_key(self.open_tuplet_number)) {
                    if let Some(placement) = n.attribute("placement") {
                        let tuplet = sheet.tuplet_mut(t);
                        tuplet.tuplet_label_number_placement =
                            Some(if placement == "below" { PlacementEnum::Below } else { PlacementEnum::Above });
                        tuplet.placement_from_xml = true;
                    }
                    sheet.tuplet_mut(t).notes.push(vec![note]);
                    Self::placement_from_first_non_rest(sheet, t);
                    let fraction = self.get_tuplet_note_duration_from_type(sheet, node)?;
                    sheet.tuplet_mut(t).fractions.push(fraction);
                    sheet.note_mut(note).tuplet = Some(t);
                    if self.tuplet_dict.is_empty() {
                        self.open_tuplet_number = 0.0;
                    } else if self.tuplet_dict.len() > 1 {
                        self.open_tuplet_number -= 1.0;
                    }
                    self.tuplet_dict.remove(&number_key(tuplet_number));
                }
            }
        }
        Ok(self.open_tuplet_number)
    }

    /// Without a placement from the XML, the first non-rest's stem direction decides.
    fn placement_from_first_non_rest(sheet: &mut MusicSheet, t: TupletIx) {
        if sheet.tuplet(t).placement_from_xml {
            return;
        }
        let first = sheet.tuplet(t).notes.iter().flatten().copied().find(|&n| !sheet.note(n).is_rest());
        if let Some(n) = first {
            let below = sheet.note(n).stem_direction_xml == StemDirectionType::Down;
            sheet.tuplet_mut(t).tuplet_label_number_placement =
                Some(if below { PlacementEnum::Below } else { PlacementEnum::Above });
        }
    }

    fn read_show_number_none_given(tuplet_node: &IXmlElement) -> bool {
        tuplet_node.attribute("show-number") == Some("none")
    }

    /// A tuplet note that neither starts nor stops the tuplet.
    fn handle_time_modification_node(&mut self, sheet: &mut MusicSheet, note_node: &IXmlElement) -> Result<(), String> {
        let note = self.current_note.expect("current note");
        let ve = self.current_voice_entry.expect("voice entry");
        if let Some(&t) = self.tuplet_dict.get(&number_key(self.open_tuplet_number)) {
            let last = sheet.tuplet(t).notes.last().ok_or("TypeError: empty tuplet")?;
            let last_ve = sheet.note(last[0]).voice_entry;
            let same = sheet.voice_entry(last_ve).timestamp.equals(&sheet.voice_entry(ve).timestamp);
            if !same {
                let fraction = match self.get_tuplet_note_duration_from_type(sheet, note_node) {
                    Ok(f) => f,
                    Err(e) => {
                        sheet.sheet_errors().push_measure_error("Invalid tuplet number.");
                        return Err(e);
                    }
                };
                let tuplet = sheet.tuplet_mut(t);
                tuplet.notes.push(Vec::new());
                tuplet.fractions.push(fraction);
            }
            sheet.tuplet_mut(t).notes.last_mut().expect("a note list").push(note);
            sheet.note_mut(note).tuplet = Some(t);
        } else if let Some(&first) = sheet.voice_entry(ve).notes.first()
            && let Some(t) = sheet.note(first).tuplet
        {
            sheet.tuplet_mut(t).notes.last_mut().ok_or("TypeError: empty tuplet")?.push(note);
            sheet.note_mut(note).tuplet = Some(t);
        }
        Ok(())
    }

    fn add_tie(
        &mut self,
        sheet: &mut MusicSheet,
        tie_node_list: &[IXmlElement],
        tie_type: TieTypes,
    ) -> Result<(), String> {
        let note = self.current_note.expect("current note");
        if tie_node_list.len() == 1 {
            let tie_node = &tie_node_list[0];
            let tie_direction = Self::get_tie_direction(tie_node);
            let type_ = tie_node.attribute("type").ok_or("TypeError: tie without type")?;
            // errors inside are caught here, like OSMD's inner try
            let inner = (|| -> Result<(), String> {
                if type_ == "start" {
                    // OSMD deletes `openTieDict[num]` only for num < 0 (a no-op); kept.
                    let _num = self.find_current_note_in_tie_dict(sheet, note)?;
                    let new_tie_number = self.get_next_available_number_for_tie(sheet);
                    let tie = Tie::create(sheet, note, tie_type);
                    sheet.staff_mut(self.staff).open_tie_dict.insert(new_tie_number, tie);
                    let t = sheet.tie_mut(tie);
                    t.tie_number = new_tie_number;
                    t.tie_direction = tie_direction;
                } else if type_ == "stop" {
                    let tie_number = self.find_current_note_in_tie_dict(sheet, note)?;
                    if let Some(&tie) = sheet.staff(self.staff).open_tie_dict.get(&tie_number) {
                        Tie::add_note(sheet, tie, note);
                        sheet.staff_mut(self.staff).open_tie_dict.remove(&tie_number);
                    }
                }
                Ok(())
            })();
            if inner.is_err() {
                sheet.sheet_errors().push_measure_error("Error while reading tie.");
            }
        } else if tie_node_list.len() == 2 {
            // stop + start
            let tie_number = self.find_current_note_in_tie_dict(sheet, note)?;
            if tie_number >= 0 {
                let tie = *sheet.staff(self.staff).open_tie_dict.get(&tie_number).ok_or("TypeError: no tie")?;
                Tie::add_note(sheet, tie, note);
                for tie_node in tie_node_list {
                    if tie_node.attribute("type").ok_or("TypeError: tie without type")? == "start" {
                        let placement = Self::get_tie_direction(tie_node);
                        let index = sheet.tie(tie).notes.len() - 1;
                        sheet.tie_mut(tie).note_index_to_tie_direction.insert(index, placement);
                    }
                }
            }
        }
        Ok(())
    }

    fn get_tie_direction(tie_node: &IXmlElement) -> PlacementEnum {
        let mut tie_direction = PlacementEnum::NotYetDefined;
        match tie_node.attribute("placement") {
            Some("above") => tie_direction = PlacementEnum::Above,
            Some("below") => tie_direction = PlacementEnum::Below,
            _ => {}
        }
        match tie_node.attribute("orientation") {
            Some("over") => tie_direction = PlacementEnum::Above,
            Some("under") => tie_direction = PlacementEnum::Below,
            _ => {}
        }
        tie_direction
    }

    /// The first free tie number, starting from 1.
    fn get_next_available_number_for_tie(&self, sheet: &MusicSheet) -> i64 {
        let keys: Vec<i64> = sheet.staff(self.staff).open_tie_dict.keys().copied().collect();
        if keys.is_empty() {
            return 1;
        }
        for (i, &k) in keys.iter().enumerate() {
            if k != i as i64 + 1 {
                return i as i64 + 1;
            }
        }
        keys[keys.len() - 1] + 1
    }

    /// The open tie whose pitch has the same step and octave (or the same tab string), -1
    /// if none. A rest has no pitch: OSMD throws a TypeError there.
    fn find_current_note_in_tie_dict(&self, sheet: &MusicSheet, candidate: NoteIx) -> Result<i64, String> {
        for (&key, &tie) in &sheet.staff(self.staff).open_tie_dict {
            let tie_pitch = sheet.tie(tie).pitch(sheet).ok_or("TypeError: tie without pitch")?;
            let cand = sheet.note(candidate);
            let cand_pitch = cand.pitch.as_ref().ok_or("TypeError: note without pitch")?;
            if tie_pitch.fundamental_note() == cand_pitch.fundamental_note()
                && tie_pitch.octave() == cand_pitch.octave()
            {
                return Ok(key);
            }
            if let Some(tab) = &sheet.note(sheet.tie(tie).start_note()).tab
                && Some(tab.string_number_tab) == cand.tab.as_ref().map(|t| t.string_number_tab)
            {
                return Ok(key);
            }
        }
        Ok(-1)
    }

    /// The `<type>` duration of a tuplet note; `None` without `<type>` (OSMD: undefined).
    fn get_tuplet_note_duration_from_type(
        &self,
        sheet: &mut MusicSheet,
        xml_node: &IXmlElement,
    ) -> Result<Option<Fraction>, String> {
        let Some(type_node) = xml_node.element("type") else { return Ok(None) };
        match NoteTypeHandler::get_note_duration_from_type(&type_node.value) {
            Ok(f) => Ok(Some(f)),
            Err(e) => {
                sheet.sheet_errors().push_measure_error("Invalid note duration.");
                Err(e.message)
            }
        }
    }
}

/// `NoteEnum[name]`.
pub(crate) fn note_enum_from_name(name: &str) -> Option<NoteEnum> {
    Pitch::PITCH_ENUM_VALUES.iter().copied().find(|&n| Pitch::get_note_enum_string(n) == name)
}
