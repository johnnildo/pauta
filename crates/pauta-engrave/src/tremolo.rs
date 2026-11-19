//! Port of `src/tremolo.js` (VexFlow 1.2.93 + OSMD VexFlowPatch). Payload of
//! `ModifierKind::Tremolo`. The patch adds `y_spacing_scale` and `extra_stroke_scale` (OSMD sets
//! them from `EngravingRules.TremoloYSpacingScale` / `TremoloStrokeScale`).
//!
//! The constructor sets `position = Modifier.Position.CENTER`, which is `undefined` in 1.2.93,
//! so `getModifierStartXY` adds no offset. The port leaves `Modifier::position` at its default and
//! `draw` computes the start point without a position (DIVERGENCE: `setPosition` on a Tremolo is
//! ignored; nothing calls it).

use crate::gracenote::GraceNote;
use crate::glyph::Glyph;
use crate::modifier::{Modifier, ModifierFont, ModifierKind};
use crate::note::{Note, NoteKind, Point};
use crate::render_context::RenderContext;
use crate::vex::{self, RuntimeError};
use crate::vf::{ModifierId, Vf};

/// `render_options` of a Tremolo (set by `draw`).
#[derive(Clone, Debug, PartialEq)]
pub struct TremoloRenderOptions {
    pub font_scale: f64,
    pub stroke_px: f64,
    pub stroke_spacing: f64,
}

/// The Tremolo part of a [`Modifier`].
#[derive(Clone, Debug, PartialEq)]
pub struct Tremolo {
    /// The number of strokes.
    pub num: f64,
    pub code: String,
    /// VexFlowPatch.
    pub y_spacing_scale: f64,
    /// VexFlowPatch.
    pub extra_stroke_scale: f64,
    pub y_offset_for_beam: f64,
    /// Set by `draw` (NaN before).
    pub y_spacing: f64,
    /// Set by `draw`.
    pub font: Option<ModifierFont>,
    /// Set by `draw`.
    pub render_options: Option<TremoloRenderOptions>,
}

fn trem_mut(m: &mut Modifier) -> &mut Tremolo {
    match &mut m.kind {
        ModifierKind::Tremolo(t) => t,
        _ => panic!("not a Tremolo"),
    }
}

/// `note.getModifierStartXY(undefined, index)`.
fn start_xy(note: &Note, vf: &Vf, index: usize) -> vex::Result<Point> {
    if !note.pre_formatted {
        return Err(RuntimeError::new("UnformattedNote", "Can't call GetModifierStartXY on an unformatted note"));
    }
    if let NoteKind::Stave(_) = note.kind
        && note.ys.is_empty()
    {
        return Err(RuntimeError::new("NoYValues", "No Y-Values calculated for this note."));
    }
    let y = match note.kind {
        NoteKind::Stave(_) => note.ys.get(index),
        _ => note.ys.first(),
    };
    Ok(Point { x: note.get_absolute_x(vf), y: y.copied().unwrap_or(f64::NAN) })
}

impl Tremolo {
    pub const CATEGORY: &'static str = "tremolo";
    pub const YOFFSETSTEMUP: f64 = -9.0;
    pub const YOFFSETSTEMDOWN: f64 = -21.0;
    pub const XOFFSETSTEMUP: f64 = 6.0;
    pub const XOFFSETSTEMDOWN: f64 = -2.0;

    /// `new Tremolo(num)`.
    #[allow(clippy::new_ret_no_self)]
    pub fn new(num: f64) -> Modifier {
        let mut m = Modifier::new_base(
            "Tremolo",
            ModifierKind::Tremolo(Box::new(Tremolo {
                num,
                code: "v74".to_string(),
                y_spacing_scale: 1.0,
                extra_stroke_scale: 1.0,
                y_offset_for_beam: 5.0,
                y_spacing: f64::NAN,
                font: None,
                render_options: None,
            })),
        );
        m.note = None;
        m.index = None;
        m
    }

    /// `draw()`: `num` strokes over the stem.
    pub fn draw(vf: &mut Vf, id: ModifierId, ctx: &mut dyn RenderContext) -> vex::Result<()> {
        let (Some(note_id), Some(index)) = (vf[id].note, vf[id].index) else {
            return Err(RuntimeError::new("NoAttachedNote", "Can't draw Tremolo without a note and index."));
        };
        vf[id].element.set_rendered(true);

        let note = &vf[note_id];
        let stem_direction = note.get_stem_direction();
        let start = start_xy(note, vf, index)?;
        let mut x = start.x;
        let mut y = note.stem.as_ref().expect("tremolo.js draw: note without stem").get_extents().top_y;
        let is_grace = note.get_category() == "gracenotes";
        let has_beam = note.beam.is_some();

        let t = trem_mut(&mut vf[id]);
        t.y_spacing = 4.0 * stem_direction * t.y_spacing_scale;
        let mut scale = if is_grace { GraceNote::SCALE } else { 1.0 };
        scale *= t.extra_stroke_scale;
        if stem_direction < 0.0 {
            y += Tremolo::YOFFSETSTEMDOWN * scale;
        } else {
            y += Tremolo::YOFFSETSTEMUP * scale;
        }
        if has_beam {
            y += t.y_offset_for_beam * stem_direction;
        }

        t.font = Some(ModifierFont::new("Arial", 16.0 * scale, Some("")));
        let render_options = TremoloRenderOptions { font_scale: 35.0 * scale, stroke_px: 3.0, stroke_spacing: 10.0 * scale };
        let font_scale = render_options.font_scale;
        t.render_options = Some(render_options);

        x += if stem_direction < 0.0 { Tremolo::XOFFSETSTEMDOWN } else { Tremolo::XOFFSETSTEMUP };
        let mut i = 0.0;
        while i < t.num {
            Glyph::render_glyph(ctx, x, y, font_scale, &t.code);
            y += t.y_spacing;
            i += 1.0;
        }
        Ok(())
    }
}
