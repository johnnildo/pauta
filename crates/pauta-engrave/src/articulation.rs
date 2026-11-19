//! Port of `src/articulation.js` (VexFlow 1.2.93 + OSMD VexFlowPatch). Payload of
//! `ModifierKind::Articulation`.
//!
//! The patch adds breath marks (type `abr`, glyph `v6c`, placed `breath_mark_distance` of the way
//! to the next note), `x_shift` and `y_shift` support in `draw`.
//!
//! OSMD replaces `getWidth` of accent articulations by `() => 0` (and spreads `extra_left_px` /
//! `extra_right_px` into `render_options`, which nothing reads). An Articulation never sets its
//! width after construction, so the port's equivalent is `m.set_width(0.0)`.

use crate::boundingbox::{js_max, js_min};
use crate::element::Element;
use crate::glyph::Glyph;
use crate::modifier::{Modifier, ModifierKind, Position};
use crate::note::Note;
use crate::render_context::RenderContext;
use crate::stave::Stave;
use crate::stavenote::StaveNote;
use crate::stem::{Stem, StemExtents};
use crate::tables::{self, ArticulationCode};
use crate::tickcontext::TickContext;
use crate::vex::{self, RuntimeError};
use crate::vf::{ModifierContextId, ModifierId, Vf};

/// `render_options` of an Articulation.
#[derive(Clone, Debug, PartialEq)]
pub struct ArticulationRenderOptions {
    pub font_scale: f64,
}

/// The Articulation part of a [`Modifier`].
#[derive(Clone, Debug, PartialEq)]
pub struct Articulation {
    /// `type`.
    pub type_: String,
    pub render_options: ArticulationRenderOptions,
    /// `breathMarkDistance` (VexFlowPatch): how far towards the next note (or the stave end) a
    /// breath mark sits, 0.8 = 80 %. OSMD sets it from `EngravingRules.BreathMarkDistance`.
    pub breath_mark_distance: f64,
    pub articulation: ArticulationCode,
    pub glyph: Glyph,
}

fn art(m: &Modifier) -> &Articulation {
    match &m.kind {
        ModifierKind::Articulation(a) => a,
        _ => panic!("not an Articulation"),
    }
}

fn art_mut(m: &mut Modifier) -> &mut Articulation {
    match &mut m.kind {
        ModifierKind::Articulation(a) => a,
        _ => panic!("not an Articulation"),
    }
}

type Rounding = fn(f64) -> f64;

fn round_to_nearest_half(math_fn: Rounding, value: f64) -> f64 {
    math_fn(value / 0.5) * 0.5
}

/// Staff and ledger lines.
fn is_within_lines(line: f64, position: Position) -> bool {
    if position == Position::Above { line <= 5.0 } else { line >= 1.0 }
}

fn get_rounding_function(line: f64, position: Position) -> Rounding {
    if is_within_lines(line, position) {
        if position == Position::Above { f64::ceil } else { f64::floor }
    } else {
        vex::js_round
    }
}

fn snap_line_to_staff(can_sit_between_lines: bool, line: f64, position: Position, offset_direction: f64) -> f64 {
    let snapped_line = round_to_nearest_half(get_rounding_function(line, position), line);
    let can_snap_to_staff_space = can_sit_between_lines && is_within_lines(snapped_line, position);
    let on_staff_line = snapped_line % 1.0 == 0.0;

    if can_snap_to_staff_space && on_staff_line {
        let half_staff_space = 0.5;
        snapped_line + (half_staff_space * -offset_direction)
    } else {
        snapped_line
    }
}

fn is_stave_note(note: &Note) -> bool {
    let category = note.get_category();
    category == "stavenotes" || category == "gracenotes"
}

fn unknown_category() -> RuntimeError {
    RuntimeError::new("UnknownCategory", "Only can get the top and bottom ys of stavenotes and tabnotes")
}

fn min_y(note: &Note) -> vex::Result<f64> {
    Ok(note.get_ys()?.iter().fold(f64::INFINITY, |a, &b| js_min(a, b)))
}

fn max_y(note: &Note) -> vex::Result<f64> {
    Ok(note.get_ys()?.iter().fold(f64::NEG_INFINITY, |a, &b| js_max(a, b)))
}

/// `note.getStemExtents()`, which both helpers call first (a TypeError without a stem).
fn stem_extents(note: &Note) -> vex::Result<StemExtents> {
    note.stem.as_ref().map(Stem::get_extents).ok_or_else(|| RuntimeError::new("TypeError", "getStemExtents: note without stem"))
}

fn get_top_y(note: &Note, stave: &Stave, text_line: f64) -> vex::Result<f64> {
    let stem_direction = note.get_stem_direction();
    let extents = stem_extents(note)?;
    if is_stave_note(note) {
        if note.has_stem() {
            Ok(if stem_direction == Stem::UP { extents.top_y } else { extents.base_y })
        } else {
            min_y(note)
        }
    } else if note.get_category() == "tabnotes" {
        if note.has_stem() && stem_direction == Stem::UP {
            Ok(extents.top_y)
        } else {
            Ok(stave.get_y_for_top_text(text_line))
        }
    } else {
        Err(unknown_category())
    }
}

fn get_bottom_y(note: &Note, stave: &Stave, text_line: f64) -> vex::Result<f64> {
    let stem_direction = note.get_stem_direction();
    let extents = stem_extents(note)?;
    if is_stave_note(note) {
        if note.has_stem() {
            Ok(if stem_direction == Stem::UP { extents.base_y } else { extents.top_y })
        } else {
            max_y(note)
        }
    } else if note.get_category() == "tabnotes" {
        if note.has_stem() && stem_direction != Stem::UP {
            Ok(extents.top_y)
        } else {
            Ok(stave.get_y_for_bottom_text(text_line))
        }
    } else {
        Err(unknown_category())
    }
}

/// `getInitialOffset(note, position)`: the top/bottom text positions already have spacing
/// applied, the note's top/bottom ys don't.
fn get_initial_offset(note: &Note, position: Position) -> f64 {
    let is_on_stem_tip = (position == Position::Above && note.get_stem_direction() == Stem::UP)
        || (position == Position::Below && note.get_stem_direction() == Stem::DOWN);

    if is_stave_note(note) {
        if note.has_stem() && is_on_stem_tip { 0.5 } else { 1.0 }
    } else if note.has_stem() && is_on_stem_tip {
        1.0
    } else {
        0.0
    }
}

impl Articulation {
    pub const CATEGORY: &'static str = "articulations";
    pub const INITIAL_OFFSET: f64 = -0.5;

    /// `Articulation.format(articulations, state)`: stacks text lines above and below.
    pub fn format(vf: &mut Vf, articulations: &[ModifierId], mc: ModifierContextId) -> bool {
        if articulations.is_empty() {
            return false;
        }

        let margin = 0.5;
        let get_increment = |vf: &Vf, a: ModifierId, line: f64, position: Position| {
            round_to_nearest_half(
                get_rounding_function(line, position),
                (art(&vf[a]).glyph.get_metrics().height / 10.0) + margin,
            )
        };

        let filtered: Vec<ModifierId> = articulations.iter().copied().filter(|&a| vf[a].get_position() == Position::Above).collect();
        for a in filtered {
            let line = vf[mc].state.top_text_line;
            vf[a].set_text_line(line);
            vf[mc].state.top_text_line += get_increment(vf, a, line, Position::Above);
        }

        let filtered: Vec<ModifierId> = articulations.iter().copied().filter(|&a| vf[a].get_position() == Position::Below).collect();
        for a in filtered {
            let line = vf[mc].state.text_line;
            vf[a].set_text_line(line);
            vf[mc].state.text_line += get_increment(vf, a, line, Position::Below);
        }

        let width = articulations[1..].iter().fold(vf[articulations[0]].get_width(), |max_width, &a| js_max(vf[a].get_width(), max_width));

        let state = &mut vf[mc].state;
        state.left_shift += width / 2.0;
        state.right_shift += width / 2.0;
        true
    }

    /// `new Articulation(type)`: `type` is a key of `Flow.articulationCodes`, or `abr` for a
    /// breath mark.
    #[allow(clippy::new_ret_no_self)]
    pub fn new(type_: &str) -> vex::Result<Modifier> {
        let element = Element::with_type("Articulation");
        let render_options = ArticulationRenderOptions { font_scale: 38.0 };
        let articulation = if type_ == "abr" {
            ArticulationCode { code: "v6c", between_lines: false }
        } else {
            *tables::articulation_codes(type_)
                .ok_or_else(|| RuntimeError::new("ArgumentError", format!("Articulation not found: {type_}")))?
        };
        let glyph = Glyph::new(articulation.code, render_options.font_scale);
        let width = glyph.get_metrics().width;

        let mut m = Modifier::from_parts(
            element,
            ModifierKind::Articulation(Box::new(Articulation {
                type_: type_.to_string(),
                render_options,
                breath_mark_distance: 0.8,
                articulation,
                glyph,
            })),
        );
        m.note = None;
        m.index = None;
        m.position = Position::Below;
        m.set_width(width);
        Ok(m)
    }

    /// `draw()`: centered over/under the note head, snapped to staff spaces.
    pub fn draw(vf: &mut Vf, id: ModifierId, ctx: &mut dyn RenderContext) -> vex::Result<()> {
        let m = &vf[id];
        let (Some(note_id), Some(index)) = (m.note, m.index) else {
            return Err(RuntimeError::new("NoAttachedNote", "Can't draw Articulation without a note and index."));
        };
        vf[id].element.set_rendered(true);

        let m = &vf[id];
        let a = art(m);
        let position = m.position;
        let text_line = m.text_line;
        let can_sit_between_lines = a.articulation.between_lines;
        let note = &vf[note_id];
        let stave = &vf[note.stave.expect("articulation.js draw: note without stave")];
        let staff_space = stave.get_spacing_between_lines();
        let is_tab = note.get_category() == "tabnotes";

        let mut x = note.get_modifier_start_xy(vf, position, index, false)?.x;
        if a.type_ == "abr" {
            let note_tick_context = note.get_tick_context().expect("articulation.js draw: breath mark note without tick context");
            let next_context = TickContext::get_next_context(vf, note_tick_context);
            let note_x = vf[note_tick_context].get_x();
            // OSMD #1548: a next context left of this one is ignored.
            let delay_x_shift = match next_context {
                Some(next) if vf[next].x > vf[note_tick_context].x => (vf[next].get_x() - note_x) * a.breath_mark_distance,
                _ => (stave.get_x() + stave.get_width() - note_x + stave.start_x) * a.breath_mark_distance,
            };
            x += delay_x_shift;
            if x > stave.end_x {
                let note_x_absolute = stave.start_x + note_x;
                x = note_x_absolute + (stave.end_x - note_x_absolute) * a.breath_mark_distance;
            }
        }
        let x_shift = m.get_x_shift();
        if vex::truthy(x_shift) {
            x += x_shift;
        }
        let should_sit_outside_staff = !can_sit_between_lines || is_tab;

        let initial_offset = get_initial_offset(note, position);

        let (mut y, origin_y) = match position {
            Position::Above => {
                let y = get_top_y(note, stave, text_line)? - ((text_line + initial_offset) * staff_space);
                (if should_sit_outside_staff { js_min(stave.get_y_for_top_text(Articulation::INITIAL_OFFSET), y) } else { y }, 1.0)
            }
            Position::Below => {
                let y = get_bottom_y(note, stave, text_line)? + ((text_line + initial_offset) * staff_space);
                (if should_sit_outside_staff { js_max(stave.get_y_for_bottom_text(Articulation::INITIAL_OFFSET), y) } else { y }, 0.0)
            }
            // `{ [ABOVE]: ..., [BELOW]: ... }[position]()` is not a function.
            _ => return Err(RuntimeError::new("TypeError", "articulation.js draw: position is neither above nor below")),
        };
        if vex::truthy(m.y_shift) {
            y += m.y_shift;
        }

        let mut centered = false;
        if !is_tab {
            let offset_direction = if position == Position::Above { -1.0 } else { 1.0 };
            let note_line = StaveNote::get_key_props(note)[index].line;
            let distance_from_note = (note.get_ys()?[index] - y) / staff_space;
            let artic_line = distance_from_note + note_line;
            let snapped_line = snap_line_to_staff(can_sit_between_lines, artic_line, position, offset_direction);

            centered = is_within_lines(snapped_line, position);

            y += (snapped_line - artic_line).abs() * staff_space * offset_direction;
        }

        let glyph = &mut art_mut(&mut vf[id]).glyph;
        glyph.set_origin(0.5, origin_y);
        if centered {
            glyph.set_origin(0.5, 0.5);
        }
        glyph.render(ctx, x, y);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapping() {
        assert_eq!(snap_line_to_staff(true, 4.2, Position::Above, -1.0), 4.5);
        assert_eq!(snap_line_to_staff(true, 3.2, Position::Above, -1.0), 3.5);
        assert_eq!(snap_line_to_staff(false, 6.3, Position::Above, -1.0), 6.5);
        assert_eq!(snap_line_to_staff(true, 0.7, Position::Below, 1.0), 0.5);
        assert_eq!(snap_line_to_staff(true, 2.0, Position::Below, 1.0), 1.5);
    }

    #[test]
    fn unknown_type_throws() {
        assert!(Articulation::new("a?").is_err());
        assert_eq!(art(&Articulation::new("abr").unwrap()).glyph.code, "v6c");
    }
}
