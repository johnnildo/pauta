//! Port of `src/MusicalScore/Graphical/GraphicalOctaveShift.ts` (OSMD 1.9.7) together with the
//! non-VexFlow parts of `VexFlow/VexFlowOctaveShift.ts`.
//!
//! `VexFlowOctaveShift` keeps the VexFlow notes the bracket starts and ends at; here
//! `start_voice_entry`/`end_voice_entry` keep the graphical voice entries those notes belong to.

use crate::common::data_objects::PointF2D;
use crate::musical_score::graphical::graphical_music_sheet::GraphicalMusicSheet;
use crate::musical_score::graphical::graphical_object::GraphicalObjectRef;
use crate::musical_score::graphical::ix::*;
use crate::musical_score::graphical::music_symbol::MusicSymbol;
use crate::musical_score::ix::OctaveShiftIx;
use crate::musical_score::voice_data::expressions::OctaveEnum;

/// `VF.TextBracket.Positions`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TextBracketPosition {
    Top,
    Bottom,
}

#[derive(Clone, Debug)]
pub struct GraphicalOctaveShift {
    pub position_and_shape: BoundingBoxIx,
    pub get_octave_shift: OctaveShiftIx,
    pub octave_symbol: MusicSymbol,
    pub dashes_start: Option<PointF2D>,
    pub dashes_end: Option<PointF2D>,
    pub ends_on_different_staff_line: bool,
    /// Draw the bracket to the end of the measure instead of the end note.
    pub graphical_end_at_measure_end: bool,
    /// The measure where this part of the shift ends graphically.
    pub end_measure: Option<GraphicalMeasureIx>,
    pub is_first_part: bool,
    pub is_second_part: bool,
    // VexFlowOctaveShift
    /// Undefined (with an OSMD error log) for `OctaveEnum.NONE`.
    pub position: Option<TextBracketPosition>,
    pub supscript: Option<&'static str>,
    pub text: Option<&'static str>,
    /// The voice entry whose `vfStaveNote` is `startNote`.
    pub start_voice_entry: Option<GraphicalVoiceEntryIx>,
    /// The voice entry whose `vfStaveNote` is `endNote`.
    pub end_voice_entry: Option<GraphicalVoiceEntryIx>,
    pub vf: VexFlowOctaveShiftPart,
}

/// `VexFlowOctaveShift.startNote`/`endNote`: the `vfStaveNote`s of the start and end voice
/// entries.
#[derive(Clone, Debug, Default)]
pub struct VexFlowOctaveShiftPart {
    pub start_note: Option<pauta_engrave::vf::NoteId>,
    pub end_note: Option<pauta_engrave::vf::NoteId>,
}

impl GraphicalOctaveShift {
    /// `new VexFlowOctaveShift(octaveShift, parent)`.
    pub fn create(
        g: &mut GraphicalMusicSheet,
        octave_shift: OctaveShiftIx,
        parent: BoundingBoxIx,
    ) -> GraphicalOctaveShiftIx {
        let ix = GraphicalOctaveShiftIx::new(g.octave_shifts.len());
        let octave_value = g.sheet.octave_shift(octave_shift).octave_value;
        let octave_symbol = Self::set_symbol(octave_value);
        let bb = g.boxes.create(Some(GraphicalObjectRef::OctaveShift(ix)), Some(parent), false);
        let (position, supscript, text) = match octave_value {
            OctaveEnum::VA8 => (Some(TextBracketPosition::Top), Some("va"), Some("8")),
            OctaveEnum::MA15 => (Some(TextBracketPosition::Top), Some("ma"), Some("15")),
            OctaveEnum::VB8 => (Some(TextBracketPosition::Bottom), Some("vb"), Some("8")),
            OctaveEnum::MB15 => (Some(TextBracketPosition::Bottom), Some("mb"), Some("15")),
            OctaveEnum::None => (None, None, None), // OSMD logs an error
        };
        g.octave_shifts.push(GraphicalOctaveShift {
            position_and_shape: bb,
            get_octave_shift: octave_shift,
            octave_symbol,
            dashes_start: None,
            dashes_end: None,
            ends_on_different_staff_line: false,
            graphical_end_at_measure_end: false,
            end_measure: None,
            is_first_part: false,
            is_second_part: false,
            position,
            supscript,
            text,
            start_voice_entry: None,
            end_voice_entry: None,
            vf: VexFlowOctaveShiftPart::default(),
        });
        ix
    }

    fn set_symbol(octave_value: OctaveEnum) -> MusicSymbol {
        match octave_value {
            OctaveEnum::VA8 => MusicSymbol::VA8,
            OctaveEnum::VB8 => MusicSymbol::VB8,
            OctaveEnum::MA15 => MusicSymbol::MA15,
            OctaveEnum::MB15 => MusicSymbol::MB15,
            OctaveEnum::None => panic!("ArgumentOutOfRangeException: GraphicalOctaveShift.setSymbol"),
        }
    }

    /// `setStartNote`: the first voice entry of the staff entry that has a VexFlow note.
    pub fn set_start_note(
        g: &mut GraphicalMusicSheet,
        this: GraphicalOctaveShiftIx,
        staff_entry: GraphicalStaffEntryIx,
    ) -> bool {
        for &gve in &g[staff_entry].graphical_voice_entries {
            if has_vf_stave_note(g, gve) {
                g[this].start_voice_entry = Some(gve);
                g[this].vf.start_note = g[gve].vf.vf_stave_note;
                return true;
            }
        }
        false
    }

    /// `setEndNote`: as `setStartNote`, also sets the end measure and, for a whole-measure note
    /// with `OctaveShiftOnWholeMeasureNoteUntilEndOfMeasure`, draws to the measure end.
    pub fn set_end_note(
        g: &mut GraphicalMusicSheet,
        this: GraphicalOctaveShiftIx,
        staff_entry: GraphicalStaffEntryIx,
    ) -> bool {
        let gves = g[staff_entry].graphical_voice_entries.clone();
        for gve in gves {
            if has_vf_stave_note(g, gve) {
                g[this].end_voice_entry = Some(gve);
                g[this].vf.end_note = g[gve].vf.vf_stave_note;
                let end_measure = g[staff_entry].parent_measure;
                g[this].end_measure = Some(end_measure);
                let first_note = g[gve].notes[0];
                let source_note = g[first_note].source_note;
                if g.sheet.rules.octave_shift_on_whole_measure_note_until_end_of_measure
                    && g.sheet.note(source_note).is_whole_measure_note(&g.sheet)
                {
                    g[this].graphical_end_at_measure_end = true;
                }
                return true;
            }
        }
        false
    }

    /// `getTextBracket`: the `VF.TextBracket` from the start note to the end note, or to the end
    /// of the end measure (OSMD's mock stop note). `None` without a start note, where VexFlow
    /// would throw when drawing.
    pub fn get_text_bracket(
        g: &GraphicalMusicSheet,
        this: GraphicalOctaveShiftIx,
    ) -> Option<pauta_engrave::textbracket::TextBracket> {
        use pauta_engrave::textbracket::{TextBracket, TextBracketPosition as VfPosition, TextBracketStop};
        let shift = &g[this];
        let start = shift.vf.start_note?;
        let stop = if shift.graphical_end_at_measure_end {
            let end_measure = shift.end_measure.expect("VexFlowOctaveShift: end at measure end without end measure");
            let bb = &g.boxes[g[end_measure].position_and_shape];
            TextBracketStop::Fixed { absolute_x: (bb.absolute_position().x + bb.size().width) * 10.0, glyph_width: 0.0 }
        } else {
            TextBracketStop::Note(shift.vf.end_note?)
        };
        // `position` undefined (OctaveEnum.NONE) is VexFlow's default, TOP
        let position = match shift.position {
            Some(TextBracketPosition::Bottom) => VfPosition::Bottom,
            _ => VfPosition::Top,
        };
        let mut vf_bracket =
            TextBracket::new(start, stop, shift.text.unwrap_or(""), shift.supscript.unwrap_or(""), position);
        if shift.ends_on_different_staff_line {
            vf_bracket.render_options.show_bracket = false;
        }
        Some(vf_bracket)
    }
}

/// `vve?.vfStaveNote`: whether the voice entry has a VexFlow note.
pub(crate) fn has_vf_stave_note(g: &GraphicalMusicSheet, gve: GraphicalVoiceEntryIx) -> bool {
    g[gve].vf.vf_stave_note.is_some()
}
