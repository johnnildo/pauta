//! Port of `src/stavetempo.js` (VexFlow 1.2.93 + OSMD VexFlowPatch, which wraps the drawing and
//! the bpm text in groups).

use crate::element::Element;
use crate::glyph::Glyph;
use crate::render_context::RenderContext;
use crate::stave::{Stave, StaveFont};
use crate::stavemodifier::{Position, StaveModifier, StaveModifierKind};
use crate::tables;
use crate::vex::{js_number_to_string, truthy};

/// The `tempo` object: `{ name, duration, dots, bpm }`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tempo {
    pub name: Option<String>,
    pub duration: Option<String>,
    /// A count; OSMD passes a boolean (`true` counts as 1). `undefined` is 0.
    pub dots: f64,
    pub bpm: Option<f64>,
}

/// `render_options`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StaveTempoRenderOptions {
    /// Font size of the note.
    pub glyph_font_scale: f64,
}

/// The StaveTempo part of a [`StaveModifier`]; `x` is the base field.
#[derive(Clone, Debug, PartialEq)]
pub struct StaveTempo {
    pub tempo: Tempo,
    pub shift_x: f64,
    pub shift_y: f64,
    pub font: StaveFont,
    pub render_options: StaveTempoRenderOptions,
}

fn tempo(m: &StaveModifier) -> &StaveTempo {
    match &m.kind {
        StaveModifierKind::StaveTempo(t) => t,
        _ => unreachable!("not a StaveTempo"),
    }
}

impl StaveTempo {
    pub const CATEGORY: &'static str = "stavetempo";

    /// `new StaveTempo(tempo, x, shift_y)`.
    #[allow(clippy::new_ret_no_self)]
    pub fn new(tempo: Tempo, x: f64, shift_y: f64) -> StaveModifier {
        let element = Element::with_type("StaveTempo");
        let payload = StaveTempo {
            tempo,
            shift_x: 10.0,
            shift_y,
            font: StaveFont { family: "times".to_string(), size: 14.0, weight: "bold".to_string() },
            render_options: StaveTempoRenderOptions { glyph_font_scale: 30.0 },
        };
        let mut m = StaveModifier::from_parts(element, StaveModifierKind::StaveTempo(Box::new(payload)));
        // `Modifier.Position.ABOVE`, the same value as the stave modifier default.
        m.position = Position::Above;
        m.x = x;
        m
    }

    pub fn get_category(&self) -> &'static str {
        StaveTempo::CATEGORY
    }

    pub fn set_tempo(&mut self, tempo: Tempo) -> &mut Self {
        self.tempo = tempo;
        self
    }

    pub fn set_shift_x(&mut self, x: f64) -> &mut Self {
        self.shift_x = x;
        self
    }

    pub fn set_shift_y(&mut self, y: f64) -> &mut Self {
        self.shift_y = y;
        self
    }

    pub fn draw(m: &mut StaveModifier, stave: &Stave, shift_x: f64, ctx: &mut dyn RenderContext) {
        m.element.set_rendered(true);
        let this_x = m.x;
        let t = tempo(m);
        ctx.open_group(Some("stavetempo"), None, None);

        let options = t.render_options;
        let scale = options.glyph_font_scale / 38.0;
        let name = t.tempo.name.as_deref().filter(|n| !n.is_empty());
        let duration = t.tempo.duration.as_deref().filter(|d| !d.is_empty());
        let dots = t.tempo.dots;
        let bpm = t.tempo.bpm.filter(|&b| truthy(b));
        let font = &t.font;
        let mut x = this_x + t.shift_x + shift_x;
        let y = stave.get_y_for_top_text(1.0) + t.shift_y;

        ctx.save();

        if let Some(name) = name {
            ctx.set_font(&font.family, font.size, Some(&font.weight));
            ctx.fill_text(name, x, y);
            x += ctx.measure_text(name).width;
        }

        if let (Some(duration), Some(bpm)) = (duration, bpm) {
            ctx.set_font(&font.family, font.size, Some("normal"));

            if name.is_some() {
                x += ctx.measure_text(" ").width;
                ctx.fill_text("(", x, y);
                x += ctx.measure_text("(").width;
            }

            let code = tables::get_glyph_props(duration, None)
                .unwrap_or_else(|e| panic!("stavetempo.js draw: {e}"))
                .unwrap_or_else(|| panic!("stavetempo.js draw: no glyph for duration {duration}"));

            x += 3.0 * scale;
            Glyph::render_glyph(ctx, x, y, options.glyph_font_scale, code.code_head.expect("stavetempo.js draw: code_head"));
            x += code.get_width(None) * scale;

            if code.stem {
                let mut stem_height = 30.0;

                if let Some(beam_count) = code.beam_count.filter(|&b| truthy(b)) {
                    stem_height += 3.0 * (beam_count - 1.0);
                }

                stem_height *= scale;

                let y_top = y - stem_height;
                ctx.fill_rect(x - scale, y_top, scale, stem_height);

                if code.flag {
                    let flag = code.code_flag_upstem.expect("stavetempo.js draw: code_flag_upstem");
                    Glyph::render_glyph(ctx, x, y_top, options.glyph_font_scale, flag);

                    if !truthy(dots) {
                        x += 6.0 * scale;
                    }
                }
            }

            let mut i = 0.0;
            while i < dots {
                x += 6.0 * scale;
                ctx.begin_path();
                ctx.arc(x, y + 2.0 * scale, 2.0 * scale, 0.0, std::f64::consts::PI * 2.0, false);
                ctx.fill();
                i += 1.0;
            }

            ctx.open_group(Some("bpm"), None, None);
            let text = format!(" = {}{}", js_number_to_string(bpm), if name.is_some() { ")" } else { "" });
            ctx.fill_text(&text, x + 3.0 * scale, y);
            ctx.close_group();
        }

        ctx.close_group();
        ctx.restore();
    }
}
