//! Port of `src/MusicalScore/ScoreIO/MusicSymbolModules/ArticulationReader.ts` (OSMD 1.9.7).
//!
//! OSMD keeps a reference to `musicSheet.Rules`; the only setting read
//! (`FingeringPositionFromXML`) is taken from `sheet.rules` at call time instead.

use crate::common::data_objects::AccidentalEnum;
use crate::common::file_io::IXmlElement;
use crate::musical_score::ix::*;
use crate::musical_score::music_sheet::MusicSheet;
use crate::musical_score::voice_data::articulation::Articulation;
use crate::musical_score::voice_data::expressions::abstract_expression::PlacementEnum;
use crate::musical_score::voice_data::instructions::technical_instruction::{
    TechnicalInstruction, TechnicalInstructionType,
};
use crate::musical_score::voice_data::ornament_container::{OrnamentContainer, OrnamentEnum};
use crate::musical_score::voice_data::voice_entry::{ArticulationEnum, VoiceEntry};

#[derive(Clone, Debug, Default)]
pub struct ArticulationReader;

impl ArticulationReader {
    pub fn new() -> Self {
        ArticulationReader
    }

    fn get_acc_enum_from_string(&self, input: &str) -> AccidentalEnum {
        match input {
            "sharp" => AccidentalEnum::Sharp,
            "flat" => AccidentalEnum::Flat,
            "natural" => AccidentalEnum::Natural,
            "double-sharp" | "sharp-sharp" => AccidentalEnum::DoubleSharp,
            "double-flat" | "flat-flat" => AccidentalEnum::DoubleFlat,
            "triple-sharp" => AccidentalEnum::TripleSharp,
            "triple-flat" => AccidentalEnum::TripleFlat,
            "quarter-sharp" => AccidentalEnum::QuarterToneSharp,
            "quarter-flat" => AccidentalEnum::QuarterToneFlat,
            "three-quarters-sharp" => AccidentalEnum::ThreeQuartersSharp,
            "three-quarters-flat" => AccidentalEnum::ThreeQuartersFlat,
            "slash-quarter-sharp" => AccidentalEnum::SlashQuarterSharp,
            "slash-sharp" => AccidentalEnum::SlashSharp,
            "double-slash-flat" => AccidentalEnum::DoubleSlashFlat,
            "sori" => AccidentalEnum::Sori,
            "koron" => AccidentalEnum::Koron,
            _ => AccidentalEnum::None,
        }
    }

    pub fn add_articulation_expression(
        &self,
        sheet: &mut MusicSheet,
        node: &IXmlElement,
        current_voice_entry: VoiceEntryIx,
    ) {
        for child_node in node.elements_all() {
            // OSMD's try/catch returns on the first error, skipping the remaining children.
            if self.add_articulation(sheet, &child_node, current_voice_entry).is_err() {
                return;
            }
        }
    }

    fn add_articulation(
        &self,
        sheet: &mut MusicSheet,
        child_node: &IXmlElement,
        current_voice_entry: VoiceEntryIx,
    ) -> Result<(), ()> {
        // `name.replace("-", "")` replaces the first dash only.
        let name = child_node.name.replacen('-', "", 1);
        let Some(articulation_enum) = articulation_enum_from_name(&name) else {
            return Ok(());
        };
        if !VoiceEntry::is_supported_articulation(articulation_enum) {
            return Ok(());
        }
        let mut placement = PlacementEnum::NotYetDefined;
        match child_node.attribute("placement") {
            Some("above") => placement = PlacementEnum::Above,
            Some("below") => placement = PlacementEnum::Below,
            _ => {}
        }
        let mut new_articulation = Articulation::new(articulation_enum, Some(placement));
        if name == "staccato" {
            let articulations = &mut sheet.voice_entry_mut(current_voice_entry).articulations;
            if !articulations.is_empty() && articulations[0].articulation_enum != ArticulationEnum::Staccato {
                articulations.insert(0, new_articulation);
            }
        } else if name == "breathmark" {
            if placement == PlacementEnum::NotYetDefined {
                new_articulation.placement = Some(PlacementEnum::Above);
            }
        } else if name == "strongaccent" {
            match child_node.attribute("type") {
                Some("up") => new_articulation.articulation_enum = ArticulationEnum::Marcatoup,
                Some("down") => new_articulation.articulation_enum = ArticulationEnum::Marcatodown,
                _ => {}
            }
        } else if articulation_enum == ArticulationEnum::Softaccent {
            let staff_entry = sheet.voice_entry(current_voice_entry).parent_source_staff_entry.ok_or(())?;
            let staff_entry = sheet.source_staff_entry(staff_entry);
            let staff_id = sheet.staff(staff_entry.parent_staff.ok_or(())?).id() as i64 - 1;
            if placement == PlacementEnum::NotYetDefined {
                placement = PlacementEnum::Above;
                if staff_id > 0 {
                    placement = PlacementEnum::Below;
                }
            }
            let source_measure =
                sheet.vertical_container(staff_entry.vertical_container_parent.ok_or(())?).parent_measure;
            let timestamp = sheet.voice_entry(current_voice_entry).timestamp;
            add_soft_accent_expressions(sheet, source_measure, timestamp, placement, staff_id)?;
        }

        let voice_entry = sheet.voice_entry_mut(current_voice_entry);
        if !voice_entry.has_articulation(&new_articulation) {
            voice_entry.articulations.push(new_articulation);
        }
        Ok(())
    }

    pub fn add_fermata(&self, sheet: &mut MusicSheet, xml_node: &IXmlElement, current_voice_entry: VoiceEntryIx) {
        let mut articulation_enum = ArticulationEnum::Fermata;
        if !xml_node.attributes().is_empty() && xml_node.attribute("type") == Some("inverted") {
            articulation_enum = ArticulationEnum::Invertedfermata;
        }
        let mut placement = PlacementEnum::Above;
        if xml_node.attribute("placement") == Some("below") {
            placement = PlacementEnum::Below;
        }
        sheet
            .voice_entry_mut(current_voice_entry)
            .articulations
            .push(Articulation::new(articulation_enum, Some(placement)));
    }

    pub fn add_technical_articulations(
        &self,
        sheet: &mut MusicSheet,
        technical_node: &IXmlElement,
        current_voice_entry: VoiceEntryIx,
        current_note: NoteIx,
    ) {
        // fingering is a special case, handled below
        const XML_ELEMENT_TO_ARTICULATION_ENUM: [(&str, ArticulationEnum); 7] = [
            ("bend", ArticulationEnum::Bend),
            ("down-bow", ArticulationEnum::Downbow),
            ("open-string", ArticulationEnum::Naturalharmonic),
            ("snap-pizzicato", ArticulationEnum::Snappizzicato),
            ("stopped", ArticulationEnum::Lefthandpizzicato),
            ("up-bow", ArticulationEnum::Upbow),
            ("harmonic", ArticulationEnum::Naturalharmonic),
        ];
        for (xml_articulation, articulation_enum) in XML_ELEMENT_TO_ARTICULATION_ENUM {
            let Some(node) = technical_node.element(xml_articulation) else {
                continue;
            };
            let placement = match node.attribute("placement") {
                Some("above") => Some(PlacementEnum::Above),
                Some("below") => Some(PlacementEnum::Below),
                _ => None,
            };
            let new_articulation = Articulation::new(articulation_enum, placement);
            let voice_entry = sheet.voice_entry_mut(current_voice_entry);
            if !voice_entry.has_articulation(&new_articulation) {
                voice_entry.articulations.push(new_articulation);
            }
        }

        for node_fingering in technical_node.elements("fingering") {
            let technical_instruction = self.create_technical_instruction(
                sheet,
                &node_fingering,
                current_note,
                TechnicalInstructionType::Fingering,
            );
            let current_technical_instruction = sheet.push_technical_instruction(technical_instruction);
            let note = sheet.note_mut(current_note);
            if note.fingering.is_none() {
                note.fingering = Some(current_technical_instruction);
            }
            sheet.voice_entry_mut(current_voice_entry).technical_instructions.push(current_technical_instruction);
        }
        if let Some(node_string) = technical_node.element("string") {
            let technical_instruction =
                self.create_technical_instruction(sheet, &node_string, current_note, TechnicalInstructionType::String);
            let current_technical_instruction = sheet.push_technical_instruction(technical_instruction);
            sheet.note_mut(current_note).string_instruction = Some(current_technical_instruction);
            sheet.voice_entry_mut(current_voice_entry).technical_instructions.push(current_technical_instruction);
        }
    }

    /// OSMD sets `type` right after construction; here it is a constructor argument.
    fn create_technical_instruction(
        &self,
        sheet: &MusicSheet,
        string_or_fingering_node: &IXmlElement,
        note: NoteIx,
        type_: TechnicalInstructionType,
    ) -> TechnicalInstruction {
        let placement = string_or_fingering_node.attribute("placement");
        TechnicalInstruction {
            type_,
            value: string_or_fingering_node.value.clone(),
            placement: sheet
                .rules
                .fingering_position_from_xml
                .then(|| self.get_placement(placement, PlacementEnum::NotYetDefined)),
            source_note: Some(note),
            font_family: None,
        }
    }

    fn get_placement(&self, placement_attr: Option<&str>, default_placement: PlacementEnum) -> PlacementEnum {
        if default_placement != PlacementEnum::NotYetDefined {
            return default_placement;
        }
        match placement_attr {
            Some("above") => PlacementEnum::Above,
            Some("below") => PlacementEnum::Below,
            Some("left") => PlacementEnum::Left,
            Some("right") => PlacementEnum::Right,
            _ => PlacementEnum::NotYetDefined,
        }
    }

    pub fn add_ornament(
        &self,
        sheet: &mut MusicSheet,
        ornaments_node: &IXmlElement,
        current_voice_entry: VoiceEntryIx,
    ) {
        // further ornaments are not yet supported by MusicXML (3.1). Later matches win.
        const ELEMENT_TO_ORNAMENT_ENUM: [(&str, OrnamentEnum); 7] = [
            ("delayed-inverted-turn", OrnamentEnum::DelayedInvertedTurn),
            ("delayed-turn", OrnamentEnum::DelayedTurn),
            ("inverted-mordent", OrnamentEnum::InvertedMordent),
            ("inverted-turn", OrnamentEnum::InvertedTurn),
            ("mordent", OrnamentEnum::Mordent),
            ("trill-mark", OrnamentEnum::Trill),
            ("turn", OrnamentEnum::Turn),
        ];
        let mut ornament: Option<OrnamentContainer> = None;
        for (ornament_element, ornament_enum) in ELEMENT_TO_ORNAMENT_ENUM {
            let Some(node) = ornaments_node.element(ornament_element) else {
                continue;
            };
            let mut container = OrnamentContainer::new(ornament_enum);
            if node.attribute("placement") == Some("below") {
                container.placement = PlacementEnum::Below;
            }
            ornament = Some(container);
        }
        let Some(mut ornament) = ornament else { return };
        let mut placement = PlacementEnum::Below;
        for accidental_node in ornaments_node.elements("accidental-mark") {
            let accidental = self.get_acc_enum_from_string(&accidental_node.value);
            if accidental_node.has_attributes {
                match accidental_node.attribute("placement") {
                    Some("above") => placement = PlacementEnum::Above,
                    Some("below") => placement = PlacementEnum::Below,
                    _ => {}
                }
            }
            if placement == PlacementEnum::Above {
                ornament.set_accidental_above(accidental);
            } else if placement == PlacementEnum::Below {
                ornament.set_accidental_below(accidental);
            }
        }
        sheet.voice_entry_mut(current_voice_entry).ornament_container = Some(ornament);
    }
}

/// `ArticulationEnum[name]`: the member with that (lower-case) TS name.
fn articulation_enum_from_name(name: &str) -> Option<ArticulationEnum> {
    use ArticulationEnum::*;
    Some(match name {
        "accent" => Accent,
        "strongaccent" => Strongaccent,
        "softaccent" => Softaccent,
        "marcatoup" => Marcatoup,
        "marcatodown" => Marcatodown,
        "invertedstrongaccent" => Invertedstrongaccent,
        "staccato" => Staccato,
        "staccatissimo" => Staccatissimo,
        "spiccato" => Spiccato,
        "tenuto" => Tenuto,
        "fermata" => Fermata,
        "invertedfermata" => Invertedfermata,
        "breathmark" => Breathmark,
        "caesura" => Caesura,
        "lefthandpizzicato" => Lefthandpizzicato,
        "naturalharmonic" => Naturalharmonic,
        "snappizzicato" => Snappizzicato,
        "upbow" => Upbow,
        "downbow" => Downbow,
        "scoop" => Scoop,
        "plop" => Plop,
        "doit" => Doit,
        "falloff" => Falloff,
        "stress" => Stress,
        "unstress" => Unstress,
        "detachedlegato" => Detachedlegato,
        "otherarticulation" => Otherarticulation,
        "bend" => Bend,
        _ => return None,
    })
}

/// The soft accent's `MultiExpression`: a crescendo starting and a diminuendo ending at the
/// voice entry, pushed to `sourceMeasure.StaffLinkedExpressions[staffId]`. OSMD hands the
/// voice entry's own `Timestamp` object to the MultiExpression; voice entry timestamps are
/// never changed afterwards, so a copy behaves the same.
fn add_soft_accent_expressions(
    sheet: &mut MusicSheet,
    source_measure: SourceMeasureIx,
    timestamp: crate::common::data_objects::Fraction,
    placement: PlacementEnum,
    staff_id: i64,
) -> Result<(), ()> {
    use crate::musical_score::voice_data::expressions::MultiExpression;
    use crate::musical_score::voice_data::expressions::continuous_expressions::continuous_dynamic_expression::{
        ContDynamicEnum, ContinuousDynamicExpression,
    };
    let multi = sheet.push_multi_expression(MultiExpression::new(source_measure, timestamp));
    let new_dynamic = |sheet: &mut MusicSheet, kind: ContDynamicEnum| {
        let mut e = ContinuousDynamicExpression::new(Some(kind), placement, staff_id as f64, source_measure, -1.0, "", multi);
        e.end_multi_expression = Some(multi);
        sheet.push_continuous_dynamic_expression(e)
    };
    let crescendo = new_dynamic(sheet, ContDynamicEnum::Crescendo);
    sheet.continuous_dynamic_expression_mut(crescendo).is_start_of_soft_accent = true;
    sheet.multi_expression_mut(multi).starting_continuous_dynamic = Some(crescendo);
    let diminuendo = new_dynamic(sheet, ContDynamicEnum::Diminuendo);
    sheet.multi_expression_mut(multi).ending_continuous_dynamic = Some(diminuendo);
    let staff_index = usize::try_from(staff_id).map_err(|_| ())?;
    sheet.source_measure_mut(source_measure).staff_linked_expressions.get_mut(staff_index).ok_or(())?.push(multi);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::data_objects::Fraction;
    use crate::musical_score::voice_data::note::Note;
    use crate::musical_score::voice_data::voice::Voice;

    fn voice_entry(sheet: &mut MusicSheet) -> VoiceEntryIx {
        let voice = sheet.push_voice(Voice::new(InstrumentIx::new(0), 1.0));
        VoiceEntry::create(sheet, Fraction::of(0.0, 1.0), voice, None, false, false, false)
    }

    fn xml(text: &str) -> IXmlElement {
        IXmlElement::parse_document(text).unwrap()
    }

    fn articulations(sheet: &MusicSheet, ve: VoiceEntryIx) -> Vec<(ArticulationEnum, Option<PlacementEnum>)> {
        sheet.voice_entry(ve).articulations.iter().map(|a| (a.articulation_enum, a.placement)).collect()
    }

    #[test]
    fn articulations_mapping() {
        let mut sheet = MusicSheet::new();
        let ve = voice_entry(&mut sheet);
        let reader = ArticulationReader::new();
        let node = xml(
            r#"<articulations><accent placement="below"/><staccato/><strong-accent type="down"/><breath-mark/><detached-legato/><tenuto/><accent placement="below"/></articulations>"#,
        );
        reader.add_articulation_expression(&mut sheet, &node, ve);
        use ArticulationEnum::*;
        use PlacementEnum::*;
        assert_eq!(
            articulations(&sheet, ve),
            vec![
                (Staccato, Some(NotYetDefined)),
                (Accent, Some(Below)),
                (Marcatodown, Some(NotYetDefined)),
                (Breathmark, Some(Above)),
                (Tenuto, Some(NotYetDefined)),
            ]
        );
    }

    #[test]
    fn soft_accent_without_staff_entry_stops_reading() {
        let mut sheet = MusicSheet::new();
        let ve = voice_entry(&mut sheet);
        let node = xml("<articulations><accent/><soft-accent/><tenuto/></articulations>");
        ArticulationReader::new().add_articulation_expression(&mut sheet, &node, ve);
        assert_eq!(articulations(&sheet, ve), vec![(ArticulationEnum::Accent, Some(PlacementEnum::NotYetDefined))]);
    }

    #[test]
    fn fermata() {
        let mut sheet = MusicSheet::new();
        let ve = voice_entry(&mut sheet);
        let reader = ArticulationReader::new();
        reader.add_fermata(&mut sheet, &xml(r#"<fermata type="inverted" placement="below"/>"#), ve);
        reader.add_fermata(&mut sheet, &xml("<fermata/>"), ve);
        assert_eq!(
            articulations(&sheet, ve),
            vec![
                (ArticulationEnum::Invertedfermata, Some(PlacementEnum::Below)),
                (ArticulationEnum::Fermata, Some(PlacementEnum::Above)),
            ]
        );
    }

    #[test]
    fn technical() {
        let mut sheet = MusicSheet::new();
        let ve = voice_entry(&mut sheet);
        let note = sheet.push_note(Note::new(ve, None, Fraction::of(1.0, 4.0), None, SourceMeasureIx::new(0), false));
        let node = xml(
            r#"<technical><up-bow placement="above"/><harmonic/><fingering placement="below">3</fingering><fingering>4</fingering><string>2</string></technical>"#,
        );
        ArticulationReader::new().add_technical_articulations(&mut sheet, &node, ve, note);
        assert_eq!(
            articulations(&sheet, ve),
            vec![(ArticulationEnum::Upbow, Some(PlacementEnum::Above)), (ArticulationEnum::Naturalharmonic, None)]
        );
        let instructions = &sheet.voice_entry(ve).technical_instructions;
        assert_eq!(instructions.len(), 3);
        let fingering = sheet.technical_instruction(sheet.note(note).fingering.unwrap());
        assert_eq!((fingering.value.as_str(), fingering.placement), ("3", Some(PlacementEnum::Below)));
        let string = sheet.technical_instruction(sheet.note(note).string_instruction.unwrap());
        assert_eq!((string.type_, string.value.as_str()), (TechnicalInstructionType::String, "2"));
    }

    #[test]
    fn ornaments() {
        let mut sheet = MusicSheet::new();
        let ve = voice_entry(&mut sheet);
        let reader = ArticulationReader::new();
        let node = xml(
            r#"<ornaments><turn/><trill-mark placement="below"/><accidental-mark placement="above">sharp</accidental-mark><accidental-mark>flat</accidental-mark></ornaments>"#,
        );
        reader.add_ornament(&mut sheet, &node, ve);
        let ornament = sheet.voice_entry(ve).ornament_container.clone().unwrap();
        // "turn" comes after "trill-mark" in OSMD's table, so it wins, with the default placement.
        assert_eq!(ornament.get_ornament(), OrnamentEnum::Turn);
        assert_eq!(ornament.placement, PlacementEnum::Above);
        // The placement carries over to the next accidental mark.
        assert_eq!(ornament.accidental_above(), AccidentalEnum::Flat);
        assert_eq!(ornament.accidental_below(), AccidentalEnum::None);

        let ve2 = voice_entry(&mut sheet);
        reader.add_ornament(&mut sheet, &xml("<ornaments><tremolo>3</tremolo></ornaments>"), ve2);
        assert!(sheet.voice_entry(ve2).ornament_container.is_none());
        reader.add_ornament(&mut sheet, &xml(r#"<ornaments><inverted-mordent placement="below"/></ornaments>"#), ve2);
        let ornament = sheet.voice_entry(ve2).ornament_container.clone().unwrap();
        assert_eq!(
            (ornament.get_ornament(), ornament.placement),
            (OrnamentEnum::InvertedMordent, PlacementEnum::Below)
        );
    }
}
