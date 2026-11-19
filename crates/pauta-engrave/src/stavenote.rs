//! Port of `src/stavenote.js` (VexFlow 1.2.93 + OSMD VexFlowPatch). Payload of
//! `NoteKind::Stave`; a GraceNote is a StaveNote with `grace` set (`gracenote.rs`).
//!
//! The StaveNote methods take the whole [`Note`] (`fn x(note: &Note, ...)`), or the arena and
//! the id when they reach other notes, contexts or modifiers. `getDots()` (which shadows
//! Note.getDots with the ModifierContext's dot list) is `get_dot_modifiers`.

use crate::boundingbox::{BoundingBox, js_max, js_min};
use crate::dot::Dot;
use crate::element::{Element, ElementStyle};
use crate::modifier::{Modifier, Position};
use crate::modifiercontext::ModifierContext;
use crate::note::{Note, NoteKind, NoteStruct, Point};
use crate::notehead::{NoteHead, NoteHeadOptions};
use crate::render_context::{GroupAttributes, RenderContext};
use crate::stave::Stave;
use crate::stem::{Stem, StemOptions};
use crate::tables::{self, KeyProps};
use crate::vex::{self, RuntimeError};
use crate::vf::{ModifierContextId, ModifierId, NoteId, StaveId, Vf, VoiceId};

/// The StaveNote part of a [`Note`].
#[derive(Clone, Debug, PartialEq)]
pub struct StaveNote {
    pub keys: Vec<String>,
    pub clef: Option<String>,
    pub octave_shift: Option<f64>,
    pub displaced: bool,
    /// `dot_shiftY`.
    pub dot_shift_y: f64,
    /// VexflowPatch: dots added with `addDot`, as opposed to the dots of the duration.
    pub add_dots_count: f64,
    pub key_props: Vec<KeyProps>,
    pub use_default_head_x: bool,
    /// VexFlowPatch: optional padding to the right (e.g. for large lyrics).
    pub padding_right: f64,
    pub note_heads: Vec<Note>,
    /// Set by `autoStem`; NaN (undefined) otherwise.
    pub min_line: f64,
    pub max_line: f64,
    pub has_ledger_lined_rest: bool,
    pub shift_rest_vertical_disabled: bool,
    /// Set by OSMD (`EngravingRules.StaggerSameWholeNotes`), read by `format`.
    pub stagger_same_whole_notes: bool,
    pub ledger_line_style: Option<ElementStyle>,
    pub flag_style: Option<ElementStyle>,
    /// The GraceNote data (`None` for a plain StaveNote).
    pub grace: Option<crate::gracenote::GraceNote>,
}

/// What `getNoteHeadBounds` returns. `None` is `null`, or `false` for the displaced lines.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NoteHeadBounds {
    pub y_top: Option<f64>,
    pub y_bottom: Option<f64>,
    pub displaced_x: Option<f64>,
    pub non_displaced_x: Option<f64>,
    pub highest_line: f64,
    pub lowest_line: f64,
    pub highest_displaced_line: Option<f64>,
    pub lowest_displaced_line: Option<f64>,
    pub highest_non_displaced_line: f64,
    pub lowest_non_displaced_line: f64,
}

/// One entry of `notesList` in `format`.
#[derive(Clone, Copy, Debug)]
struct NoteInfo {
    line: f64,
    max_line: f64,
    min_line: f64,
    isrest: bool,
    stem_direction: f64,
    stem_min: f64,
    voice_shift: f64,
    note: NoteId,
}

fn sn(note: &Note) -> &StaveNote {
    note.stave_note().expect("not a StaveNote")
}

fn sn_mut(note: &mut Note) -> &mut StaveNote {
    note.stave_note_mut().expect("not a StaveNote")
}

/// `null` as a number (JS arithmetic and comparisons treat it as 0).
fn null0(v: Option<f64>) -> f64 {
    v.unwrap_or(0.0)
}

fn get_stem_adjustment(note: &Note) -> f64 {
    Stem::WIDTH / (2.0 * -note.get_stem_direction())
}

fn is_inner_note_index(note: &Note, index: usize) -> bool {
    let len = sn(note).key_props.len();
    index == if note.get_stem_direction() == Stem::UP { len.wrapping_sub(1) } else { 0 }
}

/// `shiftRestVertical(rest, note, dir)`.
fn shift_rest_vertical(vf: &mut Vf, rest: &mut NoteInfo, note: &NoteInfo, dir: f64) {
    if sn(&vf[rest.note]).shift_rest_vertical_disabled {
        return;
    }
    let delta = (if note.isrest { 0.0 } else { 1.0 }) * dir;
    rest.line += delta;
    rest.max_line += delta;
    rest.min_line += delta;
    let line = StaveNote::get_key_line(&vf[rest.note], 0);
    StaveNote::set_key_line(vf, rest.note, 0, line + delta);
}

/// `centerRest(rest, noteU, noteL)`.
fn center_rest(vf: &mut Vf, rest: &mut NoteInfo, note_u: &NoteInfo, note_l: &NoteInfo) {
    let delta = rest.line - vex::mid_line(note_u.min_line, note_l.max_line);
    let line = StaveNote::get_key_line(&vf[rest.note], 0);
    StaveNote::set_key_line(vf, rest.note, 0, line - delta);
    rest.line -= delta;
    rest.max_line -= delta;
    rest.min_line -= delta;
}

impl StaveNote {
    pub const CATEGORY: &'static str = "stavenotes";
    pub const STEM_UP: f64 = Stem::UP;
    pub const STEM_DOWN: f64 = Stem::DOWN;
    pub const DEFAULT_LEDGER_LINE_OFFSET: f64 = 3.0;

    /// `StaveNote.format(notes, state)`: positions the notes of several voices sharing a
    /// ModifierContext (state is `vf[mc].state`, unused here).
    pub fn format(vf: &mut Vf, notes: &[NoteId], _mc: ModifierContextId) -> bool {
        if notes.len() < 2 {
            return false;
        }

        // VexFlowPatch: formatByY is not used (it staggers notes wrongly).
        let stagger_same_whole_notes = sn(&vf[notes[0]]).stagger_same_whole_notes;

        let mut notes_list: Vec<NoteInfo> = Vec::new();
        for &id in notes {
            let note = &vf[id];
            let props = &sn(note).key_props;
            let line = props[0].line;
            let stem_direction = note.get_stem_direction();
            let stem_max = note.get_stem_length() / 10.0;
            let stem_min = note.get_stem_minumum_length() / 10.0;

            let (max_l, min_l);
            if note.is_rest() {
                let glyph = note.glyph.as_ref().expect("rest glyph");
                max_l = line + glyph.line_above;
                min_l = line - glyph.line_below;
            } else {
                let last = props[props.len() - 1].line;
                max_l = if stem_direction == 1.0 { last + stem_max } else { last };
                min_l = if stem_direction == 1.0 { props[0].line } else { props[0].line - stem_max };
            }

            notes_list.push(NoteInfo {
                line: props[0].line,
                max_line: max_l,
                min_line: min_l,
                isrest: note.is_rest(),
                stem_direction,
                stem_min,
                voice_shift: StaveNote::get_voice_shift_width(note),
                note: id,
            });
        }

        let voices = notes_list.len();

        let mut u = 0;
        let m = if voices > 2 { Some(1) } else { None };
        let mut l = if voices > 2 { 2 } else { 1 };

        // `!noteL.isRest` reads a property the list entries do not have (they have `isrest`), so
        // it is always true.
        if voices == 2 && notes_list[u].stem_direction == -1.0 && notes_list[l].stem_direction == 1.0 && !notes_list[u].isrest {
            u = 1;
            l = 0;
        }

        let voice_x_shift = js_max(notes_list[u].voice_shift, notes_list[l].voice_shift);
        let x_shift;

        if voices == 2 {
            let (mut note_u, mut note_l) = (notes_list[u], notes_list[l]);
            let line_spacing = if note_u.stem_direction == note_l.stem_direction { 0.0 } else { 0.5 };
            if note_u.stem_direction == note_l.stem_direction && note_u.min_line <= note_l.max_line && !note_u.isrest {
                let mut stem_delta = (note_u.line - (note_l.max_line + 0.5)).abs();
                stem_delta = js_max(stem_delta, note_u.stem_min);
                note_u.min_line = note_u.line - stem_delta;
                vf[note_u.note].set_stem_length(stem_delta * 10.0);
            }
            if note_u.min_line <= note_l.max_line + line_spacing {
                if note_u.isrest {
                    shift_rest_vertical(vf, &mut note_u, &note_l, 1.0);
                    if sn(&vf[note_u.note]).has_ledger_lined_rest {
                        sn_mut(&mut vf[note_u.note]).shift_rest_vertical_disabled = true;
                    }
                } else if note_l.isrest {
                    shift_rest_vertical(vf, &mut note_l, &note_u, -1.0);
                    if sn(&vf[note_l.note]).has_ledger_lined_rest {
                        sn_mut(&mut vf[note_l.note]).shift_rest_vertical_disabled = true;
                    }
                } else {
                    x_shift = voice_x_shift;
                    // VexFlowPatch: instead of shifting notes, drop a flag or flip a stem; offset
                    // only notes on the same line that would otherwise merge.
                    let line_diff = (note_u.line - note_l.line).abs();
                    let (u_dur, l_dur) = (vf[note_u.note].duration.clone(), vf[note_l.note].duration.clone());
                    let mut half_note_count = 0;
                    let mut whole_note_count = 0;
                    for d in [&u_dur, &l_dur] {
                        if d == "h" {
                            half_note_count += 1;
                        } else if d == "w" {
                            whole_note_count += 1;
                        }
                    }
                    let mut stagger_conditions =
                        half_note_count == 1 || whole_note_count == 1 || vf[note_u.note].dots != vf[note_l.note].dots;
                    if stagger_same_whole_notes {
                        stagger_conditions = stagger_conditions || whole_note_count == 2;
                    }
                    if line_diff == 0.0 && stagger_conditions {
                        vf[note_l.note].set_x_shift(x_shift);
                        let u_dots = vf[note_u.note].dots;
                        if u_dots > 0.0 {
                            let mut found_dots = 0.0;
                            let mods = vf[note_u.note].modifiers.clone();
                            for m in mods {
                                if Modifier::is_dot(&vf[m]) {
                                    found_dots += 1.0;
                                    vf[m].set_y_shift(-10.0 * (note_l.max_line - note_u.line + 1.0));
                                    if found_dots == u_dots {
                                        break;
                                    }
                                }
                            }
                        }
                    } else if line_diff < 1.0 && line_diff > 0.0 {
                        vf[note_l.note].set_x_shift(x_shift);
                    } else if vf[note_u.note].voice != vf[note_l.note].voice && note_u.stem_direction == note_l.stem_direction {
                        if note_u.line > note_l.line {
                            if note_u.stem_direction == 1.0 {
                                vf[note_l.note].render_flag = false;
                            } else {
                                vf[note_u.note].render_flag = false;
                            }
                        } else if note_l.line > note_u.line {
                            if note_l.stem_direction == 1.0 {
                                vf[note_u.note].render_flag = false;
                            } else {
                                vf[note_l.note].render_flag = false;
                            }
                        } else if note_l.stem_direction == 1.0 {
                            note_l.stem_direction = -1.0;
                            Note::set_stem_direction(vf, note_l.note, Some(-1.0)).expect("a valid direction");
                        }
                    }
                }
            }
            return true;
        }

        let mi = m.expect("three voices");
        let (mut note_u, mut note_m, mut note_l) = (notes_list[u], notes_list[mi], notes_list[l]);

        if note_m.min_line < note_l.max_line + 0.5 && !note_m.isrest {
            let mut stem_delta = (note_m.line - (note_l.max_line + 0.5)).abs();
            stem_delta = js_max(stem_delta, note_m.stem_min);
            note_m.min_line = note_m.line - stem_delta;
            vf[note_m.note].set_stem_length(stem_delta * 10.0);
        }

        // Special case 1: middle voice rest between two notes.
        if note_m.isrest && !note_u.isrest && !note_l.isrest && (note_u.min_line <= note_m.max_line || note_m.min_line <= note_l.max_line) {
            let rest_height = note_m.max_line - note_m.min_line;
            let space = note_u.min_line - note_l.max_line;
            if rest_height < space {
                center_rest(vf, &mut note_m, &note_u, &note_l);
            } else {
                x_shift = voice_x_shift + 3.0;
                vf[note_m.note].set_x_shift(x_shift);
            }
            return true;
        }

        // Special case 2: all voices are rests.
        if note_u.isrest && note_m.isrest && note_l.isrest {
            shift_rest_vertical(vf, &mut note_u, &note_m, 1.0);
            shift_rest_vertical(vf, &mut note_l, &note_m, -1.0);
            return true;
        }

        if note_m.isrest && note_u.isrest && note_m.min_line <= note_l.max_line {
            shift_rest_vertical(vf, &mut note_m, &note_l, 1.0);
        }
        if note_m.isrest && note_l.isrest && note_u.min_line <= note_m.max_line {
            shift_rest_vertical(vf, &mut note_m, &note_u, -1.0);
        }
        if note_u.isrest && note_u.min_line <= note_m.max_line {
            shift_rest_vertical(vf, &mut note_u, &note_m, 1.0);
        }
        if note_l.isrest && note_m.min_line <= note_l.max_line {
            shift_rest_vertical(vf, &mut note_l, &note_m, -1.0);
        }

        if (!note_u.isrest && !note_m.isrest && note_u.min_line <= note_m.max_line + 0.5)
            || (!note_m.isrest && !note_l.isrest && note_m.min_line <= note_l.max_line)
        {
            x_shift = voice_x_shift + 3.0;
            vf[note_m.note].set_x_shift(x_shift);
        }

        true
    }

    /// `StaveNote.formatByY(notes, state)` (not called by `format` in the patched VexFlow).
    pub fn format_by_y(vf: &mut Vf, notes: &[NoteId], mc: ModifierContextId) -> vex::Result<()> {
        let has_stave = notes.iter().all(|&n| vf[n].stave.is_some());
        if !has_stave {
            return Err(RuntimeError::new(
                "Stave Missing",
                "All notes must have a stave - Vex.Flow.ModifierContext.formatMultiVoice!",
            ));
        }

        let mut x_shift = 0.0;
        for i in 0..notes.len().saturating_sub(1) {
            let mut top_note = notes[i];
            let mut bottom_note = notes[i + 1];

            // VexFlowPatch: the actual top note by line, not by stem direction.
            if sn(&vf[top_note]).max_line < sn(&vf[bottom_note]).max_line {
                top_note = notes[i + 1];
                bottom_note = notes[i];
            }

            let top_keys = &sn(&vf[top_note]).key_props;
            let bottom_keys = &sn(&vf[bottom_note]).key_props;
            const HALF_NOTEHEAD_HEIGHT: f64 = 0.5;

            let top_note_bottom_y =
                vf[vf[top_note].stave.expect("checked")].get_y_for_line(5.0 - top_keys[0].line + HALF_NOTEHEAD_HEIGHT);
            let bottom_note_top_y = vf[vf[bottom_note].stave.expect("checked")]
                .get_y_for_line(5.0 - bottom_keys[bottom_keys.len() - 1].line - HALF_NOTEHEAD_HEIGHT);

            let are_notes_colliding = bottom_note_top_y - top_note_bottom_y < 0.0;
            // VexFlowPatch: only shift notes of the same voice.
            if are_notes_colliding && vf[top_note].voice == vf[bottom_note].voice {
                x_shift = StaveNote::get_voice_shift_width(&vf[top_note]) + 2.0;
                vf[bottom_note].set_x_shift(x_shift);
            }
        }

        vf[mc].state.right_shift += x_shift;
        Ok(())
    }

    /// `StaveNote.postFormat(notes)`.
    pub fn post_format(vf: &mut Vf, notes: &[NoteId]) -> bool {
        for &n in notes {
            Note::post_format(vf, n);
        }
        true
    }

    /// `new StaveNote(noteStruct)`.
    #[allow(clippy::new_ret_no_self)]
    pub fn new(note_struct: NoteStruct) -> vex::Result<Note> {
        StaveNote::new_typed(note_struct, "StaveNote", None)
    }

    /// The StaveNote constructor with the subclass's type attribute and grace data (GraceNote).
    pub(crate) fn new_typed(note_struct: NoteStruct, type_: &str, grace: Option<crate::gracenote::GraceNote>) -> vex::Result<Note> {
        let payload = StaveNote {
            keys: Vec::new(),
            clef: note_struct.clef.clone(),
            octave_shift: note_struct.octave_shift,
            displaced: false,
            dot_shift_y: 0.0,
            add_dots_count: 0.0,
            key_props: Vec::new(),
            use_default_head_x: false,
            padding_right: 0.0,
            note_heads: Vec::new(),
            min_line: f64::NAN,
            max_line: f64::NAN,
            has_ledger_lined_rest: false,
            shift_rest_vertical_disabled: false,
            stagger_same_whole_notes: false,
            ledger_line_style: None,
            flag_style: None,
            grace,
        };
        let mut note = Note::new_base(&note_struct, type_, NoteKind::Stave(Box::new(payload)))?;
        sn_mut(&mut note).keys = note_struct.keys.clone().expect("stavenote.js: keys is undefined");
        note.beam = None;

        note.glyph = tables::get_glyph_props(&note.duration, Some(&note.note_type))?;
        if note.glyph.is_none() {
            return Err(RuntimeError::new(
                "BadArguments",
                format!("Invalid note initialization data (No glyph found): {:?}", note_struct.duration),
            ));
        }

        note.modifiers = Vec::new();
        note.render_options.glyph_font_scale =
            Some(note_struct.glyph_font_scale.filter(|&s| vex::truthy(s)).unwrap_or(tables::DEFAULT_NOTATION_FONT_SCALE));
        note.render_options.stroke_px =
            note_struct.stroke_px.filter(|&s| vex::truthy(s)).unwrap_or(StaveNote::DEFAULT_LEDGER_LINE_OFFSET);

        StaveNote::calculate_key_props(&mut note)?;
        note.build_stem();

        if note_struct.auto_stem {
            StaveNote::auto_stem(&mut note)?;
        } else {
            note.set_stem_direction_with(note_struct.stem_direction, None)?;
        }
        note.reset_with(None);
        note.build_flag();
        Ok(note)
    }

    /// `reset()`: rebuilds the heads, keeping their styles and (VexFlowPatch) their types.
    pub fn reset(note: &mut Note, stave: Option<&Stave>) {
        let s = sn(note);
        let note_head_styles: Vec<Option<ElementStyle>> = s.note_heads.iter().map(|h| h.element.style.clone()).collect();
        let note_types: Vec<Option<String>> = s.note_heads.iter().map(|h| NoteHead::head(h).note_type.clone()).collect();
        StaveNote::build_note_heads(note);
        let s = sn_mut(note);
        for (index, head) in s.note_heads.iter_mut().enumerate() {
            head.element.style = note_head_styles.get(index).cloned().flatten();
            if let Some(t) = note_types.get(index).cloned().flatten().filter(|t| !t.is_empty()) {
                NoteHead::head_mut(head).note_type = Some(t);
            }
        }

        if let (Some(stave), Some(stave_id)) = (stave, note.stave) {
            for head in &mut sn_mut(note).note_heads {
                NoteHead::set_stave(head, stave_id, stave);
            }
        }
        StaveNote::calc_extra_px(note);
    }

    /// `buildStem()`.
    pub fn build_stem(note: &mut Note) {
        let mut stem = Stem::new(StemOptions { hide: note.is_rest(), ..StemOptions::default() });
        stem.id = Some(vex::prefix(&format!("{}-stem", note.element.attrs.id)));
        note.set_stem(stem);
    }

    /// `buildNoteHeads()`: one head per key, built from the stem end inwards (so the Element ids
    /// run that way).
    pub fn build_note_heads(note: &mut Note) {
        let stem_direction = note.get_stem_direction();
        let n = sn(note).keys.len();
        let mut heads: Vec<Option<Note>> = vec![None; n];

        let order: Vec<usize> = if stem_direction == Stem::UP {
            (0..n).collect()
        } else if stem_direction == Stem::DOWN {
            (0..n).rev().collect()
        } else {
            Vec::new()
        };

        let mut last_line: Option<f64> = None;
        let mut displaced = false;
        let note_id = note.element.attrs.id.clone();
        for i in order {
            let note_props = sn(note).key_props[i].clone();
            let line = note_props.line;

            match last_line {
                None => {}
                Some(last) => {
                    let line_diff = (last - line).abs();
                    if line_diff == 0.0 || line_diff == 0.5 {
                        displaced = !displaced;
                    } else {
                        displaced = false;
                        sn_mut(note).use_default_head_x = true;
                    }
                }
            }
            last_line = Some(line);

            let mut notehead = NoteHead::new(NoteHeadOptions {
                duration: note.duration.clone(),
                note_type: Some(note.note_type.clone()),
                displaced,
                stem_direction: Some(stem_direction),
                custom_glyph_code: note_props.code.clone(),
                glyph_font_scale: note.render_options.glyph_font_scale,
                x_shift: note_props.shift_right,
                stem_up_x_offset: note_props.stem_up_x_offset,
                stem_down_x_offset: note_props.stem_down_x_offset,
                stem_up_y_shift: note_props.stem_up_y_shift,
                stem_down_y_shift: note_props.stem_down_y_shift,
                line: Some(note_props.line),
                ..NoteHeadOptions::default()
            })
            .expect("stavenote.js buildNoteHeads: bad note head");
            if NoteHead::head(&notehead).is_ledger_lined_rest {
                sn_mut(note).has_ledger_lined_rest = true;
            }
            let id = vex::prefix(&format!("{note_id}-stem{i}"));
            NoteHead::head_mut(&mut notehead).id = Some(id.clone());
            if let Some(stem) = note.stem.as_mut() {
                stem.id = Some(id);
            }

            heads[i] = Some(notehead);
        }
        sn_mut(note).note_heads = heads.into_iter().flatten().collect();
    }

    /// `autoStem()`.
    pub fn auto_stem(note: &mut Note) -> vex::Result<()> {
        let s = sn_mut(note);
        s.min_line = s.key_props[0].line;
        s.max_line = s.key_props[s.key_props.len() - 1].line;

        const MIDDLE_LINE: f64 = 3.0;
        let decider = (s.min_line + s.max_line) / 2.0;
        let stem_direction = if decider < MIDDLE_LINE { Stem::UP } else { Stem::DOWN };
        note.set_stem_direction_with(Some(stem_direction), None)
    }

    /// `calculateKeyProps()`.
    pub fn calculate_key_props(note: &mut Note) -> vex::Result<()> {
        let mut last_line: Option<f64> = None;
        let keys = sn(note).keys.clone();
        let duration = note.duration.clone();
        for (i, key) in keys.iter().enumerate() {
            let glyph = note.glyph.as_mut().expect("checked in the constructor");
            if glyph.rest {
                glyph.position = Some(key.clone());
            }

            let s = sn(note);
            let octave_shift = s.octave_shift.filter(|&o| vex::truthy(o)).unwrap_or(0.0);
            let mut props = tables::key_properties(key, s.clef.as_deref(), Some(octave_shift))
                .map_err(|_| RuntimeError::new("BadArguments", format!("Invalid key for note properties: {key}")))?;

            if props.key == "R" {
                props.line = if duration == "1" || duration == "w" { 4.0 } else { 3.0 };
            }

            let line = props.line;
            let s = sn_mut(note);
            if let Some(last) = last_line
                && (last - line).abs() < 1.0
            {
                s.displaced = true;
                props.displaced = true;
                if !s.key_props.is_empty() {
                    s.key_props[i - 1].displaced = true;
                }
            }

            last_line = Some(line);
            s.key_props.push(props);
        }

        sn_mut(note).key_props.sort_by(|a, b| (a.line - b.line).partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal));
        Ok(())
    }

    /// `getBoundingBox()`.
    pub fn get_bounding_box(note: &Note, vf: &Vf) -> BoundingBox {
        assert!(note.pre_formatted, "UnformattedNote: Can't call getBoundingBox on an unformatted note.");
        let metrics = note.get_metrics(vf);
        let w = metrics.width;
        // VexFlowPatch: paddingRight does not shift the box.
        let x = note.get_absolute_x(vf) - metrics.mod_left_px - metrics.extra_left_px - sn(note).padding_right;

        let mut min_y;
        let mut max_y;
        let stave = &vf[note.stave.expect("stavenote.js getBoundingBox: no stave")];
        let half_line_spacing = stave.get_spacing_between_lines() / 2.0;
        let line_spacing = half_line_spacing * 2.0;
        let glyph = note.glyph.as_ref().expect("glyph");
        if note.is_rest() {
            let y = note.ys[0];
            let frac = tables::duration_to_fraction(&note.duration).expect("duration");
            if frac.equals(crate::fraction::Fraction::new(1.0, 1.0)) || frac.equals(crate::fraction::Fraction::new(2.0, 1.0)) {
                min_y = y - half_line_spacing;
                max_y = y + half_line_spacing;
            } else {
                min_y = y - (glyph.line_above * line_spacing);
                max_y = y + (glyph.line_below * line_spacing);
            }
        } else if glyph.stem {
            let mut ys = note.get_stem_extents();
            ys.base_y += half_line_spacing * note.stem_direction;
            min_y = js_min(ys.top_y, ys.base_y);
            max_y = js_max(ys.top_y, ys.base_y);
        } else {
            min_y = 0.0;
            max_y = 0.0;
            for (i, &yy) in note.ys.iter().enumerate() {
                if i == 0 {
                    min_y = yy;
                    max_y = yy;
                } else {
                    min_y = js_min(yy, min_y);
                    max_y = js_max(yy, max_y);
                }
            }
            min_y -= half_line_spacing;
            max_y += half_line_spacing;
        }

        BoundingBox::new(x, min_y, w, max_y - min_y)
    }

    /// `getLineNumber(isTopNote)`.
    pub fn get_line_number(note: &Note, is_top_note: bool) -> f64 {
        let key_props = &sn(note).key_props;
        assert!(!key_props.is_empty(), "NoKeyProps: Can't get bottom note line, because note is not initialized properly.");
        let mut result_line = key_props[0].line;
        for kp in key_props {
            let this_line = kp.line;
            if is_top_note {
                if this_line > result_line {
                    result_line = this_line;
                }
            } else if this_line < result_line {
                result_line = this_line;
            }
        }
        result_line
    }

    /// `isChord()`.
    pub fn is_chord(note: &Note) -> bool {
        !note.is_rest() && sn(note).keys.len() > 1
    }

    /// `getStemX()`.
    pub fn get_stem_x(note: &Note, vf: &Vf) -> f64 {
        if note.note_type == "r" {
            note.get_center_glyph_x(vf)
        } else {
            note.get_stem_x_stemmable(vf) + get_stem_adjustment(note)
        }
    }

    /// `setStave(stave)`: also places the heads and the stem's y bounds.
    pub fn set_stave(note: &mut Note, stave_id: StaveId, stave: &Stave) {
        note.set_stave_base(stave_id, stave);
        let mut ys = Vec::new();
        for head in &mut sn_mut(note).note_heads {
            NoteHead::set_stave(head, stave_id, stave);
            ys.push(NoteHead::head(head).get_y());
        }
        note.set_ys(ys);

        let b = StaveNote::get_note_head_bounds_with(note, stave);
        if let Some(stem) = note.stem.as_mut() {
            stem.set_y_bounds(null0(b.y_top), null0(b.y_bottom));
        }
    }

    pub fn get_keys(note: &Note) -> &[String] {
        &sn(note).keys
    }

    pub fn get_key_props(note: &Note) -> &[KeyProps] {
        &sn(note).key_props
    }

    pub fn is_displaced(note: &Note) -> bool {
        sn(note).displaced
    }

    pub fn set_note_displaced(note: &mut Note, displaced: bool) {
        sn_mut(note).displaced = displaced;
    }

    /// `getTieRightX()`.
    pub fn get_tie_right_x(note: &Note, vf: &Vf) -> f64 {
        let mut tie_start_x = note.get_absolute_x(vf);
        tie_start_x += note.get_glyph_width() + note.x_shift + note.extra_right_px;
        if let Some(mc) = note.modifier_context {
            tie_start_x += vf[mc].get_extra_right_px();
        }
        tie_start_x
    }

    /// `getTieLeftX()`.
    pub fn get_tie_left_x(note: &Note, vf: &Vf) -> f64 {
        let mut tie_end_x = note.get_absolute_x(vf);
        tie_end_x += note.x_shift - note.extra_left_px;
        tie_end_x
    }

    /// `getModifierStartXY(position, index, options)`.
    pub fn get_modifier_start_xy(note: &Note, vf: &Vf, position: Position, index: usize, force_flag_right: bool) -> vex::Result<Point> {
        if !note.pre_formatted {
            return Err(RuntimeError::new("UnformattedNote", "Can't call GetModifierStartXY on an unformatted note"));
        }
        if note.ys.is_empty() {
            return Err(RuntimeError::new("NoYValues", "No Y-Values calculated for this note."));
        }

        let x = match position {
            Position::Left => -2.0,
            Position::Right => {
                let mut x = note.get_glyph_width() + note.x_shift + 2.0;
                if note.stem_direction == Stem::UP
                    && note.has_flag()
                    && (force_flag_right || is_inner_note_index(note, index))
                {
                    x += note.flag.as_ref().expect("stavenote.js: flagged note without flag").get_metrics().width;
                }
                x
            }
            Position::Below | Position::Above => note.get_glyph_width() / 2.0,
        };

        Ok(Point { x: note.get_absolute_x(vf) + x, y: note.ys.get(index).copied().unwrap_or(f64::NAN) })
    }

    /// `setStyle(style)`: the note, every head and the stem.
    pub fn set_style(note: &mut Note, style: Option<ElementStyle>) {
        note.element.style = style.clone();
        for head in &mut sn_mut(note).note_heads {
            head.element.style = style.clone();
        }
        if let Some(stem) = note.stem.as_mut() {
            stem.set_style(style);
        }
    }

    pub fn set_stem_style(note: &mut Note, style: Option<ElementStyle>) {
        if let Some(stem) = note.stem.as_mut() {
            stem.set_style(style);
        }
    }

    pub fn get_stem_style(note: &Note) -> Option<&ElementStyle> {
        note.stem.as_ref().expect("no stem").get_style()
    }

    pub fn set_ledger_line_style(note: &mut Note, style: Option<ElementStyle>) {
        sn_mut(note).ledger_line_style = style;
    }

    pub fn get_ledger_line_style(note: &Note) -> Option<&ElementStyle> {
        sn(note).ledger_line_style.as_ref()
    }

    pub fn set_flag_style(note: &mut Note, style: Option<ElementStyle>) {
        sn_mut(note).flag_style = style;
    }

    pub fn get_flag_style(note: &Note) -> Option<&ElementStyle> {
        sn(note).flag_style.as_ref()
    }

    /// `setKeyStyle(index, style)`: one head's style.
    pub fn set_key_style(note: &mut Note, index: usize, style: Option<ElementStyle>) {
        sn_mut(note).note_heads[index].element.style = style;
    }

    /// `setKeyLine(index, line)`: moves a key and rebuilds the heads.
    pub fn set_key_line(vf: &mut Vf, id: NoteId, index: usize, line: f64) {
        sn_mut(&mut vf[id]).key_props[index].line = line;
        Note::reset(vf, id);
    }

    pub fn get_key_line(note: &Note, index: usize) -> f64 {
        sn(note).key_props[index].line
    }

    /// `addToModifierContext(mContext)`: the note's modifiers, then the note itself.
    pub fn add_to_modifier_context(vf: &mut Vf, id: NoteId, mc: ModifierContextId) {
        vf[id].set_modifier_context(mc);
        let mods = vf[id].modifiers.clone();
        for m in mods {
            ModifierContext::add_modifier(vf, mc, m);
        }
        ModifierContext::add_note(vf, mc, id);
        vf[id].pre_formatted = false;
    }

    /// `addAccidental(index, accidental)` (and `addArticulation`, `addAnnotation`): `addModifier`.
    pub fn add_accidental(vf: &mut Vf, id: NoteId, index: usize, accidental: ModifierId) {
        Note::add_modifier(vf, id, accidental, index);
    }

    /// `addDot(index)`: a new Dot with the glyph's `dot_shiftY`.
    pub fn add_dot(vf: &mut Vf, id: NoteId, index: usize) -> ModifierId {
        let mut dot = Dot::new();
        let shift = vf[id].glyph.as_ref().expect("glyph").dot_shift_y;
        Dot::set_dot_shift_y(&mut dot, shift);
        sn_mut(&mut vf[id]).add_dots_count += 1.0;
        let d = vf.add_modifier(dot);
        Note::add_modifier(vf, id, d, index);
        d
    }

    /// `addDotToAll()`.
    pub fn add_dot_to_all(vf: &mut Vf, id: NoteId) -> Vec<ModifierId> {
        let n = sn(&vf[id]).keys.len();
        (0..n).map(|i| StaveNote::add_dot(vf, id, i)).collect()
    }

    /// `getAccidentals()`: the ModifierContext's accidentals.
    pub fn get_accidentals(note: &Note, vf: &Vf) -> Vec<ModifierId> {
        vf[note.modifier_context.expect("stavenote.js getAccidentals: no modifier context")].get_modifiers("accidentals").to_vec()
    }

    /// StaveNote.prototype.getDots: the ModifierContext's dots.
    pub fn get_dot_modifiers(note: &Note, vf: &Vf) -> Vec<ModifierId> {
        vf[note.modifier_context.expect("stavenote.js getDots: no modifier context")].get_modifiers("dots").to_vec()
    }

    /// `getVoiceShiftWidth()`.
    pub fn get_voice_shift_width(note: &Note) -> f64 {
        note.get_glyph_width() * if sn(note).displaced { 2.0 } else { 1.0 }
    }

    /// `calcExtraPx()`.
    pub fn calc_extra_px(note: &mut Note) {
        let displaced = sn(note).displaced;
        let left = if displaced && note.stem_direction == Stem::DOWN { note.get_glyph_width() } else { 0.0 };
        note.set_extra_left_px(left);
        let right = if !note.has_flag() && displaced && note.stem_direction == Stem::UP { note.get_glyph_width() } else { 0.0 };
        note.set_extra_right_px(right);
    }

    /// `preFormat()`.
    pub fn pre_format(vf: &mut Vf, id: NoteId) {
        if vf[id].pre_formatted {
            return;
        }
        if let Some(mc) = vf[id].modifier_context {
            ModifierContext::pre_format(vf, mc);
        }

        let note = &mut vf[id];
        // VexFlowPatch: paddingRight.
        let mut width = note.get_glyph_width() + note.extra_left_px + note.extra_right_px + sn(note).padding_right;

        let glyph_flag = note.glyph.as_ref().is_some_and(|g| g.flag);
        if note.render_flag && glyph_flag && note.beam.is_none() && note.stem_direction == Stem::UP {
            width += note.get_glyph_width();
        }

        note.set_width(width);
        Note::set_pre_formatted(vf, id, true);
    }

    /// `getNoteHeadBounds()`.
    pub fn get_note_head_bounds(note: &Note, vf: &Vf) -> NoteHeadBounds {
        StaveNote::get_note_head_bounds_with(note, &vf[note.stave.expect("stavenote.js getNoteHeadBounds: no stave")])
    }

    pub fn get_note_head_bounds_with(note: &Note, stave: &Stave) -> NoteHeadBounds {
        let mut y_top: Option<f64> = None;
        let mut y_bottom: Option<f64> = None;
        let mut non_displaced_x: Option<f64> = None;
        let mut displaced_x: Option<f64> = None;

        let mut highest_line = stave.get_num_lines();
        let mut lowest_line = 1.0;
        let mut highest_displaced_line: Option<f64> = None;
        let mut lowest_displaced_line: Option<f64> = None;
        let mut highest_non_displaced_line = highest_line;
        let mut lowest_non_displaced_line = lowest_line;

        for notehead in &sn(note).note_heads {
            let h = NoteHead::head(notehead);
            let line = h.get_line();
            let y = h.get_y();

            if y_top.is_none_or(|t| y < t) {
                y_top = Some(y);
            }
            if y_bottom.is_none_or(|b| y > b) {
                y_bottom = Some(y);
            }
            if displaced_x.is_none() && h.is_displaced() {
                displaced_x = Some(NoteHead::get_absolute_x(notehead, None));
            }
            if non_displaced_x.is_none() && !h.is_displaced() {
                non_displaced_x = Some(NoteHead::get_absolute_x(notehead, None));
            }

            highest_line = if line > highest_line { line } else { highest_line };
            lowest_line = if line < lowest_line { line } else { lowest_line };

            if h.is_displaced() {
                highest_displaced_line = Some(match highest_displaced_line {
                    None => line,
                    Some(l) => js_max(line, l),
                });
                lowest_displaced_line = Some(match lowest_displaced_line {
                    None => line,
                    Some(l) => js_min(line, l),
                });
            } else {
                highest_non_displaced_line = js_max(line, highest_non_displaced_line);
                lowest_non_displaced_line = js_min(line, lowest_non_displaced_line);
            }
        }

        NoteHeadBounds {
            y_top,
            y_bottom,
            displaced_x,
            non_displaced_x,
            highest_line,
            lowest_line,
            highest_displaced_line,
            lowest_displaced_line,
            highest_non_displaced_line,
            lowest_non_displaced_line,
        }
    }

    /// `getNoteHeadBeginX()`.
    pub fn get_note_head_begin_x(note: &Note, vf: &Vf) -> f64 {
        note.get_absolute_x(vf) + note.x_shift
    }

    /// `getNoteHeadEndX()`.
    pub fn get_note_head_end_x(note: &Note, vf: &Vf) -> f64 {
        let x_begin = StaveNote::get_note_head_begin_x(note, vf);
        x_begin + note.get_glyph_width()
    }

    /// `drawLedgerLines()`.
    pub fn draw_ledger_lines(note: &Note, stave: &Stave, ctx: &mut dyn RenderContext) {
        let glyph = note.glyph.as_ref().expect("glyph");
        let stroke_px = note.render_options.stroke_px;

        let width = glyph.get_width(None) + (stroke_px * 2.0);
        let double_width = 2.0 * (glyph.get_width(None) + stroke_px) - (Stem::WIDTH / 2.0);

        if note.is_rest() {
            return;
        }

        let b = StaveNote::get_note_head_bounds_with(note, stave);
        let min_x = js_min(null0(b.displaced_x), null0(b.non_displaced_x));

        let draw_ledger_line = |ctx: &mut dyn RenderContext, y: f64, normal: bool, displaced: bool| {
            let x = if displaced && normal {
                min_x - stroke_px
            } else if normal {
                null0(b.non_displaced_x) - stroke_px
            } else {
                null0(b.displaced_x) - stroke_px
            };
            let ledger_width = if normal && displaced { double_width } else { width };

            ctx.begin_path();
            ctx.move_to(x, y);
            ctx.line_to(x + ledger_width, y);
            ctx.stroke();
        };

        let mut style = stave.get_style();
        if let Some(own) = &sn(note).ledger_line_style {
            merge_style(&mut style, own);
        }
        Element::apply_style(ctx, Some(&style));

        // VexFlowPatch: a group around the ledger lines.
        let ledger_lines_drawn = b.highest_line >= 6.0 || b.lowest_line <= 0.0;
        if ledger_lines_drawn {
            ctx.open_group(Some("ledgers"), Some(&format!("{}ledgers", note.element.attrs.id)), None);
        }
        let mut line = 6.0;
        while line <= b.highest_line {
            let normal = b.non_displaced_x.is_some() && line <= b.highest_non_displaced_line;
            let displaced = b.displaced_x.is_some() && b.highest_displaced_line.is_some_and(|h| line <= h);
            draw_ledger_line(ctx, stave.get_y_for_note(line), normal, displaced);
            line += 1.0;
        }

        let mut line = 0.0;
        while line >= b.lowest_line {
            let normal = b.non_displaced_x.is_some() && line >= b.lowest_non_displaced_line;
            let displaced = b.displaced_x.is_some() && b.lowest_displaced_line.is_some_and(|l| line >= l);
            draw_ledger_line(ctx, stave.get_y_for_note(line), normal, displaced);
            line -= 1.0;
        }
        if ledger_lines_drawn {
            ctx.close_group();
        }

        Element::restore_style(ctx, Some(&style));
    }

    /// `drawModifiers()`: each modifier inside its head's style.
    pub fn draw_modifiers(vf: &mut Vf, id: NoteId, ctx: &mut dyn RenderContext) -> vex::Result<()> {
        ctx.open_group(Some("modifiers"), None, None);
        let mods = vf[id].modifiers.clone();
        for m in mods {
            let index = vf[m].get_index().unwrap_or(usize::MAX);
            let notehead_style = sn(&vf[id]).note_heads.get(index).expect("stavenote.js drawModifiers: no head").element.style.clone();
            Element::apply_style(ctx, notehead_style.as_ref());
            Modifier::draw_with_style(vf, m, ctx)?;
            Element::restore_style(ctx, notehead_style.as_ref());
        }
        ctx.close_group();
        Ok(())
    }

    /// `drawFlag()`.
    pub fn draw_flag(vf: &mut Vf, id: NoteId, ctx: &mut dyn RenderContext) {
        let note = &vf[id];
        let should_render_flag = note.beam.is_none() && note.render_flag;
        let glyph_flag = note.glyph.as_ref().is_some_and(|g| g.flag);

        if glyph_flag && should_render_flag {
            let b = StaveNote::get_note_head_bounds(note, vf);
            let note_stem_height = note.stem.as_ref().expect("stem").get_height();
            let flag_x = note.get_stem_x(vf);
            let flag_y = if note.get_stem_direction() == Stem::DOWN {
                null0(b.y_top) - note_stem_height + 2.0
            } else {
                null0(b.y_bottom) - note_stem_height - 2.0
            };

            ctx.open_group(Some("flag"), None, Some(GroupAttributes { pointer_bbox: true }));
            let flag_style = sn(note).flag_style.clone();
            Element::apply_style(ctx, flag_style.as_ref());
            vf[id].flag.as_mut().expect("stavenote.js drawFlag: no flag glyph").render(ctx, flag_x, flag_y);
            Element::restore_style(ctx, flag_style.as_ref());
            ctx.close_group();
        }
    }

    /// `drawNoteHeads()`.
    pub fn draw_note_heads(note: &mut Note, stave: &Stave, ctx: &mut dyn RenderContext) {
        for head in &mut sn_mut(note).note_heads {
            ctx.open_group(Some("notehead"), None, Some(GroupAttributes { pointer_bbox: true }));
            let x = NoteHead::get_absolute_x(head, None);
            NoteHead::draw(head, Some(stave), x, ctx);
            ctx.close_group();
        }
    }

    /// `drawStem(stemStruct)`.
    pub fn draw_stem(note: &mut Note, stem_struct: Option<StemOptions>, ctx: &mut dyn RenderContext) {
        if let Some(s) = stem_struct {
            note.set_stem(Stem::new(s));
        }
        let id = vex::prefix(&format!("{}-stem", note.element.attrs.id));
        if let Some(stem) = note.stem.as_mut() {
            stem.id = Some(id);
            ctx.open_group(Some("stem"), None, Some(GroupAttributes { pointer_bbox: true }));
            stem.draw(ctx);
            ctx.close_group();
        }
    }

    /// `draw()`.
    pub fn draw(vf: &mut Vf, id: NoteId, ctx: &mut dyn RenderContext) -> vex::Result<()> {
        vf[id].stave.ok_or_else(|| RuntimeError::new("NoStave", "Can't draw without a stave."))?;
        if vf[id].ys.is_empty() {
            return Err(RuntimeError::new("NoYValues", "Can't draw note without Y values."));
        }
        Note::format_stave(vf, id);

        let note = &vf[id];
        let x_begin = StaveNote::get_note_head_begin_x(note, vf);
        let should_render_stem = note.has_stem() && note.beam.is_none();
        let stem_x = note.stem.as_ref().map(|_| note.get_stem_x(vf));

        let (note, stave) = Note::split_mut(vf, id);
        let stave = stave.expect("checked");
        for head in &mut sn_mut(note).note_heads {
            NoteHead::head_mut(head).set_x(x_begin);
        }
        if let (Some(stem), Some(stem_x)) = (note.stem.as_mut(), stem_x) {
            stem.set_note_head_x_bounds(stem_x, stem_x);
        }

        StaveNote::draw_ledger_lines(note, stave, ctx);

        let style = note.element.style.clone();
        Element::apply_style(ctx, style.as_ref());
        ctx.open_group(Some("stavenote"), Some(&note.element.attrs.id.clone()), None);
        ctx.open_group(Some("note"), None, Some(GroupAttributes { pointer_bbox: true }));
        if should_render_stem {
            StaveNote::draw_stem(note, None, ctx);
        }
        StaveNote::draw_note_heads(note, stave, ctx);
        StaveNote::draw_flag(vf, id, ctx);
        ctx.close_group();
        StaveNote::draw_modifiers(vf, id, ctx)?;
        ctx.close_group();
        Element::restore_style(ctx, style.as_ref());
        vf[id].element.set_rendered(true);

        if sn(&vf[id]).grace.is_some() {
            crate::gracenote::GraceNote::draw_slash(vf, id, ctx);
        }
        Ok(())
    }

    /// `getLineForRest()`.
    pub fn get_line_for_rest(&self) -> f64 {
        let mut rest_line = self.key_props[0].line;
        if self.key_props.len() > 1 {
            let last_line = self.key_props[self.key_props.len() - 1].line;
            let top = js_max(rest_line, last_line);
            let bot = js_min(rest_line, last_line);
            rest_line = vex::mid_line(top, bot);
        }
        rest_line
    }

    /// The voice of the note (for `noteU.note.voice !== noteL.note.voice`).
    pub fn voice_of(note: &Note) -> Option<VoiceId> {
        note.voice
    }
}

/// `{ ...a, ...b }` of two style objects: `b`'s present keys win.
pub(crate) fn merge_style(a: &mut ElementStyle, b: &ElementStyle) {
    if b.shadow_color.is_some() {
        a.shadow_color.clone_from(&b.shadow_color);
    }
    if b.shadow_blur.is_some() {
        a.shadow_blur = b.shadow_blur;
    }
    if b.fill_style.is_some() {
        a.fill_style.clone_from(&b.fill_style);
    }
    if b.stroke_style.is_some() {
        a.stroke_style.clone_from(&b.stroke_style);
    }
    if b.line_width.is_some() {
        a.line_width = b.line_width;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stave::{Stave, StaveOptions};

    fn note(keys: &[&str], duration: &str) -> Note {
        StaveNote::new(NoteStruct::new(keys, duration)).unwrap()
    }

    /// stavenote_tests.js "Tick".
    #[test]
    fn ticks_and_note_types() {
        let beat = tables::RESOLUTION / 4.0;
        for (d, beats, t) in [
            ("1/2", 8.0, "n"),
            ("w", 4.0, "n"),
            ("hd", 3.0, "n"),
            ("hddd", 3.75, "n"),
            ("hddr", 3.5, "r"),
            ("qdddh", 1.875, "h"),
            ("8ddm", 0.875, "m"),
        ] {
            let n = note(&["c/4", "e/4", "g/4"], d);
            assert_eq!(n.get_ticks().value(), beat * beats, "{d}");
            assert_eq!(n.get_note_type(), t, "{d}");
        }
        assert_eq!(StaveNote::new(NoteStruct::new(&["c/4"], "8.7dddm")).unwrap_err().code, "BadArguments");
        assert_eq!(StaveNote::new(NoteStruct::new(&["c/4"], "2Z")).unwrap_err().code, "BadArguments");
    }

    /// stavenote_tests.js "Stem", "Automatic Stem Direction" and the displacement test.
    #[test]
    fn stem_directions_and_displacement() {
        assert_eq!(note(&["c/4", "e/4", "g/4"], "w").get_stem_direction(), Stem::UP);
        for (keys, dir) in [
            (&["c/5", "e/5", "g/5"][..], Stem::DOWN),
            (&["e/4", "g/4", "c/5"][..], Stem::UP),
            (&["c/5"][..], Stem::DOWN),
            (&["a/4", "e/5", "g/5"][..], Stem::DOWN),
            (&["b/4"][..], Stem::DOWN),
        ] {
            let mut s = NoteStruct::new(keys, "8");
            s.auto_stem = true;
            assert_eq!(StaveNote::new(s).unwrap().get_stem_direction(), dir, "{keys:?}");
        }

        let mut vf = Vf::new();
        let mut s = NoteStruct::new(&["c/5", "d/5", "g/5"], "4");
        s.stem_direction = Some(Stem::UP);
        let id = vf.add_note(StaveNote::new(s).unwrap());
        let displaced = |vf: &Vf| sn(&vf[id]).note_heads.iter().map(|h| NoteHead::head(h).displaced).collect::<Vec<_>>();
        assert_eq!(displaced(&vf), [false, true, false]);
        Note::set_stem_direction(&mut vf, id, Some(Stem::DOWN)).unwrap();
        assert_eq!(displaced(&vf), [true, false, false]);
    }

    /// stavenote_tests.js "StaveLine" and "Width".
    #[test]
    fn stave_lines_and_unformatted_width() {
        let mut vf = Vf::new();
        let stave = vf.add_stave(Stave::new(10.0, 10.0, 300.0, StaveOptions::default()));
        let id = vf.add_note(note(&["c/4", "e/4", "a/4"], "w"));
        Note::set_stave(&mut vf, id, stave);
        let lines: Vec<f64> = StaveNote::get_key_props(&vf[id]).iter().map(|p| p.line).collect();
        assert_eq!(lines, [0.0, 1.0, 2.5]);
        assert_eq!(vf[id].get_ys().unwrap(), [100.0, 90.0, 75.0]);
        let r = std::panic::catch_unwind(|| vf[id].get_width(&vf));
        assert!(r.is_err(), "an unformatted note has no width");
    }
}
