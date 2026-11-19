//! Port of `src/frethandfinger.js` (VexFlow 1.2.93 + OSMD VexFlowPatch). Payload of
//! `ModifierKind::FretHandFinger`: a fingering number beside a note head.

use crate::modifier::{Modifier, ModifierFont, ModifierKind, Position};
use crate::render_context::RenderContext;
use crate::stavenote::StaveNote;
use crate::vex::{self, RuntimeError};
use crate::vf::{ModifierContextId, ModifierId, NoteId, Vf};

/// The FretHandFinger part of a [`Modifier`].
#[derive(Clone, Debug, PartialEq)]
pub struct FretHandFinger {
    /// Drawn with `'' + finger`.
    pub finger: String,
    pub x_offset: f64,
    pub y_offset: f64,
    pub font: ModifierFont,
}

fn fhf(m: &Modifier) -> &FretHandFinger {
    match &m.kind {
        ModifierKind::FretHandFinger(f) => f,
        _ => panic!("not a FretHandFinger"),
    }
}

fn fhf_mut(m: &mut Modifier) -> &mut FretHandFinger {
    match &mut m.kind {
        ModifierKind::FretHandFinger(f) => f,
        _ => panic!("not a FretHandFinger"),
    }
}

struct NumInfo {
    note: NoteId,
    num: ModifierId,
    pos: Position,
    line: f64,
    shift_l: f64,
    shift_r: f64,
}

impl FretHandFinger {
    pub const CATEGORY: &'static str = "frethandfinger";

    /// `FretHandFinger.format(nums, state)`.
    pub fn format(vf: &mut Vf, nums: &[ModifierId], mc: ModifierContextId) -> bool {
        let left_shift = vf[mc].state.left_shift;
        let right_shift = vf[mc].state.right_shift;
        let num_spacing = 1.0;

        if nums.is_empty() {
            return false;
        }

        let mut nums_list: Vec<NumInfo> = Vec::new();
        let mut prev_note: Option<NoteId> = None;
        let mut shift_left = 0.0;
        let mut shift_right = 0.0;

        for &num in nums {
            let note_id = vf[num].get_note().expect("frethandfinger.js format: fingering without note");
            let note = &vf[note_id];
            let pos = vf[num].get_position();
            let props = &StaveNote::get_key_props(note)[vf[num].get_index().expect("fingering index")];
            if prev_note != Some(note_id) {
                for props_tmp in StaveNote::get_key_props(note).iter().take(StaveNote::get_keys(note).len()) {
                    if left_shift == 0.0 {
                        shift_left = if props_tmp.displaced { note.get_extra_left_px() } else { shift_left };
                    }
                    if right_shift == 0.0 {
                        shift_right = if props_tmp.displaced { note.get_extra_right_px() } else { shift_right };
                    }
                }
                prev_note = Some(note_id);
            }

            nums_list.push(NumInfo { note: note_id, num, pos, line: props.line, shift_l: shift_left, shift_r: shift_right });
        }

        nums_list.sort_by(|a, b| (b.line - a.line).partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal));

        let mut num_shift_l = 0.0;
        let mut num_shift_r = 0.0;
        let mut x_width_l = 0.0;
        let mut x_width_r = 0.0;
        let mut last_line: Option<f64> = None;
        let mut last_note: Option<NoteId> = None;

        for info in &nums_list {
            let NumInfo { note, num, pos, line, shift_l, shift_r } = *info;

            // Reset the position of the string number every line.
            if Some(line) != last_line || Some(note) != last_note {
                num_shift_l = left_shift + shift_l;
                num_shift_r = right_shift + shift_r;
            }

            let num_width = vf[num].get_width() + num_spacing;
            if pos == Position::Left {
                vf[num].set_x_shift(left_shift + num_shift_l);
                let num_shift = left_shift + num_width;
                x_width_l = if num_shift > x_width_l { num_shift } else { x_width_l };
            } else if pos == Position::Right {
                vf[num].set_x_shift(num_shift_r);
                let num_shift = shift_right + num_width;
                x_width_r = if num_shift > x_width_r { num_shift } else { x_width_r };
            }
            last_line = Some(line);
            last_note = Some(note);
        }

        let state = &mut vf[mc].state;
        state.left_shift += x_width_l;
        state.right_shift += x_width_r;
        true
    }

    /// `new FretHandFinger(number)`.
    #[allow(clippy::new_ret_no_self)]
    pub fn new(number: &str) -> Modifier {
        let mut m = Modifier::new_base(
            "FretHandFinger",
            ModifierKind::FretHandFinger(Box::new(FretHandFinger {
                finger: number.to_string(),
                x_offset: 0.0,
                y_offset: 0.0,
                font: ModifierFont::new("sans-serif", 9.0, Some("bold")),
            })),
        );
        m.note = None;
        m.index = None;
        m.width = 7.0;
        m.position = Position::Left;
        m.x_shift = 0.0;
        m.y_shift = 0.0;
        m
    }

    pub fn set_fret_hand_finger(m: &mut Modifier, number: &str) {
        fhf_mut(m).finger = number.to_string();
    }

    pub fn set_offset_x(m: &mut Modifier, x: f64) {
        fhf_mut(m).x_offset = x;
    }

    pub fn set_offset_y(m: &mut Modifier, y: f64) {
        fhf_mut(m).y_offset = y;
    }

    /// `draw()`.
    pub fn draw(vf: &mut Vf, id: ModifierId, ctx: &mut dyn RenderContext) -> vex::Result<()> {
        let m = &vf[id];
        let (Some(note_id), Some(index)) = (m.note, m.index) else {
            return Err(RuntimeError::new("NoAttachedNote", "Can't draw string number without a note and index."));
        };
        vf[id].element.set_rendered(true);

        let m = &vf[id];
        let f = fhf(m);
        let start = vf[note_id].get_modifier_start_xy(vf, m.position, index, false)?;
        let mut dot_x = start.x + m.x_shift + f.x_offset;
        let mut dot_y = start.y + m.y_shift + f.y_offset + 5.0;

        match m.position {
            Position::Above => {
                dot_x -= 4.0;
                dot_y -= 12.0;
            }
            Position::Below => {
                dot_x -= 2.0;
                dot_y += 10.0;
            }
            Position::Left => dot_x -= m.width,
            Position::Right => dot_x += 1.0,
        }

        ctx.save();
        ctx.set_font(&f.font.family, f.font.size, f.font.weight.as_deref());
        ctx.fill_text(&f.finger, dot_x, dot_y);
        ctx.restore();
        Ok(())
    }
}
