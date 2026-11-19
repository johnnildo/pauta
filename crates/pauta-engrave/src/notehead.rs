//! Port of `src/notehead.js` (VexFlow 1.2.93 + OSMD VexFlowPatch). Payload of
//! `NoteKind::NoteHead`: a NoteHead is a [`Note`] (it extends Note in JS, and VexFlow's own
//! tests put bare heads in voices). A StaveNote owns its heads (`StaveNote::note_heads`); those
//! are never preformatted and have no tick context, so their x is their own `x`.

use crate::boundingbox::BoundingBox;
use crate::element::{Element, ElementStyle};
use crate::glyph::Glyph;
use crate::note::{Note, NoteKind, NoteStruct};
use crate::render_context::RenderContext;
use crate::stave::Stave;
use crate::stem::Stem;
use crate::tables;
use crate::vex::{self, RuntimeError};
use crate::vf::{NoteId, StaveId, Vf};

/// The `head_options` of `new NoteHead(head_options)`. `None`/`false` is an absent key.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NoteHeadOptions {
    pub duration: String,
    pub note_type: Option<String>,
    pub displaced: bool,
    pub stem_direction: Option<f64>,
    pub custom_glyph_code: Option<String>,
    pub glyph_font_scale: Option<f64>,
    pub x_shift: Option<f64>,
    pub stem_up_x_offset: Option<f64>,
    pub stem_down_x_offset: Option<f64>,
    pub stem_up_y_shift: Option<f64>,
    pub stem_down_y_shift: Option<f64>,
    pub line: Option<f64>,
    pub x: Option<f64>,
    pub y: Option<f64>,
    pub index: Option<f64>,
    pub style: Option<ElementStyle>,
    pub slashed: Option<bool>,
}

/// The NoteHead part of a [`Note`]. `duration`, `glyph` (the head's props), `stem_direction`,
/// `x_shift` and `width` are on the Note.
#[derive(Clone, Debug, PartialEq)]
pub struct NoteHead {
    /// The JS property `notehead.id` StaveNote sets (not the Element id).
    pub id: Option<String>,
    pub index: Option<f64>,
    pub x: f64,
    pub y: f64,
    pub note_type: Option<String>,
    pub displaced: bool,
    /// NaN while `undefined`.
    pub line: f64,
    pub glyph_code: String,
    pub x_shift_ledger_rest: f64,
    pub y_shift_ledger_rest: f64,
    pub is_ledger_lined_rest: bool,
    pub custom_glyph: bool,
    pub stem_up_x_offset: f64,
    pub stem_down_x_offset: f64,
    pub stem_up_y_shift: f64,
    pub stem_down_y_shift: f64,
    pub slashed: Option<bool>,
}

fn or0(v: Option<f64>) -> f64 {
    v.filter(|&v| vex::truthy(v)).unwrap_or(0.0)
}

/// `drawSlashNoteHead(ctx, duration, x, y, stem_direction, staveSpace)`.
fn draw_slash_note_head(ctx: &mut dyn RenderContext, duration: &str, mut x: f64, y: f64, stem_direction: f64, stave_space: f64) {
    let width = tables::SLASH_NOTEHEAD_WIDTH;
    ctx.save();
    ctx.set_line_width(tables::STEM_WIDTH);

    let fill = tables::duration_to_number(duration).expect("notehead.js: bad duration") > 2.0;

    if !fill {
        x -= (tables::STEM_WIDTH / 2.0) * stem_direction;
    }

    ctx.begin_path();
    ctx.move_to(x, y + stave_space);
    ctx.line_to(x, y + 1.0);
    ctx.line_to(x + width, y - stave_space);
    ctx.line_to(x + width, y);
    ctx.line_to(x, y + stave_space);
    ctx.close_path();

    if fill {
        ctx.fill();
    } else {
        ctx.stroke();
    }

    if tables::duration_to_fraction(duration).expect("checked").equals(crate::fraction::Fraction::new(0.5, 1.0)) {
        let breve_lines = [-3.0, -1.0, width + 1.0, width + 3.0];
        for l in breve_lines {
            ctx.begin_path();
            ctx.move_to(x + l, y - 10.0);
            ctx.line_to(x + l, y + 11.0);
            ctx.stroke();
        }
    }

    ctx.restore();
}

impl NoteHead {
    pub const CATEGORY: &'static str = "notehead";

    /// `new NoteHead(head_options)`.
    #[allow(clippy::new_ret_no_self)]
    pub fn new(head_options: NoteHeadOptions) -> vex::Result<Note> {
        let placeholder = NoteKind::NoteHead(Box::new(NoteHead {
            id: None,
            index: None,
            x: 0.0,
            y: 0.0,
            note_type: None,
            displaced: false,
            line: f64::NAN,
            glyph_code: String::new(),
            x_shift_ledger_rest: 0.0,
            y_shift_ledger_rest: 0.0,
            is_ledger_lined_rest: false,
            custom_glyph: false,
            stem_up_x_offset: 0.0,
            stem_down_x_offset: 0.0,
            stem_up_y_shift: 0.0,
            stem_down_y_shift: 0.0,
            slashed: None,
        }));
        let note_struct = NoteStruct { duration: head_options.duration.clone(), ..NoteStruct::default() };
        let mut note = Note::new_base(&note_struct, "NoteHead", placeholder)?;

        let x_shift = or0(head_options.x_shift);
        note.x_shift = x_shift;
        let mut h = NoteHead {
            id: None,
            index: head_options.index,
            x: or0(head_options.x) + x_shift,
            y: or0(head_options.y),
            note_type: head_options.note_type.clone(),
            displaced: head_options.displaced,
            line: head_options.line.unwrap_or(f64::NAN),
            glyph_code: String::new(),
            x_shift_ledger_rest: 0.0,
            y_shift_ledger_rest: 0.0,
            is_ledger_lined_rest: false,
            custom_glyph: false,
            stem_up_x_offset: 0.0,
            stem_down_x_offset: 0.0,
            stem_up_y_shift: 0.0,
            stem_down_y_shift: 0.0,
            slashed: head_options.slashed,
        };
        note.duration = head_options.duration.clone();
        note.stem_direction = head_options.stem_direction.filter(|&d| vex::truthy(d)).unwrap_or(Stem::UP);

        let glyph = tables::get_glyph_props(&note.duration, h.note_type.as_deref())?.ok_or_else(|| {
            RuntimeError::new(
                "BadArguments",
                format!("No glyph found for duration '{}' and type '{}'", note.duration, h.note_type.as_deref().unwrap_or("undefined")),
            )
        })?;
        h.glyph_code = glyph.code_head.unwrap_or("").to_string();

        let mut custom_glyph_code = head_options.custom_glyph_code.clone();
        if glyph.rest && (h.line > 5.0 || h.line < 0.0) {
            h.is_ledger_lined_rest = true;
            if note.duration == "h" {
                custom_glyph_code = Some("rhl".to_string());
                h.x_shift_ledger_rest -= 4.0;
            } else if note.duration == "w" {
                custom_glyph_code = Some("rwl".to_string());
                h.x_shift_ledger_rest -= 4.0;
                h.y_shift_ledger_rest = -5.0;
            }
        }
        if let Some(code) = custom_glyph_code.filter(|c| !c.is_empty()) {
            h.custom_glyph = true;
            h.glyph_code = code;
            h.stem_up_x_offset = or0(head_options.stem_up_x_offset);
            h.stem_down_x_offset = or0(head_options.stem_down_x_offset);
            // VexFlowPatch: stem_up_y_shift / stem_down_y_shift shift the head itself.
            h.stem_up_y_shift = or0(head_options.stem_up_y_shift);
            h.stem_down_y_shift = or0(head_options.stem_down_y_shift);
        }

        note.element.style = head_options.style.clone();

        note.render_options.glyph_font_scale =
            Some(head_options.glyph_font_scale.filter(|&s| vex::truthy(s)).unwrap_or(tables::DEFAULT_NOTATION_FONT_SCALE));
        note.render_options.stroke_px = 3.0;

        let width = glyph.get_width(note.render_options.glyph_font_scale);
        note.glyph = Some(glyph);
        note.kind = NoteKind::NoteHead(Box::new(h));
        note.set_width(width);
        Ok(note)
    }

    pub fn head(note: &Note) -> &NoteHead {
        match &note.kind {
            NoteKind::NoteHead(h) => h,
            _ => panic!("not a NoteHead"),
        }
    }

    pub fn head_mut(note: &mut Note) -> &mut NoteHead {
        match &mut note.kind {
            NoteKind::NoteHead(h) => h,
            _ => panic!("not a NoteHead"),
        }
    }

    pub fn is_displaced(&self) -> bool {
        self.displaced
    }

    pub fn set_x(&mut self, x: f64) -> &mut Self {
        self.x = x;
        self
    }

    pub fn get_y(&self) -> f64 {
        self.y
    }

    pub fn set_y(&mut self, y: f64) -> &mut Self {
        self.y = y;
        self
    }

    pub fn get_line(&self) -> f64 {
        self.line
    }

    pub fn set_line(&mut self, line: f64) -> &mut Self {
        self.line = line;
        self
    }

    /// `getAbsoluteX()`: the head's own x until it is preformatted, then the tick context's
    /// (which needs `vf`); plus the displacement.
    pub fn get_absolute_x(note: &Note, vf: Option<&Vf>) -> f64 {
        let h = NoteHead::head(note);
        let x = if !note.pre_formatted {
            h.x
        } else {
            note.get_absolute_x_base(vf.expect("NoTickContext: a StaveNote's note head has no tick context"))
        };
        let displacement_stem_adjustment = Stem::WIDTH / 2.0;
        x + if h.displaced { (note.width - displacement_stem_adjustment) * note.stem_direction } else { 0.0 }
    }

    /// `getBoundingBox()`.
    pub fn get_bounding_box(note: &Note, vf: &Vf) -> BoundingBox {
        assert!(note.pre_formatted, "UnformattedNote: Can't call getBoundingBox on an unformatted note.");
        let stave = &vf[note.stave.expect("notehead.js getBoundingBox: no stave")];
        let spacing = stave.get_spacing_between_lines();
        let half_spacing = spacing / 2.0;
        let min_y = NoteHead::head(note).y - half_spacing;
        BoundingBox::new(NoteHead::get_absolute_x(note, Some(vf)), min_y, note.width, spacing)
    }

    /// `setStave(stave)`: y from the head's line.
    pub fn set_stave(note: &mut Note, stave_id: StaveId, stave: &Stave) {
        let line = NoteHead::head(note).line;
        note.stave = Some(stave_id);
        NoteHead::head_mut(note).set_y(stave.get_y_for_note(line));
    }

    /// `preFormat()`.
    pub fn pre_format(vf: &mut Vf, id: NoteId) {
        if vf[id].pre_formatted {
            return;
        }
        let note = &mut vf[id];
        let width = note.width + note.extra_left_px + note.extra_right_px;
        note.set_width(width);
        Note::set_pre_formatted(vf, id, true);
    }

    /// `draw()`, given `getAbsoluteX()` (computed by the caller, which may hold the arena).
    pub fn draw(note: &mut Note, stave: Option<&Stave>, abs_x: f64, ctx: &mut dyn RenderContext) {
        note.element.set_rendered(true);
        let stem_direction = note.stem_direction;
        let glyph_font_scale = note.render_options.glyph_font_scale.unwrap_or(f64::NAN);
        let style = note.element.style.clone();
        let duration = note.duration.clone();
        let h = NoteHead::head(note);

        let mut head_x = abs_x;
        let mut y = h.y;
        if h.custom_glyph {
            head_x += h.x_shift_ledger_rest;
            if stem_direction == Stem::UP {
                head_x += h.stem_up_x_offset;
                // VexFlowPatch: shift the head independent of the stem length.
                y += h.stem_up_y_shift;
            } else if stem_direction == Stem::DOWN {
                head_x += h.stem_down_x_offset;
                y += h.stem_down_y_shift;
            }
            y += h.y_shift_ledger_rest;
        }

        if style.is_some() {
            Element::apply_style(ctx, style.as_ref());
        }

        if h.note_type.as_deref() == Some("s") {
            let stave_space = stave.expect("notehead.js draw: no stave").get_spacing_between_lines();
            draw_slash_note_head(ctx, &duration, head_x, y, stem_direction, stave_space);
        } else {
            Glyph::render_glyph(ctx, head_x, y, glyph_font_scale, &h.glyph_code);
        }

        if style.is_some() {
            Element::restore_style(ctx, style.as_ref());
        }
    }
}
