//! Port of `src/MusicalScore/Graphical/VexFlow/VexFlowConverter.ts` (OSMD 1.9.7).
//!
//! Static helpers that turn OSMD objects into VexFlow ones. Notes and modifiers VexFlow would
//! `new` go into the graphical sheet's [`Vf`](pauta_engrave::vf::Vf) arena and are returned by
//! id; stave modifiers (time signatures) are returned by value. VexFlow constructor errors,
//! which nothing catches in OSMD, panic.
//!
//! ALIAS: `StaveNote` compares `sourceNote.TypeLength !== baseNoteLength` by reference. The
//! reader always gives `TypeLength` its own `Fraction` and the graphical length is never that
//! object, so the test is always true when `TypeLength` is set.

use pauta_engrave::accidental::Accidental;
use pauta_engrave::articulation::Articulation as VfArticulation;
use pauta_engrave::bend::Bend;
use pauta_engrave::element::ElementStyle;
use pauta_engrave::ghostnote::GhostNote;
use pauta_engrave::gracenote::GraceNote;
use pauta_engrave::modifier::{Modifier, Position};
use pauta_engrave::note::{Note as VfNote, NoteKind, NoteStruct};
use pauta_engrave::notehead::NoteHead;
use pauta_engrave::ornament::Ornament;
use pauta_engrave::staveconnector::ConnectorType;
use pauta_engrave::stavemodifier::StaveModifier;
use pauta_engrave::stavenote::StaveNote;
use pauta_engrave::stem::Stem;
use pauta_engrave::strokes::StrokeType;
use pauta_engrave::tables;
use pauta_engrave::tabnote::{Fret, TabNote as VfTabNote, TabPosition, TabStruct};
use pauta_engrave::timesignature::TimeSignature;
use pauta_engrave::tremolo::Tremolo;
use pauta_engrave::vf::NoteId;
use pauta_engrave::vibrato::Vibrato;

use crate::common::data_objects::{AccidentalEnum, Fraction, Pitch};
use crate::common::enums::{FontStyles, Fonts};
use crate::common::js::js_number_to_string;
use crate::musical_score::graphical::drawing_enums::OutlineAndFillStyleEnum;
use crate::musical_score::graphical::engraving_rules::EngravingRules;
use crate::musical_score::graphical::graphical_lyric_entry::GraphicalLyricEntry;
use crate::musical_score::graphical::graphical_music_sheet::GraphicalMusicSheet;
use crate::musical_score::graphical::graphical_note::GraphicalNote;
use crate::musical_score::graphical::graphical_voice_entry::GraphicalVoiceEntry;
use crate::musical_score::graphical::ix::*;
use crate::musical_score::graphical::system_line_position::SystemLinePosition;
use crate::musical_score::graphical::system_lines_enum::SystemLinesEnum;
use crate::musical_score::voice_data::arpeggio::ArpeggioType;
use crate::musical_score::voice_data::expressions::PlacementEnum;
use crate::musical_score::voice_data::instructions::clef_instruction::{ClefEnum, ClefInstruction};
use crate::musical_score::voice_data::instructions::key_instruction::{KeyEnum, KeyInstruction};
use crate::musical_score::voice_data::instructions::rhythm_instruction::{RhythmInstruction, RhythmSymbolEnum};
use crate::musical_score::voice_data::notehead::{NoteHeadShape, Notehead};
use crate::musical_score::voice_data::ornament_container::{OrnamentContainer, OrnamentEnum};
use crate::musical_score::voice_data::voice_entry::{ArticulationEnum, StemDirectionType};

/// `unitInPixels` (VexFlowMusicSheetDrawer.ts).
pub const UNIT_IN_PIXELS: f64 = 10.0;

/// What `pitch()` returns: `[key, accidental, clef]`, e.g. `["cn/4", "#", clef]`.
#[derive(Clone, Debug)]
pub struct VfPitch {
    pub key: String,
    /// `undefined` without accidental (and after `vfpitch[1] = undefined`).
    pub accidental: Option<String>,
    pub clef: ClefInstruction,
}

/// What `Clef()` returns.
#[derive(Clone, Debug, PartialEq)]
pub struct VfClef {
    pub type_: String,
    pub size: String,
    pub annotation: Option<String>,
}

/// `majorMap`
fn major_map(key: i32) -> Option<&'static str> {
    Some(match key {
        -1 => "F",
        -2 => "Bb",
        -3 => "Eb",
        -4 => "Ab",
        -5 => "Db",
        -6 => "Gb",
        -7 => "Cb",
        -8 => "Fb",
        0 => "C",
        1 => "G",
        2 => "D",
        3 => "A",
        4 => "E",
        5 => "B",
        6 => "F#",
        7 => "C#",
        8 => "G#",
        _ => return None,
    })
}

/// `minorMap`
fn minor_map(key: i32) -> Option<&'static str> {
    Some(match key {
        -1 => "D",
        -2 => "G",
        -3 => "C",
        -4 => "F",
        -5 => "Bb",
        -6 => "Eb",
        -7 => "Ab",
        -8 => "Db",
        0 => "A",
        1 => "E",
        2 => "B",
        3 => "F#",
        4 => "C#",
        5 => "G#",
        6 => "D#",
        7 => "A#",
        8 => "E#",
        _ => return None,
    })
}

/// VexFlow duration strings for `fraction`; several when one (undotted) note can't express it.
pub fn durations(fraction: &Fraction, is_tuplet: bool) -> Vec<String> {
    let mut durations: Vec<String> = Vec::new();
    let mut remaining_fraction = *fraction;
    while remaining_fraction.real_value() > 0.0001 {
        let dur = remaining_fraction.real_value();
        let (name, sub) = if dur >= 2.0 {
            ("1/2", Fraction::of(2.0, 1.0))
        } else if dur >= 1.0 {
            ("w", Fraction::of(1.0, 1.0))
        } else if dur >= 0.5 {
            if is_tuplet && dur > 0.5 {
                return vec!["w".to_string()];
            }
            ("h", Fraction::of(1.0, 2.0))
        } else if dur >= 0.25 {
            if is_tuplet && dur > 0.25 {
                return vec!["h".to_string()];
            }
            ("q", Fraction::of(1.0, 4.0))
        } else if dur >= 0.125 {
            if is_tuplet && dur > 0.125 {
                return vec!["q".to_string()];
            }
            ("8", Fraction::of(1.0, 8.0))
        } else if dur >= 0.0625 {
            if is_tuplet && dur > 0.0625 {
                return vec!["8".to_string()];
            }
            ("16", Fraction::of(1.0, 16.0))
        } else if dur >= 0.03125 {
            if is_tuplet && dur > 0.03125 {
                return vec!["16".to_string()];
            }
            ("32", Fraction::of(1.0, 32.0))
        } else if dur >= 0.015625 {
            if is_tuplet && dur > 0.015625 {
                return vec!["32".to_string()];
            }
            ("64", Fraction::of(1.0, 64.0))
        } else {
            if is_tuplet {
                return vec!["64".to_string()];
            }
            ("128", Fraction::of(1.0, 128.0))
        };
        durations.push(name.to_string());
        remaining_fraction.sub(&sub);
    }
    durations
}

/// The VexFlow key of `pitch` (`"b/4"` plus notehead code) and its accidental.
pub fn pitch(
    pitch: &Pitch,
    is_rest: bool,
    clef: &ClefInstruction,
    notehead: Option<&Notehead>,
    octave_offset_given: Option<f64>,
) -> VfPitch {
    let mut octave_offset = octave_offset_given.unwrap_or(3.0);
    if is_rest && octave_offset_given.is_none() {
        octave_offset = 0.0;
        if clef.clef_type() == ClefEnum::F {
            octave_offset = 2.0;
        }
        if clef.clef_type() == ClefEnum::C {
            octave_offset = 2.0;
        }
    }
    let fund = Pitch::get_note_enum_string(pitch.fundamental_note()).to_lowercase();
    let acc = Pitch::accidental_vexflow(pitch.accidental()).map(str::to_string);
    let octave = f64::from(pitch.octave()) - clef.octave_offset() + octave_offset;
    let notehead_code = notehead.map_or("", note_head_code);
    VfPitch {
        key: format!("{fund}n/{}{notehead_code}", js_number_to_string(octave)),
        accidental: acc,
        clef: clef.clone(),
    }
}

pub fn rest_to_note_pitch(pitch: &Pitch, clef_type: ClefEnum) -> Pitch {
    let mut octave = pitch.octave();
    if matches!(clef_type, ClefEnum::C | ClefEnum::F) {
        octave += 2;
    }
    Pitch::new(pitch.fundamental_note(), octave, AccidentalEnum::None)
}

/// The VexFlow code of a notehead shape (`""` for the default head).
pub fn note_head_code(notehead: &Notehead) -> &'static str {
    let filled = notehead.filled();
    match notehead.shape() {
        NoteHeadShape::Normal | NoteHeadShape::None | NoteHeadShape::Slash => "",
        NoteHeadShape::Diamond => {
            if filled {
                "/D2"
            } else {
                "/D1"
            }
        }
        NoteHeadShape::Triangle => {
            if filled {
                "/T2"
            } else {
                "/T1"
            }
        }
        NoteHeadShape::TriangleInverted => "/TI",
        NoteHeadShape::X => {
            if filled {
                "/X2"
            } else {
                "/X1"
            }
        }
        NoteHeadShape::Circlex => "/X3",
        NoteHeadShape::Rectangle => {
            if filled {
                "/R2"
            } else {
                "/R1"
            }
        }
        NoteHeadShape::Square => {
            if filled {
                "/S2"
            } else {
                "/S1"
            }
        }
    }
}

/// Ghost notes filling `frac`, in the arena.
pub fn ghost_notes(g: &mut GraphicalMusicSheet, frac: &Fraction) -> Vec<NoteId> {
    durations(frac, false)
        .into_iter()
        .map(|duration| {
            let note = GhostNote::from_struct(NoteStruct { duration, ..NoteStruct::default() })
                .expect("VexFlowConverter.GhostNotes: new VF.GhostNote");
            g.vf.add_note(note)
        })
        .collect()
}

/// `StaveNote(gve)`: the VexFlow StaveNote (or GraceNote) of a voice entry, with its
/// accidentals, tremolos and dots; sets the notes' `vfnote` and `staffLine`.
pub fn stave_note(g: &mut GraphicalMusicSheet, gve: GraphicalVoiceEntryIx) -> NoteId {
    let notes = GraphicalVoiceEntry::sort_for_vexflow(g, gve);
    let gse = g[gve].parent_staff_entry.expect("VexFlowConverter.StaveNote: voice entry without staff entry");
    let parent_measure = g[gse].parent_measure;

    let base_note = notes[0];
    let mut keys: Vec<String> = Vec::new();
    let mut accidentals: Vec<Option<String>> = Vec::new();
    let base_note_length = g[base_note].graphical_note_length;
    let base_source = g.sheet.note(g[base_note].source_note).clone();
    let is_tuplet = base_source.tuplet.is_some();
    let mut duration = durations(&base_note_length, is_tuplet)[0].clone();
    // `undefined` when `DotsXml` is
    let mut num_dots: Option<u32> = Some(g[base_note].number_of_dots);
    if let Some(type_length) = base_source.type_length
        && type_length.real_value() != 0.0
    {
        duration = durations(&type_length, is_tuplet)[0].clone();
        num_dots = base_source.dots_xml.map(|d| d as u32);
        g[base_note].number_of_dots = num_dots.unwrap_or(0);
    }
    let mut vf_clef_type: Option<String> = None;
    let mut align_center = false;
    let mut x_shift = 0.0;
    let mut is_rest = false;
    for &note in &notes {
        if let Some(n) = num_dots
            && n < g[note].number_of_dots
        {
            num_dots = Some(g[note].number_of_dots);
        }

        let source_note_ix = g[note].source_note;
        let source_note = g.sheet.note(source_note_ix).clone();
        if source_note.is_rest() {
            is_rest = true;
            if source_note.pitch.is_some() {
                let rest_vf_pitch = g[note].vf.vfpitch.clone().expect("rest with pitch has a vfpitch");
                keys = vec![rest_vf_pitch.key];
                break;
            }
            keys = vec!["b/4".to_string()];
            rest_between_beamed_notes(g, note, &mut keys);
            let active_time_signature = g.sheet.source_measures[source_note.source_measure.ix()]
                .active_time_signature
                .expect("VexFlowConverter.StaveNote: measure without ActiveTimeSignature");
            let is_whole_measure_rest = source_note.is_whole_measure_rest
                || base_note_length.real_value() == active_time_signature.real_value();
            if is_whole_measure_rest {
                keys = vec!["d/5".to_string()];
                let staff = g[parent_measure].parent_staff.expect("measure without staff");
                if g.sheet.staff(staff).staffline_count == 1.0 {
                    keys = vec!["b/4".to_string()];
                }
                duration = "w".to_string();
                num_dots = Some(0);
                align_center = true;
                x_shift = g.sheet.rules.whole_rest_x_shift_vexflow * UNIT_IN_PIXELS;
            }
            let staff = source_note.parent_staff(&g.sheet).expect("rest without ParentStaff");
            if g.sheet.staff(staff).voices.len() > 1 {
                shift_rest_for_other_voices(g, note, &duration, &mut keys);
            }
            break;
        }

        let pitch = g[note].vf.vfpitch.clone().expect("VexFlowConverter.StaveNote: note without vfpitch");
        keys.push(pitch.key.clone());
        accidentals.push(pitch.accidental.clone());
        if vf_clef_type.is_none() {
            vf_clef_type = Some(clef(&pitch.clef, "default").type_);
        }
    }

    for _ in 0..num_dots.unwrap_or(0) {
        duration.push('d');
    }
    if notes.len() == 1 && notehead_shape(g, notes[0]) == Some(NoteHeadShape::Slash) {
        duration.push('s');
    }
    if is_rest {
        duration.push('r');
    }

    let rules = &g.sheet.rules;
    let mut vfnote_struct = NoteStruct {
        align_center,
        auto_stem: true,
        clef: vf_clef_type,
        duration: duration.clone(),
        keys: Some(keys),
        slash: g[gve].grace_slash.unwrap_or(false),
        ..NoteStruct::default()
    };
    let first_note = g.sheet.note(g[notes[0]].source_note).clone();
    if first_note.is_cue_note {
        vfnote_struct.glyph_font_scale = Some(tables::DEFAULT_NOTATION_FONT_SCALE * GraceNote::SCALE);
        vfnote_struct.stroke_px = Some(GraceNote::LEDGER_LINE_OFFSET);
    }
    let parent_voice_entry = g[gve].parent_voice_entry;
    let is_grace = g.sheet.voice_entry(parent_voice_entry).is_grace;
    let vfnote: VfNote = if is_grace || first_note.is_cue_note {
        GraceNote::new(vfnote_struct).expect("VexFlowConverter.StaveNote: new VF.GraceNote")
    } else {
        let mut note = StaveNote::new(vfnote_struct).expect("VexFlowConverter.StaveNote: new VF.StaveNote");
        note.stave_note_mut().expect("StaveNote").stagger_same_whole_notes = rules.stagger_same_whole_notes;
        if let Some(padding_right) = lyrics_padding(g, gve, &notes) {
            note.stave_note_mut().expect("StaveNote").padding_right = padding_right;
        }
        note
    };
    let vfnote = g.vf.add_note(vfnote);

    let line_shift = g[notes[0]].line_shift;
    if line_shift != 0.0 {
        let sn = g.vf[vfnote].stave_note_mut().expect("StaveNote");
        sn.key_props[0].line += line_shift;
    }
    if notes.len() > 1 {
        for (n, &note) in notes.iter().enumerate() {
            if notehead_shape(g, note) == Some(NoteHeadShape::Slash) {
                let sn = g.vf[vfnote].stave_note_mut().expect("StaveNote");
                NoteHead::head_mut(&mut sn.note_heads[n]).note_type = Some("s".to_string());
            }
        }
    }

    let lines: Vec<f64> = StaveNote::get_key_props(&g.vf[vfnote]).iter().map(|p| p.line).collect();
    for (i, line) in lines.into_iter().enumerate() {
        let gn = g[gve].notes[i];
        g[gn].staff_line = Some(line);
    }

    let rules = g.sheet.rules.clone();
    let width_set = rules.ledger_line_width != 0.0 && !rules.ledger_line_width.is_nan();
    if width_set || rules.ledger_line_stroke_style.is_some() {
        let sn = g.vf[vfnote].stave_note_mut().expect("StaveNote");
        let style = sn.ledger_line_style.get_or_insert_with(ElementStyle::default);
        if width_set {
            style.line_width = Some(rules.ledger_line_width);
        }
        if let Some(s) = &rules.ledger_line_stroke_style {
            style.stroke_style = Some(s.clone());
        }
    }

    if rules.coloring_enabled {
        let default_color_stem = rules.default_color_stem.clone();
        let mut stem_color = g.sheet.voice_entry(parent_voice_entry).stem_color.clone();
        if stem_color.is_none() && default_color_stem.is_some() {
            stem_color = default_color_stem;
        }
        if let Some(stem_color) = stem_color {
            let stem_style = ElementStyle {
                fill_style: Some(stem_color.clone()),
                stroke_style: Some(stem_color),
                ..ElementStyle::default()
            };
            let note = &mut g.vf[vfnote];
            StaveNote::set_stem_style(note, Some(stem_style.clone()));
            if note.flag.is_some() && rules.color_flags {
                StaveNote::set_flag_style(note, Some(stem_style));
            }
        }
    }

    g.vf[vfnote].x_shift = x_shift;

    if is_grace && let Some(beam) = first_note.beam {
        let first_beam_note = g.sheet.beam(beam).notes[0];
        let beam_ve = g.sheet.note(first_beam_note).voice_entry;
        let wanted = g.sheet.voice_entry(beam_ve).wanted_stem_direction;
        g.sheet.voice_entry_mut(parent_voice_entry).wanted_stem_direction = wanted;
    }
    let wanted_stem_direction = g.sheet.voice_entry(parent_voice_entry).wanted_stem_direction;
    match wanted_stem_direction {
        StemDirectionType::Up => {
            VfNote::set_stem_direction(&mut g.vf, vfnote, Some(Stem::UP)).expect("setStemDirection");
            g.sheet.voice_entry_mut(parent_voice_entry).stem_direction = StemDirectionType::Up;
        }
        StemDirectionType::Down => {
            VfNote::set_stem_direction(&mut g.vf, vfnote, Some(Stem::DOWN)).expect("setStemDirection");
            g.sheet.voice_entry_mut(parent_voice_entry).stem_direction = StemDirectionType::Down;
        }
        _ => {}
    }

    for (i, &note) in notes.iter().enumerate() {
        GraphicalNote::set_index(g, note, vfnote, i);
        if let Some(Some(accidental)) = accidentals.get(i) {
            let parts: &[&str] = match accidental.as_str() {
                "###" => &["##", "#"],
                "bbs" => &["bb", "b"],
                a => &[a],
            };
            for part in parts {
                let acc = g.vf.add_modifier(Accidental::new(part).expect("new VF.Accidental"));
                StaveNote::add_accidental(&mut g.vf, vfnote, i, acc);
            }
            if parts.len() > 1 {
                continue;
            }
        }
        if let Some(strokes) = g.sheet.note(g[note].source_note).tremolo_strokes()
            && strokes > 0.0
        {
            let mut tremolo = Tremolo::new(strokes);
            if let pauta_engrave::modifier::ModifierKind::Tremolo(t) = &mut tremolo.kind {
                t.extra_stroke_scale = rules.tremolo_stroke_scale;
                t.y_spacing_scale = rules.tremolo_y_spacing_scale;
            }
            let tremolo = g.vf.add_modifier(tremolo);
            VfNote::add_modifier(&mut g.vf, vfnote, tremolo, i);
        }
    }

    if first_note.length.real_value() == 0.25 && first_note.notehead.as_ref().is_some_and(|h| !h.filled()) {
        let sn = g.vf[vfnote].stave_note_mut().expect("StaveNote");
        for props in &mut sn.key_props {
            props.code = Some("v81".to_string());
        }
    }

    for _ in 0..num_dots.unwrap_or(0) {
        StaveNote::add_dot_to_all(&mut g.vf, vfnote);
    }
    vfnote
}

fn notehead_shape(g: &GraphicalMusicSheet, note: GraphicalNoteIx) -> Option<NoteHeadShape> {
    g.sheet.note(g[note].source_note).notehead.as_ref().map(Notehead::shape)
}

/// A rest between two beamed notes goes just below the previous note.
fn rest_between_beamed_notes(g: &GraphicalMusicSheet, note: GraphicalNoteIx, keys: &mut Vec<String>) {
    let gve = g[note].parent_voice_entry;
    let pause_voice_entry = g[gve].parent_voice_entry;
    let gse = g[gve].parent_staff_entry.expect("voice entry without staff entry");
    let neighbor_gses = &g[g[gse].parent_measure].staff_entries;
    let first_ve = |se: GraphicalStaffEntryIx| g[se].graphical_voice_entries.first().map(|&v| g[v].parent_voice_entry);
    let Some(pause_ve_index) = neighbor_gses.iter().position(|&se| first_ve(se) == Some(pause_voice_entry)) else {
        return;
    };
    if pause_ve_index >= 1 && neighbor_gses.len() > pause_ve_index + 1 {
        let previous_voice_entry = first_ve(neighbor_gses[pause_ve_index - 1]);
        let following_voice_entry = first_ve(neighbor_gses[pause_ve_index + 1]);
        if let (Some(previous), Some(following)) = (previous_voice_entry, following_voice_entry) {
            let previous_note = g.sheet.voice_entry(previous).notes[0];
            let following_note = g.sheet.voice_entry(following).notes[0];
            if let Some(beam) = g.sheet.note(previous_note).beam
                && g.sheet.beam(beam).notes.contains(&following_note)
            {
                let last = *g.sheet.voice_entry(previous).notes.last().expect("voice entry without notes");
                let previous_note_pitch =
                    g.sheet.note(last).pitch.clone().expect("VexFlowConverter.StaveNote: previous note without pitch");
                let clef_instruction = g[note].clef.clone();
                let vfpitch = pitch(
                    &rest_to_note_pitch(&previous_note_pitch.get_transposed_pitch(-2), clef_instruction.clef_type()),
                    false,
                    &clef_instruction,
                    None,
                    None,
                );
                *keys = vec![vfpitch.key];
            }
        }
    }
}

/// With more than one voice on the staff, moves the rest above (voice 1/5) or below the other
/// voices' notes (`lineShift`) and places it at their extreme pitch.
fn shift_rest_for_other_voices(
    g: &mut GraphicalMusicSheet,
    note: GraphicalNoteIx,
    duration: &str,
    keys: &mut Vec<String>,
) {
    let gve = g[note].parent_voice_entry;
    let gse = g[gve].parent_staff_entry.expect("voice entry without staff entry");
    let staff_gves = g[gse].graphical_voice_entries.clone();
    let rest_voice = g.sheet.voice_entry(g[gve].parent_voice_entry).parent_voice;
    let rest_voice_id = g.sheet.voice(rest_voice).voice_id();
    let rest_collision_y_padding = g.sheet.rules.rest_collision_y_padding;
    let mut max_halftone: Option<f64> = None;
    for staff_gve in staff_gves {
        for gve_note in g[staff_gve].notes.clone() {
            let source = g.sheet.note(g[gve_note].source_note);
            if gve_note == note || source.is_rest() || !source.print_object {
                continue;
            }
            let wanted_stem_direction =
                g.sheet.voice_entry(g[g[gve_note].parent_voice_entry].parent_voice_entry).wanted_stem_direction;
            let is_upper_voice_rest = rest_voice_id == 1.0 || rest_voice_id == 5.0;
            let line_shift_direction = if is_upper_voice_rest { 1.0 } else { -1.0 };
            let note_halftone =
                source.pitch.as_ref().expect("VexFlowConverter.StaveNote: note without pitch").get_half_tone();
            let new_high = line_shift_direction == 1.0 && max_halftone.is_some_and(|m| note_halftone > m);
            let new_low = line_shift_direction == -1.0 && max_halftone.is_some_and(|m| note_halftone < m);
            // `!maxHalftone`: undefined or 0
            if max_halftone.is_none_or(|m| m == 0.0 || m.is_nan()) || new_high || new_low {
                max_halftone = Some(note_halftone);
                let mut lines_shift = 0.0;
                if (is_upper_voice_rest && wanted_stem_direction == StemDirectionType::Up)
                    || (!is_upper_voice_rest && wanted_stem_direction == StemDirectionType::Down)
                {
                    lines_shift += 7.0;
                } else if is_upper_voice_rest {
                    lines_shift += 1.0;
                } else {
                    lines_shift += 2.0;
                }
                if !duration.contains('8')
                    && wanted_stem_direction == StemDirectionType::Up
                    && line_shift_direction == -1.0
                {
                    lines_shift += 1.0;
                }
                if source.beam.is_some() {
                    lines_shift += 1.0;
                }
                if duration.contains('w') {
                    lines_shift /= 2.0;
                }
                lines_shift += rest_collision_y_padding.ceil() * 0.5;
                lines_shift *= line_shift_direction;
                g[note].line_shift = lines_shift;
            }
        }
    }
    if let Some(max_halftone) = max_halftone
        && max_halftone > 0.0
    {
        let rest_clef_instruction = g[note].clef.clone();
        let octave_offset = match rest_clef_instruction.clef_type() {
            ClefEnum::F => 5.0,
            ClefEnum::C => 4.0,
            _ => 3.0,
        };
        let rest_y_pitch = Pitch::from_halftone(max_halftone);
        *keys = vec![pitch(&rest_y_pitch, true, &rest_clef_instruction, None, Some(octave_offset)).key];
    }
}

/// VexFlowPatch `paddingRight` for long lyrics, when the rules ask for it.
fn lyrics_padding(g: &GraphicalMusicSheet, gve: GraphicalVoiceEntryIx, notes: &[GraphicalNoteIx]) -> Option<f64> {
    let rules = &g.sheet.rules;
    let gse = g[gve].parent_staff_entry.expect("voice entry without staff entry");
    let lyrics_entries = &g[gse].lyrics_entries;
    let mut next_or_close_note_has_lyrics = true;
    let mut extra_existing_padding = 0.0;
    if !lyrics_entries.is_empty() && rules.render_lyrics && rules.lyrics_use_x_padding_for_long_lyrics {
        let starting_g_measure = g[gse].parent_measure;
        let measure_entries = &g[starting_g_measure].staff_entries;
        let starting_se_index = measure_entries.iter().position(|&se| se == gse).map_or(-1, |i| i as i64);
        let staff_entries_to_check: Vec<GraphicalStaffEntryIx> = measure_entries
            .iter()
            .skip((starting_se_index + 1) as usize)
            .copied()
            .filter(|&se| !g[se].graphical_voice_entries.is_empty())
            .collect();
        let ve_timestamp = g.sheet.voice_entry(g[gve].parent_voice_entry).timestamp;
        let mut last_timestamp = g[gse].rel_in_measure_timestamp.expect("staff entry without timestamp");
        for current_se in staff_entries_to_check {
            let current_timestamp = g[current_se].rel_in_measure_timestamp.expect("staff entry without timestamp");
            let total_distance_from_first_note = Fraction::minus(current_timestamp, ve_timestamp);
            if total_distance_from_first_note.real_value() > 0.25 {
                next_or_close_note_has_lyrics = false;
                break;
            }
            if !g[current_se].lyrics_entries.is_empty() {
                break;
            }
            let last_distance_covered = Fraction::minus(current_timestamp, last_timestamp);
            extra_existing_padding += last_distance_covered.real_value() * 32.0;
            last_timestamp = current_timestamp;
        }
    }
    if !(rules.render_lyrics
        && rules.lyrics_use_x_padding_for_long_lyrics
        && !lyrics_entries.is_empty()
        && next_or_close_note_has_lyrics)
    {
        return None;
    }
    let has_short_notes = notes.iter().any(|&n| g.sheet.note(g[n].source_note).length.real_value() <= 0.125);
    let mut padding = 0.0;
    let mut add_padding = false;
    for &lyrics_entry in lyrics_entries {
        let width_threshold = rules.lyrics_x_padding_width_threshold;
        let label = g[lyrics_entry].graphical_label;
        let mut current_lyrics_width = g.boxes[g[label].position_and_shape].size().width;
        if GraphicalLyricEntry::has_dash_from_lyric_word(g, lyrics_entry) {
            current_lyrics_width += 0.5;
        }
        if current_lyrics_width > width_threshold {
            padding += current_lyrics_width - width_threshold;
            let measure_staff_entries = &g[g[gse].parent_measure].staff_entries;
            let current_staff_entry_index =
                measure_staff_entries.iter().position(|&se| se == gse).map_or(-1, |i| i as i64);
            let is_last_note_in_measure = current_staff_entry_index == measure_staff_entries.len() as i64 - 1;
            if is_last_note_in_measure {
                extra_existing_padding += rules.lyrics_x_padding_reduction_for_last_note_in_measure;
            }
            if !has_short_notes {
                extra_existing_padding += rules.lyrics_x_padding_reduction_for_long_notes;
            }
            if (rules.lyrics_x_padding_for_last_note_in_measure || !is_last_note_in_measure)
                && current_lyrics_width > width_threshold + extra_existing_padding
            {
                add_padding = true;
                padding -= extra_existing_padding;
            }
            break;
        }
    }
    add_padding.then_some(10.0 * rules.lyrics_x_padding_factor_for_long_lyrics * padding)
}

/// Adds the articulations of the note's voice entry to `vfnote` (key 0).
pub fn generate_articulations(g: &mut GraphicalMusicSheet, vfnote: Option<NoteId>, g_note: GraphicalNoteIx) {
    let Some(vfnote) = vfnote else { return };
    if g.vf[vfnote].element.get_attribute("type") == Some("GhostNote") {
        return;
    }
    let rules = g.sheet.rules.clone();
    let source_note = g[g_note].source_note;
    let pve = g.sheet.note(source_note).voice_entry;
    // `for...of` keeps iterating the original array when the inverted fermata replaces it
    let articulations = g.sheet.voice_entry(pve).articulations.clone();
    for articulation in articulations {
        let mut vf_art_position = Position::Above;
        if g.vf[vfnote].get_stem_direction() == Stem::UP {
            vf_art_position = Position::Below;
            if rules.articulation_above_note_for_stem_up {
                let gse = g[g[g_note].parent_voice_entry].parent_staff_entry.expect("voice entry without staff entry");
                let parent_staff = g[g[gse].parent_measure].parent_staff.expect("measure without staff");
                let staves = &g.sheet.instrument(g.sheet.staff(parent_staff).parent_instrument).staves;
                if staves.len() == 1 || staves.len() == 2 && parent_staff != staves[1] {
                    vf_art_position = Position::Above;
                }
            }
        }
        if rules.articulation_placement_from_xml {
            match articulation.placement {
                Some(PlacementEnum::Above) => vf_art_position = Position::Above,
                Some(PlacementEnum::Below) => vf_art_position = Position::Below,
                _ => {}
            }
        }
        // `articulation.placement = ...` on the shared object
        let set_placement = |g: &mut GraphicalMusicSheet, placement: PlacementEnum| {
            let ve = g.sheet.voice_entry_mut(pve);
            if let Some(a) = ve.articulations.iter_mut().find(|a| **a == articulation) {
                a.placement = Some(placement);
            }
        };
        let new_art = |code: &str| VfArticulation::new(code).expect("new VF.Articulation");
        let vf_art: Option<Modifier> = match articulation.articulation_enum {
            ArticulationEnum::Accent => {
                let mut a = new_art("a>");
                let slurs = g.sheet.note(source_note).slurs.clone();
                for slur in slurs {
                    let slur = g.sheet.slur(slur);
                    if slur.start_note == Some(source_note) {
                        match slur.placement_xml {
                            Some(PlacementEnum::Above) => {
                                a.set_y_shift(-rules.slur_start_articulation_y_offset_of_articulation * 10.0);
                            }
                            Some(PlacementEnum::Below) => {
                                a.set_y_shift(rules.slur_start_articulation_y_offset_of_articulation * 10.0);
                            }
                            _ => {}
                        }
                    }
                }
                // OSMD overrides getWidth on this instance to return 0 (no extra spacing); the
                // extra_left_px/extra_right_px it adds to render_options are read by nothing.
                if let pauta_engrave::modifier::ModifierKind::Articulation(art) = &mut a.kind {
                    art.width_override = Some(0.0);
                }
                Some(a)
            }
            ArticulationEnum::Breathmark => {
                let mut a = new_art("abr");
                if articulation.placement == Some(PlacementEnum::Above) {
                    vf_art_position = Position::Above;
                }
                if let pauta_engrave::modifier::ModifierKind::Articulation(art) = &mut a.kind {
                    art.breath_mark_distance = rules.breath_mark_distance;
                }
                Some(a)
            }
            ArticulationEnum::Downbow => {
                let a = new_art("am");
                if articulation.placement.is_none() {
                    vf_art_position = Position::Above;
                    set_placement(g, PlacementEnum::Above);
                }
                Some(a)
            }
            ArticulationEnum::Fermata => {
                vf_art_position = Position::Above;
                set_placement(g, PlacementEnum::Above);
                Some(new_art("a@a"))
            }
            ArticulationEnum::Marcatodown => Some(new_art("a|")),
            ArticulationEnum::Marcatoup => {
                vf_art_position = Position::Above;
                Some(new_art("a^"))
            }
            ArticulationEnum::Invertedfermata => {
                let parent_se =
                    g.sheet.voice_entry(pve).parent_source_staff_entry.expect("voice entry without staff entry");
                let last_ve = *g
                    .sheet
                    .source_staff_entry(parent_se)
                    .voice_entries
                    .last()
                    .expect("staff entry without voice entries");
                if pve != last_ve {
                    // moved to the staff entry's last voice entry; `slice(indexOf)` keeps this one too
                    let ve = g.sheet.voice_entry_mut(pve);
                    let index = ve.articulations.iter().position(|a| *a == articulation).unwrap_or(0);
                    ve.articulations = ve.articulations[index..].to_vec();
                    g.sheet.voice_entry_mut(last_ve).articulations.push(articulation);
                    continue;
                }
                vf_art_position = Position::Below;
                set_placement(g, PlacementEnum::Below);
                Some(new_art("a@u"))
            }
            ArticulationEnum::Lefthandpizzicato => Some(new_art("a+")),
            ArticulationEnum::Naturalharmonic => Some(new_art("ah")),
            ArticulationEnum::Snappizzicato => Some(new_art("ao")),
            ArticulationEnum::Staccatissimo => Some(new_art("av")),
            ArticulationEnum::Staccato => Some(new_art("a.")),
            ArticulationEnum::Tenuto => Some(new_art("a-")),
            ArticulationEnum::Upbow => {
                let a = new_art("a|");
                if articulation.placement.is_none() {
                    vf_art_position = Position::Above;
                    set_placement(g, PlacementEnum::Above);
                }
                Some(a)
            }
            ArticulationEnum::Strongaccent => Some(new_art("a^")),
            _ => None,
        };
        if let Some(mut vf_art) = vf_art {
            vf_art.set_position(vf_art_position);
            let id = g.vf.add_modifier(vf_art);
            VfNote::add_modifier(&mut g.vf, vfnote, id, 0);
        }
    }
}

/// Adds the ornament of `o_container` to `vfnote` (key 0).
pub fn generate_ornaments(g: &mut GraphicalMusicSheet, vfnote: NoteId, o_container: &OrnamentContainer) {
    let vf_position = if o_container.placement == PlacementEnum::Below { Position::Below } else { Position::Above };
    let (type_, delayed) = match o_container.get_ornament() {
        OrnamentEnum::DelayedInvertedTurn => ("turn_inverted", true),
        OrnamentEnum::DelayedTurn => ("turn", true),
        OrnamentEnum::InvertedMordent => ("mordent", false),
        OrnamentEnum::InvertedTurn => ("turn_inverted", false),
        OrnamentEnum::Mordent => ("mordent_inverted", false),
        OrnamentEnum::Trill => ("tr", false),
        OrnamentEnum::Turn => ("turn", false),
    };
    let mut vf_orna = Ornament::new(type_).expect("new VF.Ornament");
    Ornament::set_delayed(&mut vf_orna, delayed);
    if o_container.accidental_below() != AccidentalEnum::None
        && let Some(acc) = Pitch::accidental_vexflow(o_container.accidental_below())
    {
        Ornament::set_lower_accidental(&mut vf_orna, acc).expect("Ornament.setLowerAccidental");
    }
    if o_container.accidental_above() != AccidentalEnum::None
        && let Some(acc) = Pitch::accidental_vexflow(o_container.accidental_above())
    {
        Ornament::set_upper_accidental(&mut vf_orna, acc).expect("Ornament.setUpperAccidental");
    }
    vf_orna.set_position(vf_position);
    let id = g.vf.add_modifier(vf_orna);
    VfNote::add_modifier(&mut g.vf, vfnote, id, 0);
}

/// OSMD swaps up and down ("somehow up and down are mixed up in Vexflow").
pub fn stroke_type_from_arpeggio_type(arpeggio_type: ArpeggioType) -> StrokeType {
    match arpeggio_type {
        ArpeggioType::ArpeggioDirectionless => StrokeType::ArpeggioDirectionless,
        ArpeggioType::BrushDown => StrokeType::BrushUp,
        ArpeggioType::BrushUp => StrokeType::BrushDown,
        ArpeggioType::RasquedoDown => StrokeType::RasquedoUp,
        ArpeggioType::RasquedoUp => StrokeType::RasquedoDown,
        ArpeggioType::RollDown => StrokeType::RollUp,
        ArpeggioType::RollUp => StrokeType::RollDown,
    }
}

/// `CreateTabNote(gve)`. ALIAS: OSMD reverses `gve.notes` in place (`notes = gve.notes.reverse()`).
pub fn create_tab_note(g: &mut GraphicalMusicSheet, gve: GraphicalVoiceEntryIx) -> NoteId {
    let mut tab_positions: Vec<TabPosition> = Vec::new();
    g[gve].notes.reverse();
    let notes = g[gve].notes.clone();
    let mut tab_phrases: Vec<(bool, String)> = Vec::new();
    let frac = g[notes[0]].graphical_note_length;
    let is_tuplet = g.sheet.note(g[notes[0]].source_note).tuplet.is_some();
    let mut duration = durations(&frac, is_tuplet)[0].clone();
    let mut num_dots = 0;
    let mut tab_vibrato = false;
    let rules = g.sheet.rules.clone();
    let mut is_x_notehead = false;
    for &note in &notes {
        let source = g.sheet.note(g[note].source_note);
        let mut tab_position = match &source.tab {
            Some(t) => TabPosition { str_: t.string_number_tab, fret: Fret::Num(t.fret_number) },
            None => TabPosition { str_: 1.0, fret: Fret::Num(0.0) },
        };
        if rules.tab_use_x_notehead_shape_for_tab_note
            && source.notehead.as_ref().is_some_and(|h| h.shape() == NoteHeadShape::X)
        {
            tab_position.fret = Fret::Str("x".to_string());
            is_x_notehead = true;
        }
        if let Some(tab) = &source.tab {
            for bend in &tab.bend_array {
                // `bend.bendalter - tabPosition.fret`: "x" makes it NaN
                let fret = match &tab_position.fret {
                    Fret::Num(f) => *f,
                    Fret::Str(_) => f64::NAN,
                };
                let phrase_step = bend.bendalter - fret;
                let phrase_text = if phrase_step > 1.0 {
                    "Full"
                } else if phrase_step == 1.0 {
                    "1/2"
                } else {
                    "1/4"
                };
                tab_phrases.push((bend.direction == "up", phrase_text.to_string()));
            }
            if tab.vibrato_stroke {
                tab_vibrato = true;
            }
        }
        tab_positions.push(tab_position);
        if num_dots < g[note].number_of_dots {
            num_dots = g[note].number_of_dots;
        }
    }
    for _ in 0..num_dots {
        duration.push('d');
    }
    let mut vfnote = VfTabNote::new(TabStruct { duration, positions: tab_positions, ..TabStruct::default() }, false)
        .expect("new VF.TabNote");
    if is_x_notehead {
        let NoteKind::Tab(tab) = &mut vfnote.kind else { unreachable!("new VF.TabNote is a TabNote") };
        tab.render_options.scale = rules.tab_x_notehead_scale;
        tab.render_options.tab_use_x_notehead_alternative_glyph = rules.tab_use_x_notehead_alternative_glyph;
        VfTabNote::update_width(&mut vfnote);
    }
    if rules.use_page_background_color_for_tab_notes
        && let NoteKind::Tab(tab) = &mut vfnote.kind
    {
        tab.background_color = rules.page_background_color.clone();
    }
    let vfnote = g.vf.add_note(vfnote);
    for (i, &note) in notes.iter().enumerate() {
        GraphicalNote::set_index(g, note, vfnote, i);
    }
    for (up, text) in tab_phrases {
        let bend = g.vf.add_modifier(Bend::new(Some(&text), !up, None));
        VfNote::add_modifier(&mut g.vf, vfnote, bend, 0);
    }
    if tab_vibrato {
        let vibrato = g.vf.add_modifier(Vibrato::new());
        VfNote::add_modifier(&mut g.vf, vfnote, vibrato, 0);
    }
    vfnote
}

/// The VexFlow clef type, size (`"default"` or `"small"`) and annotation of a clef.
pub fn clef(clef: &ClefInstruction, size: &str) -> VfClef {
    let size = if size != "default" && size != "small" { "default" } else { size };
    let type_ = match clef.clef_type() {
        ClefEnum::G => match clef.line() {
            1.0 => "french",
            _ => "treble",
        },
        ClefEnum::F => match clef.line() {
            4.0 => "bass",
            3.0 => "baritone-f",
            5.0 => "subbass",
            _ => "bass",
        },
        ClefEnum::C => match clef.line() {
            3.0 => "alto",
            4.0 => "tenor",
            1.0 => "soprano",
            2.0 => "mezzo-soprano",
            _ => "alto",
        },
        ClefEnum::Percussion => "percussion",
        ClefEnum::Tab => "treble",
    };
    let annotation = if clef.octave_offset() == 1.0 && type_ != "bass" {
        Some("8va".to_string())
    } else if clef.octave_offset() == -1.0 {
        Some("8vb".to_string())
    } else {
        None
    };
    VfClef { type_: type_.to_string(), size: size.to_string(), annotation }
}

pub fn time_signature(rhythm: &RhythmInstruction) -> StaveModifier {
    let time_spec = match rhythm.symbol_enum {
        RhythmSymbolEnum::None => format!(
            "{}/{}",
            js_number_to_string(rhythm.rhythm.numerator()),
            js_number_to_string(rhythm.rhythm.denominator())
        ),
        RhythmSymbolEnum::Common => "C".to_string(),
        RhythmSymbolEnum::Cut => "C|".to_string(),
    };
    TimeSignature::new(Some(&time_spec), None, None).expect("new VF.TimeSignature")
}

/// The VexFlow key name (`"Bb"`, `"F#m"`); `None` without key. A key outside -8..8 gives
/// `"undefined"` (`map[key]` is undefined), as in OSMD.
pub fn key_signature(key: Option<&KeyInstruction>) -> Option<String> {
    let key = key?;
    let undefined = || "undefined".to_string();
    Some(match key.mode() {
        Some(KeyEnum::Minor) => format!("{}m", minor_map(key.key()).unwrap_or("undefined")),
        Some(KeyEnum::Major) | Some(KeyEnum::None) => major_map(key.key()).map_or_else(undefined, str::to_string),
        _ => "C".to_string(),
    })
}

/// The stave connector type of a system line; `None` (undefined) for the types OSMD omits.
pub fn line(line_type: SystemLinesEnum, line_position: SystemLinePosition) -> Option<ConnectorType> {
    match line_type {
        SystemLinesEnum::SingleThin => Some(if line_position == SystemLinePosition::MeasureBegin {
            ConnectorType::SINGLE
        } else {
            ConnectorType::SingleRight
        }),
        SystemLinesEnum::DoubleThin => Some(ConnectorType::ThinDouble),
        SystemLinesEnum::ThinBold => Some(ConnectorType::BoldDoubleRight),
        SystemLinesEnum::BoldThinDots => Some(ConnectorType::BoldDoubleLeft),
        SystemLinesEnum::DotsThinBold => Some(ConnectorType::BoldDoubleRight),
        SystemLinesEnum::DotsBoldBoldDots => Some(ConnectorType::BoldDoubleRight),
        SystemLinesEnum::None => Some(ConnectorType::None),
        #[allow(unreachable_patterns)]
        _ => None,
    }
}

/// A CSS font string: `"normal bold 20px 'Times New Roman'"`.
pub fn font(
    font_size: f64,
    font_style: FontStyles,
    font: Fonts,
    rules: &EngravingRules,
    font_family: Option<&str>,
) -> String {
    font_with_default_family(font_size, font_style, font, &rules.default_font_family, font_family)
}

/// [`font`] with `rules.DefaultFontFamily` given directly.
pub fn font_with_default_family(
    font_size: f64,
    font_style: FontStyles,
    _font: Fonts,
    default_font_family: &str,
    font_family: Option<&str>,
) -> String {
    let mut style = "normal";
    let mut weight = "normal";
    let mut family = format!("'{default_font_family}'");
    match font_style {
        FontStyles::Bold => weight = "bold",
        FontStyles::Italic => style = "italic",
        FontStyles::BoldItalic => {
            style = "italic";
            weight = "bold";
        }
        _ => {}
    }
    if let Some(f) = font_family
        && !f.is_empty()
        && f != "default"
    {
        family = format!("'{f}'");
    }
    format!("{style} {weight} {}px {family}", js_number_to_string(font_size.floor()))
}

pub fn font_style(style: FontStyles) -> &'static str {
    match style {
        FontStyles::Bold => "bold",
        FontStyles::Italic => "italic",
        FontStyles::BoldItalic => "italic bold",
        _ => "normal",
    }
}

pub fn style(style_id: OutlineAndFillStyleEnum) -> &'static str {
    style_id.color_name()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::data_objects::NoteEnum;

    fn f(n: f64, d: f64) -> Fraction {
        Fraction::of(n, d)
    }

    const ONE_MEASURE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<score-partwise version="3.1"><part-list><score-part id="P1"><part-name>P</part-name></score-part></part-list>
<part id="P1"><measure number="1"><attributes><divisions>2</divisions><key><fifths>0</fifths></key>
<time><beats>4</beats><beat-type>4</beat-type></time><clef><sign>G</sign><line>2</line></clef></attributes>
<note><pitch><step>C</step><alter>1</alter><octave>5</octave></pitch><duration>3</duration><type>quarter</type><dot/><accidental>sharp</accidental></note>
<note><pitch><step>D</step><octave>4</octave></pitch><duration>1</duration><type>eighth</type></note>
<note><pitch><step>E</step><octave>4</octave></pitch><duration>2</duration><type>quarter</type></note>
<note><chord/><pitch><step>G</step><octave>4</octave></pitch><duration>2</duration><type>quarter</type></note>
<note><rest/><duration>2</duration><type>quarter</type></note>
</measure></part></score-partwise>"#;

    #[test]
    fn stave_notes_from_voice_entries() {
        use crate::musical_score::graphical::graphical_music_sheet::test_support::graphical_sheet_from_musicxml;
        use crate::musical_score::graphical::music_sheet_calculator::MusicSheetCalculator;
        let mut g = graphical_sheet_from_musicxml(ONE_MEASURE);
        MusicSheetCalculator::default().initialize(&mut g);
        let gves: Vec<GraphicalVoiceEntryIx> =
            (0..g.voice_entries.len()).map(GraphicalVoiceEntryIx::new).filter(|&v| !g[v].notes.is_empty()).collect();
        assert_eq!(gves.len(), 4);
        let made: Vec<NoteId> = gves.iter().map(|&v| stave_note(&mut g, v)).collect();
        let keys = |id: NoteId| StaveNote::get_keys(&g.vf[id]).to_vec();
        // dotted quarter with its sharp: one dot modifier, one accidental
        assert_eq!(keys(made[0]), vec!["cn/5"]);
        assert_eq!(g.vf[made[0]].get_duration(), "q");
        let kinds: Vec<&str> = g.vf[made[0]]
            .get_modifiers()
            .iter()
            .map(|&m| match g.vf[m].kind {
                pauta_engrave::modifier::ModifierKind::Accidental(_) => "accidental",
                pauta_engrave::modifier::ModifierKind::Dot(_) => "dot",
                _ => "other",
            })
            .collect();
        assert_eq!(kinds, vec!["accidental", "dot"]);
        assert_eq!(keys(made[1]), vec!["dn/4"]);
        assert_eq!(g.vf[made[1]].get_duration(), "8");
        // the chord: sorted by pitch, both notes point at the StaveNote
        assert_eq!(keys(made[2]), vec!["en/4", "gn/4"]);
        let chord_notes = g[gves[2]].notes.clone();
        assert_eq!(g[chord_notes[1]].vf.vfnote, Some((made[2], 1)));
        assert_eq!(g[chord_notes[0]].staff_line, Some(1.0));
        assert_eq!(g[chord_notes[1]].staff_line, Some(2.0));
        // a rest without display step: b/4
        assert_eq!(keys(made[3]), vec!["b/4"]);
        assert!(g.vf[made[3]].is_rest());
        // G4 and E4 stems go up (auto stem), the C5 down
        assert_eq!(g.vf[made[0]].get_stem_direction(), Stem::DOWN);
        assert_eq!(g.vf[made[2]].get_stem_direction(), Stem::UP);
    }

    #[test]
    fn durations_split_and_tuplets() {
        assert_eq!(durations(&f(1.0, 4.0), false), vec!["q"]);
        assert_eq!(durations(&f(3.0, 8.0), false), vec!["q", "8"]);
        assert_eq!(durations(&f(5.0, 16.0), false), vec!["q", "16"]);
        assert_eq!(durations(&f(3.0, 2.0), false), vec!["w", "h"]);
        assert_eq!(durations(&f(2.0, 1.0), false), vec!["1/2"]);
        // shorter than a 128th: one 128th, then the remainder is negative
        assert_eq!(durations(&f(1.0, 256.0), false), vec!["128"]);
        // a triplet eighth (1/12) is shown as an eighth
        assert_eq!(durations(&f(1.0, 12.0), true), vec!["8"]);
        assert_eq!(durations(&f(1.0, 6.0), true), vec!["q"]);
        assert_eq!(durations(&f(1.0, 8.0), true), vec!["8"]);
        assert!(durations(&f(0.0, 1.0), false).is_empty());
    }

    #[test]
    fn pitch_keys_with_clef_offsets() {
        let treble = ClefInstruction::new(ClefEnum::G, 0.0, 2.0);
        let bass = ClefInstruction::new(ClefEnum::F, 0.0, 4.0);
        let treble8vb = ClefInstruction::new(ClefEnum::G, -1.0, 2.0);
        let c4 = Pitch::new(NoteEnum::C, 1, AccidentalEnum::Sharp);
        let p = pitch(&c4, false, &treble, None, None);
        assert_eq!(p.key, "cn/4");
        assert_eq!(p.accidental.as_deref(), Some("#"));
        assert_eq!(pitch(&c4, false, &treble8vb, None, None).key, "cn/5");
        // rests: offset 0, or 2 in F and C clefs
        let b = Pitch::new(NoteEnum::B, 4, AccidentalEnum::None);
        assert_eq!(pitch(&b, true, &treble, None, None).key, "bn/4");
        assert_eq!(pitch(&b, true, &bass, None, None).key, "bn/6");
        assert_eq!(pitch(&b, true, &bass, None, Some(5.0)).key, "bn/9");
        assert_eq!(pitch(&b, false, &treble, None, None).accidental, None);
        let x = Notehead::new(Some(f(1.0, 4.0)), "x", None);
        assert_eq!(pitch(&c4, false, &treble, Some(&x), None).key, "cn/4/X2");
        let half_diamond = Notehead::new(Some(f(1.0, 2.0)), "diamond", None);
        assert_eq!(note_head_code(&half_diamond), "/D1");
        assert_eq!(note_head_code(&Notehead::new(Some(f(1.0, 4.0)), "slash", None)), "");
        assert_eq!(rest_to_note_pitch(&b, ClefEnum::F).octave(), 6);
    }

    #[test]
    fn clefs_keys_fonts() {
        assert_eq!(clef(&ClefInstruction::new(ClefEnum::G, 0.0, 2.0), "small").type_, "treble");
        let c = clef(&ClefInstruction::new(ClefEnum::F, 1.0, 4.0), "huge");
        assert_eq!((c.type_.as_str(), c.size.as_str(), c.annotation), ("bass", "default", None));
        let c = clef(&ClefInstruction::new(ClefEnum::G, -1.0, 2.0), "default");
        assert_eq!(c.annotation.as_deref(), Some("8vb"));
        assert_eq!(clef(&ClefInstruction::new(ClefEnum::C, 0.0, 4.0), "default").type_, "tenor");
        assert_eq!(key_signature(Some(&KeyInstruction::new(-2, Some(KeyEnum::Major)))).as_deref(), Some("Bb"));
        assert_eq!(key_signature(Some(&KeyInstruction::new(3, Some(KeyEnum::Minor)))).as_deref(), Some("F#m"));
        assert_eq!(key_signature(Some(&KeyInstruction::new(1, Some(KeyEnum::None)))).as_deref(), Some("G"));
        assert_eq!(key_signature(Some(&KeyInstruction::new(1, Some(KeyEnum::Dorian)))).as_deref(), Some("C"));
        assert_eq!(key_signature(None), None);
        let rules = EngravingRules::default();
        assert_eq!(
            font(20.7, FontStyles::BoldItalic, Fonts::TimesNewRoman, &rules, None),
            "italic bold 20px 'Times New Roman'"
        );
        assert_eq!(
            font(10.0, FontStyles::Regular, Fonts::TimesNewRoman, &rules, Some("Arial")),
            "normal normal 10px 'Arial'"
        );
        assert_eq!(font_style(FontStyles::BoldItalic), "italic bold");
        assert_eq!(
            line(SystemLinesEnum::SingleThin, SystemLinePosition::MeasureBegin),
            Some(ConnectorType::SingleLeft)
        );
        assert_eq!(line(SystemLinesEnum::SingleThin, SystemLinePosition::MeasureEnd), Some(ConnectorType::SingleRight));
        assert_eq!(stroke_type_from_arpeggio_type(ArpeggioType::RollUp), StrokeType::RollDown);
    }
}
