//! Port of `src/stringnumber.js` (VexFlow 1.2.93 + OSMD VexFlowPatch). Payload of
//! `ModifierKind::StringNumber`: a circled string number beside a note, optionally with a dashed
//! extension to `last_note`. OSMD also uses it for fingerings above/below the staff, and with
//! `radius = 0` for classical string numbers.

use crate::modifier::{Modifier, ModifierFont, ModifierKind, Position};
use crate::render_context::RenderContext;
use crate::renderer::{LineEndType, Renderer};
use crate::stavenote::StaveNote;
use crate::vex::{self, RuntimeError};
use crate::vf::{ModifierContextId, ModifierId, NoteId, Vf};

/// The StringNumber part of a [`Modifier`].
#[derive(Clone, Debug, PartialEq)]
pub struct StringNumber {
    pub last_note: Option<NoteId>,
    /// `string_number`: drawn with `'' + number`.
    pub string_number: String,
    pub x_offset: f64,
    pub y_offset: f64,
    /// Dashed (or else solid) extension line.
    pub dashed: bool,
    pub leg: LineEndType,
    pub radius: f64,
    pub font: ModifierFont,
}

fn sn(m: &Modifier) -> &StringNumber {
    match &m.kind {
        ModifierKind::StringNumber(s) => s,
        _ => panic!("not a StringNumber"),
    }
}

fn sn_mut(m: &mut Modifier) -> &mut StringNumber {
    match &mut m.kind {
        ModifierKind::StringNumber(s) => s,
        _ => panic!("not a StringNumber"),
    }
}

struct NumInfo {
    pos: Position,
    note: NoteId,
    num: ModifierId,
    line: f64,
    shift_r: f64,
}

impl StringNumber {
    pub const CATEGORY: &'static str = "stringnumber";

    /// `StringNumber.format(nums, state)`. (Its two nested loops share `i`, so they run once.)
    pub fn format(vf: &mut Vf, nums: &[ModifierId], mc: ModifierContextId) -> bool {
        let left_shift = vf[mc].state.left_shift;
        let right_shift = vf[mc].state.right_shift;
        let num_spacing = 1.0;

        if nums.is_empty() {
            return true;
        }

        let mut nums_list: Vec<NumInfo> = Vec::new();
        let mut prev_note: Option<NoteId> = None;
        let mut shift_left = 0.0;
        let mut shift_right = 0.0;

        for &num in nums {
            let note_id = vf[num].get_note().expect("stringnumber.js format: string number without note");
            let note = &vf[note_id];
            let pos = vf[num].get_position();
            let props = &StaveNote::get_key_props(note)[vf[num].get_index().expect("string number index")];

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

            nums_list.push(NumInfo { pos, note: note_id, num, line: props.line, shift_r: shift_right });
        }

        nums_list.sort_by(|a, b| (b.line - a.line).partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal));

        let mut num_shift_r = 0.0;
        let mut x_width_l = 0.0;
        let mut x_width_r = 0.0;
        let mut last_line: Option<f64> = None;
        let mut last_note: Option<NoteId> = None;
        for info in &nums_list {
            let mut num_shift = 0.0;
            let NumInfo { pos, note, num, line, shift_r } = *info;

            // Reset the position of the string number every line.
            if Some(line) != last_line || Some(note) != last_note {
                num_shift_r = right_shift + shift_r;
            }

            let num_width = vf[num].get_width() + num_spacing;
            if pos == Position::Left {
                vf[num].set_x_shift(left_shift);
                num_shift = shift_left + num_width;
                x_width_l = if num_shift > x_width_l { num_shift } else { x_width_l };
            } else if pos == Position::Right {
                vf[num].set_x_shift(num_shift_r);
                num_shift += num_width;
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

    /// `new StringNumber(number)`.
    #[allow(clippy::new_ret_no_self)]
    pub fn new(number: &str) -> Modifier {
        let mut m = Modifier::new_base(
            "StringNumber",
            ModifierKind::StringNumber(Box::new(StringNumber {
                last_note: None,
                string_number: number.to_string(),
                x_offset: 0.0,
                y_offset: 0.0,
                dashed: true,
                leg: LineEndType::None,
                radius: 8.0,
                font: ModifierFont::new("sans-serif", 10.0, Some("bold")),
            })),
        );
        m.note = None;
        m.index = None;
        m.set_width(20.0);
        m.position = Position::Above;
        m.x_shift = 0.0;
        m.y_shift = 0.0;
        m
    }

    pub fn set_line_end_type(m: &mut Modifier, leg: LineEndType) {
        sn_mut(m).leg = leg;
    }

    pub fn set_string_number(m: &mut Modifier, number: &str) {
        sn_mut(m).string_number = number.to_string();
    }

    pub fn set_offset_x(m: &mut Modifier, x: f64) {
        sn_mut(m).x_offset = x;
    }

    pub fn set_offset_y(m: &mut Modifier, y: f64) {
        sn_mut(m).y_offset = y;
    }

    pub fn set_last_note(m: &mut Modifier, note: Option<NoteId>) {
        sn_mut(m).last_note = note;
    }

    pub fn set_dashed(m: &mut Modifier, dashed: bool) {
        sn_mut(m).dashed = dashed;
    }

    pub fn set_radius(m: &mut Modifier, radius: f64) {
        sn_mut(m).radius = radius;
    }

    /// `draw()`.
    pub fn draw(vf: &mut Vf, id: ModifierId, ctx: &mut dyn RenderContext) -> vex::Result<()> {
        let m = &vf[id];
        let (Some(note_id), Some(index)) = (m.note, m.index) else {
            return Err(RuntimeError::new("NoAttachedNote", "Can't draw string number without a note and index."));
        };
        vf[id].element.set_rendered(true);

        let m = &vf[id];
        let s = sn(m);
        let note = &vf[note_id];
        let line_space = vf[note.stave.expect("stringnumber.js draw: note without stave")].options.spacing_between_lines_px;

        let start = note.get_modifier_start_xy(vf, m.position, index, false)?;
        let mut dot_x = start.x + m.x_shift + s.x_offset;
        let mut dot_y = start.y + m.y_shift + s.y_offset;

        match m.position {
            Position::Above | Position::Below => {
                let stem_ext = note.get_stem_extents();
                let mut top = stem_ext.top_y;
                let mut bottom = stem_ext.base_y + 2.0;

                if note.stem_direction == StaveNote::STEM_DOWN {
                    top = stem_ext.base_y;
                    bottom = stem_ext.top_y - 2.0;
                }

                if m.position == Position::Above {
                    dot_y = if note.has_stem() { top - (line_space * 1.75) } else { start.y - (line_space * 1.75) };
                } else {
                    dot_y = if note.has_stem() { bottom + (line_space * 1.5) } else { start.y + (line_space * 1.75) };
                }

                dot_y += m.y_shift + s.y_offset;
            }
            Position::Left => dot_x -= (s.radius / 2.0) + 5.0,
            Position::Right => dot_x += (s.radius / 2.0) + 6.0,
        }

        ctx.save();
        ctx.begin_path();
        ctx.arc(dot_x, dot_y, s.radius, 0.0, std::f64::consts::PI * 2.0, false);
        ctx.assign_line_width(1.5);
        ctx.stroke();
        ctx.set_font(&s.font.family, s.font.size, s.font.weight.as_deref());
        let x = dot_x - ctx.measure_text(&s.string_number).width / 2.0;
        ctx.fill_text(&s.string_number, x, dot_y + 4.5);

        if let Some(last_note) = s.last_note {
            let end = vf[last_note].get_stem_x(vf) - note.get_x(vf) + 5.0;
            ctx.assign_stroke_style("#000000");
            ctx.assign_line_cap("round");
            ctx.assign_line_width(0.6);
            let pattern: &[f64] = if s.dashed { &[3.0, 3.0] } else { &[3.0, 0.0] };
            Renderer::draw_dashed_line(ctx, dot_x + 10.0, dot_y, dot_x + end, dot_y, pattern);

            let len = match s.leg {
                LineEndType::Up => Some(-10.0),
                LineEndType::Down => Some(10.0),
                LineEndType::None => None,
            };
            if let Some(len) = len {
                Renderer::draw_dashed_line(ctx, dot_x + end, dot_y, dot_x + end, dot_y + len, pattern);
            }
        }

        ctx.restore();
        Ok(())
    }
}
