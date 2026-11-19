//! Port of `src/annotation.js` (VexFlow 1.2.93 + OSMD VexFlowPatch). Payload of
//! `ModifierKind::Annotation`.
//!
//! `setJustification` / `setVerticalJustification` with an unknown string store `undefined` in
//! JS, which `draw` treats like `CENTER_STEM` (its `else` branches); the port stores
//! `CenterStem`.

use crate::boundingbox::{js_max, js_min};
use crate::modifier::{Modifier, ModifierFont, ModifierKind, Position};
use crate::render_context::RenderContext;
use crate::tables;
use crate::vex::{self, RuntimeError};
use crate::vf::{ModifierContextId, ModifierId, Vf};

/// `Annotation.Justify`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum Justify {
    Left = 1,
    Center = 2,
    Right = 3,
    CenterStem = 4,
}

impl Justify {
    /// `Annotation.JustifyString[s]`.
    pub fn from_string(s: &str) -> Option<Justify> {
        match s {
            "left" => Some(Justify::Left),
            "right" => Some(Justify::Right),
            "center" => Some(Justify::Center),
            "centerStem" => Some(Justify::CenterStem),
            _ => None,
        }
    }
}

/// `Annotation.VerticalJustify`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum VerticalJustify {
    Top = 1,
    Center = 2,
    Bottom = 3,
    CenterStem = 4,
}

impl VerticalJustify {
    /// `Annotation.VerticalJustifyString[s]`.
    pub fn from_string(s: &str) -> Option<VerticalJustify> {
        match s {
            "above" | "top" => Some(VerticalJustify::Top),
            "below" | "bottom" => Some(VerticalJustify::Bottom),
            "center" => Some(VerticalJustify::Center),
            "centerStem" => Some(VerticalJustify::CenterStem),
            _ => None,
        }
    }
}

/// The Annotation part of a [`Modifier`].
#[derive(Clone, Debug, PartialEq)]
pub struct Annotation {
    pub text: String,
    pub justification: Justify,
    /// `vert_justification`.
    pub vert_justification: VerticalJustify,
    pub font: ModifierFont,
}

fn ann(m: &Modifier) -> &Annotation {
    match &m.kind {
        ModifierKind::Annotation(a) => a,
        _ => panic!("not an Annotation"),
    }
}

fn ann_mut(m: &mut Modifier) -> &mut Annotation {
    match &mut m.kind {
        ModifierKind::Annotation(a) => a,
        _ => panic!("not an Annotation"),
    }
}

impl Annotation {
    pub const CATEGORY: &'static str = "annotations";

    /// `Annotation.format(annotations, state)`: one text line each, above or below.
    pub fn format(vf: &mut Vf, annotations: &[ModifierId], mc: ModifierContextId) -> bool {
        if annotations.is_empty() {
            return false;
        }

        let mut width = 0.0;
        for &a in annotations {
            width = js_max(vf[a].get_width(), width);
            if vf[a].get_position() == Position::Above {
                let line = vf[mc].state.top_text_line;
                vf[a].set_text_line(line);
                vf[mc].state.top_text_line += 1.0;
            } else {
                let line = vf[mc].state.text_line;
                vf[a].set_text_line(line);
                vf[mc].state.text_line += 1.0;
            }
        }

        let state = &mut vf[mc].state;
        state.left_shift += width / 2.0;
        state.right_shift += width / 2.0;
        true
    }

    /// `new Annotation(text)`: width from `Flow.textWidth`.
    #[allow(clippy::new_ret_no_self)]
    pub fn new(text: &str) -> Modifier {
        let mut m = Modifier::new_base(
            "Annotation",
            ModifierKind::Annotation(Box::new(Annotation {
                text: text.to_string(),
                justification: Justify::Center,
                vert_justification: VerticalJustify::Top,
                font: ModifierFont::new("Arial", 10.0, Some("")),
            })),
        );
        m.note = None;
        m.index = None;
        m.set_width(tables::text_width(text));
        m
    }

    /// `setFont(family, size, weight)`.
    pub fn set_font(m: &mut Modifier, family: &str, size: f64, weight: Option<&str>) {
        ann_mut(m).font = ModifierFont::new(family, size, weight);
    }

    /// `setVerticalJustification(just)`.
    pub fn set_vertical_justification(m: &mut Modifier, just: VerticalJustify) {
        ann_mut(m).vert_justification = just;
    }

    /// `setVerticalJustification("below")`.
    pub fn set_vertical_justification_str(m: &mut Modifier, just: &str) {
        Annotation::set_vertical_justification(m, VerticalJustify::from_string(just).unwrap_or(VerticalJustify::CenterStem));
    }

    pub fn get_justification(m: &Modifier) -> Justify {
        ann(m).justification
    }

    /// `setJustification(just)`.
    pub fn set_justification(m: &mut Modifier, just: Justify) {
        ann_mut(m).justification = just;
    }

    /// `setJustification("left")`.
    pub fn set_justification_str(m: &mut Modifier, just: &str) {
        Annotation::set_justification(m, Justify::from_string(just).unwrap_or(Justify::CenterStem));
    }

    /// `draw()`: the text beside the note.
    pub fn draw(vf: &mut Vf, id: ModifierId, ctx: &mut dyn RenderContext) -> vex::Result<()> {
        let Some(note_id) = vf[id].note else {
            return Err(RuntimeError::new("NoNoteForAnnotation", "Can't draw text annotation without an attached note."));
        };
        vf[id].element.set_rendered(true);

        let m = &vf[id];
        let a = ann(m);
        let text_line = m.text_line;
        let note = &vf[note_id];
        // `getModifierStartXY(ABOVE, this.index)`: a null index only spoils `y`, which is unused.
        let start = note.get_modifier_start_xy(vf, Position::Above, m.index.unwrap_or(usize::MAX), false)?;

        ctx.save();
        ctx.set_font(&a.font.family, a.font.size, a.font.weight.as_deref());
        let text_width = ctx.measure_text(&a.text).width;

        // The text height is estimated as the width of an 'm' (no text height in canvas or SVG).
        let text_height = ctx.measure_text("m").width;

        let x = match a.justification {
            Justify::Left => start.x,
            Justify::Right => start.x - text_width,
            Justify::Center => start.x - text_width / 2.0,
            Justify::CenterStem => note.get_stem_x(vf) - text_width / 2.0,
        };

        let has_stem = note.has_stem();
        let stave = &vf[note.stave.expect("annotation.js draw: note without stave")];

        let stem = if has_stem {
            Some((note.get_stem().expect("annotation.js draw: note without stem").get_extents(), stave.get_spacing_between_lines()))
        } else {
            None
        };

        let y = match a.vert_justification {
            VerticalJustify::Bottom => {
                // The text's origin is its bottom-left: compensate for its height.
                let mut y = stave.get_y_for_bottom_text(text_line + tables::TEXT_HEIGHT_OFFSET_HACK);
                if let Some((stem_ext, spacing)) = stem {
                    let stem_base = if note.get_stem_direction() == 1.0 { stem_ext.base_y } else { stem_ext.top_y };
                    y = js_max(y, stem_base + (spacing * (text_line + 2.0)));
                }
                y
            }
            VerticalJustify::Center => {
                let yt = note.get_y_for_top_text(vf, text_line) - 1.0;
                let yb = stave.get_y_for_bottom_text(text_line);
                yt + (yb - yt) / 2.0 + text_height / 2.0
            }
            VerticalJustify::Top => {
                let mut y = js_min(stave.get_y_for_top_text(text_line), note.get_ys()?[0] - 10.0);
                if let Some((stem_ext, spacing)) = stem {
                    y = js_min(y, (stem_ext.top_y - 5.0) - (spacing * text_line));
                }
                y
            }
            VerticalJustify::CenterStem => {
                let extents = note.get_stem_extents();
                extents.top_y + (extents.base_y - extents.top_y) / 2.0 + text_height / 2.0
            }
        };

        ctx.fill_text(&a.text, x, y);
        ctx.restore();
        Ok(())
    }
}
