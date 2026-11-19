//! Port of `src/tabnote.js` (VexFlow 1.2.93 + OSMD VexFlowPatch). Payload of `NoteKind::Tab`:
//! the fret numbers of one chord on a tab stave, drawn with or without a stem.
//!
//! JS replaces `this.glyph.getWidth` (the glyph props' width function) by `() => this.width`;
//! here `Note::get_glyph_width` returns `width` for a TabNote. `getStemExtension` tests
//! `stem_extension_override`, a property nothing sets (the real one is `stemExtensionOverride`),
//! so `setStemLength` never applies, as in JS.
//!
//! `setStave` measures the fret texts with the stave's context (`stave.context`), which is not
//! stored here: [`TabNote::set_stave_with`] takes the context as an argument, `None` for a stave
//! without one. `Voice::draw` passes its context; `reset` (from `setStemDirection`) and the
//! other `Note::set_stave` callers pass none.
//! DIVERGENCE: `reset` after a `setStave` with a context re-measures in JS (same widths, but the
//! measuring calls are not repeated here).

use crate::dot::Dot;
use crate::glyph::Glyph;
use crate::modifier::{Modifier, Position};
use crate::note::{Note, NoteKind, NoteStruct, Point};
use crate::render_context::{GroupAttributes, RenderContext};
use crate::stave::Stave;
use crate::stem::Stem;
use crate::tables::{self, TabGlyph};
use crate::vex::{self, RuntimeError};
use crate::vf::{ModifierContextId, ModifierId, NoteId, StaveId, Vf};
use crate::modifiercontext::ModifierContext;

/// A fret: JS takes numbers and strings (`"x"` for a dead note).
#[derive(Clone, Debug, PartialEq)]
pub enum Fret {
    Num(f64),
    Str(String),
}

impl Fret {
    /// `'' + fret`.
    pub fn to_js_string(&self) -> String {
        match self {
            Fret::Num(n) => vex::js_number_to_string(*n),
            Fret::Str(s) => s.clone(),
        }
    }
}

/// `{ str, fret }`: `str` is the 1-based string (line) number.
#[derive(Clone, Debug, PartialEq)]
pub struct TabPosition {
    pub str_: f64,
    pub fret: Fret,
}

/// The `tab_struct` of `new TabNote(tab_struct, draw_stem)`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TabStruct {
    pub positions: Vec<TabPosition>,
    pub duration: String,
    /// `type`.
    pub type_: Option<String>,
    pub dots: Option<f64>,
    pub stem_direction: Option<f64>,
}

/// The TabNote keys merged into `render_options` (the Note ones are on the Note).
#[derive(Clone, Debug, PartialEq)]
pub struct TabNoteRenderOptions {
    pub draw_stem: bool,
    pub draw_dots: bool,
    pub draw_stem_through_stave: bool,
    pub y_shift: f64,
    pub scale: f64,
    pub font: String,
    /// `fretScale` (VexFlowPatch); `scale` when `None`.
    pub fret_scale: Option<f64>,
    /// `TabUseXNoteheadAlternativeGlyph` (VexFlowPatch, set by OSMD).
    pub tab_use_x_notehead_alternative_glyph: bool,
}

/// A fret glyph: what `Flow.tabToGlyph` returns, plus the `isXGlyph` flag `updateWidth` sets.
/// After `setStave` measured the text, `glyph.width` is the measured width and `glyph.scale` 1
/// (JS replaces `getWidth` by `() => glyph.width`).
#[derive(Clone, Debug, PartialEq)]
pub struct TabNoteGlyph {
    pub glyph: TabGlyph,
    pub is_x_glyph: bool,
}

/// The TabNote part of a [`Note`].
#[derive(Clone, Debug, PartialEq)]
pub struct TabNote {
    /// Parentheses around the frets.
    pub ghost: bool,
    pub positions: Vec<TabPosition>,
    pub render_options: TabNoteRenderOptions,
    pub glyphs: Vec<TabNoteGlyph>,
    /// `BackgroundColor` (VexFlowPatch): fills the box behind the frets instead of clearing it
    /// (OSMD's `UsePageBackgroundColorForTabNotes`). Empty is unset.
    pub background_color: Option<String>,
}

fn tab(note: &Note) -> &TabNote {
    match &note.kind {
        NoteKind::Tab(t) => t,
        _ => unreachable!("not a TabNote"),
    }
}

fn tab_mut(note: &mut Note) -> &mut TabNote {
    match &mut note.kind {
        NoteKind::Tab(t) => t,
        _ => unreachable!("not a TabNote"),
    }
}

/// `getUnusedStringGroups(num_lines, strings_used)`: runs of strings without a fret.
fn get_unused_string_groups(num_lines: f64, strings_used: &[f64]) -> Vec<Vec<f64>> {
    let mut stem_through = Vec::new();
    let mut group = Vec::new();
    let mut string = 1.0;
    while string <= num_lines {
        if !strings_used.contains(&string) {
            group.push(string);
        } else {
            stem_through.push(std::mem::take(&mut group));
        }
        string += 1.0;
    }
    if !group.is_empty() {
        stem_through.push(group);
    }
    stem_through
}

/// `getPartialStemLines(stem_y, unused_strings, stave, stem_direction)`: the y ranges of the stem
/// pieces between fret positions.
fn get_partial_stem_lines(stem_y: f64, unused_strings: Vec<Vec<f64>>, stave: &Stave, stem_direction: f64) -> Vec<Vec<f64>> {
    let up_stem = stem_direction != 1.0;
    let down_stem = stem_direction != -1.0;

    let line_spacing = stave.get_spacing_between_lines();
    let total_lines = stave.get_num_lines();

    let mut stem_lines = Vec::new();
    for mut strings in unused_strings {
        let contains_last_string = strings.contains(&total_lines);
        let contains_first_string = strings.contains(&1.0);

        if (up_stem && contains_first_string) || (down_stem && contains_last_string) {
            continue;
        }

        if strings.len() == 1 {
            strings.push(strings[0]);
        }

        let mut line_ys = Vec::new();
        let n = strings.len();
        for (index, &string) in strings.iter().enumerate() {
            let is_top_bound = string == 1.0;
            let is_bottom_bound = string == total_lines;

            let mut y = stave.get_y_for_line(string - 1.0);

            if index == 0 && !is_top_bound {
                y -= line_spacing / 2.0 - 1.0;
            } else if index == n - 1 && !is_bottom_bound {
                y += line_spacing / 2.0 - 1.0;
            }

            line_ys.push(y);

            if stem_direction == 1.0 && is_top_bound {
                line_ys.push(stem_y - 2.0);
            } else if stem_direction == -1.0 && is_bottom_bound {
                line_ys.push(stem_y + 2.0);
            }
        }

        line_ys.sort_by(|a, b| (a - b).partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal));
        stem_lines.push(line_ys);
    }
    stem_lines
}

impl TabNote {
    pub const CATEGORY: &'static str = "tabnotes";

    /// `new TabNote(tab_struct, draw_stem)`.
    #[allow(clippy::new_ret_no_self)]
    pub fn new(tab_struct: TabStruct, draw_stem: bool) -> vex::Result<Note> {
        let note_struct = NoteStruct {
            duration: tab_struct.duration.clone(),
            type_: tab_struct.type_.clone(),
            dots: tab_struct.dots,
            stem_direction: tab_struct.stem_direction,
            ..NoteStruct::default()
        };
        let payload = TabNote {
            ghost: false,
            positions: tab_struct.positions.clone(),
            render_options: TabNoteRenderOptions {
                draw_stem,
                draw_dots: draw_stem,
                draw_stem_through_stave: false,
                y_shift: 0.0,
                scale: 1.0,
                font: "10pt Arial".to_string(),
                fret_scale: None,
                tab_use_x_notehead_alternative_glyph: false,
            },
            glyphs: Vec::new(),
            background_color: None,
        };
        let mut note = Note::new_base(&note_struct, "TabNote", NoteKind::Tab(Box::new(payload)))?;
        note.render_options.glyph_font_scale = Some(tables::DEFAULT_TABLATURE_FONT_SCALE);

        note.glyph = tables::get_glyph_props(&note.duration, Some(&note.note_type))?;
        if note.glyph.is_none() {
            return Err(RuntimeError::new(
                "BadArguments",
                format!("Invalid note initialization data (No glyph found): {:?}", tab_struct.duration),
            ));
        }

        note.build_stem();
        note.set_stem_direction_with(tab_struct.stem_direction, None)?;

        tab_mut(&mut note).ghost = false;
        TabNote::update_width(&mut note);
        Ok(note)
    }

    /// `reset()`: puts the note on its stave again (measuring the frets again with the stave's
    /// context, if it has one).
    pub fn reset(note: &mut Note, stave: Option<&Stave>, ctx: Option<&mut dyn RenderContext>) {
        if let (Some(stave), Some(id)) = (stave, note.stave) {
            TabNote::set_stave_with(note, id, stave, ctx);
        }
    }

    /// `setGhost(ghost)`: parentheses around the frets.
    pub fn set_ghost(note: &mut Note, ghost: bool) {
        tab_mut(note).ghost = ghost;
        TabNote::update_width(note);
    }

    /// `hasStem()`.
    pub fn has_stem(note: &Note) -> bool {
        tab(note).render_options.draw_stem
    }

    /// `getStemExtension()`.
    pub fn get_stem_extension(note: &Note) -> f64 {
        match &note.glyph {
            Some(glyph) => {
                if note.get_stem_direction() == 1.0 {
                    glyph.tabnote_stem_up_extension
                } else {
                    glyph.tabnote_stem_down_extension
                }
            }
            None => 0.0,
        }
    }

    /// `addDot()`: a Dot on fret position 0.
    pub fn add_dot(vf: &mut Vf, id: NoteId) -> ModifierId {
        let dot = vf.add_modifier(Dot::new());
        vf[id].dots += 1.0;
        Note::add_modifier(vf, id, dot, 0);
        dot
    }

    /// `updateWidth()`: the fret glyphs and the widest of them.
    pub fn update_width(note: &mut Note) {
        let t = tab_mut(note);
        t.glyphs = Vec::new();
        let mut width: f64 = 0.0;
        for p in &t.positions {
            let fret = if t.ghost { format!("({})", p.fret.to_js_string()) } else { p.fret.to_js_string() };
            let glyph_scale = t.render_options.fret_scale.unwrap_or(t.render_options.scale);
            let glyph = tables::tab_to_glyph(&fret, glyph_scale, t.render_options.tab_use_x_notehead_alternative_glyph);
            let is_x_glyph = !t.ghost && p.fret == Fret::Str("x".to_string());
            width = crate::boundingbox::js_max(glyph.get_width(), width);
            t.glyphs.push(TabNoteGlyph { glyph, is_x_glyph });
        }
        note.width = width;
    }

    /// `setStave(stave)` given the stave and (JS `stave.context`) its context: the ys of the
    /// strings, and, with a context, the fret widths measured in the note's font.
    pub fn set_stave_with(note: &mut Note, stave_id: StaveId, stave: &Stave, ctx: Option<&mut dyn RenderContext>) {
        note.set_stave_base(stave_id, stave);

        if let Some(ctx) = ctx {
            let mut width: f64 = 0.0;
            let t = tab_mut(note);
            for g in &mut t.glyphs {
                let text = g.glyph.text.clone();
                if text.to_uppercase() != "X" {
                    ctx.save();
                    ctx.set_raw_font(&t.render_options.font);
                    g.glyph.width = ctx.measure_text(&text).width;
                    g.glyph.scale = 1.0;
                    ctx.restore();
                }
                width = crate::boundingbox::js_max(g.glyph.get_width(), width);
            }
            note.width = width;
        }

        let ys = tab(note).positions.iter().map(|p| stave.get_y_for_line(p.str_ - 1.0)).collect();
        note.set_ys(ys);

        let y = TabNote::get_stem_y(note, stave);
        if let Some(stem) = note.stem.as_mut() {
            stem.set_y_bounds(y, y);
        }
    }

    /// `setStave(stave)` with the stave's context.
    pub fn set_stave(vf: &mut Vf, id: NoteId, stave: StaveId, ctx: Option<&mut dyn RenderContext>) {
        let Vf { notes, staves, .. } = vf;
        TabNote::set_stave_with(&mut notes[id.0 as usize], stave, &staves[stave.0 as usize], ctx);
    }

    pub fn get_positions(note: &Note) -> &[TabPosition] {
        &tab(note).positions
    }

    /// `addToModifierContext(mc)`: the modifiers, then the note itself.
    pub fn add_to_modifier_context(vf: &mut Vf, id: NoteId, mc: ModifierContextId) {
        vf[id].set_modifier_context(mc);
        let mods = vf[id].modifiers.clone();
        for m in mods {
            ModifierContext::add_modifier(vf, mc, m);
        }
        ModifierContext::add_note(vf, mc, id);
        vf[id].pre_formatted = false;
    }

    /// `getTieRightX()`.
    pub fn get_tie_right_x(note: &Note, vf: &Vf) -> f64 {
        let mut tie_start_x = note.get_absolute_x(vf);
        let note_glyph_width = note.get_glyph_width();
        tie_start_x += note_glyph_width / 2.0;
        tie_start_x += (-note.width / 2.0) + note.width + 2.0;
        tie_start_x
    }

    /// `getTieLeftX()`.
    pub fn get_tie_left_x(note: &Note, vf: &Vf) -> f64 {
        let mut tie_end_x = note.get_absolute_x(vf);
        let note_glyph_width = note.get_glyph_width();
        tie_end_x += note_glyph_width / 2.0;
        tie_end_x -= (note.width / 2.0) + 2.0;
        tie_end_x
    }

    /// `getModifierStartXY(position, index)`.
    pub fn get_modifier_start_xy(note: &Note, vf: &Vf, position: Position, index: usize) -> vex::Result<Point> {
        if !note.pre_formatted {
            return Err(RuntimeError::new("UnformattedNote", "Can't call GetModifierStartXY on an unformatted note"));
        }
        if note.ys.is_empty() {
            return Err(RuntimeError::new("NoYValues", "No Y-Values calculated for this note."));
        }

        let x = match position {
            Position::Left => -2.0,
            Position::Right => note.width + 2.0,
            Position::Below | Position::Above => note.get_glyph_width() / 2.0,
        };

        Ok(Point { x: note.get_absolute_x(vf) + x, y: note.ys.get(index).copied().unwrap_or(f64::NAN) })
    }

    /// `getLineForRest()`.
    pub fn get_line_for_rest(note: &Note) -> f64 {
        tab(note).positions[0].str_
    }

    /// `preFormat()`: the modifier context; the width is set at construction.
    pub fn pre_format(vf: &mut Vf, id: NoteId) {
        if vf[id].pre_formatted {
            return;
        }
        if let Some(mc) = vf[id].modifier_context {
            ModifierContext::pre_format(vf, mc);
        }
        Note::set_pre_formatted(vf, id, true);
    }

    /// `getStemX()`: the middle of the frets.
    pub fn get_stem_x(note: &Note, vf: &Vf) -> f64 {
        note.get_center_glyph_x(vf)
    }

    /// `getStemY()`: just outside the stave, on the stem's side.
    pub fn get_stem_y(note: &Note, stave: &Stave) -> f64 {
        let num_lines = stave.get_num_lines();
        let stem_up_line = -0.5;
        let stem_down_line = num_lines - 0.5;
        let stem_start_line = if Stem::UP == note.stem_direction { stem_up_line } else { stem_down_line };
        stave.get_y_for_line(stem_start_line)
    }

    /// `drawFlag()`.
    fn draw_flag(note: &Note, stem_x: f64, stave: &Stave, ctx: &mut dyn RenderContext) {
        let t = tab(note);
        let should_draw_flag = note.beam.is_none() && t.render_options.draw_stem;
        let glyph = note.glyph.as_ref().expect("checked in the constructor");

        if glyph.flag && should_draw_flag {
            let stem = note.stem.as_ref().expect("tabnote.js drawFlag: no stem");
            let flag_x = stem_x + 1.0;
            let flag_y = TabNote::get_stem_y(note, stave) - stem.get_height();
            let flag_code = if note.stem_direction == Stem::DOWN { glyph.code_flag_downstem } else { glyph.code_flag_upstem };
            let code = flag_code.expect("tabnote.js drawFlag: no flag code");
            Glyph::render_glyph(ctx, flag_x, flag_y, note.render_options.glyph_font_scale.unwrap_or(f64::NAN), code);
        }
    }

    /// `drawModifiers()`: dots only with `draw_dots`.
    fn draw_modifiers(vf: &mut Vf, id: NoteId, ctx: &mut dyn RenderContext) -> vex::Result<()> {
        let draw_dots = tab(&vf[id]).render_options.draw_dots;
        let mods = vf[id].modifiers.clone();
        for m in mods {
            if vf[m].get_category() == Dot::CATEGORY && !draw_dots {
                continue;
            }
            Modifier::draw_with_style(vf, m, ctx)?;
        }
        Ok(())
    }

    /// `drawStemThrough()`: the stem pieces between the fret positions.
    fn draw_stem_through(note: &Note, stem_x: f64, stave: &Stave, ctx: &mut dyn RenderContext) {
        let t = tab(note);
        let stem_y = TabNote::get_stem_y(note, stave);

        if t.render_options.draw_stem && t.render_options.draw_stem_through_stave {
            let total_lines = stave.get_num_lines();
            let strings_used: Vec<f64> = t.positions.iter().map(|p| p.str_).collect();

            let unused_strings = get_unused_string_groups(total_lines, &strings_used);
            let stem_lines = get_partial_stem_lines(stem_y, unused_strings, stave, note.get_stem_direction());

            ctx.save();
            ctx.set_line_width(Stem::WIDTH);
            for bounds in stem_lines {
                if bounds.is_empty() {
                    continue;
                }
                ctx.begin_path();
                ctx.move_to(stem_x, bounds[0]);
                ctx.line_to(stem_x, bounds[bounds.len() - 1]);
                ctx.stroke();
                ctx.close_path();
            }
            ctx.restore();
        }
    }

    /// `drawPositions()`: the frets, each over a cleared (or background-filled) box.
    fn draw_positions(note: &Note, x: f64, ctx: &mut dyn RenderContext) {
        let t = tab(note);
        for (i, g) in t.glyphs.iter().enumerate().take(t.positions.len()) {
            let y = note.ys[i] + t.render_options.y_shift;
            let glyph = &g.glyph;

            let mut current_glyph_width = glyph.get_width();
            if current_glyph_width == 0.0 && !glyph.text.is_empty() {
                // VexflowPatch: workaround for the generateImages script (SVG export).
                current_glyph_width = glyph.text.encode_utf16().count() as f64 * 7.0;
            }
            let mut note_glyph_width = note.get_glyph_width();
            if note_glyph_width == 0.0 {
                // VexflowPatch: correct positioning after the change above.
                note_glyph_width = current_glyph_width;
            }
            let tab_x = x + (note_glyph_width / 2.0) - (current_glyph_width / 2.0);

            // VexFlowPatch: fill instead of clear, e.g. with OSMD's PageBackgroundColor.
            match t.background_color.as_deref().filter(|c| !c.is_empty()) {
                Some(color) => {
                    ctx.save();
                    ctx.set_fill_style(color);
                    ctx.set_line_width(0.0);
                    ctx.fill_rect(tab_x - 2.0, y - 3.0, current_glyph_width + 4.0, 6.0);
                    ctx.restore();
                }
                None => ctx.clear_rect(tab_x - 2.0, y - 3.0, current_glyph_width + 4.0, 6.0),
            }

            match glyph.code {
                Some(code) => Glyph::render_glyph(
                    ctx,
                    tab_x,
                    y,
                    note.render_options.glyph_font_scale.unwrap_or(f64::NAN) * t.render_options.scale,
                    code,
                ),
                None => {
                    ctx.save();
                    ctx.set_raw_font(&t.render_options.font);
                    ctx.fill_text(&glyph.text, tab_x, y + 5.0 * t.render_options.scale);
                    ctx.restore();
                }
            }
        }
    }

    /// `draw()`.
    pub fn draw(vf: &mut Vf, id: NoteId, ctx: &mut dyn RenderContext) -> vex::Result<()> {
        if vf[id].stave.is_none() {
            return Err(RuntimeError::new("NoStave", "Can't draw without a stave."));
        }
        if vf[id].ys.is_empty() {
            return Err(RuntimeError::new("NoYValues", "Can't draw note without Y values."));
        }

        vf[id].element.set_rendered(true);
        Note::format_stave(vf, id);
        let render_stem = vf[id].beam.is_none() && tab(&vf[id]).render_options.draw_stem;

        // VexFlowPatch: a group with the note's id, as for StaveNotes.
        let element_id = vf[id].element.attrs.id.clone();
        ctx.open_group(Some("tabnote"), Some(&element_id), Some(GroupAttributes { pointer_bbox: true }));

        let note = &vf[id];
        let stave = &vf[note.stave.expect("checked")];
        let x = note.get_absolute_x(vf);
        TabNote::draw_positions(note, x, ctx);
        let stem_x = TabNote::get_stem_x(note, vf);
        TabNote::draw_stem_through(note, stem_x, stave, ctx);

        let (note, stave) = Note::split_mut(vf, id);
        let stave = stave.expect("checked");
        let stem = note.stem.as_mut().expect("tabnote.js draw: no stem");
        stem.set_note_head_x_bounds(stem_x, stem_x);

        if render_stem {
            ctx.open_group(Some("stem"), None, Some(GroupAttributes { pointer_bbox: true }));
            stem.draw(ctx);
            ctx.close_group();
        }

        TabNote::draw_flag(note, stem_x, stave, ctx);
        TabNote::draw_modifiers(vf, id, ctx)?;
        ctx.close_group();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stave::StaveOptions;
    use crate::tabstave::TabStave;
    use crate::tickcontext::TickContext;

    fn pos(str_: f64, fret: f64) -> TabPosition {
        TabPosition { str_, fret: Fret::Num(fret) }
    }

    fn tab_struct(positions: Vec<TabPosition>, duration: &str) -> TabStruct {
        TabStruct { positions, duration: duration.to_string(), ..TabStruct::default() }
    }

    /// tabnote_tests.js "Tick".
    #[test]
    fn ticks() {
        let beat = tables::RESOLUTION / 4.0;
        let n = TabNote::new(tab_struct(vec![pos(6.0, 6.0)], "1"), false).unwrap();
        assert_eq!(n.get_ticks().value(), beat * 4.0);
        let n = TabNote::new(tab_struct(vec![pos(3.0, 4.0)], "4"), false).unwrap();
        assert_eq!(n.get_ticks().value(), beat);
    }

    /// tabnote_tests.js "TabStave Line".
    #[test]
    fn tab_stave_line() {
        let mut vf = Vf::new();
        let n = vf.add_note(TabNote::new(tab_struct(vec![pos(6.0, 6.0), pos(4.0, 5.0)], "1"), false).unwrap());
        assert_eq!(TabNote::get_positions(&vf[n])[1], pos(4.0, 5.0));
        let s = vf.add_stave(Stave::new(10.0, 10.0, 300.0, StaveOptions::default()));
        Note::set_stave(&mut vf, n, s);
        assert_eq!(vf[n].get_ys().unwrap(), &[100.0, 80.0]);
    }

    /// tabnote_tests.js "TickContext".
    #[test]
    fn tick_context_width() {
        let mut vf = Vf::new();
        let n = vf.add_note(TabNote::new(tab_struct(vec![pos(6.0, 6.0), pos(4.0, 5.0)], "1"), false).unwrap());
        let tc = vf.add_tick_context(TickContext::new());
        TickContext::add_tickable(&mut vf, tc, n);
        TickContext::pre_format(&mut vf, tc);
        vf[tc].set_x(10.0).set_padding(0.0);
        assert_eq!(vf[tc].get_width(), 7.0);
    }

    #[test]
    fn x_frets_use_the_glyph_and_ghosts_add_parentheses() {
        let s = TabStave::new(0.0, 0.0, 100.0, TabStave::default_options());
        let mut n = TabNote::new(tab_struct(vec![TabPosition { str_: 2.0, fret: Fret::Str("x".into()) }], "4"), false).unwrap();
        assert!(tab(&n).glyphs[0].is_x_glyph);
        assert_eq!(tab(&n).glyphs[0].glyph.code, Some("v7f"));
        TabNote::set_ghost(&mut n, true);
        assert_eq!(tab(&n).glyphs[0].glyph.text, "(x)");
        assert_eq!(n.width, 21.0);
        assert_eq!(TabNote::get_stem_y(&n, &s), s.get_y_for_line(-0.5));
    }

    #[test]
    fn partial_stem_lines_skip_the_outer_groups() {
        assert_eq!(get_unused_string_groups(6.0, &[2.0, 5.0]), vec![vec![1.0], vec![3.0, 4.0], vec![6.0]]);
    }
}
