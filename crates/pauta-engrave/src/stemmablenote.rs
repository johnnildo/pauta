//! Port of `src/stemmablenote.js` (VexFlow 1.2.93 + OSMD VexFlowPatch): the StemmableNote
//! methods of [`Note`] (fields on `Note`: `stem`, `stem_extension_override`, `beam`,
//! `render_flag`, `flag`, `stem_direction`).

use crate::beam::Beam;
use crate::glyph::Glyph;
use crate::note::{Note, NoteKind, vex_max, vex_min};
use crate::render_context::RenderContext;
use crate::stave::Stave;
use crate::stem::{Stem, StemExtents, StemOptions};
use crate::tables::{self, GlyphProps};
use crate::vex::{self, RuntimeError};
use crate::vf::{BeamId, NoteId, Vf};

impl Note {
    pub fn get_stem(&self) -> Option<&Stem> {
        self.stem.as_ref()
    }

    pub fn get_stem_mut(&mut self) -> Option<&mut Stem> {
        self.stem.as_mut()
    }

    pub fn set_stem(&mut self, stem: Stem) -> &mut Self {
        self.stem = Some(stem);
        self
    }

    /// `buildStem()`, with StaveNote's override.
    pub fn build_stem(&mut self) -> &mut Self {
        if let NoteKind::Stave(_) = self.kind {
            crate::stavenote::StaveNote::build_stem(self);
        } else {
            self.set_stem(Stem::new(StemOptions::default()));
        }
        self
    }

    /// `buildFlag()`.
    pub fn build_flag(&mut self) {
        let should_render_flag = self.beam.is_none() && self.render_flag;
        if let Some(glyph) = &self.glyph
            && glyph.flag
            && should_render_flag
        {
            let flag_code = if self.get_stem_direction() == Stem::DOWN {
                glyph.code_flag_downstem
            } else {
                glyph.code_flag_upstem
            };
            let code = flag_code.expect("stemmablenote.js buildFlag: no flag code");
            self.flag = Some(Glyph::new(code, self.render_options.glyph_font_scale.unwrap_or(f64::NAN)));
        }
    }

    /// `getTopGlyph()`: the custom glyph of the outermost key (may be a hole).
    pub fn get_top_glyph(&self) -> Option<&GlyphProps> {
        let g = if self.get_stem_direction() == Stem::DOWN {
            self.custom_glyphs.last()
        } else {
            self.custom_glyphs.first()
        };
        g.and_then(Option::as_ref)
    }

    pub fn get_stem_length(&self) -> f64 {
        Stem::HEIGHT + self.get_stem_extension()
    }

    pub fn get_beam_count(&self) -> f64 {
        match &self.glyph {
            Some(g) => g.beam_count.unwrap_or(f64::NAN),
            None => 0.0,
        }
    }

    /// `getStemMinumumLength()` (sic).
    pub fn get_stem_minumum_length(&self) -> f64 {
        let frac = tables::duration_to_fraction(&self.duration).expect("stemmablenote.js: bad duration");
        let mut length = if frac.value() <= 1.0 { 0.0 } else { 20.0 };
        let beamless = self.beam.is_none();
        match self.duration.as_str() {
            "8" => {
                if beamless {
                    length = 35.0;
                }
            }
            "16" => length = if beamless { 35.0 } else { 25.0 },
            "32" => length = if beamless { 45.0 } else { 35.0 },
            "64" => length = if beamless { 50.0 } else { 40.0 },
            "128" => length = if beamless { 55.0 } else { 45.0 },
            _ => {}
        }
        length
    }

    pub fn get_stem_direction(&self) -> f64 {
        self.stem_direction
    }

    /// `setStemDirection(direction)`.
    pub fn set_stem_direction(vf: &mut Vf, id: NoteId, direction: Option<f64>) -> vex::Result<()> {
        Note::set_stem_direction_ctx(vf, id, direction, None)
    }

    /// `setStemDirection(direction)` on a note whose stave has the context `ctx` (JS
    /// `stave.context`: a TabNote's `reset` measures its frets with it).
    pub fn set_stem_direction_ctx(vf: &mut Vf, id: NoteId, direction: Option<f64>, ctx: Option<&mut dyn RenderContext>) -> vex::Result<()> {
        let (note, stave) = Note::split_mut(vf, id);
        note.set_stem_direction_with_ctx(direction, stave, ctx)?;
        if vf[id].pre_formatted {
            Note::pre_format(vf, id);
        }
        Ok(())
    }

    /// `setStemDirection` up to (not including) its final `preFormat`, given the note's stave
    /// (which `reset` reads). Constructors call it directly: a new note is not preformatted.
    pub fn set_stem_direction_with(&mut self, direction: Option<f64>, stave: Option<&Stave>) -> vex::Result<()> {
        self.set_stem_direction_with_ctx(direction, stave, None)
    }

    /// `set_stem_direction_with` with the stave's context (see `set_stem_direction_ctx`).
    pub fn set_stem_direction_with_ctx(
        &mut self,
        direction: Option<f64>,
        stave: Option<&Stave>,
        ctx: Option<&mut dyn RenderContext>,
    ) -> vex::Result<()> {
        let direction = direction.filter(|&d| vex::truthy(d)).unwrap_or(Stem::UP);
        if direction != Stem::UP && direction != Stem::DOWN {
            return Err(RuntimeError::new("BadArgument", format!("Invalid stem direction: {}", vex::js_number_to_string(direction))));
        }

        self.stem_direction = direction;
        if self.stem.is_some() {
            let extension = self.get_stem_extension();
            let glyph = self.get_top_glyph().or(self.glyph.as_ref()).expect("stemmablenote.js: no glyph");
            let (up, down) = (glyph.stem_up_y_offset, glyph.stem_down_y_offset);
            let Some(stem) = self.stem.as_mut() else { unreachable!() };
            stem.set_direction(direction);
            stem.set_extension(extension);
            stem.set_options(up, down);
        }

        self.reset_with_ctx(stave, ctx);
        if self.flag.is_some() && self.render_flag {
            self.build_flag();
        }

        self.beam = None;
        Ok(())
    }

    /// `getStemX()`, with the StaveNote and TabNote overrides.
    pub fn get_stem_x(&self, vf: &Vf) -> f64 {
        match self.kind {
            NoteKind::Stave(_) => crate::stavenote::StaveNote::get_stem_x(self, vf),
            NoteKind::Tab(_) => crate::tabnote::TabNote::get_stem_x(self, vf),
            _ => self.get_stem_x_stemmable(vf),
        }
    }

    /// StemmableNote.prototype.getStemX.
    pub fn get_stem_x_stemmable(&self, vf: &Vf) -> f64 {
        let x_begin = self.get_absolute_x(vf) + self.x_shift;
        let x_end = self.get_absolute_x(vf) + self.x_shift + self.get_glyph_width();
        if self.stem_direction == Stem::DOWN { x_begin } else { x_end }
    }

    pub fn get_center_glyph_x(&self, vf: &Vf) -> f64 {
        self.get_absolute_x(vf) + self.x_shift + (self.get_glyph_width() / 2.0)
    }

    /// `getStemExtension()`, with the GraceNote and TabNote overrides.
    pub fn get_stem_extension(&self) -> f64 {
        if let NoteKind::Tab(_) = self.kind {
            return crate::tabnote::TabNote::get_stem_extension(self);
        }
        if let NoteKind::Stave(s) = &self.kind
            && s.grace.is_some()
        {
            return crate::gracenote::GraceNote::get_stem_extension(self);
        }
        self.get_stem_extension_stemmable()
    }

    /// StemmableNote.prototype.getStemExtension.
    pub fn get_stem_extension_stemmable(&self) -> f64 {
        if let Some(o) = self.stem_extension_override {
            return o;
        }
        match &self.glyph {
            Some(glyph) => {
                if self.get_stem_direction() == 1.0 {
                    glyph.stem_up_extension
                } else {
                    glyph.stem_down_extension
                }
            }
            None => 0.0,
        }
    }

    /// `setStemLength(height)`: overrides the extension.
    pub fn set_stem_length(&mut self, height: f64) -> &mut Self {
        self.stem_extension_override = Some(height - Stem::HEIGHT);
        self
    }

    /// `getStemExtents()`: throws (TypeError) without a stem.
    pub fn get_stem_extents(&self) -> StemExtents {
        self.stem.as_ref().expect("stemmablenote.js getStemExtents: no stem").get_extents()
    }

    /// `setBeam(beam)`, with StaveNote's override (which recomputes the extra px).
    pub fn set_beam(&mut self, beam: Option<BeamId>) -> &mut Self {
        self.beam = beam;
        if let NoteKind::Stave(_) = self.kind {
            crate::stavenote::StaveNote::calc_extra_px(self);
        }
        self
    }

    /// StemmableNote.prototype.getYForTopText.
    pub(crate) fn get_y_for_top_text_stemmable(&self, stave: &Stave, text_line: f64) -> f64 {
        let extents = self.get_stem_extents();
        if self.has_stem() {
            vex_min(stave.get_y_for_top_text(text_line), extents.top_y - (self.render_options.annotation_spacing * (text_line + 1.0)))
        } else {
            stave.get_y_for_top_text(text_line)
        }
    }

    /// StemmableNote.prototype.getYForBottomText.
    pub(crate) fn get_y_for_bottom_text_stemmable(&self, stave: &Stave, text_line: f64) -> f64 {
        let extents = self.get_stem_extents();
        if self.has_stem() {
            vex_max(stave.get_y_for_top_text(text_line), extents.base_y + (self.render_options.annotation_spacing * text_line))
        } else {
            stave.get_y_for_bottom_text(text_line)
        }
    }

    /// `hasFlag()`, with StaveNote's override.
    pub fn has_flag(&self) -> bool {
        let base = self.render_flag
            && tables::get_glyph_props(&self.duration, None).ok().flatten().is_some_and(|g| g.flag)
            && self.beam.is_none();
        match self.kind {
            NoteKind::Stave(_) => base && !self.is_rest() && self.render_flag,
            _ => base,
        }
    }

    /// StemmableNote.prototype.postFormat.
    pub fn post_format_stemmable(vf: &mut Vf, id: NoteId) {
        if let Some(beam) = vf[id].beam {
            Beam::post_format(vf, beam);
        }
        vf[id].post_formatted = true;
    }

    /// StemmableNote.prototype.drawStem(stem_struct).
    pub fn draw_stem_stemmable(&mut self, stem_struct: StemOptions, ctx: &mut dyn RenderContext) {
        self.element.set_rendered(true);
        self.set_stem(Stem::new(stem_struct));
        self.stem.as_mut().expect("just set").draw(ctx);
    }
}
