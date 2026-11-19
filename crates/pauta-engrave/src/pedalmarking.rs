//! Port of `src/pedalmarking.js` (VexFlow 1.2.93 + OSMD VexFlowPatch): sustain pedal markings
//! as text ("Ped." / "*" glyphs or custom text), brackets, or both. A plain struct owned by the
//! caller.
//!
//! The patch's additions are all here: the open-ended styles, `setEndStave`, `EndsStave`,
//! `BeginsStave`, `ChangeBegin`, `ChangeEnd`, and `null` notes (a pedal ending past the last
//! note, measured from the end stave). Left out: the debug logging.
//!
//! The constructor's `this.style = PedalMarking.TEXT` reads a static that does not exist, so a
//! new marking has no style (`None`) and draws nothing until `setStyle`.

use crate::element::Element;
use crate::glyph::Glyph;
use crate::note::Note;
use crate::render_context::RenderContext;
use crate::stavemodifier::Position;
use crate::stavenote::StaveNote;
use crate::vex;
use crate::vf::{NoteId, StaveId, Vf};

/// `PedalMarking.Styles`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PedalStyle {
    Text = 1,
    Bracket = 2,
    Mixed = 3,
    /// VexFlowPatch.
    MixedOpenEnd = 4,
    /// VexFlowPatch.
    BracketOpenBegin = 5,
    /// VexFlowPatch.
    BracketOpenEnd = 6,
    /// VexFlowPatch.
    BracketOpenBoth = 7,
}

impl PedalStyle {
    /// `PedalMarking.StylesString`.
    pub fn from_string(s: &str) -> Option<PedalStyle> {
        Some(match s {
            "text" => PedalStyle::Text,
            "bracket" => PedalStyle::Bracket,
            "mixed" => PedalStyle::Mixed,
            "mixed_open_end" => PedalStyle::MixedOpenEnd,
            "bracket_open_begin" => PedalStyle::BracketOpenBegin,
            "bracket_open_end" => PedalStyle::BracketOpenEnd,
            "bracket_open_both" => PedalStyle::BracketOpenBoth,
            _ => return None,
        })
    }

    pub fn from_value(v: f64) -> Option<PedalStyle> {
        [
            PedalStyle::Text,
            PedalStyle::Bracket,
            PedalStyle::Mixed,
            PedalStyle::MixedOpenEnd,
            PedalStyle::BracketOpenBegin,
            PedalStyle::BracketOpenEnd,
            PedalStyle::BracketOpenBoth,
        ]
        .into_iter()
        .find(|&s| f64::from(s as i32) == v)
    }
}

/// One entry of `PedalMarking.GLYPHS`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PedalGlyph {
    pub code: &'static str,
    pub x_shift: f64,
    pub y_shift: f64,
}

/// `{ family, size, weight }`.
#[derive(Clone, Debug, PartialEq)]
pub struct PedalFont {
    pub family: String,
    pub size: f64,
    pub weight: String,
}

/// `render_options`.
#[derive(Clone, Debug, PartialEq)]
pub struct PedalMarkingRenderOptions {
    pub bracket_height: f64,
    pub text_margin_right: f64,
    pub bracket_line_width: f64,
    pub glyph_point_size: f64,
    pub color: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PedalMarking {
    pub element: Element,
    /// VexFlowPatch `EndsStave`: the release goes to the end of the (end) stave.
    pub ends_stave: bool,
    /// VexFlowPatch `BeginsStave` (set by OSMD): the depress starts at the stave's note start.
    pub begins_stave: bool,
    /// VexFlowPatch `ChangeBegin`: the pedal starts with a pedal change (a notch).
    pub change_begin: bool,
    /// VexFlowPatch `ChangeEnd`: the pedal ends with a pedal change.
    pub change_end: bool,
    /// Alternately depress and release; `None` is OSMD's missing end note.
    pub notes: Vec<Option<NoteId>>,
    pub style: Option<PedalStyle>,
    pub line: f64,
    pub custom_depress_text: String,
    pub custom_release_text: String,
    pub font: PedalFont,
    pub render_options: PedalMarkingRenderOptions,
    /// VexFlowPatch `setEndStave`.
    pub end_stave: Option<StaveId>,
    /// NaN until `setEndStave`.
    pub end_stave_added_width: f64,
    /// NaN until `setEndStave` (written by `drawBracketed`, read by nobody in VexFlow).
    pub start_margin: f64,
    pub end_margin: f64,
}

/// `drawPedalGlyph(name, context, x, y, point)`.
fn draw_pedal_glyph(glyph_data: PedalGlyph, ctx: &mut dyn RenderContext, x: f64, y: f64, point: f64) {
    let mut glyph = Glyph::new(glyph_data.code, point);
    glyph.render(ctx, x + glyph_data.x_shift, y + glyph_data.y_shift);
}

impl PedalMarking {
    /// `PedalMarking.GLYPHS.pedal_depress`.
    pub const PEDAL_DEPRESS: PedalGlyph = PedalGlyph { code: "v36", x_shift: -10.0, y_shift: 0.0 };
    /// `PedalMarking.GLYPHS.pedal_release`.
    pub const PEDAL_RELEASE: PedalGlyph = PedalGlyph { code: "v5d", x_shift: -2.0, y_shift: 3.0 };

    /// `PedalMarking.createSustain(notes)`.
    pub fn create_sustain(notes: Vec<Option<NoteId>>) -> PedalMarking {
        PedalMarking::new(notes)
    }

    /// `PedalMarking.createSostenuto(notes)`.
    pub fn create_sostenuto(notes: Vec<Option<NoteId>>) -> PedalMarking {
        let mut pedal = PedalMarking::new(notes);
        pedal.set_style(PedalStyle::Mixed);
        pedal.set_custom_text(Some("Sost. Ped."), None);
        pedal
    }

    /// `PedalMarking.createUnaCorda(notes)`.
    pub fn create_una_corda(notes: Vec<Option<NoteId>>) -> PedalMarking {
        let mut pedal = PedalMarking::new(notes);
        pedal.set_style(PedalStyle::Text);
        pedal.set_custom_text(Some("una corda"), Some("tre corda"));
        pedal
    }

    pub fn new(notes: Vec<Option<NoteId>>) -> PedalMarking {
        PedalMarking {
            element: Element::with_type("PedalMarking"),
            ends_stave: false,
            begins_stave: false,
            change_begin: false,
            change_end: false,
            notes,
            style: None,
            line: 0.0,
            custom_depress_text: String::new(),
            custom_release_text: String::new(),
            font: PedalFont { family: "Times New Roman".into(), size: 12.0, weight: "italic bold".into() },
            render_options: PedalMarkingRenderOptions {
                bracket_height: 10.0,
                text_margin_right: 6.0,
                bracket_line_width: 1.0,
                glyph_point_size: 40.0,
                color: "black".into(),
            },
            end_stave: None,
            end_stave_added_width: f64::NAN,
            start_margin: f64::NAN,
            end_margin: f64::NAN,
        }
    }

    /// `setEndStave(stave)` (VexFlowPatch): also adds up the widths of its end modifiers.
    pub fn set_end_stave(&mut self, vf: &Vf, stave: StaveId) {
        self.end_stave = Some(stave);
        self.end_stave_added_width = 0.0;
        self.start_margin = 0.0;
        self.end_margin = 0.0;
        for next_mod in &vf[stave].modifiers {
            if next_mod.position == Position::End && vex::truthy(next_mod.width) {
                self.end_stave_added_width += next_mod.width;
            }
        }
    }

    /// `setCustomText(depress, release)`: `None` (or empty) is no custom text.
    pub fn set_custom_text(&mut self, depress: Option<&str>, release: Option<&str>) -> &mut Self {
        self.custom_depress_text = depress.unwrap_or("").to_string();
        self.custom_release_text = release.unwrap_or("").to_string();
        self
    }

    /// `setStyle(style)`.
    pub fn set_style(&mut self, style: PedalStyle) -> &mut Self {
        self.style = Some(style);
        self
    }

    pub fn set_line(&mut self, line: f64) -> &mut Self {
        self.line = line;
        self
    }

    fn end_stave(&self) -> StaveId {
        self.end_stave.expect("pedalmarking.js: a missing note needs setEndStave")
    }

    /// `drawBracketed()`.
    pub fn draw_bracketed(&mut self, vf: &mut Vf, ctx: &mut dyn RenderContext) {
        use PedalStyle::*;
        let mut is_pedal_depressed = false;
        let mut prev_x = f64::NAN;
        let mut prev_y = f64::NAN;
        let margin = self.render_options.text_margin_right;
        let notes = self.notes.clone();

        for (index, &note) in notes.iter().enumerate() {
            is_pedal_depressed = !is_pedal_depressed;
            let mut x;
            if let Some(n) = note {
                Note::format_stave(vf, n);
                x = StaveNote::get_note_head_begin_x(&vf[n], vf);
                if self.begins_stave {
                    let stave = vf[n].stave.expect("pedalmarking.js: the note has no stave");
                    x = vf[stave].get_note_start_x();
                }
            } else {
                x = vf[self.end_stave()].end_x + self.end_stave_added_width;
            }

            if !self.ends_stave {
                if let Some(n) = note {
                    if !is_pedal_depressed {
                        match self.style {
                            Some(BracketOpenEnd | BracketOpenBoth | MixedOpenEnd) => {
                                x = StaveNote::get_note_head_end_x(&vf[n], vf);
                            }
                            _ => {
                                if self.change_end {
                                    x = vf[n].get_absolute_x(vf);
                                } else {
                                    x = StaveNote::get_note_head_begin_x(&vf[n], vf) - margin;
                                    self.start_margin = -margin;
                                }
                            }
                        }
                    } else if self.change_begin {
                        x = vf[n].get_absolute_x(vf);
                    }
                }
            } else if !is_pedal_depressed {
                if let Some(n) = note {
                    if self.change_end {
                        x = vf[n].get_absolute_x(vf);
                    } else {
                        let stave = vf[n].stave.expect("pedalmarking.js: the note has no stave");
                        x = vf[stave].end_x + self.end_stave_added_width - margin;
                    }
                } else {
                    x = vf[self.end_stave()].end_x + self.end_stave_added_width - margin;
                }
                self.end_margin = -margin;
            } else if self.change_begin {
                x = vf[note.expect("pedalmarking.js: note is null")].get_absolute_x(vf);
            }

            let stave = match note {
                Some(n) => vf[n].stave.expect("pedalmarking.js: the note has no stave"),
                None => self.end_stave(),
            };
            let mut y = vf[stave].get_y_for_bottom_text(self.line + 3.0);
            if vex::truthy(prev_y) && prev_y > y {
                y = prev_y;
            }

            let next_is_same = notes.get(index + 1) == Some(&note);
            let prev_is_same = index.checked_sub(1).and_then(|i| notes.get(i)) == Some(&note);

            let mut x_shift;
            if is_pedal_depressed {
                x_shift = if prev_is_same { 5.0 } else { 0.0 };

                if matches!(self.style, Some(Mixed | MixedOpenEnd)) && !prev_is_same {
                    if !self.custom_depress_text.is_empty() {
                        let text_width = ctx.measure_text(&self.custom_depress_text).width;
                        ctx.fill_text(&self.custom_depress_text, x - (text_width / 2.0), y);
                        x_shift = (text_width / 2.0) + margin;
                    } else {
                        draw_pedal_glyph(PedalMarking::PEDAL_DEPRESS, ctx, x, y, self.render_options.glyph_point_size);
                        x_shift = 20.0 + margin;
                    }
                } else {
                    ctx.begin_path();
                    if matches!(self.style, Some(BracketOpenBegin | BracketOpenBoth)) {
                        ctx.move_to(x + x_shift, y);
                    } else {
                        if self.change_begin {
                            x += 5.0;
                        }
                        ctx.move_to(x, y - self.render_options.bracket_height);
                        if self.change_begin {
                            x += 5.0;
                        }
                        ctx.line_to(x + x_shift, y);
                    }
                    ctx.stroke();
                    ctx.close_path();
                }
            } else {
                x_shift = if next_is_same && !self.ends_stave { -5.0 } else { 0.0 };

                ctx.begin_path();
                ctx.move_to(prev_x, prev_y);
                ctx.line_to(x + x_shift, y);
                if !matches!(self.style, Some(BracketOpenEnd | MixedOpenEnd | BracketOpenBoth)) {
                    if self.change_end {
                        x += 5.0;
                    }
                    ctx.line_to(x, y - self.render_options.bracket_height);
                }
                ctx.stroke();
                ctx.close_path();
            }

            prev_x = x + x_shift;
            prev_y = y;
        }
    }

    /// `drawText()`: "Ped." / "*" glyphs, or the custom texts, under the notes.
    pub fn draw_text(&mut self, vf: &mut Vf, ctx: &mut dyn RenderContext) {
        let mut is_pedal_depressed = false;
        let point = self.render_options.glyph_point_size;

        for note in self.notes.clone() {
            let Some(n) = note else { continue };
            is_pedal_depressed = !is_pedal_depressed;
            let stave = vf[n].stave.expect("pedalmarking.js: the note has no stave");
            Note::format_stave(vf, n);
            let x = vf[n].get_absolute_x(vf);
            let y = vf[stave].get_y_for_bottom_text(self.line + 3.0);

            let (text, glyph) = if is_pedal_depressed {
                (&self.custom_depress_text, PedalMarking::PEDAL_DEPRESS)
            } else {
                (&self.custom_release_text, PedalMarking::PEDAL_RELEASE)
            };
            if !text.is_empty() {
                let text_width = ctx.measure_text(text).width;
                ctx.fill_text(text, x - (text_width / 2.0), y);
            } else {
                draw_pedal_glyph(glyph, ctx, x, y, point);
            }
        }
    }

    /// `setContext(ctx).draw()`.
    pub fn draw(&mut self, vf: &mut Vf, ctx: &mut dyn RenderContext) -> vex::Result<()> {
        self.element.set_rendered(true);

        ctx.save();
        ctx.set_stroke_style(&self.render_options.color);
        ctx.set_fill_style(&self.render_options.color);
        ctx.set_font(&self.font.family, self.font.size, Some(&self.font.weight));

        match self.style {
            Some(PedalStyle::Text) => self.draw_text(vf, ctx),
            Some(_) => {
                ctx.set_line_width(self.render_options.bracket_line_width);
                self.draw_bracketed(vf, ctx);
            }
            None => {}
        }

        ctx.restore();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn styles_by_name_and_value() {
        assert_eq!(PedalStyle::from_string("mixed_open_end"), Some(PedalStyle::MixedOpenEnd));
        assert_eq!(PedalStyle::from_value(7.0), Some(PedalStyle::BracketOpenBoth));
        assert_eq!(PedalStyle::from_value(8.0), None);
        let p = PedalMarking::create_una_corda(vec![]);
        assert_eq!((p.style, p.custom_release_text.as_str()), (Some(PedalStyle::Text), "tre corda"));
        assert_eq!(PedalMarking::new(vec![]).style, None);
    }
}
