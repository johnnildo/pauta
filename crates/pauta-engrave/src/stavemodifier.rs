//! Port of `src/stavemodifier.js` (VexFlow 1.2.93 + OSMD VexFlowPatch).
//!
//! `StaveModifier` holds the base-class fields; the subclass (barline, clef, key and time
//! signature, repetition, section, tempo, text, volta) is `kind`. Virtual methods dispatch here
//! with a `match` on the kind. A modifier is owned by its `Stave` (`stave.modifiers`); JS
//! `setStave`/`this.stave` become a `stave: &Stave` parameter of the methods that read it,
//! called while the stave's modifier list is taken out (see `Stave::format`). Such methods must
//! not read `stave.modifiers`.
//!
//! `x` and `width` are NaN where JS has `undefined`: every use is arithmetic or a comparison,
//! where `undefined` behaves as NaN.

use crate::clef::Clef;
use crate::element::{Element, ElementStyle};
use crate::glyph::Glyph;
use crate::keysignature::KeySignature;
use crate::render_context::RenderContext;
use crate::stave::Stave;
use crate::stavebarline::Barline;
use crate::staverepetition::Repetition;
use crate::stavesection::StaveSection;
use crate::stavetempo::StaveTempo;
use crate::stavetext::StaveText;
use crate::stavevolta::Volta;
use crate::timesignature::TimeSignature;

/// `StaveModifier.Position`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum Position {
    Left = 1,
    Right = 2,
    Above = 3,
    Below = 4,
    Begin = 5,
    End = 6,
}

impl Position {
    pub fn from_value(v: f64) -> Option<Position> {
        [Position::Left, Position::Right, Position::Above, Position::Below, Position::Begin, Position::End]
            .into_iter()
            .find(|&p| f64::from(p as i32) == v)
    }
}

/// `layoutMetrics` (`xMin`, `xMax`, `paddingLeft`, `paddingRight`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LayoutMetrics {
    pub x_min: f64,
    pub x_max: f64,
    pub padding_left: f64,
    pub padding_right: f64,
}

/// The subclass of a stave modifier.
#[derive(Clone, Debug, PartialEq)]
pub enum StaveModifierKind {
    Barline(Box<Barline>),
    Clef(Box<Clef>),
    KeySignature(Box<KeySignature>),
    TimeSignature(Box<TimeSignature>),
    Repetition(Box<Repetition>),
    StaveSection(Box<StaveSection>),
    StaveTempo(Box<StaveTempo>),
    StaveText(Box<StaveText>),
    Volta(Box<Volta>),
}

/// What `makeSpacer(padding)` returns: a stand-in glyph whose only metric is its width.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spacer {
    pub padding: f64,
}

impl Spacer {
    pub fn get_metrics_width(&self) -> f64 {
        self.padding
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct StaveModifier {
    pub element: Element,
    pub padding: f64,
    pub position: Position,
    pub layout_metrics: Option<LayoutMetrics>,
    pub width: f64,
    pub x: f64,
    /// OSMD's `(modifier as any).hidden = true` (VexFlowPatch): SVG puts `visibility="hidden"`
    /// on the group, which is not a context call. OSMD also sets a transparent fill style, which
    /// is what hides the modifier on other backends.
    pub hidden: bool,
    pub kind: StaveModifierKind,
}

impl StaveModifier {
    /// `super()` of a subclass: `element` must be created before anything the subclass builds,
    /// so that Element ids are drawn in JS order.
    pub fn from_parts(element: Element, kind: StaveModifierKind) -> StaveModifier {
        StaveModifier {
            element,
            padding: 10.0,
            position: Position::Above,
            layout_metrics: None,
            width: f64::NAN,
            x: f64::NAN,
            hidden: false,
            kind,
        }
    }

    pub fn get_position(&self) -> Position {
        self.position
    }

    pub fn set_position(&mut self, position: Position) -> &mut Self {
        self.position = position;
        self
    }

    /// `setStave(stave)`: only the clef reacts (tab clefs size their glyph to the stave).
    pub fn set_stave(&mut self, stave: &Stave) -> &mut Self {
        if let StaveModifierKind::Clef(clef) = &mut self.kind {
            clef.set_stave(stave);
        }
        self
    }

    pub fn get_width(&mut self, stave: &Stave) -> f64 {
        match &self.kind {
            StaveModifierKind::Clef(_) => Clef::get_width(self),
            StaveModifierKind::KeySignature(_) => KeySignature::get_width(self, stave),
            _ => self.width,
        }
    }

    pub fn set_width(&mut self, width: f64) -> &mut Self {
        self.width = width;
        self
    }

    pub fn get_x(&self) -> f64 {
        self.x
    }

    pub fn set_x(&mut self, x: f64) -> &mut Self {
        self.x = x;
        self
    }

    pub fn get_category(&self) -> &'static str {
        match &self.kind {
            StaveModifierKind::Barline(_) => Barline::CATEGORY,
            StaveModifierKind::Clef(_) => Clef::CATEGORY,
            StaveModifierKind::KeySignature(_) => KeySignature::CATEGORY,
            StaveModifierKind::TimeSignature(_) => TimeSignature::CATEGORY,
            StaveModifierKind::Repetition(_) => Repetition::CATEGORY,
            StaveModifierKind::StaveSection(_) => StaveSection::CATEGORY,
            StaveModifierKind::StaveTempo(_) => StaveTempo::CATEGORY,
            StaveModifierKind::StaveText(_) => StaveText::CATEGORY,
            StaveModifierKind::Volta(_) => Volta::CATEGORY,
        }
    }

    pub fn make_spacer(&self, padding: f64) -> Spacer {
        Spacer { padding }
    }

    pub fn place_glyph_on_line(glyph: &mut Glyph, stave: &Stave, line: f64) {
        glyph.set_y_shift(stave.get_y_for_line(line) - stave.get_y_for_glyphs());
    }

    /// `getPadding(index)`; `None` is an `undefined` index.
    pub fn get_padding(&mut self, stave: &Stave, index: Option<f64>) -> f64 {
        match &self.kind {
            StaveModifierKind::KeySignature(_) => KeySignature::get_padding(self, stave, index),
            _ => {
                if index.is_some_and(|i| i < 2.0) {
                    0.0
                } else {
                    self.padding
                }
            }
        }
    }

    pub fn set_padding(&mut self, padding: f64) -> &mut Self {
        self.padding = padding;
        self
    }

    pub fn set_layout_metrics(&mut self, layout_metrics: Option<LayoutMetrics>) -> &mut Self {
        self.layout_metrics = layout_metrics;
        self
    }

    pub fn get_layout_metrics(&self) -> Option<LayoutMetrics> {
        self.layout_metrics
    }

    pub fn set_style(&mut self, style: ElementStyle) -> &mut Self {
        self.element.set_style(style);
        self
    }

    pub fn get_style(&self) -> Option<&ElementStyle> {
        self.element.get_style()
    }

    pub fn apply_style(&self, ctx: &mut dyn RenderContext) {
        Element::apply_style(ctx, self.element.get_style());
    }

    pub fn restore_style(&self, ctx: &mut dyn RenderContext) {
        Element::restore_style(ctx, self.element.get_style());
    }

    /// `draw(stave, x_shift)`.
    pub fn draw(&mut self, stave: &Stave, x_shift: f64, ctx: &mut dyn RenderContext) {
        match &self.kind {
            StaveModifierKind::Barline(_) => Barline::draw(self, stave, ctx),
            StaveModifierKind::Clef(_) => Clef::draw(self, stave, ctx),
            StaveModifierKind::KeySignature(_) => KeySignature::draw(self, stave, ctx),
            StaveModifierKind::TimeSignature(_) => TimeSignature::draw(self, stave, ctx),
            StaveModifierKind::Repetition(_) => Repetition::draw(self, stave, x_shift, ctx),
            StaveModifierKind::StaveSection(_) => StaveSection::draw(self, stave, x_shift, ctx),
            StaveModifierKind::StaveTempo(_) => StaveTempo::draw(self, stave, x_shift, ctx),
            StaveModifierKind::StaveText(_) => StaveText::draw(self, stave, ctx),
            StaveModifierKind::Volta(_) => Volta::draw(self, stave, x_shift, ctx),
        }
    }
}
