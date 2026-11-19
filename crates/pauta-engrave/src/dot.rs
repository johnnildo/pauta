//! Port of `src/dot.js` (VexFlow 1.2.93 + OSMD VexFlowPatch). Payload of `ModifierKind::Dot`.

use crate::modifier::{Modifier, ModifierKind, Position};
use crate::note::NoteKind;
use crate::render_context::RenderContext;
use crate::stavenote::StaveNote;
use crate::vex::{self, RuntimeError};
use crate::vf::{ModifierContextId, ModifierId, NoteId, Vf};

/// The Dot part of a [`Modifier`].
#[derive(Clone, Debug, PartialEq)]
pub struct Dot {
    pub radius: f64,
    /// `dot_shiftY`.
    pub dot_shift_y: f64,
}

fn dot(m: &Modifier) -> &Dot {
    match &m.kind {
        ModifierKind::Dot(d) => d,
        _ => panic!("not a Dot"),
    }
}

fn dot_mut(m: &mut Modifier) -> &mut Dot {
    match &mut m.kind {
        ModifierKind::Dot(d) => d,
        _ => panic!("not a Dot"),
    }
}

struct DotInfo {
    line: f64,
    note: NoteId,
    note_id: String,
    dot: ModifierId,
}

impl Dot {
    pub const CATEGORY: &'static str = "dots";

    /// `Dot.format(dots, state)`: right of the notes, in columns per line.
    pub fn format(vf: &mut Vf, dots: &[ModifierId], mc: ModifierContextId) -> bool {
        let right_shift = vf[mc].state.right_shift;
        let dot_spacing = 1.0;

        if dots.is_empty() {
            return false;
        }

        let mut dot_list: Vec<DotInfo> = Vec::new();
        let mut max_shift_map: Vec<(String, f64)> = Vec::new();
        for &d in dots {
            let note_id = vf[d].get_note().expect("dot.js format: dot without note");
            let note = &vf[note_id];

            let (line, shift) = if let NoteKind::Stave(_) = note.kind {
                let props = &StaveNote::get_key_props(note)[vf[d].get_index().expect("dot index")];
                (props.line, if props.displaced { note.get_extra_right_px() } else { 0.0 })
            } else {
                // A TabNote: shim key props for dot placement.
                (0.5, 0.0)
            };

            let id = note.element.attrs.id.clone();
            dot_list.push(DotInfo { line, note: note_id, note_id: id.clone(), dot: d });
            match max_shift_map.iter_mut().find(|(k, _)| *k == id) {
                Some((_, v)) => {
                    let cur = if vex::truthy(*v) { *v } else { shift };
                    *v = crate::boundingbox::js_max(cur, shift);
                }
                None => max_shift_map.push((id, crate::boundingbox::js_max(shift, shift))),
            }
        }

        dot_list.sort_by(|a, b| (b.line - a.line).partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal));

        let mut dot_shift = right_shift;
        let mut x_width = 0.0;
        let mut last_line: Option<f64> = None;
        let mut last_note: Option<NoteId> = None;
        let mut prev_dotted_space: Option<f64> = None;
        let mut half_shift_y = 0.0;

        for info in &dot_list {
            let DotInfo { dot: d, note, ref note_id, line } = *info;

            if Some(line) != last_line || Some(note) != last_note {
                dot_shift = max_shift_map.iter().find(|(k, _)| k == note_id).map_or(f64::NAN, |(_, v)| *v);
            }

            let is_rest = vf[note].is_rest();
            if !is_rest && Some(line) != last_line {
                if (line % 1.0).abs() == 0.5 {
                    half_shift_y = 0.0;
                } else {
                    half_shift_y = 0.5;
                    let last_is_note = last_note.is_some_and(|n| !vf[n].is_rest());
                    if (last_is_note && last_line.is_some_and(|l| l - line == 0.5))
                        || prev_dotted_space == Some(line + half_shift_y)
                    {
                        half_shift_y = -0.5;
                    }
                }
            }

            let dm = dot_mut(&mut vf[d]);
            if is_rest {
                dm.dot_shift_y += -half_shift_y;
            } else {
                dm.dot_shift_y = -half_shift_y;
            }
            prev_dotted_space = Some(line + half_shift_y);

            vf[d].set_x_shift(dot_shift);
            dot_shift += vf[d].get_width() + dot_spacing;
            x_width = if dot_shift > x_width { dot_shift } else { x_width };
            last_line = Some(line);
            last_note = Some(note);
        }

        vf[mc].state.right_shift += x_width;
        true
    }

    /// `new Dot()`.
    #[allow(clippy::new_ret_no_self)]
    pub fn new() -> Modifier {
        let mut m = Modifier::new_base("Dot", ModifierKind::Dot(Box::new(Dot { radius: 2.0, dot_shift_y: 0.0 })));
        m.note = None;
        m.index = None;
        m.position = Position::Right;
        m.set_width(5.0);
        m
    }

    /// `setNote(note)`: smaller dots on grace notes.
    pub fn set_note(m: &mut Modifier, note: NoteId, note_category: &str) {
        m.note = Some(note);
        if note_category == "gracenotes" {
            dot_mut(m).radius *= 0.50;
            m.set_width(3.0);
        }
    }

    pub fn set_dot_shift_y(m: &mut Modifier, y: f64) {
        dot_mut(m).dot_shift_y = y;
    }

    pub fn get_dot_shift_y(m: &Modifier) -> f64 {
        dot(m).dot_shift_y
    }

    /// `draw()`.
    pub fn draw(vf: &mut Vf, id: ModifierId, ctx: &mut dyn RenderContext) -> vex::Result<()> {
        vf[id].element.set_rendered(true);
        let m = &vf[id];
        let (Some(note_id), Some(index)) = (m.note, m.index) else {
            return Err(RuntimeError::new("NoAttachedNote", "Can't draw dot without a note and index."));
        };
        let note = &vf[note_id];
        let line_space = vf[note.stave.expect("dot.js draw: note without stave")].options.spacing_between_lines_px;

        let mut start = note.get_modifier_start_xy(vf, m.position, index, true)?;

        if note.get_category() == "tabnotes" {
            start.y = note.get_stem_extents().base_y;
        }

        let d = dot(m);
        let x = (start.x + m.x_shift) + m.width - d.radius;
        let y = start.y + m.y_shift + (d.dot_shift_y * line_space);

        ctx.begin_path();
        ctx.arc(x, y, d.radius, 0.0, std::f64::consts::PI * 2.0, false);
        ctx.fill();
        Ok(())
    }
}
