//! Port of `src/MusicalScore/ScoreIO/MusicSymbolModules/ExpressionReader.ts` (OSMD 1.9.7).
//!
//! One reader per staff of an instrument. The sheet is passed into each call instead of
//! being stored. Every Fraction the reader keeps or hands to an expression is a clone, so
//! the caller may go on mutating the fractions it passes in.
//!
//! OSMD compares `MultiTempoExpression.Timestamp` with `this.directionTimestamp` by
//! reference, but the tempo expression always holds its own clone: a new
//! MultiTempoExpression is made for every tempo instruction, and the two duplicate checks
//! in `createExpressionFromString` never fire (they and `hasDigit` are left out).
//!
//! `read` returns `Err` where OSMD throws out of it (the InstrumentReader catches that as a
//! measure error); the try/catch blocks inside OSMD's methods that nothing can trigger
//! are left out.

use std::sync::LazyLock;

use regex::Regex;

use crate::common::data_objects::Fraction;
use crate::common::data_objects::fraction::js_round;
use crate::common::enums::{FontStyles, TextAlignmentEnum};
use crate::common::file_io::IXmlElement;
use crate::musical_score::exceptions::MusicSheetReadingException;
use crate::musical_score::ix::*;
use crate::musical_score::music_sheet::MusicSheet;
use crate::common::js::{js_parse_float, js_parse_int, js_trim};
use crate::musical_score::voice_data::expressions::{
    AbstractTempoExpressionRef, ContDynamicEnum, ContinuousDynamicExpression, ContinuousTempoExpression, DynamicEnum,
    ExpressionRef, InstantaneousDynamicExpression, InstantaneousTempoExpression, MoodExpression, MultiExpression,
    MultiTempoExpression, OctaveShift, Pedal, PlacementEnum, RehearsalExpression, UnknownExpression,
};

static SOUND_TEMPO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^([0-9]+)(\.[0-9]+)?$").unwrap());
static FIRST_DIGITS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[0-9]+").unwrap());
static FIRST_DECIMAL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"([0-9]+\.?[0-9]*)").unwrap());

/// `activeInstantaneousDynamic`: OSMD keeps a separate InstantaneousDynamicExpression that
/// never joins a MultiExpression and only reads its `DynEnum` and `StaffNumber` (always 1).
#[derive(Clone, Debug, PartialEq)]
struct ActiveInstantaneousDynamic {
    dyn_enum: Option<DynamicEnum>,
    staff_number: f64,
}

#[derive(Clone, Debug)]
pub struct ExpressionReader {
    placement: PlacementEnum,
    sound_tempo: f64,
    sound_dynamic: f64,
    /// NaN (undefined) until `read_expression_parameters`.
    divisions: f64,
    offset_divisions: f64,
    staff_number: f64,
    global_staff_index: usize,
    direction_timestamp: Option<Fraction>,
    current_multi_tempo_expression: Option<MultiTempoExpressionIx>,
    open_continuous_dynamic_expressions: Vec<ContinuousDynamicExpressionIx>,
    /// Never assigned in OSMD 1.9.7.
    open_continuous_tempo_expression: Option<ContinuousTempoExpressionIx>,
    active_instantaneous_dynamic: Option<ActiveInstantaneousDynamic>,
    /// JS `Map`s keyed by number (SameValueZero, so NaN finds NaN).
    open_octave_shifts: Vec<(f64, OctaveShiftIx)>,
    pending_octave_shift_stops: Vec<(f64, (SourceMeasureIx, Fraction))>,
    last_wedge: Option<ContinuousDynamicExpressionIx>,
    wedge_y_pos_xml: Option<f64>,
    open_pedal: Option<PedalIx>,
    pub get_multi_expression: Option<MultiExpressionIx>,
}

impl ExpressionReader {
    pub fn new(sheet: &MusicSheet, instrument: InstrumentIx, staff_number: usize) -> Self {
        let mut reader = ExpressionReader {
            placement: PlacementEnum::NotYetDefined,
            sound_tempo: 0.0,
            sound_dynamic: 0.0,
            divisions: f64::NAN,
            offset_divisions: 0.0,
            staff_number: staff_number as f64,
            global_staff_index: sheet.get_global_staff_index_of_first_staff(instrument) + (staff_number - 1),
            direction_timestamp: None,
            current_multi_tempo_expression: None,
            open_continuous_dynamic_expressions: Vec::new(),
            open_continuous_tempo_expression: None,
            active_instantaneous_dynamic: None,
            open_octave_shifts: Vec::new(),
            pending_octave_shift_stops: Vec::new(),
            last_wedge: None,
            wedge_y_pos_xml: None,
            open_pedal: None,
            get_multi_expression: None,
        };
        reader.initialize();
        reader
    }

    #[allow(clippy::too_many_arguments)]
    pub fn read_expression_parameters(
        &mut self,
        sheet: &MusicSheet,
        xml_node: &IXmlElement,
        current_instrument: InstrumentIx,
        divisions: f64,
        in_source_measure_current_fraction: Fraction,
        in_source_measure_former_fraction: Option<Fraction>,
        _current_measure_index: usize,
        ignore_divisions_offset: bool,
    ) {
        self.initialize();
        self.divisions = divisions;
        if let Some(offset_node) = xml_node.element("offset")
            && !ignore_divisions_offset
        {
            self.offset_divisions = js_parse_int(&offset_node.value);
        }
        let current = in_source_measure_current_fraction;
        self.direction_timestamp = Some(Fraction::create_from_fraction(&current));
        let mut offset_fraction = Fraction::of(self.offset_divisions.abs(), divisions * 4.0);
        let former = || in_source_measure_former_fraction.expect("ExpressionReader: inSourceMeasureFormerFraction");
        if self.offset_divisions > 0.0 {
            if current.real_value() > 0.0 {
                offset_fraction = Fraction::multiply(Fraction::minus(current, former()), offset_fraction);
                self.direction_timestamp = Some(Fraction::plus(offset_fraction, current));
            } else {
                self.direction_timestamp = Some(Fraction::create_from_fraction(&offset_fraction));
            }
        } else if self.offset_divisions < 0.0 {
            if current.real_value() > 0.0 {
                offset_fraction = Fraction::multiply(Fraction::minus(current, former()), offset_fraction);
                self.direction_timestamp = Some(Fraction::minus(current, offset_fraction));
            } else {
                self.direction_timestamp = Some(Fraction::create_from_fraction(&offset_fraction));
            }
        }

        if let Some(placement_string) = xml_node.attribute("placement") {
            if placement_string == "below" {
                self.placement = PlacementEnum::Below;
            } else if placement_string == "above" {
                self.placement = PlacementEnum::Above;
            }
        }
        for direction_type_node in xml_node.elements("direction-type") {
            if let Some(wedge_node) = direction_type_node.element("wedge")
                && let Some(def_attr) = wedge_node.attribute("default-y")
            {
                self.wedge_y_pos_xml = Some(js_parse_int(def_attr));
                if self.placement == PlacementEnum::NotYetDefined {
                    self.read_expression_placement(def_attr);
                }
            }
            if self.placement == PlacementEnum::NotYetDefined {
                for name in ["dynamics", "words", "rehearsal"] {
                    if let Some(node) = direction_type_node.element(name)
                        && let Some(def_attr) = node.attribute("default-y")
                    {
                        self.read_expression_placement(def_attr);
                    }
                }
            }
        }
        if self.placement == PlacementEnum::NotYetDefined {
            let instrument = sheet.instrument(current_instrument);
            self.placement = if instrument.staves.len() > 1 {
                PlacementEnum::Below
            } else if instrument.has_lyrics {
                PlacementEnum::Above
            } else {
                PlacementEnum::Below
            };
        }
    }

    pub fn read(
        &mut self,
        sheet: &mut MusicSheet,
        direction_node: &IXmlElement,
        current_measure: SourceMeasureIx,
        in_source_measure_current_fraction: Fraction,
        in_source_measure_previous_fraction: Option<Fraction>,
    ) -> Result<(), MusicSheetReadingException> {
        let mut is_tempo_instruction = false;
        let mut is_dynamic_instruction = false;

        let mut timestamp_fraction = Fraction::create_from_fraction(&in_source_measure_current_fraction);
        if let Some(offset_node) = direction_node.element("offset")
            && !offset_node.value.is_empty()
        {
            let offset_value = js_parse_int(&offset_node.value);
            timestamp_fraction.add(&Fraction::of(offset_value, 4.0 * self.divisions));
        }

        if let Some(n) = direction_node.element("sound") {
            if let Some(tempo) = n.attribute("tempo") {
                self.sound_tempo = if SOUND_TEMPO.is_match(tempo) { js_round(js_parse_float(tempo)) } else { 100.0 };
                sheet.source_measure_mut(current_measure).tempo_in_bpm = self.sound_tempo;
                if sheet.default_start_tempo_in_bpm() == 0.0 {
                    sheet.set_default_start_tempo_in_bpm(self.sound_tempo);
                }
                sheet.has_bpm_info = true;
                is_tempo_instruction = true;
            }
            if let Some(dynamics) = n.attribute("dynamics") {
                // `match(/\d+/)` gives null, which passes OSMD's `!== undefined` and throws on `[0]`.
                let Some(m) = FIRST_DIGITS.find(dynamics) else {
                    return Err(MusicSheetReadingException::new("Cannot read properties of null (reading '0')"));
                };
                self.sound_dynamic = js_parse_int(m.as_str());
                is_dynamic_instruction = true;
            }
        }
        let measure_number = sheet.source_measure(current_measure).measure_number;
        for dir_node in direction_node.elements("direction-type") {
            if let Some(dir_content_node) = dir_node.element("metronome") {
                let beat_unit = dir_content_node.element("beat-unit");
                let dotted = dir_content_node.element("beat-unit-dot").is_some();
                let bpm = dir_content_node.element("per-minute");
                if let (Some(beat_unit), Some(bpm)) = (beat_unit, bpm) {
                    // `attribute("default-x") !== undefined` is true even when absent (DOM null).
                    let use_current_fraction_for_positioning = dir_content_node.has_attributes;
                    if use_current_fraction_for_positioning {
                        self.direction_timestamp = Some(Fraction::create_from_fraction(&timestamp_fraction));
                    }
                    let bpm_number = FIRST_DECIMAL.find(&bpm.value).map_or(f64::NAN, |m| js_parse_float(m.as_str()));
                    let mte = self.create_new_tempo_expression_if_needed(sheet, current_measure);
                    let mut instantaneous_tempo_expression = InstantaneousTempoExpression::new(
                        sheet,
                        None,
                        self.placement,
                        self.staff_number,
                        bpm_number,
                        mte,
                        true,
                    );
                    instantaneous_tempo_expression.base.base.parent_measure = Some(current_measure);
                    self.sound_tempo = bpm_number;
                    sheet.source_measure_mut(current_measure).tempo_in_bpm =
                        self.sound_tempo * if dotted { 1.5 } else { 1.0 };
                    if sheet.default_start_tempo_in_bpm() == 0.0 {
                        sheet.set_default_start_tempo_in_bpm(self.sound_tempo);
                    }
                    sheet.has_bpm_info = true;
                    instantaneous_tempo_expression.dotted = dotted;
                    instantaneous_tempo_expression.beat_unit = Some(beat_unit.value.clone());
                    let ite = sheet.push_instantaneous_tempo_expression(instantaneous_tempo_expression);
                    MultiTempoExpression::add_expression(sheet, mte, AbstractTempoExpressionRef::Instantaneous(ite), "");
                    sheet.multi_tempo_expression_mut(mte).combined_expressions_text = Some("test".to_string());
                }
                continue;
            }

            if let Some(dir_content_node) = dir_node.element("dynamics") {
                let from_notation = direction_node.element("notations").is_some();
                self.interpret_instantaneous_dynamics(
                    sheet,
                    &dir_content_node,
                    current_measure,
                    timestamp_fraction,
                    from_notation,
                );
                continue;
            }

            if let Some(dir_content_node) = dir_node.element("words") {
                if is_tempo_instruction {
                    let mte = self.create_new_tempo_expression_if_needed(sheet, current_measure);
                    sheet.multi_tempo_expression_mut(mte).combined_expressions_text =
                        Some(dir_content_node.value.clone());
                    let instantaneous_tempo_expression = InstantaneousTempoExpression::new(
                        sheet,
                        Some(dir_content_node.value.clone()),
                        self.placement,
                        self.staff_number,
                        self.sound_tempo,
                        mte,
                        false,
                    );
                    let ite = sheet.push_instantaneous_tempo_expression(instantaneous_tempo_expression);
                    MultiTempoExpression::add_expression(sheet, mte, AbstractTempoExpressionRef::Instantaneous(ite), "");
                } else if !is_dynamic_instruction {
                    self.interpret_words(sheet, &dir_content_node, current_measure, timestamp_fraction);
                }
                continue;
            }

            if let Some(dir_content_node) = dir_node.element("wedge") {
                self.interpret_wedge(
                    sheet,
                    direction_node,
                    &dir_content_node,
                    current_measure,
                    in_source_measure_previous_fraction,
                    measure_number,
                )?;
                continue;
            }

            if let Some(dir_content_node) = dir_node.element("rehearsal") {
                self.interpret_rehearsal_mark(
                    sheet,
                    &dir_content_node,
                    current_measure,
                    in_source_measure_current_fraction,
                    measure_number,
                );
                continue;
            }
        }
        Ok(())
    }

    /// Usually called at the end of the last measure.
    pub fn close_open_expressions(&mut self, sheet: &mut MusicSheet, source_measure: SourceMeasureIx, timestamp: Fraction) {
        for open_cont in self.open_continuous_dynamic_expressions.clone() {
            let number_xml = sheet.continuous_dynamic_expression(open_cont).number_xml;
            self.create_new_multi_expression_if_needed(sheet, source_measure, number_xml, Some(timestamp));
            self.close_open_continuous_dynamic(sheet, Some(open_cont), source_measure, Some(timestamp));
        }
        if self.open_continuous_tempo_expression.is_some() {
            let end = Fraction::plus(sheet.source_measure(source_measure).absolute_timestamp, timestamp);
            self.close_open_continuous_tempo(sheet, end);
        }
    }

    pub fn add_octave_shift(
        &mut self,
        sheet: &mut MusicSheet,
        direction_node: &IXmlElement,
        current_measure: SourceMeasureIx,
        end_timestamp: Fraction,
    ) {
        let mut octave_staff_number = 1.0;
        if let Some(staff_node) = direction_node.element("staff") {
            octave_staff_number = js_parse_int(&staff_node.value);
        }
        let placement = Self::read_placement(direction_node);
        for direction_type_node in direction_node.elements("direction-type") {
            let Some(octave_shift_node) = direction_type_node.element("octave-shift") else { continue };
            if !octave_shift_node.has_attributes {
                continue;
            }
            let number_xml = Self::read_number(&octave_shift_node);
            let Some(size) = octave_shift_node.attribute("size") else { continue };
            let size = js_parse_int(size);
            let octave = if size == 8.0 {
                1.0
            } else if size == 15.0 {
                2.0
            } else {
                0.0
            };
            let mut type_ = octave_shift_node.attribute("type").map(str::to_string);
            if type_.as_deref().is_none_or(str::is_empty) {
                if placement == PlacementEnum::Above {
                    type_ = Some("down".to_string());
                } else if placement == PlacementEnum::Below {
                    type_ = Some("up".to_string());
                }
            }
            match type_.as_deref() {
                Some(t @ ("up" | "down")) => {
                    let mut octave_shift = OctaveShift::new(t, octave);
                    octave_shift.staff_number = Some(octave_staff_number);
                    octave_shift.number_xml = number_xml;
                    let shift = sheet.push_octave_shift(octave_shift);
                    let me = self.create_new_multi_expression_if_needed(sheet, current_measure, number_xml, None);
                    sheet.multi_expression_mut(me).octave_shift_start = Some(shift);
                    sheet.octave_shift_mut(shift).start_multi_expression = Some(me);
                    map_set(&mut self.open_octave_shifts, number_xml, shift);
                    // The matching stop came first (voice/backup order in the MusicXML).
                    if let Some((measure, end)) = map_delete(&mut self.pending_octave_shift_stops, number_xml) {
                        let me = self.create_new_multi_expression_if_needed(sheet, measure, number_xml, Some(end));
                        sheet.multi_expression_mut(me).octave_shift_end = Some(shift);
                        sheet.octave_shift_mut(shift).end_multi_expression = Some(me);
                        map_delete(&mut self.open_octave_shifts, number_xml);
                    }
                }
                Some("stop") => {
                    if let Some(matching_shift) = map_get(&self.open_octave_shifts, number_xml) {
                        let matching_number = sheet.octave_shift(matching_shift).number_xml;
                        let me = self.create_new_multi_expression_if_needed(
                            sheet,
                            current_measure,
                            matching_number,
                            Some(end_timestamp),
                        );
                        sheet.multi_expression_mut(me).octave_shift_end = Some(matching_shift);
                        sheet.octave_shift_mut(matching_shift).end_multi_expression = Some(me);
                        map_delete(&mut self.open_octave_shifts, number_xml);
                    } else {
                        // Stop before its start: keep it, ending one division before the
                        // (exclusive) direction timestamp so notes there are still shifted.
                        let direction_timestamp = self.direction_timestamp.expect("ExpressionReader.directionTimestamp");
                        let inclusive_end = Fraction::minus(direction_timestamp, Fraction::of(1.0, 4.0 * self.divisions));
                        map_set(&mut self.pending_octave_shift_stops, number_xml, (current_measure, inclusive_end));
                    }
                }
                _ => {}
            }
        }
    }

    pub fn add_pedal_marking(
        &mut self,
        sheet: &mut MusicSheet,
        direction_node: &IXmlElement,
        current_measure: SourceMeasureIx,
        end_timestamp: Fraction,
    ) {
        for direction_type_node in direction_node.elements("direction-type") {
            let Some(pedal_node) = direction_type_node.element("pedal") else { continue };
            if !pedal_node.has_attributes {
                continue;
            }
            let (mut sign, mut line) = (false, false);
            let line_attr = pedal_node.attribute("line");
            if line_attr == Some("yes") {
                line = true;
            } else if line_attr == Some("no") {
                // no line implies sign
                sign = true;
            } else if pedal_node.attribute("sign") == Some("yes") {
                sign = true;
            } else {
                line = true;
            }
            let Some(pedal_type) = pedal_node.attribute("type") else {
                // `attribute("type").value` throws inside OSMD's try.
                sheet.sheet_errors().push_measure_error("Error while reading pedal.");
                continue;
            };
            match pedal_type {
                "start" => {
                    // ending only line pedals keeps the final "Ped." of Dichterliebe from overlapping a "*"
                    if let Some(open) = self.open_pedal
                        && sheet.pedal(open).is_line()
                    {
                        self.end_open_pedal(sheet, current_measure, None);
                    }
                    let me = self.create_new_multi_expression_if_needed(sheet, current_measure, -1.0, None);
                    let pedal = sheet.push_pedal(Pedal::new(line, sign));
                    self.open_pedal = Some(pedal);
                    sheet.multi_expression_mut(me).pedal_start = Some(pedal);
                    sheet.pedal_mut(pedal).parent_start_multi_expression = Some(me);
                }
                "stop" => {
                    if self.open_pedal.is_some() {
                        self.end_open_pedal(sheet, current_measure, Some(end_timestamp));
                    }
                }
                "change" => {
                    if let Some(open) = self.open_pedal
                        && sheet.pedal(open).is_line()
                    {
                        sheet.pedal_mut(open).change_end = true;
                        let me = self.create_new_multi_expression_if_needed(sheet, current_measure, -1.0, None);
                        sheet.multi_expression_mut(me).pedal_end = Some(open);
                        sheet.pedal_mut(open).parent_end_multi_expression = Some(me);

                        let me = self.create_new_multi_expression_if_needed(sheet, current_measure, -1.0, None);
                        let mut pedal = Pedal::new(line, sign);
                        pedal.change_begin = true;
                        let pedal = sheet.push_pedal(pedal);
                        self.open_pedal = Some(pedal);
                        sheet.multi_expression_mut(me).pedal_start = Some(pedal);
                        sheet.pedal_mut(pedal).parent_start_multi_expression = Some(me);
                    }
                }
                _ => {}
            }
        }
    }

    fn end_open_pedal(&mut self, sheet: &mut MusicSheet, current_measure: SourceMeasureIx, end_time_stamp: Option<Fraction>) {
        let me = self.create_new_multi_expression_if_needed(sheet, current_measure, -1.0, end_time_stamp);
        let open = self.open_pedal.expect("ExpressionReader.openPedal");
        sheet.multi_expression_mut(me).pedal_end = Some(open);
        sheet.pedal_mut(open).parent_end_multi_expression = Some(me);
        self.open_pedal = None;
    }

    fn initialize(&mut self) {
        self.placement = PlacementEnum::NotYetDefined;
        self.sound_tempo = 0.0;
        self.sound_dynamic = 0.0;
        self.offset_divisions = 0.0;
    }

    fn read_placement(node: &IXmlElement) -> PlacementEnum {
        match node.attribute("placement") {
            Some("above") => PlacementEnum::Above,
            Some("below") => PlacementEnum::Below,
            _ => PlacementEnum::NotYetDefined,
        }
    }

    fn read_expression_placement(&mut self, y_pos_attr: &str) {
        let y = self.read_position(y_pos_attr);
        if y < 0.0 {
            self.placement = PlacementEnum::Below;
        } else if y > 0.0 {
            self.placement = PlacementEnum::Above;
        }
    }

    fn read_position(&mut self, pos_attr: &str) -> f64 {
        let x_or_y = js_parse_int(pos_attr);
        if x_or_y < 0.0 {
            self.placement = PlacementEnum::Below;
        } else if x_or_y > 0.0 {
            self.placement = PlacementEnum::Above;
        }
        x_or_y
    }

    fn interpret_instantaneous_dynamics(
        &mut self,
        sheet: &mut MusicSheet,
        dynamics_node: &IXmlElement,
        current_measure: SourceMeasureIx,
        in_source_measure_current_fraction: Fraction,
        from_notation: bool,
    ) {
        if !dynamics_node.has_elements {
            return;
        }
        if dynamics_node.has_attributes && dynamics_node.attribute("default-x").is_some() {
            self.direction_timestamp = Some(Fraction::create_from_fraction(&in_source_measure_current_fraction));
        }
        // probably never given, only for create_new_multi_expression_if_needed
        let number_xml = Self::read_number(dynamics_node);
        // can be empty although `hasElements` (text children count), see osmd #1269
        let first = dynamics_node.elements_all().into_iter().next();
        let mut expression_text = first.as_ref().map(|e| e.name.clone());
        if expression_text.as_deref() == Some("other-dynamics") {
            expression_text = first.map(|e| e.value);
        }
        let Some(expression_text) = expression_text.filter(|t| !t.is_empty()) else { return };
        if sheet.rules.ignore_repeated_dynamics {
            let dynamic_enum = DynamicEnum::from_key(&expression_text);
            // `activeInstantaneousDynamic?.DynEnum === dynamicEnum`: also true when both are undefined.
            if self.active_instantaneous_dynamic.as_ref().and_then(|a| a.dyn_enum) == dynamic_enum {
                return;
            }
        }
        let timestamp = from_notation.then(|| Fraction::create_from_fraction(&in_source_measure_current_fraction));
        let me = self.create_new_multi_expression_if_needed(sheet, current_measure, number_xml, timestamp);
        let mut instantaneous_dynamic_expression = InstantaneousDynamicExpression::new(
            &expression_text,
            self.sound_dynamic,
            self.placement,
            self.staff_number,
            current_measure,
            me,
        );
        instantaneous_dynamic_expression.in_measure_timestamp =
            Some(Fraction::create_from_fraction(&in_source_measure_current_fraction));
        let dyn_enum = instantaneous_dynamic_expression.dynamic_enum;
        let ide = sheet.push_instantaneous_dynamic_expression(instantaneous_dynamic_expression);
        MultiExpression::add_expression(sheet, me, ExpressionRef::InstantaneousDynamic(ide), "");
        match &mut self.active_instantaneous_dynamic {
            Some(active) => active.dyn_enum = dyn_enum,
            None => {
                self.active_instantaneous_dynamic = Some(ActiveInstantaneousDynamic {
                    dyn_enum: DynamicEnum::from_key(&expression_text.to_lowercase()),
                    staff_number: 1.0,
                });
            }
        }
    }

    fn interpret_words(
        &mut self,
        sheet: &mut MusicSheet,
        words_node: &IXmlElement,
        current_measure: SourceMeasureIx,
        in_source_measure_current_fraction: Fraction,
    ) {
        let text = &words_node.value;
        if sheet.rules.ignore_brackets_words && (is_empty_brackets(text, '(', ')') || is_empty_brackets(text, '[', ']')) {
            return;
        }
        let mut font_style = None;
        let font_style_text = words_node.attribute("font-style");
        if font_style_text == Some("italic") {
            font_style = Some(FontStyles::Italic);
        }
        if words_node.attribute("font-weight") == Some("bold") {
            font_style = Some(FontStyles::Bold);
            if font_style_text == Some("italic") {
                font_style = Some(FontStyles::BoldItalic);
            }
        }
        let font_color = words_node.attribute("color").map(str::to_string);
        let mut default_y_xml = None;
        if sheet.rules.place_words_inside_staffline_from_xml
            && let Some(default_y_string) = words_node.attribute("default-y")
            && !default_y_string.is_empty()
        {
            default_y_xml = Some(js_parse_int(default_y_string));
        }
        if !text.is_empty() {
            if words_node.has_attributes && words_node.attribute("default-x").is_some() {
                self.direction_timestamp = Some(Fraction::create_from_fraction(&in_source_measure_current_fraction));
            }
            if Self::check_if_words_node_is_repetition_instruction(text) {
                return;
            }
            self.fill_multi_or_tempo_expression(
                sheet,
                text,
                current_measure,
                in_source_measure_current_fraction,
                font_style,
                font_color,
                default_y_xml,
            );
            self.initialize();
        }
    }

    fn read_number(node: &IXmlElement) -> f64 {
        match node.attribute("number") {
            Some(number_string_xml) if !number_string_xml.is_empty() => js_parse_int(number_string_xml),
            _ => 1.0,
        }
    }

    fn interpret_wedge(
        &mut self,
        sheet: &mut MusicSheet,
        _direction_node: &IXmlElement,
        wedge_node: &IXmlElement,
        current_measure: SourceMeasureIx,
        in_source_measure_current_fraction: Option<Fraction>,
        _current_measure_index: usize,
    ) -> Result<(), MusicSheetReadingException> {
        if wedge_node.has_attributes && wedge_node.attribute("default-x").is_some() {
            let Some(current) = in_source_measure_current_fraction else {
                return Err(MusicSheetReadingException::new("Cannot read properties of undefined (reading 'numerator')"));
            };
            self.direction_timestamp = Some(Fraction::create_from_fraction(&current));
        }
        let wedge_number_xml = Self::read_number(wedge_node);
        let type_attribute_string = wedge_node.attribute("type").map(str::to_lowercase);

        if let Some(last_wedge) = self.last_wedge {
            let w = sheet.continuous_dynamic_expression(last_wedge);
            let parent = w.base.parent_measure.expect("wedge parentMeasure");
            let direction_timestamp = self.direction_timestamp.expect("ExpressionReader.directionTimestamp");
            if sheet.source_measure(parent).measure_number_xml == sheet.source_measure(current_measure).measure_number_xml
                && w.staff_number == self.staff_number
                && self.placement == w.base.placement
                && self.wedge_y_pos_xml.is_some()
                && w.y_pos_xml == self.wedge_y_pos_xml
                && sheet.multi_expression(w.start_multi_expression).timestamp.equals(&direction_timestamp)
                && w.dynamic_type == type_attribute_string.as_deref().and_then(ContDynamicEnum::from_key)
            {
                // duplicate
                return Ok(());
            }
        }
        // a stop uses the previous fraction: the current one is off when a system break follows
        if type_attribute_string.as_deref() == Some("stop") {
            let me = self.create_new_multi_expression_if_needed(
                sheet,
                current_measure,
                wedge_number_xml,
                in_source_measure_current_fraction,
            );
            sheet.multi_expression_mut(me).end_offset_fraction =
                Some(Fraction::of(self.offset_divisions, self.divisions * 4.0));
        } else {
            self.create_new_multi_expression_if_needed(sheet, current_measure, wedge_number_xml, None);
        }
        self.add_wedge(sheet, wedge_node, current_measure, in_source_measure_current_fraction)?;
        self.initialize();
        Ok(())
    }

    fn interpret_rehearsal_mark(
        &mut self,
        sheet: &mut MusicSheet,
        rehearsal_node: &IXmlElement,
        current_measure: SourceMeasureIx,
        _in_source_measure_current_fraction: Fraction,
        _current_measure_index: usize,
    ) {
        sheet.source_measure_mut(current_measure).rehearsal_expression =
            Some(RehearsalExpression::new(rehearsal_node.value.clone(), self.placement));
    }

    /// Reuses the last MultiExpression when measure, number and timestamp all match.
    fn create_new_multi_expression_if_needed(
        &mut self,
        sheet: &mut MusicSheet,
        current_measure: SourceMeasureIx,
        number_xml: f64,
        timestamp: Option<Fraction>,
    ) -> MultiExpressionIx {
        let timestamp =
            timestamp.unwrap_or_else(|| self.direction_timestamp.expect("ExpressionReader.directionTimestamp"));
        let needs_new = match self.get_multi_expression {
            None => true,
            Some(existing) => {
                let existing = sheet.multi_expression(existing);
                existing.source_measure != current_measure
                    || existing.number_xml != Some(number_xml)
                    || !existing.timestamp.equals(&timestamp)
            }
        };
        if needs_new {
            let mut multi_expression = MultiExpression::new(current_measure, Fraction::create_from_fraction(&timestamp));
            multi_expression.number_xml = Some(number_xml);
            let me = sheet.push_multi_expression(multi_expression);
            self.get_multi_expression = Some(me);
            sheet.source_measure_mut(current_measure).staff_linked_expressions[self.global_staff_index].push(me);
        }
        self.get_multi_expression.expect("set above")
    }

    /// Always creates one (see the module comment).
    fn create_new_tempo_expression_if_needed(
        &mut self,
        sheet: &mut MusicSheet,
        current_measure: SourceMeasureIx,
    ) -> MultiTempoExpressionIx {
        let direction_timestamp = self.direction_timestamp.expect("ExpressionReader.directionTimestamp");
        let mte = sheet.push_multi_tempo_expression(MultiTempoExpression::new(
            current_measure,
            Fraction::create_from_fraction(&direction_timestamp),
        ));
        self.current_multi_tempo_expression = Some(mte);
        sheet.source_measure_mut(current_measure).tempo_expressions.push(mte);
        mte
    }

    fn add_wedge(
        &mut self,
        sheet: &mut MusicSheet,
        wedge_node: &IXmlElement,
        current_measure: SourceMeasureIx,
        in_source_measure_current_fraction: Option<Fraction>,
    ) -> Result<(), MusicSheetReadingException> {
        if !wedge_node.has_attributes {
            return Ok(());
        }
        let number_xml = Self::read_number(wedge_node);
        // outside OSMD's try: a wedge with attributes but no type throws out of `read`
        let Some(type_) = wedge_node.attribute("type") else {
            return Err(MusicSheetReadingException::new("Cannot read properties of null (reading 'value')"));
        };
        let type_ = type_.to_lowercase();
        if type_ == "crescendo" || type_ == "diminuendo" {
            let multi_expression = match self.get_multi_expression {
                Some(me) => me,
                None => self.create_new_multi_expression_if_needed(sheet, current_measure, number_xml, None),
            };
            let mut continuous_dynamic_expression = ContinuousDynamicExpression::new(
                ContDynamicEnum::from_key(&type_),
                self.placement,
                self.staff_number,
                current_measure,
                number_xml,
                "",
                multi_expression,
            );
            continuous_dynamic_expression.y_pos_xml = self.wedge_y_pos_xml;
            let staff_number = continuous_dynamic_expression.staff_number;
            let cde = sheet.push_continuous_dynamic_expression(continuous_dynamic_expression);
            self.last_wedge = Some(cde);
            self.open_continuous_dynamic_expressions.push(cde);
            sheet.multi_expression_mut(multi_expression).starting_continuous_dynamic = Some(cde);
            if self.active_instantaneous_dynamic.as_ref().is_some_and(|a| a.staff_number == staff_number) {
                self.active_instantaneous_dynamic = None;
            }
        } else if type_ == "stop" {
            for open_cont in self.open_continuous_dynamic_expressions.clone() {
                if sheet.continuous_dynamic_expression(open_cont).number_xml == number_xml {
                    self.close_open_continuous_dynamic(
                        sheet,
                        Some(open_cont),
                        current_measure,
                        in_source_measure_current_fraction,
                    );
                }
            }
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn fill_multi_or_tempo_expression(
        &mut self,
        sheet: &mut MusicSheet,
        input_string: &str,
        current_measure: SourceMeasureIx,
        in_source_measure_current_fraction: Fraction,
        font_style: Option<FontStyles>,
        font_color: Option<String>,
        default_y_xml: Option<f64>,
    ) {
        if input_string.is_empty() {
            return;
        }
        let tmp_input_string = js_trim(input_string);
        self.create_expression_from_string(
            sheet,
            "",
            tmp_input_string,
            current_measure,
            in_source_measure_current_fraction,
            input_string,
            font_style,
            font_color,
            default_y_xml,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn create_expression_from_string(
        &mut self,
        sheet: &mut MusicSheet,
        prefix: &str,
        string_trimmed: &str,
        current_measure: SourceMeasureIx,
        in_source_measure_current_fraction: Fraction,
        input_string: &str,
        font_style: Option<FontStyles>,
        font_color: Option<String>,
        default_y_xml: Option<f64>,
    ) -> bool {
        let is_instantaneous_tempo = InstantaneousTempoExpression::is_input_string_instantaneous_tempo(string_trimmed);
        let is_continuous_tempo = ContinuousTempoExpression::is_input_string_continuous_tempo(string_trimmed);
        if is_instantaneous_tempo || is_continuous_tempo {
            let mte = self.create_new_tempo_expression_if_needed(sheet, current_measure);
            sheet.multi_tempo_expression_mut(mte).combined_expressions_text = Some(input_string.to_string());
            if is_instantaneous_tempo {
                let mut instantaneous_tempo_expression = InstantaneousTempoExpression::new(
                    sheet,
                    Some(string_trimmed.to_string()),
                    self.placement,
                    self.staff_number,
                    self.sound_tempo,
                    mte,
                    false,
                );
                instantaneous_tempo_expression.base.base.color_xml = font_color;
                let ite = sheet.push_instantaneous_tempo_expression(instantaneous_tempo_expression);
                MultiTempoExpression::add_expression(sheet, mte, AbstractTempoExpressionRef::Instantaneous(ite), prefix);
                return true;
            }
            let mut continuous_tempo_expression =
                ContinuousTempoExpression::new(string_trimmed.to_string(), self.placement, self.staff_number, mte);
            continuous_tempo_expression.base.base.color_xml = font_color;
            let cte = sheet.push_continuous_tempo_expression(continuous_tempo_expression);
            MultiTempoExpression::add_expression(sheet, mte, AbstractTempoExpressionRef::Continuous(cte), prefix);
            return true;
        }
        if ContinuousDynamicExpression::is_input_string_continuous_dynamic(string_trimmed) {
            // <words> never seem to hold instantaneous dynamics like p or sf; those are in <dynamics>.
            if let Some(open_word_continuous_dynamic) = self.get_multi_expression {
                let starting = sheet.multi_expression(open_word_continuous_dynamic).starting_continuous_dynamic;
                self.close_open_continuous_dynamic(
                    sheet,
                    starting,
                    current_measure,
                    Some(in_source_measure_current_fraction),
                );
            }
            let me = self.create_new_multi_expression_if_needed(sheet, current_measure, -1.0, None);
            let mut continuous_dynamic_expression = ContinuousDynamicExpression::new(
                None,
                self.placement,
                self.staff_number,
                current_measure,
                -1.0,
                string_trimmed,
                me,
            );
            continuous_dynamic_expression.base.color_xml = font_color;
            if self
                .active_instantaneous_dynamic
                .as_ref()
                .is_some_and(|a| a.staff_number == continuous_dynamic_expression.staff_number)
            {
                self.active_instantaneous_dynamic = None;
            }
            let cde = sheet.push_continuous_dynamic_expression(continuous_dynamic_expression);
            self.open_continuous_dynamic_expressions.push(cde);
            MultiExpression::add_expression(sheet, me, ExpressionRef::ContinuousDynamic(cde), prefix);
            return true;
        }
        if MoodExpression::is_input_string_mood(string_trimmed) {
            let multi_expression = self.create_new_multi_expression_if_needed(sheet, current_measure, -1.0, None);
            sheet.source_measure_mut(current_measure).has_mood_expressions = true;
            let mut mood_expression = MoodExpression::new(string_trimmed.to_string(), self.placement, self.staff_number);
            mood_expression.font_style = font_style;
            mood_expression.base.color_xml = font_color;
            let mood = sheet.push_mood_expression(mood_expression);
            MultiExpression::add_expression(sheet, multi_expression, ExpressionRef::Mood(mood), prefix);
            return true;
        }

        let unknown_multi_expression = self.create_new_multi_expression_if_needed(
            sheet,
            current_measure,
            -1.0,
            Some(in_source_measure_current_fraction),
        );
        let mut text_alignment = sheet.rules.unknown_expression_text_alignment;
        if sheet.rules.compact_mode {
            text_alignment = TextAlignmentEnum::LeftBottom;
        }
        let mut unknown_expression =
            UnknownExpression::new(string_trimmed.to_string(), self.placement, Some(text_alignment), self.staff_number);
        unknown_expression.font_style = font_style;
        unknown_expression.base.color_xml = font_color;
        unknown_expression.default_y_xml = default_y_xml;
        unknown_expression.base.parent_measure = Some(current_measure);
        let unknown = sheet.push_unknown_expression(unknown_expression);
        MultiExpression::add_expression(sheet, unknown_multi_expression, ExpressionRef::Unknown(unknown), prefix);
        false
    }

    /// Also re-closes an already closed expression (OSMD passes the last MultiExpression's
    /// `StartingContinuousDynamic` without checking).
    fn close_open_continuous_dynamic(
        &mut self,
        sheet: &mut MusicSheet,
        open_continuous_dynamic_expression: Option<ContinuousDynamicExpressionIx>,
        end_measure: SourceMeasureIx,
        timestamp: Option<Fraction>,
    ) {
        let Some(open) = open_continuous_dynamic_expression else { return };
        let number_xml = sheet.continuous_dynamic_expression(open).number_xml;
        let end = self.create_new_multi_expression_if_needed(sheet, end_measure, number_xml, timestamp);
        sheet.continuous_dynamic_expression_mut(open).end_multi_expression = Some(end);
        let start = sheet.continuous_dynamic_expression(open).start_multi_expression;
        sheet.multi_expression_mut(start).ending_continuous_dynamic = Some(open);
        self.open_continuous_dynamic_expressions.retain(|&d| d != open);
    }

    fn close_open_continuous_tempo(&mut self, sheet: &mut MusicSheet, end_timestamp: Fraction) {
        let open = self.open_continuous_tempo_expression.expect("ExpressionReader.openContinuousTempoExpression");
        ContinuousTempoExpression::set_absolute_end_timestamp(sheet, open, end_timestamp);
        self.open_continuous_tempo_expression = None;
    }

    fn check_if_words_node_is_repetition_instruction(input_string: &str) -> bool {
        matches!(
            js_trim(input_string).to_lowercase().as_str(),
            "coda"
                | "tocoda"
                | "to coda"
                | "fine"
                | "d.c."
                | "dacapo"
                | "da capo"
                | "d.s."
                | "dalsegno"
                | "dal segno"
                | "d.c. al fine"
                | "d.s. al fine"
                | "d.c. al coda"
                | "d.s. al coda"
        )
    }
}

/// `/^\(\s*\)$/` and `/^\[\s*\]$/`.
fn is_empty_brackets(text: &str, open: char, close: char) -> bool {
    text.strip_prefix(open)
        .and_then(|t| t.strip_suffix(close))
        .is_some_and(|inner| js_trim(inner).is_empty())
}

fn map_get<V: Copy>(map: &[(f64, V)], key: f64) -> Option<V> {
    map.iter().find(|(k, _)| same_value_zero(*k, key)).map(|&(_, v)| v)
}

fn map_set<V>(map: &mut Vec<(f64, V)>, key: f64, value: V) {
    match map.iter_mut().find(|(k, _)| same_value_zero(*k, key)) {
        Some(entry) => entry.1 = value,
        None => map.push((key, value)),
    }
}

fn map_delete<V>(map: &mut Vec<(f64, V)>, key: f64) -> Option<V> {
    let idx = map.iter().position(|(k, _)| same_value_zero(*k, key))?;
    Some(map.remove(idx).1)
}

fn same_value_zero(a: f64, b: f64) -> bool {
    a == b || (a.is_nan() && b.is_nan())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::musical_score::instrument::Instrument;
    use crate::musical_score::voice_data::expressions::TempoType;
    use crate::musical_score::voice_data::{SourceMeasure, Staff};

    struct Fixture {
        sheet: MusicSheet,
        instrument: InstrumentIx,
        measure: SourceMeasureIx,
        reader: ExpressionReader,
    }

    fn fixture() -> Fixture {
        let mut sheet = MusicSheet::new();
        let instrument = sheet.push_instrument(Instrument::new(1, "P1", None));
        let staff = sheet.push_staff(Staff::new(instrument, 1));
        sheet.instrument_mut(instrument).staves.push(staff);
        let measure = sheet.add_measure(SourceMeasure::new(1));
        let reader = ExpressionReader::new(&sheet, instrument, 1);
        Fixture { sheet, instrument, measure, reader }
    }

    fn xml(text: &str) -> IXmlElement {
        IXmlElement::parse_document(text).unwrap()
    }

    impl Fixture {
        fn direction(&mut self, text: &str, current: Fraction, previous: Fraction) -> Result<(), MusicSheetReadingException> {
            let node = xml(text);
            self.reader.read_expression_parameters(&self.sheet, &node, self.instrument, 2.0, current, Some(previous), 0, false);
            self.reader.read(&mut self.sheet, &node, self.measure, current, Some(previous))
        }

        fn linked(&self) -> Vec<MultiExpressionIx> {
            self.sheet.source_measure(self.measure).staff_linked_expressions[0].clone()
        }
    }

    #[test]
    fn js_parse_int_is_lenient() {
        assert_eq!(js_parse_int(" 12.7abc"), 12.0);
        assert_eq!(js_parse_int("-30"), -30.0);
        assert!(js_parse_int("-0").is_sign_negative());
        assert!(js_parse_int("abc").is_nan());
        assert!(js_parse_int("").is_nan());
    }

    #[test]
    fn sound_tempo_with_tempo_words() {
        let mut f = fixture();
        let zero = Fraction::of(0.0, 1.0);
        f.direction(
            r#"<direction placement="above"><direction-type><words>Allegro</words></direction-type><sound tempo="131.5"/></direction>"#,
            zero,
            zero,
        )
        .unwrap();
        assert_eq!(f.sheet.source_measure(f.measure).tempo_in_bpm, 132.0);
        assert_eq!(f.sheet.default_start_tempo_in_bpm(), 132.0);
        assert!(f.sheet.has_bpm_info);
        let mte = f.sheet.source_measure(f.measure).tempo_expressions[0];
        let ite = f.sheet.multi_tempo_expression(mte).instantaneous_tempo.unwrap();
        let ite = f.sheet.instantaneous_tempo_expression(ite);
        assert_eq!((ite.base.label.as_deref(), ite.tempo_in_bpm()), (Some("Allegro"), 132.0));
        assert_eq!(ite.base.placement(), PlacementEnum::Above);
    }

    #[test]
    fn metronome_mark_and_dotted_beat() {
        let mut f = fixture();
        let zero = Fraction::of(0.0, 1.0);
        f.direction(
            "<direction><direction-type><metronome><beat-unit>quarter</beat-unit><beat-unit-dot/><per-minute>c. 60</per-minute></metronome></direction-type></direction>",
            zero,
            zero,
        )
        .unwrap();
        assert_eq!(f.sheet.source_measure(f.measure).tempo_in_bpm, 90.0);
        assert_eq!(f.sheet.default_start_tempo_in_bpm(), 60.0);
        let mte = f.sheet.source_measure(f.measure).tempo_expressions[0];
        let mte = f.sheet.multi_tempo_expression(mte);
        assert_eq!(mte.combined_expressions_text.as_deref(), Some("test"));
        let ite = f.sheet.instantaneous_tempo_expression(mte.instantaneous_tempo.unwrap());
        assert_eq!((ite.tempo_type, ite.tempo_in_bpm(), ite.dotted), (Some(TempoType::MetronomeMark), 60.0, true));
        assert_eq!(ite.base.label, None);
    }

    #[test]
    fn wedge_start_and_stop_share_number() {
        let mut f = fixture();
        let start = Fraction::of(1.0, 4.0);
        f.direction(
            r#"<direction placement="below"><direction-type><wedge type="crescendo" number="2"/></direction-type></direction>"#,
            start,
            Fraction::of(0.0, 1.0),
        )
        .unwrap();
        f.direction(
            r#"<direction><direction-type><wedge type="stop" number="2"/></direction-type></direction>"#,
            Fraction::of(1.0, 1.0),
            Fraction::of(3.0, 4.0),
        )
        .unwrap();
        let linked = f.linked();
        assert_eq!(linked.len(), 2);
        let start_me = f.sheet.multi_expression(linked[0]);
        let cde = start_me.starting_continuous_dynamic.unwrap();
        assert!(start_me.expressions.is_empty());
        assert_eq!(start_me.ending_continuous_dynamic, Some(cde));
        let cde = f.sheet.continuous_dynamic_expression(cde);
        assert_eq!(cde.dynamic_type, Some(ContDynamicEnum::Crescendo));
        assert_eq!(cde.end_multi_expression, Some(linked[1]));
        assert_eq!(cde.placement(), PlacementEnum::Below);
        let end_me = f.sheet.multi_expression(linked[1]);
        // the stop sits at the previous fraction
        assert!(end_me.timestamp.equals(&Fraction::of(3.0, 4.0)));
        assert!(end_me.end_offset_fraction.unwrap().equals(&Fraction::of(0.0, 1.0)));
        assert!(f.reader.open_continuous_dynamic_expressions.is_empty());
    }

    #[test]
    fn dynamics_words_and_unknown_text() {
        let mut f = fixture();
        let zero = Fraction::of(0.0, 1.0);
        f.direction("<direction><direction-type><dynamics><mf/></dynamics></direction-type></direction>", zero, zero)
            .unwrap();
        f.direction("<direction><direction-type><words>dolce</words></direction-type></direction>", zero, zero)
            .unwrap();
        f.direction("<direction><direction-type><words> (  ) </words></direction-type></direction>", zero, zero)
            .unwrap();
        f.direction("<direction><direction-type><words>()</words></direction-type></direction>", zero, zero)
            .unwrap();
        f.direction("<direction><direction-type><words>D.C. al Fine</words></direction-type></direction>", zero, zero)
            .unwrap();
        // the dynamic has number 1, the words -1: the mood and the unbracketed " (  ) " share one
        let linked = f.linked();
        assert_eq!(linked.len(), 2);
        let dynamic = f.sheet.multi_expression(linked[0]);
        assert_eq!(dynamic.expressions.len(), 1);
        let ide = f.sheet.instantaneous_dynamic_expression(dynamic.instantaneous_dynamic.unwrap());
        assert_eq!((ide.dynamic_enum, ide.parent_multi_expression), (Some(DynamicEnum::Mf), linked[0]));
        assert_eq!(ide.placement(), PlacementEnum::Below);
        let me = f.sheet.multi_expression(linked[1]);
        let labels: Vec<_> = me.expressions.iter().map(|e| e.label.as_str()).collect();
        assert_eq!(labels, ["dolce", "(  )"]);
        assert!(f.sheet.source_measure(f.measure).has_mood_expressions);
        let unknown = f.sheet.unknown_expression(me.unknown_list[0]);
        assert_eq!(unknown.text_alignment, TextAlignmentEnum::CenterBottom);
    }

    #[test]
    fn errors_thrown_out_of_read() {
        let mut f = fixture();
        let zero = Fraction::of(0.0, 1.0);
        assert!(f.direction(r#"<direction><sound dynamics="loud"/></direction>"#, zero, zero).is_err());
        assert!(f
            .direction(r#"<direction><direction-type><wedge number="1"/></direction-type></direction>"#, zero, zero)
            .is_err());
    }

    #[test]
    fn octave_shift_stop_before_start() {
        let mut f = fixture();
        let stop = xml(r#"<direction><direction-type><octave-shift type="stop" size="8"/></direction-type></direction>"#);
        let current = Fraction::of(1.0, 1.0);
        f.reader.read_expression_parameters(&f.sheet, &stop, f.instrument, 2.0, current, Some(current), 0, true);
        f.reader.add_octave_shift(&mut f.sheet, &stop, f.measure, Fraction::of(1.0, 2.0));
        let start = xml(r#"<direction placement="above"><direction-type><octave-shift size="8"/></direction-type></direction>"#);
        let zero = Fraction::of(0.0, 1.0);
        f.reader.read_expression_parameters(&f.sheet, &start, f.instrument, 2.0, zero, Some(zero), 0, true);
        f.reader.add_octave_shift(&mut f.sheet, &start, f.measure, zero);
        let shift = f.sheet.octave_shift(OctaveShiftIx::new(0));
        assert_eq!(shift.octave_value, crate::musical_score::voice_data::expressions::OctaveEnum::VA8);
        let end = f.sheet.multi_expression(shift.end_multi_expression.unwrap());
        assert!(end.timestamp.equals(&Fraction::of(7.0, 8.0)));
        assert!(f.reader.open_octave_shifts.is_empty());
    }
}
