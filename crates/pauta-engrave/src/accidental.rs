//! Port of `src/accidental.js` (VexFlow 1.2.93 + OSMD VexFlowPatch). Payload of
//! `ModifierKind::Accidental`.

use crate::element::Element;
use crate::fraction::Fraction;
use crate::glyph::Glyph;
use crate::modifier::{Modifier, ModifierKind, Position};
use crate::music::Music;
use crate::note::{Note, NoteKind};
use crate::render_context::RenderContext;
use crate::stavenote::StaveNote;
use crate::tables::{self, AccidentalCode};
use crate::vex::{self, RuntimeError};
use crate::vf::{ModifierContextId, ModifierId, NoteId, Vf, VoiceId};

/// `render_options` of an Accidental.
#[derive(Clone, Debug, PartialEq)]
pub struct AccidentalRenderOptions {
    pub font_scale: f64,
    pub stroke_px: f64,
    /// `parenLeftPadding`.
    pub paren_left_padding: f64,
    /// `parenRightPadding`.
    pub paren_right_padding: f64,
}

/// The Accidental part of a [`Modifier`].
#[derive(Clone, Debug, PartialEq)]
pub struct Accidental {
    /// `type`.
    pub type_: String,
    pub render_options: AccidentalRenderOptions,
    pub accidental: AccidentalCode,
    pub cautionary: bool,
    pub glyph: Glyph,
    pub paren_left: Option<Glyph>,
    pub paren_right: Option<Glyph>,
}

fn get_glyph_width(glyph: &Glyph) -> f64 {
    glyph.get_metrics().width
}

fn acc(m: &Modifier) -> &Accidental {
    match &m.kind {
        ModifierKind::Accidental(a) => a,
        _ => panic!("not an Accidental"),
    }
}

fn acc_mut(m: &mut Modifier) -> &mut Accidental {
    match &mut m.kind {
        ModifierKind::Accidental(a) => a,
        _ => panic!("not an Accidental"),
    }
}

/// One entry of `accList`.
#[derive(Clone, Copy)]
struct AccInfo {
    line: f64,
    shift: f64,
    acc: ModifierId,
}

/// One entry of `lineList`.
#[derive(Clone, Copy, Debug)]
struct LineInfo {
    line: f64,
    flat_line: bool,
    dbl_sharp_line: bool,
    num_acc: usize,
    width: f64,
    column: f64,
}

impl Accidental {
    pub const CATEGORY: &'static str = "accidentals";

    /// `Accidental.format(accidentals, state)`: stacks the accidentals of a ModifierContext into
    /// columns left of the notes.
    pub fn format(vf: &mut Vf, accidentals: &[ModifierId], mc: ModifierContextId) -> bool {
        let notehead_accidental_padding = 1.0;
        let left_shift = vf[mc].state.left_shift + notehead_accidental_padding;
        let accidental_spacing = 3.0;

        if accidentals.is_empty() {
            return false;
        }

        let mut acc_list: Vec<AccInfo> = Vec::new();
        let mut prev_note: Option<NoteId> = None;
        let mut shift_l = 0.0;

        for &a in accidentals {
            let note_id = vf[a].get_note().expect("accidental.js format: accidental without note");
            let note = &vf[note_id];
            let props = &StaveNote::get_key_props(note)[vf[a].get_index().expect("accidental index")];
            if prev_note != Some(note_id) {
                for n in 0..StaveNote::get_keys(note).len() {
                    let props_temp = &StaveNote::get_key_props(note)[n];
                    shift_l = if props_temp.displaced { note.get_extra_left_px() } else { shift_l };
                }
                prev_note = Some(note_id);
            }
            match note.stave {
                Some(s) => {
                    let stave = &vf[s];
                    let line_space = stave.options.spacing_between_lines_px;
                    let y = stave.get_y_for_line(props.line);
                    let acc_line = vex::js_round(y / line_space * 2.0) / 2.0;
                    acc_list.push(AccInfo { line: acc_line, shift: shift_l, acc: a });
                }
                None => acc_list.push(AccInfo { line: props.line, shift: shift_l, acc: a }),
            }
        }

        acc_list.sort_by(|a, b| (b.line - a.line).partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal));

        let mut line_list: Vec<LineInfo> = Vec::new();
        let mut acc_shift = 0.0;
        let mut previous_line: Option<f64> = None;

        for a in &acc_list {
            if previous_line.is_none_or(|p| p != a.line) {
                line_list.push(LineInfo { line: a.line, flat_line: true, dbl_sharp_line: true, num_acc: 0, width: 0.0, column: f64::NAN });
            }
            let t = acc(&vf[a.acc]).type_.clone();
            let last = line_list.last_mut().expect("pushed");
            if t != "b" && t != "bb" {
                last.flat_line = false;
            }
            if t != "##" {
                last.dbl_sharp_line = false;
            }
            last.num_acc += 1;
            last.width += vf[a.acc].get_width() + accidental_spacing;
            acc_shift = if a.shift > acc_shift { a.shift } else { acc_shift };
            previous_line = Some(a.line);
        }

        let mut total_columns = 0.0;
        let mut i = 0;
        while i < line_list.len() {
            let mut no_further_conflicts = false;
            let group_start = i;
            let mut group_end = i;

            while group_end + 1 < line_list.len() && !no_further_conflicts {
                if Accidental::check_collision(&line_list[group_end], &line_list[group_end + 1]) {
                    group_end += 1;
                } else {
                    no_further_conflicts = true;
                }
            }

            let line_of = |index: usize| line_list[group_start + index];
            let line_difference = |a: usize, b: usize| line_of(a).line - line_of(b).line;
            let not_colliding = |pairs: &[(usize, usize)]| pairs.iter().all(|&(a, b)| !Accidental::check_collision(&line_of(a), &line_of(b)));

            let group_length = group_end - group_start + 1;

            let mut end_case = if Accidental::check_collision(&line_list[group_start], &line_list[group_end]) { "a" } else { "b" };

            match group_length {
                3 => {
                    if end_case == "a" && line_difference(1, 2) == 0.5 && line_difference(0, 1) != 0.5 {
                        end_case = "second_on_bottom";
                    }
                }
                4 => {
                    if not_colliding(&[(0, 2), (1, 3)]) {
                        end_case = "spaced_out_tetrachord";
                    }
                }
                5 => {
                    if end_case == "b" && not_colliding(&[(1, 3)]) {
                        end_case = "spaced_out_pentachord";
                        if not_colliding(&[(0, 2), (2, 4)]) {
                            end_case = "very_spaced_out_pentachord";
                        }
                    }
                }
                6 => {
                    if not_colliding(&[(0, 3), (1, 4), (2, 5)]) {
                        end_case = "spaced_out_hexachord";
                    }
                    if not_colliding(&[(0, 2), (2, 4), (1, 3), (3, 5)]) {
                        end_case = "very_spaced_out_hexachord";
                    }
                }
                _ => {}
            }

            if group_length >= 7 {
                let mut pattern_length = 2;
                let mut collision_detected = true;
                while collision_detected {
                    collision_detected = false;
                    let mut line = 0;
                    while line + pattern_length < line_list.len() {
                        if Accidental::check_collision(&line_list[line], &line_list[line + pattern_length]) {
                            collision_detected = true;
                            pattern_length += 1;
                            break;
                        }
                        line += 1;
                    }
                }
                for (k, member) in line_list[i..=group_end].iter_mut().enumerate() {
                    let column = ((k % pattern_length) + 1) as f64;
                    member.column = column;
                    total_columns = if total_columns > column { total_columns } else { column };
                }
            } else {
                let columns = tables::accidental_columns_table(group_length, end_case)
                    .expect("accidental.js: no column layout for the group");
                for (k, member) in line_list[i..=group_end].iter_mut().enumerate() {
                    let column = columns[k];
                    member.column = column;
                    total_columns = if total_columns > column { total_columns } else { column };
                }
            }

            i = group_end + 1;
        }

        let n_cols = total_columns as usize + 1;
        let mut column_widths = vec![0.0; n_cols];
        let mut column_x_offsets = vec![0.0; n_cols];

        column_widths[0] = acc_shift + left_shift;
        column_x_offsets[0] = acc_shift + left_shift;

        for line in &line_list {
            let c = line.column as usize;
            if line.width > column_widths[c] {
                column_widths[c] = line.width;
            }
        }

        for i in 1..column_widths.len() {
            column_x_offsets[i] = column_widths[i] + column_x_offsets[i - 1];
        }

        let total_shift = column_x_offsets[column_x_offsets.len() - 1];
        let mut acc_count = 0;
        for line in &line_list {
            let mut line_width = 0.0;
            let last_acc_on_line = acc_count + line.num_acc;
            while acc_count < last_acc_on_line {
                let x_shift = column_x_offsets[line.column as usize - 1] + line_width;
                let a = acc_list[acc_count].acc;
                vf[a].set_x_shift(x_shift);
                line_width += vf[a].get_width() + accidental_spacing;
                acc_count += 1;
            }
        }

        vf[mc].state.left_shift += total_shift;
        true
    }

    /// `Accidental.checkCollision(line1, line2)`.
    fn check_collision(line1: &LineInfo, line2: &LineInfo) -> bool {
        let mut clearance = line2.line - line1.line;
        let clearance_required;
        if clearance > 0.0 {
            clearance_required = if line2.flat_line || line2.dbl_sharp_line { 2.5 } else { 3.0 };
            if line1.dbl_sharp_line {
                clearance -= 0.5;
            }
        } else {
            clearance_required = if line1.flat_line || line1.dbl_sharp_line { 2.5 } else { 3.0 };
            if line2.dbl_sharp_line {
                clearance -= 0.5;
            }
        }
        clearance.abs() < clearance_required
    }

    /// `Accidental.applyAccidentals(voices, keySignature)`: adds the accidentals the key
    /// signature and earlier notes in the measure call for.
    pub fn apply_accidentals(vf: &mut Vf, voices: &[VoiceId], key_signature: Option<&str>) -> vex::Result<()> {
        let mut tick_positions: Vec<f64> = Vec::new();
        let mut tick_note_map: Vec<(f64, Vec<NoteId>)> = Vec::new();

        for &voice in voices {
            let mut tick_position = Fraction::new(0.0, 1.0);
            let notes = vf[voice].get_tickables().to_vec();
            for note in notes {
                if vf[note].should_ignore_ticks() {
                    continue;
                }
                let v = tick_position.value();
                match tick_note_map.iter_mut().find(|(k, _)| *k == v) {
                    None => {
                        tick_positions.push(v);
                        tick_note_map.push((v, vec![note]));
                    }
                    Some((_, notes_at_position)) => notes_at_position.push(note),
                }
                tick_position.add(vf[note].get_ticks());
            }
        }

        let music = Music;
        let key_signature = key_signature.filter(|k| !k.is_empty()).unwrap_or("C");
        let mut scale_map = music.create_scale_map(key_signature)?;

        for tick in tick_positions {
            let notes = tick_note_map.iter().find(|(k, _)| *k == tick).expect("listed").1.clone();
            let mut modified_pitches: Vec<String> = Vec::new();
            for note in notes {
                Accidental::process_note(vf, &music, &mut scale_map, &mut modified_pitches, note)?;
            }
        }
        Ok(())
    }

    /// `processNote` of `applyAccidentals`.
    fn process_note(
        vf: &mut Vf,
        music: &Music,
        scale_map: &mut Vec<(String, String)>,
        modified_pitches: &mut Vec<String>,
        note: NoteId,
    ) -> vex::Result<()> {
        if vf[note].is_rest() || vf[note].should_ignore_ticks() {
            return Ok(());
        }

        let keys = match &vf[note].kind {
            NoteKind::Stave(s) => s.keys.clone(),
            _ => panic!("accidental.js applyAccidentals: note without keys"),
        };
        for (key_index, key_string) in keys.iter().enumerate() {
            let key = music.get_note_parts(key_string.split('/').next().unwrap_or(""))?;

            let accidental_string = key.accidental.clone().filter(|a| !a.is_empty()).unwrap_or_else(|| "n".to_string());
            let pitch = format!("{}{}", key.root, accidental_string);

            let entry = scale_map.iter().find(|(k, _)| *k == key.root).map(|(_, v)| v.clone());
            let same_accidental = entry.as_deref() == Some(pitch.as_str());
            let previously_modified = modified_pitches.contains(&pitch);

            if !same_accidental || previously_modified {
                match scale_map.iter_mut().find(|(k, _)| *k == key.root) {
                    Some((_, v)) => *v = pitch.clone(),
                    None => scale_map.push((key.root.clone(), pitch.clone())),
                }
                let accidental = Accidental::new(&accidental_string)?;
                let a = vf.add_modifier(accidental);
                StaveNote::add_accidental(vf, note, key_index, a);
                modified_pitches.push(pitch);
            }
        }

        let mods = vf[note].modifiers.clone();
        for m in mods {
            if vf[m].get_category() == "gracenotegroups" {
                for g in crate::gracenotegroup::GraceNoteGroup::get_grace_notes(vf, m) {
                    Accidental::process_note(vf, music, scale_map, modified_pitches, g)?;
                }
            }
        }
        Ok(())
    }

    /// `new Accidental(type)`.
    #[allow(clippy::new_ret_no_self)]
    pub fn new(type_: &str) -> vex::Result<Modifier> {
        let element = Element::with_type("Accidental");
        let accidental = *tables::accidental_codes(type_)
            .ok_or_else(|| RuntimeError::new("ArgumentError", format!("Unknown accidental type: {type_}")))?;
        let render_options = AccidentalRenderOptions { font_scale: 38.0, stroke_px: 3.0, paren_left_padding: 2.0, paren_right_padding: 2.0 };
        let glyph = Accidental::build_glyph(&accidental, render_options.font_scale);
        let mut m = Modifier::from_parts(
            element,
            ModifierKind::Accidental(Box::new(Accidental {
                type_: type_.to_string(),
                render_options,
                accidental,
                cautionary: false,
                glyph,
                paren_left: None,
                paren_right: None,
            })),
        );
        m.position = Position::Left;
        Ok(m)
    }

    fn build_glyph(accidental: &AccidentalCode, font_scale: f64) -> Glyph {
        let mut glyph = Glyph::new(accidental.code, font_scale);
        glyph.set_origin_x(1.0);
        glyph
    }

    /// `reset()`: rebuilds the glyphs at the current font scale.
    pub fn reset(&mut self) {
        let font_scale = self.render_options.font_scale;
        self.glyph = Accidental::build_glyph(&self.accidental, font_scale);
        if self.cautionary {
            let mut l = Glyph::new(tables::accidental_codes("{").expect("paren").code, font_scale);
            let mut r = Glyph::new(tables::accidental_codes("}").expect("paren").code, font_scale);
            l.set_origin_x(1.0);
            r.set_origin_x(1.0);
            self.paren_left = Some(l);
            self.paren_right = Some(r);
        }
    }

    /// `getWidth()`: the glyph plus the parentheses when cautionary.
    pub fn get_width(&self) -> f64 {
        let paren_width = if self.cautionary {
            get_glyph_width(self.paren_left.as_ref().expect("cautionary"))
                + get_glyph_width(self.paren_right.as_ref().expect("cautionary"))
                + self.render_options.paren_left_padding
                + self.render_options.paren_right_padding
        } else {
            0.0
        };
        get_glyph_width(&self.glyph) + paren_width
    }

    /// `setNote(note)`: smaller on grace notes.
    pub fn set_note(m: &mut Modifier, note: NoteId, note_category: &str) {
        m.note = Some(note);
        if note_category == "gracenotes" {
            let a = acc_mut(m);
            a.render_options.font_scale = 25.0;
            a.reset();
        }
    }

    /// `setAsCautionary()`.
    pub fn set_as_cautionary(m: &mut Modifier) -> &mut Modifier {
        let a = acc_mut(m);
        a.cautionary = true;
        a.render_options.font_scale = 28.0;
        a.reset();
        m
    }

    /// `draw()`.
    pub fn draw(vf: &mut Vf, id: ModifierId, ctx: &mut dyn RenderContext) -> vex::Result<()> {
        let m = &vf[id];
        let (Some(note_id), Some(index)) = (m.note, m.index) else {
            return Err(RuntimeError::new("NoAttachedNote", "Can't draw accidental without a note and index."));
        };
        let note: &Note = &vf[note_id];
        let start = note.get_modifier_start_xy(vf, m.position, index, false)?;
        let mut acc_x = start.x + m.x_shift;
        let acc_y = start.y + m.y_shift;

        let a = acc_mut(&mut vf[id]);
        if !a.cautionary {
            a.glyph.render(ctx, acc_x, acc_y);
        } else {
            let (paren_left_padding, paren_right_padding) = (a.render_options.paren_left_padding, a.render_options.paren_right_padding);
            let adjustment = a.accidental.paren_right_padding_adjustment;
            let paren_right = a.paren_right.as_mut().expect("cautionary");
            paren_right.render(ctx, acc_x, acc_y);
            acc_x -= get_glyph_width(paren_right);
            acc_x -= paren_right_padding;
            acc_x -= adjustment;
            a.glyph.render(ctx, acc_x, acc_y);
            acc_x -= get_glyph_width(&a.glyph);
            acc_x -= paren_left_padding;
            a.paren_left.as_mut().expect("cautionary").render(ctx, acc_x, acc_y);
        }

        vf[id].element.set_rendered(true);
        Ok(())
    }

    pub fn of(m: &Modifier) -> &Accidental {
        acc(m)
    }
}
