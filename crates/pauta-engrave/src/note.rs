//! Port of `src/note.js` (VexFlow 1.2.93 + OSMD VexFlowPatch).
//!
//! `Note` is the one struct for every Tickable that sits in voices: the fields of `element.js`,
//! `tickable.js`, `note.js` and `stemmablenote.js` flat, plus `kind` for the subclass payload.
//! The methods of those files are `impl Note` blocks in `tickable.rs`, here and in
//! `stemmablenote.rs`. A `NoteHead` is a Note too (it extends Note in JS and sits in voices in
//! VexFlow's own tests); a StaveNote owns its heads in `StaveNote::note_heads`.
//!
//! Conventions (see PORTING-GUIDE.md): methods that read only the note take `&self`; methods
//! that read linked objects take `&self, vf: &Vf`; methods that change linked objects (or call
//! into code that does) are `Note::name(vf: &mut Vf, id: NoteId, ...)`.
//!
//! DIVERGENCE: `getAbsoluteX` and everything built on it read the stave through `&Vf`. JS
//! formats an unformatted stave on the first `getNoteStartX`; here [`stave_note_start_x`]
//! formats a copy (keeping the Element id counter), and the mutating entry points that call
//! `getAbsoluteX` first in JS (`draw`, `Voice.draw`, `Formatter.format` with a stave) format
//! the real stave beforehand via [`Note::format_stave`], so ids are drawn at the same point.
//! Left out: `playNote` (audio).

use crate::boundingbox::BoundingBox;
use crate::clefnote::ClefNote;
use crate::element::{Element, ElementStyle};
use crate::fraction::Fraction;
use crate::ghostnote::GhostNote;
use crate::glyph::Glyph;
use crate::modifier::{Modifier, Position};
use crate::notehead::NoteHead;
use crate::render_context::RenderContext;
use crate::stave::Stave;
use crate::stavenote::StaveNote;
use crate::stem::Stem;
use crate::tables::{self, GlyphProps};
use crate::tabnote::TabNote;
use crate::vex::{self, RuntimeError};
use crate::vf::{BeamId, ModifierContextId, ModifierId, NoteId, StaveId, TickContextId, TupletId, Vf, VoiceId};

/// The `noteStruct` passed to note constructors (and the `head_options` of `NoteHead`, see
/// `NoteHeadOptions`). `None`/`false` is an absent key.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NoteStruct {
    pub duration: String,
    /// `type`.
    pub type_: Option<String>,
    pub keys: Option<Vec<String>>,
    pub dots: Option<f64>,
    pub duration_override: Option<Fraction>,
    pub align_center: bool,
    pub clef: Option<String>,
    pub octave_shift: Option<f64>,
    pub auto_stem: bool,
    pub stem_direction: Option<f64>,
    pub glyph_font_scale: Option<f64>,
    pub stroke_px: Option<f64>,
    /// GraceNote's `slash`.
    pub slash: bool,
}

impl NoteStruct {
    pub fn new(keys: &[&str], duration: &str) -> NoteStruct {
        NoteStruct {
            keys: Some(keys.iter().map(|k| k.to_string()).collect()),
            duration: duration.to_string(),
            ..NoteStruct::default()
        }
    }
}

/// `formatterMetrics.freedom`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Freedom {
    pub left: f64,
    pub right: f64,
}

/// `formatterMetrics.space`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Space {
    pub used: f64,
    pub mean: f64,
    pub deviation: f64,
}

/// `Tickable.formatterMetrics`, written by the Formatter.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FormatterMetrics {
    pub freedom: Freedom,
    pub duration: String,
    pub iterations: f64,
    pub space: Space,
}

/// `render_options` of notes. `glyph_font_scale` is `undefined` on a plain Note; `stroke_px`
/// is NaN (undefined) until StaveNote or NoteHead sets it.
#[derive(Clone, Debug, PartialEq)]
pub struct NoteRenderOptions {
    pub annotation_spacing: f64,
    pub stave_padding: f64,
    pub glyph_font_scale: Option<f64>,
    pub stroke_px: f64,
}

/// What `Note.getMetrics` returns.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NoteMetrics {
    pub width: f64,
    pub note_width: f64,
    pub left_shift: f64,
    pub mod_left_px: f64,
    pub mod_right_px: f64,
    pub extra_left_px: f64,
    pub extra_right_px: f64,
}

/// `{ x, y }` of `getModifierStartXY`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub element: Element,

    // tickable.js
    pub ticks: Fraction,
    pub intrinsic_ticks: f64,
    pub tick_multiplier: Fraction,
    pub width: f64,
    pub x_shift: f64,
    pub voice: Option<VoiceId>,
    pub tick_context: Option<TickContextId>,
    pub modifier_context: Option<ModifierContextId>,
    pub modifiers: Vec<ModifierId>,
    pub pre_formatted: bool,
    pub post_formatted: bool,
    pub tuplet: Option<TupletId>,
    pub tuplet_stack: Vec<TupletId>,
    pub align_center: bool,
    pub center_x_shift: f64,
    pub ignore_ticks: bool,
    pub formatter_metrics: FormatterMetrics,

    // note.js
    pub duration: String,
    pub dots: f64,
    /// `noteType`.
    pub note_type: String,
    pub custom_types: Vec<Option<String>>,
    /// `null` when `getGlyphProps` finds nothing.
    pub glyph: Option<GlyphProps>,
    /// The sparse JS array: `None` is a hole or a `null` lookup.
    pub custom_glyphs: Vec<Option<GlyphProps>>,
    pub extra_left_px: f64,
    pub extra_right_px: f64,
    /// `left_modPx`.
    pub left_mod_px: f64,
    /// `right_modPx`.
    pub right_mod_px: f64,
    pub ys: Vec<f64>,
    pub stave: Option<StaveId>,
    pub render_options: NoteRenderOptions,

    // stemmablenote.js
    pub stem: Option<Stem>,
    pub stem_extension_override: Option<f64>,
    pub beam: Option<BeamId>,
    pub render_flag: bool,
    pub flag: Option<Glyph>,
    /// `stem_direction`: 1 up, -1 down, NaN while `undefined` (GhostNote never sets it).
    pub stem_direction: f64,

    pub kind: NoteKind,
}

/// The subclass of a [`Note`]. A GraceNote is a StaveNote with grace data (see `gracenote.rs`).
#[derive(Clone, Debug, PartialEq)]
pub enum NoteKind {
    Stave(Box<StaveNote>),
    NoteHead(Box<NoteHead>),
    Tab(Box<TabNote>),
    Ghost(Box<GhostNote>),
    Clef(Box<ClefNote>),
}

/// `stave.getNoteStartX()` through `&Stave` (see the module DIVERGENCE note).
pub fn stave_note_start_x(stave: &Stave) -> f64 {
    if stave.formatted {
        return stave.start_x;
    }
    let next_id = Element::next_id();
    let mut copy = stave.clone();
    let x = copy.get_note_start_x();
    Element::set_next_id(next_id);
    x
}

impl Note {
    pub const CATEGORY: &'static str = "note";
    pub const STAVEPADDING: f64 = 12.0;

    /// The constructors of `Tickable`, `Note` and `StemmableNote`, creating the Element with
    /// `type_` (the subclass's type attribute). `kind` is filled in by the subclass.
    pub fn new_base(note_struct: &NoteStruct, type_: &str, kind: NoteKind) -> vex::Result<Note> {
        let element = Element::with_type(type_);
        let init_struct =
            tables::parse_note_struct(&note_struct.duration, note_struct.type_.as_deref(), note_struct.keys.as_deref(), note_struct.dots)?
                .ok_or_else(|| {
                    RuntimeError::new("BadArguments", format!("Invalid note initialization object: {:?}", note_struct.duration))
                })?;

        let mut note = Note {
            element,
            ticks: Fraction::new(0.0, 1.0),
            intrinsic_ticks: 0.0,
            tick_multiplier: Fraction::new(1.0, 1.0),
            width: 0.0,
            x_shift: 0.0,
            voice: None,
            tick_context: None,
            modifier_context: None,
            modifiers: Vec::new(),
            pre_formatted: false,
            post_formatted: false,
            tuplet: None,
            tuplet_stack: Vec::new(),
            align_center: false,
            center_x_shift: 0.0,
            ignore_ticks: false,
            formatter_metrics: FormatterMetrics::default(),
            duration: init_struct.duration.clone(),
            dots: init_struct.dots,
            note_type: init_struct.type_.clone(),
            custom_types: init_struct.custom_types.clone(),
            glyph: None,
            custom_glyphs: Vec::new(),
            extra_left_px: 0.0,
            extra_right_px: 0.0,
            left_mod_px: 0.0,
            right_mod_px: 0.0,
            ys: Vec::new(),
            stave: None,
            render_options: NoteRenderOptions {
                annotation_spacing: 5.0,
                stave_padding: Note::STAVEPADDING,
                glyph_font_scale: None,
                stroke_px: f64::NAN,
            },
            stem: None,
            stem_extension_override: None,
            beam: None,
            render_flag: true,
            flag: None,
            stem_direction: f64::NAN,
            kind,
        };

        match note_struct.duration_override {
            Some(d) => note.set_duration(d),
            None => note.set_intrinsic_ticks(init_struct.ticks),
        }

        note.glyph = tables::get_glyph_props(&note.duration, Some(&note.note_type))?;
        note.custom_glyphs = note
            .custom_types
            .iter()
            .map(|t| match t {
                Some(t) => tables::get_glyph_props(&note.duration, Some(t)),
                None => Ok(None),
            })
            .collect::<vex::Result<_>>()?;

        if note_struct.align_center {
            note.set_center_alignment(true);
        }
        Ok(note)
    }

    /// `(note, note.stave)` borrowed out of the arena together.
    pub fn split_mut(vf: &mut Vf, id: NoteId) -> (&mut Note, Option<&Stave>) {
        let Vf { notes, staves, .. } = vf;
        let note = &mut notes[id.0 as usize];
        let stave = note.stave.map(|s| &staves[s.0 as usize]);
        (note, stave)
    }

    /// Formats the note's stave if it is not yet, as the first `getNoteStartX` in JS would.
    pub fn format_stave(vf: &mut Vf, id: NoteId) {
        if let Some(s) = vf[id].stave {
            vf[s].get_note_start_x();
        }
    }

    pub fn is_stave_note(&self) -> bool {
        matches!(self.kind, NoteKind::Stave(_))
    }

    pub fn stave_note(&self) -> Option<&StaveNote> {
        match &self.kind {
            NoteKind::Stave(s) => Some(s),
            _ => None,
        }
    }

    pub fn stave_note_mut(&mut self) -> Option<&mut StaveNote> {
        match &mut self.kind {
            NoteKind::Stave(s) => Some(s),
            _ => None,
        }
    }

    /// `Note.plotMetrics(ctx, note, yPos)` (debugging aid).
    pub fn plot_metrics(ctx: &mut dyn RenderContext, vf: &Vf, id: NoteId, y_pos: f64) {
        let note = &vf[id];
        let metrics = note.get_metrics(vf);
        let abs = note.get_absolute_x(vf);
        let x_start = abs - metrics.mod_left_px - metrics.extra_left_px;
        let x_pre1 = abs - metrics.extra_left_px;
        let x_abs = abs;
        let x_post1 = abs + metrics.note_width;
        let x_post2 = abs + metrics.note_width + metrics.extra_right_px;
        let x_end = abs + metrics.note_width + metrics.extra_right_px + metrics.mod_right_px;
        let x_freedom_right = x_end + note.formatter_metrics.freedom.right;

        let x_width = x_end - x_start;
        ctx.save();
        ctx.set_font("Arial", 8.0, Some(""));
        ctx.fill_text(&format!("{}px", vex::js_number_to_string(vex::js_round(x_width))), x_start + note.x_shift, y_pos);

        let y = y_pos + 7.0;
        let stroke = |ctx: &mut dyn RenderContext, x1: f64, x2: f64, color: &str| {
            ctx.begin_path();
            ctx.set_stroke_style(color);
            ctx.set_fill_style(color);
            ctx.set_line_width(3.0);
            ctx.move_to(x1 + note.x_shift, y);
            ctx.line_to(x2 + note.x_shift, y);
            ctx.stroke();
        };
        stroke(ctx, x_start, x_pre1, "red");
        stroke(ctx, x_pre1, x_abs, "#999");
        stroke(ctx, x_abs, x_post1, "green");
        stroke(ctx, x_post1, x_post2, "#999");
        stroke(ctx, x_post2, x_end, "red");
        stroke(ctx, x_end, x_freedom_right, "#DD0");
        stroke(ctx, x_start - note.x_shift, x_start, "#BBB");
        vex::draw_dot(ctx, x_abs + note.x_shift, y, "blue");

        let fm = &note.formatter_metrics;
        if fm.iterations > 0.0 {
            let space_deviation = fm.space.deviation;
            let prefix = if space_deviation >= 0.0 { "+" } else { "" };
            ctx.set_fill_style("red");
            ctx.fill_text(
                &format!("{prefix}{}", vex::js_number_to_string(vex::js_round(space_deviation))),
                x_abs + note.x_shift,
                y_pos - 10.0,
            );
        }
        ctx.restore();
    }

    /// `isRest()`.
    pub fn is_rest(&self) -> bool {
        match &self.kind {
            NoteKind::Stave(_) => self.glyph.as_ref().is_some_and(|g| g.rest),
            NoteKind::Ghost(_) => true,
            NoteKind::Tab(_) | NoteKind::NoteHead(_) | NoteKind::Clef(_) => false,
        }
    }

    /// `addStroke(index, stroke)`.
    pub fn add_stroke(vf: &mut Vf, id: NoteId, index: usize, stroke: ModifierId) {
        Modifier::set_note(vf, stroke, id);
        vf[stroke].set_index(index);
        let note = &mut vf[id];
        note.modifiers.push(stroke);
        note.pre_formatted = false;
    }

    pub fn get_stave(&self) -> Option<StaveId> {
        self.stave
    }

    /// `setStave(stave)`, with its overrides (StaveNote, NoteHead, TabNote), for a stave
    /// without a context.
    pub fn set_stave(vf: &mut Vf, id: NoteId, stave: StaveId) {
        Note::set_stave_ctx(vf, id, stave, None);
    }

    /// `setStave(stave)` where `ctx` is the stave's context (JS `stave.context`), which TabNote
    /// measures its frets with.
    pub fn set_stave_ctx(vf: &mut Vf, id: NoteId, stave: StaveId, ctx: Option<&mut dyn RenderContext>) {
        let Vf { notes, staves, .. } = vf;
        let note = &mut notes[id.0 as usize];
        let stave_ref = &staves[stave.0 as usize];
        match &note.kind {
            NoteKind::Tab(_) => TabNote::set_stave_with(note, stave, stave_ref, ctx),
            _ => note.set_stave_with(stave, stave_ref),
        }
    }

    /// `setStave` given the stave itself (for callers that hold the arena split); no context.
    pub fn set_stave_with(&mut self, stave_id: StaveId, stave: &Stave) {
        match &self.kind {
            NoteKind::Stave(_) => StaveNote::set_stave(self, stave_id, stave),
            NoteKind::NoteHead(_) => NoteHead::set_stave(self, stave_id, stave),
            NoteKind::Tab(_) => TabNote::set_stave_with(self, stave_id, stave, None),
            NoteKind::Ghost(_) | NoteKind::Clef(_) => self.set_stave_base(stave_id, stave),
        }
    }

    /// Note.prototype.setStave.
    pub fn set_stave_base(&mut self, stave_id: StaveId, stave: &Stave) {
        self.stave = Some(stave_id);
        self.set_ys(vec![stave.get_y_for_line(0.0)]);
    }

    /// `getCategory()`.
    pub fn get_category(&self) -> &'static str {
        match &self.kind {
            NoteKind::Stave(s) if s.grace.is_some() => crate::gracenote::GraceNote::CATEGORY,
            NoteKind::Stave(_) => StaveNote::CATEGORY,
            NoteKind::NoteHead(_) => NoteHead::CATEGORY,
            NoteKind::Tab(_) => TabNote::CATEGORY,
            NoteKind::Clef(_) => ClefNote::CATEGORY,
            NoteKind::Ghost(_) => Note::CATEGORY,
        }
    }

    pub fn get_extra_left_px(&self) -> f64 {
        self.extra_left_px
    }

    pub fn get_extra_right_px(&self) -> f64 {
        self.extra_right_px
    }

    pub fn set_extra_left_px(&mut self, x: f64) -> &mut Self {
        self.extra_left_px = x;
        self
    }

    pub fn set_extra_right_px(&mut self, x: f64) -> &mut Self {
        self.extra_right_px = x;
        self
    }

    /// `getLineNumber(isTopNote)`; 0 for notes that do not override it.
    pub fn get_line_number(&self, is_top_note: bool) -> f64 {
        match &self.kind {
            NoteKind::Stave(_) => StaveNote::get_line_number(self, is_top_note),
            _ => 0.0,
        }
    }

    /// `getLineForRest()`; 0 for notes that do not override it.
    pub fn get_line_for_rest(&self) -> f64 {
        match &self.kind {
            NoteKind::Stave(s) => s.get_line_for_rest(),
            NoteKind::Tab(_) => TabNote::get_line_for_rest(self),
            _ => 0.0,
        }
    }

    pub fn get_glyph(&self) -> Option<&GlyphProps> {
        self.glyph.as_ref()
    }

    /// `glyph.getWidth(render_options.glyph_font_scale)`: builds a Glyph (bumps the Element id).
    /// TabNote replaces the glyph's `getWidth` by its own width.
    pub fn get_glyph_width(&self) -> f64 {
        if let NoteKind::Tab(_) = self.kind {
            return self.width;
        }
        self.glyph.as_ref().expect("note.js getGlyphWidth: no glyph").get_width(self.render_options.glyph_font_scale)
    }

    pub fn set_ys(&mut self, ys: Vec<f64>) -> &mut Self {
        self.ys = ys;
        self
    }

    /// `getYs()`; throws `NoYValues` when empty.
    pub fn get_ys(&self) -> vex::Result<&[f64]> {
        if self.ys.is_empty() {
            return Err(RuntimeError::new("NoYValues", "No Y-values calculated for this note."));
        }
        Ok(&self.ys)
    }

    /// `getYForTopText(textLine)`, with the StemmableNote and StaveNote overrides.
    pub fn get_y_for_top_text(&self, vf: &Vf, text_line: f64) -> f64 {
        let stave = &vf[self.stave.expect("NoStave: No stave attached to this note.")];
        match &self.kind {
            NoteKind::Stave(_) => {
                let extents = self.get_stem_extents();
                vex_min(
                    stave.get_y_for_top_text(text_line),
                    extents.top_y - (self.render_options.annotation_spacing * (text_line + 1.0)),
                )
            }
            NoteKind::Ghost(_) | NoteKind::Tab(_) => self.get_y_for_top_text_stemmable(stave, text_line),
            NoteKind::NoteHead(_) | NoteKind::Clef(_) => stave.get_y_for_top_text(text_line),
        }
    }

    /// `getYForBottomText(textLine)` (StemmableNote and StaveNote).
    pub fn get_y_for_bottom_text(&self, vf: &Vf, text_line: f64) -> f64 {
        let stave = &vf[self.stave.expect("NoStave: No stave attached to this note.")];
        match &self.kind {
            NoteKind::Stave(_) => {
                let extents = self.get_stem_extents();
                // stavenote.js asks getYForTopText here.
                crate::boundingbox::js_max(
                    stave.get_y_for_top_text(text_line),
                    extents.base_y + (self.render_options.annotation_spacing * text_line),
                )
            }
            _ => self.get_y_for_bottom_text_stemmable(stave, text_line),
        }
    }

    /// `getBoundingBox()`: `null` for notes that do not override it.
    pub fn get_bounding_box(&self, vf: &Vf) -> Option<BoundingBox> {
        match &self.kind {
            NoteKind::Stave(_) => Some(StaveNote::get_bounding_box(self, vf)),
            NoteKind::NoteHead(_) => Some(NoteHead::get_bounding_box(self, vf)),
            _ => None,
        }
    }

    /// `getVoice()`: throws `NoVoice` without one.
    pub fn get_voice(&self) -> vex::Result<VoiceId> {
        self.voice.ok_or_else(|| RuntimeError::new("NoVoice", "Note has no voice."))
    }

    pub fn set_voice(&mut self, voice: VoiceId) -> &mut Self {
        self.voice = Some(voice);
        self.pre_formatted = false;
        self
    }

    pub fn get_tick_context(&self) -> Option<TickContextId> {
        self.tick_context
    }

    pub fn set_tick_context(&mut self, tc: TickContextId) -> &mut Self {
        self.tick_context = Some(tc);
        self.pre_formatted = false;
        self
    }

    pub fn get_duration(&self) -> &str {
        &self.duration
    }

    pub fn is_dotted(&self) -> bool {
        self.dots > 0.0
    }

    /// `hasStem()`.
    pub fn has_stem(&self) -> bool {
        match &self.kind {
            NoteKind::Stave(_) => self.glyph.as_ref().is_some_and(|g| g.stem),
            NoteKind::Tab(_) => TabNote::has_stem(self),
            _ => false,
        }
    }

    /// Note.prototype.getDots: the number of dots. (StaveNote's override, which returns the dot
    /// modifiers of its ModifierContext, is `StaveNote::get_dot_modifiers`.)
    pub fn get_dots(&self) -> f64 {
        self.dots
    }

    pub fn get_note_type(&self) -> &str {
        &self.note_type
    }

    pub fn set_modifier_context(&mut self, mc: ModifierContextId) -> &mut Self {
        self.modifier_context = Some(mc);
        self
    }

    /// `addModifier`: Note's `(modifier, index = 0)` and StaveNote's `(index, modifier)` are the
    /// same code.
    pub fn add_modifier(vf: &mut Vf, id: NoteId, modifier: ModifierId, index: usize) {
        Modifier::set_note(vf, modifier, id);
        vf[modifier].set_index(index);
        let note = &mut vf[id];
        note.modifiers.push(modifier);
        note.pre_formatted = false;
    }

    pub fn get_modifiers(&self) -> &[ModifierId] {
        &self.modifiers
    }

    /// `getModifierStartXY(position, index, options)`. Note.prototype's version (GhostNote,
    /// NoteHead) ignores the arguments.
    pub fn get_modifier_start_xy(&self, vf: &Vf, position: Position, index: usize, force_flag_right: bool) -> vex::Result<Point> {
        match &self.kind {
            NoteKind::Stave(_) => StaveNote::get_modifier_start_xy(self, vf, position, index, force_flag_right),
            NoteKind::Tab(_) => TabNote::get_modifier_start_xy(self, vf, position, index),
            _ => {
                if !self.pre_formatted {
                    return Err(RuntimeError::new("UnformattedNote", "Can't call GetModifierStartXY on an unformatted note"));
                }
                Ok(Point { x: self.get_absolute_x(vf), y: self.ys.first().copied().unwrap_or(f64::NAN) })
            }
        }
    }

    /// `getMetrics()`; throws `UnformattedNote` before `preFormat`.
    pub fn get_metrics(&self, vf: &Vf) -> NoteMetrics {
        assert!(self.pre_formatted, "UnformattedNote: Can't call getMetrics on an unformatted note.");
        let (mod_left_px, mod_right_px) = match self.modifier_context {
            Some(mc) => (vf[mc].state.left_shift, vf[mc].state.right_shift),
            None => (0.0, 0.0),
        };
        let width = self.get_width(vf);
        NoteMetrics {
            width,
            note_width: width - mod_left_px - mod_right_px - self.extra_left_px - self.extra_right_px,
            left_shift: self.x_shift,
            mod_left_px,
            mod_right_px,
            extra_left_px: self.extra_left_px,
            extra_right_px: self.extra_right_px,
        }
    }

    pub fn set_width(&mut self, width: f64) {
        self.width = width;
    }

    /// `getWidth()`: with the modifier context's width; NoteHead's override is the bare width.
    /// Throws `UnformattedNote` before `preFormat`.
    pub fn get_width(&self, vf: &Vf) -> f64 {
        if let NoteKind::NoteHead(_) = self.kind {
            return self.width;
        }
        assert!(self.pre_formatted, "UnformattedNote: Can't call GetWidth on an unformatted note.");
        self.width + self.modifier_context.map_or(0.0, |mc| vf[mc].width)
    }

    pub fn set_x_shift(&mut self, x: f64) -> &mut Self {
        self.x_shift = x;
        self
    }

    pub fn get_x_shift(&self) -> f64 {
        self.x_shift
    }

    /// `getX()`: tick context x plus `x_shift`.
    pub fn get_x(&self, vf: &Vf) -> f64 {
        let tc = self.tick_context.expect("NoTickContext: Note needs a TickContext assigned for an X-Value");
        vf[tc].get_x() + self.x_shift
    }

    /// `getAbsoluteX()`, with NoteHead's override.
    pub fn get_absolute_x(&self, vf: &Vf) -> f64 {
        match &self.kind {
            NoteKind::NoteHead(_) => NoteHead::get_absolute_x(self, Some(vf)),
            _ => self.get_absolute_x_base(vf),
        }
    }

    /// Note.prototype.getAbsoluteX.
    pub fn get_absolute_x_base(&self, vf: &Vf) -> f64 {
        let tc = self.tick_context.expect("NoTickContext: Note needs a TickContext assigned for an X-Value");
        let mut x = vf[tc].get_x();
        if let Some(s) = self.stave {
            x += stave_note_start_x(&vf[s]) + self.render_options.stave_padding;
        }
        if self.is_center_aligned() {
            x += self.get_center_x_shift();
        }
        x
    }

    /// `setPreFormatted(value)`: on `true` keeps the widest left/right modifier px of the tick
    /// context (which must be set).
    pub fn set_pre_formatted(vf: &mut Vf, id: NoteId, value: bool) {
        vf[id].pre_formatted = value;
        if value {
            let tc = vf[id].tick_context.expect("note.js setPreFormatted: no tick context");
            let extra = vf[tc].get_extra_px(vf);
            let note = &mut vf[id];
            note.left_mod_px = vex_max(note.left_mod_px, extra.left);
            note.right_mod_px = vex_max(note.right_mod_px, extra.right);
        }
    }

    /// `setStyle(style)`: StaveNote's override styles the heads and the stem too.
    pub fn set_style(&mut self, style: Option<ElementStyle>) {
        if let NoteKind::Stave(_) = self.kind {
            StaveNote::set_style(self, style);
        } else {
            self.element.style = style;
        }
    }

    pub fn get_style(&self) -> Option<&ElementStyle> {
        self.element.get_style()
    }

    /// `draw()`.
    pub fn draw(vf: &mut Vf, id: NoteId, ctx: &mut dyn RenderContext) -> vex::Result<()> {
        match &vf[id].kind {
            NoteKind::Stave(_) => StaveNote::draw(vf, id, ctx),
            NoteKind::NoteHead(_) => {
                Note::format_stave(vf, id);
                let head_x = vf[id].get_absolute_x(vf);
                let (note, stave) = Note::split_mut(vf, id);
                NoteHead::draw(note, stave, head_x, ctx);
                Ok(())
            }
            NoteKind::Ghost(_) => GhostNote::draw(vf, id, ctx),
            NoteKind::Tab(_) => TabNote::draw(vf, id, ctx),
            NoteKind::Clef(_) => ClefNote::draw(vf, id, ctx),
        }
    }

    /// `drawWithStyle()`: the note's own style around `draw`.
    pub fn draw_with_style(vf: &mut Vf, id: NoteId, ctx: &mut dyn RenderContext) -> vex::Result<()> {
        let style = vf[id].element.style.clone();
        Element::apply_style(ctx, style.as_ref());
        Note::draw(vf, id, ctx)?;
        Element::restore_style(ctx, style.as_ref());
        Ok(())
    }
}

pub(crate) fn vex_min(a: f64, b: f64) -> f64 {
    crate::boundingbox::js_min(a, b)
}

pub(crate) fn vex_max(a: f64, b: f64) -> f64 {
    crate::boundingbox::js_max(a, b)
}
