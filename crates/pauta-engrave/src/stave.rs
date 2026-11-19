//! Port of `src/stave.js` (VexFlow 1.2.93 + OSMD VexFlowPatch).
//!
//! The stave owns its modifiers (`modifiers`, a `Vec<StaveModifier>`); `getModifiers` returns
//! indices into it. Modifier methods that read the stave get it as `&Stave` while the list is
//! taken out of it (`std::mem::take`), which is how `format` and `draw` call them.
//!
//! DIVERGENCE: OSMD replaces `getBottomLineY` per instance (`VexFlowMeasure.setLineNumber`);
//! `bottom_line_y_line` holds the line its replacement reads instead.

use crate::boundingbox::BoundingBox;
use crate::clef::Clef;
use crate::element::{Element, ElementStyle};
use crate::keysignature::KeySignature;
use crate::render_context::RenderContext;
use crate::stavebarline::{Barline, BarlineType};
use crate::stavemodifier::{Position, StaveModifier, StaveModifierKind};
use crate::staverepetition::{Repetition, RepetitionType};
use crate::stavesection::StaveSection;
use crate::stavetempo::{StaveTempo, Tempo};
use crate::stavetext::{StaveText, StaveTextOptions};
use crate::stavevolta::{Volta, VoltaType};
use crate::tables;
use crate::timesignature::TimeSignature;
use crate::vex;
use crate::vf::{StaveId, Vf};

/// `{ visible }` of `options.line_config`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LineConfig {
    pub visible: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StaveOptions {
    pub vertical_bar_width: f64,
    pub glyph_spacing_px: f64,
    pub num_lines: f64,
    pub fill_style: String,
    pub left_bar: bool,
    pub right_bar: bool,
    pub spacing_between_lines_px: f64,
    pub space_above_staff_ln: f64,
    pub space_below_staff_ln: f64,
    pub top_text_position: f64,
    pub line_config: Vec<LineConfig>,
    pub bottom_text_position: f64,
}

impl Default for StaveOptions {
    fn default() -> Self {
        StaveOptions {
            vertical_bar_width: 10.0,
            glyph_spacing_px: 10.0,
            num_lines: 5.0,
            fill_style: "#999999".to_string(),
            left_bar: true,
            right_bar: true,
            spacing_between_lines_px: 10.0,
            space_above_staff_ln: 4.0,
            space_below_staff_ln: 4.0,
            top_text_position: 1.0,
            line_config: Vec::new(),
            bottom_text_position: 0.0,
        }
    }
}

/// `this.font`.
#[derive(Clone, Debug, PartialEq)]
pub struct StaveFont {
    pub family: String,
    pub size: f64,
    pub weight: String,
}

/// `this.bounds`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StaveBounds {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Stave {
    pub element: Element,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub formatted: bool,
    pub start_x: f64,
    pub end_x: f64,
    pub modifiers: Vec<StaveModifier>,
    pub measure: f64,
    pub clef: String,
    pub end_clef: Option<String>,
    pub font: StaveFont,
    pub options: StaveOptions,
    pub bounds: StaveBounds,
    pub height: f64,
    /// See the module docs.
    pub bottom_line_y_line: Option<BottomLine>,
    /// A `TabStave` (tabstave.js), whose `getYForGlyphs` is overridden.
    pub tab: bool,
}

/// What OSMD's `getBottomLineY` replacement reads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BottomLine {
    /// `this.getYForLine(this.options.num_lines)`.
    NumLines,
    /// `this.getYForLine(line)`.
    Line(f64),
}

impl Stave {
    /// `new Stave(x, y, width, options)`: `options` replaces the defaults it sets
    /// (`Vex.Merge`), before the lines are reset.
    pub fn new(x: f64, y: f64, width: f64, options: StaveOptions) -> Stave {
        let element = Element::with_type("Stave");
        let mut stave = Stave {
            element,
            x,
            y,
            width,
            formatted: false,
            start_x: x + 5.0,
            end_x: x + width,
            modifiers: Vec::new(),
            measure: 0.0,
            clef: "treble".to_string(),
            end_clef: None,
            font: StaveFont { family: "sans-serif".to_string(), size: 8.0, weight: String::new() },
            options,
            bounds: StaveBounds { x, y, w: width, h: 0.0 },
            height: 0.0,
            bottom_line_y_line: None,
            tab: false,
        };
        stave.reset_lines();

        let left = if stave.options.left_bar { BarlineType::Single } else { BarlineType::None };
        stave.add_modifier(Barline::new(left), None);
        let right = if stave.options.right_bar { BarlineType::Single } else { BarlineType::None };
        stave.add_end_modifier(Barline::new(right));
        stave
    }

    pub fn space(&self, spacing: f64) -> f64 {
        self.options.spacing_between_lines_px * spacing
    }

    pub fn reset_lines(&mut self) {
        self.options.line_config = Vec::new();
        let mut i = 0.0;
        while i < self.options.num_lines {
            self.options.line_config.push(LineConfig { visible: true });
            i += 1.0;
        }
        self.height = (self.options.num_lines + self.options.space_above_staff_ln) * self.options.spacing_between_lines_px;
        self.options.bottom_text_position = self.options.num_lines;
    }

    /// Aligns note start, repeat-begin barlines and time signatures of vertically stacked staves.
    /// JS calls it on any stave instance; it only uses the argument.
    pub fn format_beg_modifiers(vf: &mut Vf, staves: &[StaveId]) {
        let mut max_x = 0.0;
        for &s in staves {
            let x = vf[s].get_note_start_x();
            if x > max_x {
                max_x = x;
            }
        }
        for &s in staves {
            vf[s].set_note_start_x(max_x);
        }

        max_x = 0.0;
        for &s in staves {
            let stave = &vf[s];
            for i in stave.get_modifiers(Some(Position::Begin), Some(Barline::CATEGORY)) {
                let m = &stave.modifiers[i];
                if is_barline_type(m, BarlineType::RepeatBegin) && m.get_x() > max_x {
                    max_x = m.get_x();
                }
            }
        }
        for &s in staves {
            let stave = &mut vf[s];
            for i in stave.get_modifiers(Some(Position::Begin), Some(Barline::CATEGORY)) {
                if is_barline_type(&stave.modifiers[i], BarlineType::RepeatBegin) {
                    stave.modifiers[i].set_x(max_x);
                }
            }
        }

        max_x = 0.0;
        for &s in staves {
            let stave = &vf[s];
            for i in stave.get_modifiers(Some(Position::Begin), Some(TimeSignature::CATEGORY)) {
                if stave.modifiers[i].get_x() > max_x {
                    max_x = stave.modifiers[i].get_x();
                }
            }
        }
        for &s in staves {
            let stave = &mut vf[s];
            for i in stave.get_modifiers(Some(Position::Begin), Some(TimeSignature::CATEGORY)) {
                stave.modifiers[i].set_x(max_x);
            }
        }
    }

    pub fn get_options(&self) -> &StaveOptions {
        &self.options
    }

    pub fn set_note_start_x(&mut self, x: f64) -> &mut Self {
        if !self.formatted {
            self.format();
        }
        self.set_start_x(x);
        self
    }

    pub fn set_start_x(&mut self, x: f64) {
        self.start_x = x;
    }

    pub fn get_note_start_x(&mut self) -> f64 {
        if !self.formatted {
            self.format();
        }
        self.start_x
    }

    pub fn get_note_end_x(&mut self) -> f64 {
        if !self.formatted {
            self.format();
        }
        self.end_x
    }

    pub fn get_tie_start_x(&self) -> f64 {
        self.start_x
    }

    pub fn get_tie_end_x(&self) -> f64 {
        self.x + self.width
    }

    pub fn get_x(&self) -> f64 {
        self.x
    }

    pub fn get_num_lines(&self) -> f64 {
        self.options.num_lines
    }

    /// `setNumLines(lines)`: `parseInt(lines, 10)`.
    pub fn set_num_lines(&mut self, lines: f64) -> &mut Self {
        self.options.num_lines = vex::parse_int_number(lines);
        self.reset_lines();
        self
    }

    pub fn set_y(&mut self, y: f64) -> &mut Self {
        self.y = y;
        self
    }

    pub fn get_top_line_top_y(&self) -> f64 {
        self.get_y_for_line(0.0) - (tables::STAVE_LINE_THICKNESS / 2.0)
    }

    pub fn get_bottom_line_bottom_y(&self) -> f64 {
        self.get_y_for_line(self.get_num_lines() - 1.0) + (tables::STAVE_LINE_THICKNESS / 2.0)
    }

    pub fn set_x(&mut self, x: f64) -> &mut Self {
        let shift = x - self.x;
        self.formatted = false;
        self.x = x;
        self.start_x += shift;
        self.end_x += shift;
        for m in &mut self.modifiers {
            if !m.x.is_nan() {
                m.x += shift;
            }
        }
        self
    }

    pub fn set_width(&mut self, width: f64) -> &mut Self {
        self.formatted = false;
        self.width = width;
        self.end_x = self.x + width;
        self
    }

    pub fn get_width(&self) -> f64 {
        self.width
    }

    /// The stave's style: the fill style for fill and stroke, the line thickness, then
    /// `this.style` on top.
    pub fn get_style(&self) -> ElementStyle {
        let mut style = ElementStyle {
            shadow_color: None,
            shadow_blur: None,
            fill_style: Some(self.options.fill_style.clone()),
            stroke_style: Some(self.options.fill_style.clone()),
            line_width: Some(tables::STAVE_LINE_THICKNESS),
        };
        if let Some(own) = &self.element.style {
            if own.shadow_color.is_some() {
                style.shadow_color.clone_from(&own.shadow_color);
            }
            if own.shadow_blur.is_some() {
                style.shadow_blur = own.shadow_blur;
            }
            if own.fill_style.is_some() {
                style.fill_style.clone_from(&own.fill_style);
            }
            if own.stroke_style.is_some() {
                style.stroke_style.clone_from(&own.stroke_style);
            }
            if own.line_width.is_some() {
                style.line_width = own.line_width;
            }
        }
        style
    }

    pub fn set_measure(&mut self, measure: f64) -> &mut Self {
        self.measure = measure;
        self
    }

    /// Pixels from the stave start to where notes may begin after the modifier at `index`.
    pub fn get_modifier_x_shift(&mut self, _index: usize) -> f64 {
        if !self.formatted {
            self.format();
        }

        if self.get_modifiers(Some(Position::Begin), None).len() == 1 {
            return 0.0;
        }

        let mut start_x = self.start_x - self.x;
        let beg_barline = &self.modifiers[0];
        if is_barline_type(beg_barline, BarlineType::RepeatBegin) && start_x > beg_barline.width {
            start_x -= beg_barline.width;
        }
        start_x
    }

    pub fn set_repetition_type_left(&mut self, type_: RepetitionType, y: f64) -> &mut Self {
        self.modifiers.push(Repetition::new(type_, self.x, y));
        self
    }

    pub fn set_repetition_type_right(&mut self, type_: RepetitionType, y: f64) -> &mut Self {
        self.modifiers.push(Repetition::new(type_, self.x, y));
        self
    }

    pub fn set_volta_type(&mut self, type_: VoltaType, number_t: &str, y: f64) -> &mut Self {
        self.modifiers.push(Volta::new(type_, number_t, self.x, y));
        self
    }

    /// `setSection(section, y, xOffset = 0, fontSize = 12)` (VexFlowPatch adds the last two).
    pub fn set_section(&mut self, section: &str, y: f64, x_offset: Option<f64>, font_size: Option<f64>) -> &mut Self {
        let mut stave_section = StaveSection::new(section, self.x + x_offset.unwrap_or(0.0), y);
        if let StaveModifierKind::StaveSection(s) = &mut stave_section.kind {
            s.font.size = font_size.unwrap_or(12.0);
        }
        self.modifiers.push(stave_section);
        self
    }

    pub fn set_tempo(&mut self, tempo: Tempo, y: f64) -> &mut Self {
        self.modifiers.push(StaveTempo::new(tempo, self.x, y));
        self
    }

    pub fn set_text(&mut self, text: &str, position: Position, options: StaveTextOptions) -> &mut Self {
        self.modifiers.push(StaveText::new(text, position, options));
        self
    }

    pub fn get_height(&self) -> f64 {
        self.height
    }

    pub fn get_spacing_between_lines(&self) -> f64 {
        self.options.spacing_between_lines_px
    }

    pub fn get_bounding_box(&self) -> BoundingBox {
        BoundingBox::new(self.x, self.y, self.width, self.get_bottom_y() - self.y)
    }

    pub fn get_bottom_y(&self) -> f64 {
        let options = &self.options;
        let spacing = options.spacing_between_lines_px;
        self.get_y_for_line(options.num_lines) + (options.space_below_staff_ln * spacing)
    }

    pub fn get_bottom_line_y(&self) -> f64 {
        match self.bottom_line_y_line {
            Some(BottomLine::Line(line)) => self.get_y_for_line(line),
            Some(BottomLine::NumLines) | None => self.get_y_for_line(self.options.num_lines),
        }
    }

    /// The y of the *center* of a staff line.
    pub fn get_y_for_line(&self, line: f64) -> f64 {
        let options = &self.options;
        let spacing = options.spacing_between_lines_px;
        let headroom = options.space_above_staff_ln;
        self.y + (line * spacing) + (headroom * spacing)
    }

    pub fn get_line_for_y(&self, y: f64) -> f64 {
        let options = &self.options;
        let spacing = options.spacing_between_lines_px;
        let headroom = options.space_above_staff_ln;
        ((y - self.y) / spacing) - headroom
    }

    /// `getYForTopText(line)`; a falsy line counts as 0.
    pub fn get_y_for_top_text(&self, line: f64) -> f64 {
        let l = if vex::truthy(line) { line } else { 0.0 };
        self.get_y_for_line(-l - self.options.top_text_position)
    }

    pub fn get_y_for_bottom_text(&self, line: f64) -> f64 {
        let l = if vex::truthy(line) { line } else { 0.0 };
        self.get_y_for_line(self.options.bottom_text_position + l)
    }

    pub fn get_y_for_note(&self, line: f64) -> f64 {
        let options = &self.options;
        let spacing = options.spacing_between_lines_px;
        let headroom = options.space_above_staff_ln;
        self.y + (headroom * spacing) + (5.0 * spacing) - (line * spacing)
    }

    pub fn get_y_for_glyphs(&self) -> f64 {
        if self.tab {
            return self.get_y_for_line(2.5);
        }
        self.get_y_for_line(3.0)
    }

    /// `addModifier(modifier, position)`. The first two modifiers are the barlines the
    /// constructor adds.
    pub fn add_modifier(&mut self, mut modifier: StaveModifier, position: Option<Position>) -> &mut Self {
        if let Some(position) = position {
            modifier.set_position(position);
        }
        modifier.set_stave(self);
        self.formatted = false;
        self.modifiers.push(modifier);
        self
    }

    pub fn add_end_modifier(&mut self, modifier: StaveModifier) -> &mut Self {
        self.add_modifier(modifier, Some(Position::End))
    }

    /// Only none, single and repeat-begin are valid at the start.
    pub fn set_beg_bar_type(&mut self, type_: BarlineType) -> &mut Self {
        if matches!(type_, BarlineType::Single | BarlineType::RepeatBegin | BarlineType::None) {
            Barline::set_type(&mut self.modifiers[0], type_);
            self.formatted = false;
        }
        self
    }

    pub fn set_end_bar_type(&mut self, type_: BarlineType) -> &mut Self {
        if type_ != BarlineType::RepeatBegin {
            Barline::set_type(&mut self.modifiers[1], type_);
            self.formatted = false;
        }
        self
    }

    pub fn set_clef(&mut self, clef_spec: &str, size: Option<&str>, annotation: Option<&str>, position: Option<Position>) -> &mut Self {
        let position = position.unwrap_or(Position::Begin);

        if position == Position::End {
            self.end_clef = Some(clef_spec.to_string());
        } else {
            self.clef = clef_spec.to_string();
        }

        let clefs = self.get_modifiers(Some(position), Some(Clef::CATEGORY));
        if clefs.is_empty() {
            self.add_clef(clef_spec, size, annotation, Some(position));
        } else if let StaveModifierKind::Clef(c) = &mut self.modifiers[clefs[0]].kind {
            c.set_type(clef_spec, size, annotation);
        }
        self
    }

    pub fn set_end_clef(&mut self, clef_spec: &str, size: Option<&str>, annotation: Option<&str>) -> &mut Self {
        self.set_clef(clef_spec, size, annotation, Some(Position::End))
    }

    pub fn set_key_signature(&mut self, key_spec: &str, cancel_key_spec: Option<&str>, position: Option<Position>) -> &mut Self {
        let position = position.unwrap_or(Position::Begin);

        let key_signatures = self.get_modifiers(Some(position), Some(KeySignature::CATEGORY));
        if key_signatures.is_empty() {
            self.add_key_signature(key_spec, cancel_key_spec, Some(position));
        } else if let StaveModifierKind::KeySignature(k) = &mut self.modifiers[key_signatures[0]].kind {
            k.set_key_sig(key_spec, cancel_key_spec, None);
        }
        self
    }

    pub fn set_end_key_signature(&mut self, key_spec: &str, cancel_key_spec: Option<&str>) -> &mut Self {
        self.set_key_signature(key_spec, cancel_key_spec, Some(Position::End))
    }

    pub fn set_time_signature(
        &mut self,
        time_spec: &str,
        custom_padding: Option<f64>,
        position: Option<Position>,
    ) -> vex::Result<&mut Self> {
        let position = position.unwrap_or(Position::Begin);

        let time_signatures = self.get_modifiers(Some(position), Some(TimeSignature::CATEGORY));
        if time_signatures.is_empty() {
            self.add_time_signature(time_spec, custom_padding, Some(position))?;
        } else if let StaveModifierKind::TimeSignature(t) = &mut self.modifiers[time_signatures[0]].kind {
            t.set_time_sig(time_spec)?;
        }
        Ok(self)
    }

    pub fn set_end_time_signature(&mut self, time_spec: &str, custom_padding: Option<f64>) -> vex::Result<&mut Self> {
        self.set_time_signature(time_spec, custom_padding, Some(Position::End))
    }

    pub fn add_key_signature(&mut self, key_spec: &str, cancel_key_spec: Option<&str>, position: Option<Position>) -> &mut Self {
        let position = position.unwrap_or(Position::Begin);
        let mut k = KeySignature::new(key_spec, cancel_key_spec, None);
        k.set_position(position);
        self.add_modifier(k, Some(position))
    }

    pub fn add_clef(&mut self, clef: &str, size: Option<&str>, annotation: Option<&str>, position: Option<Position>) -> &mut Self {
        match position {
            None | Some(Position::Begin) => self.clef = clef.to_string(),
            Some(Position::End) => self.end_clef = Some(clef.to_string()),
            _ => {}
        }
        self.add_modifier(Clef::new(clef, size, annotation), position)
    }

    pub fn add_end_clef(&mut self, clef: &str, size: Option<&str>, annotation: Option<&str>) -> &mut Self {
        self.add_clef(clef, size, annotation, Some(Position::End))
    }

    pub fn add_time_signature(&mut self, time_spec: &str, custom_padding: Option<f64>, position: Option<Position>) -> vex::Result<&mut Self> {
        let t = TimeSignature::new(Some(time_spec), custom_padding, None)?;
        Ok(self.add_modifier(t, position))
    }

    pub fn add_end_time_signature(&mut self, time_spec: &str, custom_padding: Option<f64>) -> vex::Result<&mut Self> {
        self.add_time_signature(time_spec, custom_padding, Some(Position::End))
    }

    /// Deprecated in VexFlow.
    pub fn add_treble_glyph(&mut self) -> &mut Self {
        self.add_clef("treble", None, None, None)
    }

    /// `getModifiers(position, category)`: indices into `self.modifiers`, in order.
    pub fn get_modifiers(&self, position: Option<Position>, category: Option<&str>) -> Vec<usize> {
        (0..self.modifiers.len())
            .filter(|&i| {
                let m = &self.modifiers[i];
                position.is_none_or(|p| p == m.get_position()) && category.is_none_or(|c| c == m.get_category())
            })
            .collect()
    }

    /// The bubble sort of `sortByCategory`; categories missing from `order` never compare
    /// greater (JS compares `undefined`).
    pub fn sort_by_category(items: &mut [usize], modifiers: &[StaveModifier], order: &[(&str, f64)]) {
        let rank = |i: usize| order.iter().find(|(c, _)| *c == modifiers[i].get_category()).map(|(_, r)| *r);
        for i in (0..items.len()).rev() {
            for j in 0..i {
                if let (Some(a), Some(b)) = (rank(items[j]), rank(items[j + 1]))
                    && a > b
                {
                    items.swap(j, j + 1);
                }
            }
        }
    }

    pub fn format(&mut self) {
        let mut mods = std::mem::take(&mut self.modifiers);
        let n = mods.len();
        let positioned = |mods: &[StaveModifier], p: Position| (0..mods.len()).filter(|&i| mods[i].get_position() == p).collect::<Vec<_>>();
        let mut beg_modifiers = positioned(&mods, Position::Begin);
        let mut end_modifiers = positioned(&mods, Position::End);

        Stave::sort_by_category(
            &mut beg_modifiers,
            &mods,
            &[("barlines", 0.0), ("clefs", 1.0), ("keysignatures", 2.0), ("timesignatures", 3.0)],
        );
        Stave::sort_by_category(
            &mut end_modifiers,
            &mods,
            &[("timesignatures", 0.0), ("keysignatures", 1.0), ("barlines", 2.0), ("clefs", 3.0)],
        );

        if beg_modifiers.len() > 1 && is_barline_type(&mods[0], BarlineType::RepeatBegin) {
            let first = beg_modifiers.remove(0);
            beg_modifiers.push(first);
            mods.push(Barline::new(BarlineType::Single));
            beg_modifiers.insert(0, mods.len() - 1);
        }

        if end_modifiers.iter().position(|&i| i == 1).is_some_and(|p| p > 0) {
            mods.push(Barline::new(BarlineType::None));
            end_modifiers.insert(0, mods.len() - 1);
        }

        let mut offset = 0.0;
        let mut x = self.x;
        for (i, &idx) in beg_modifiers.iter().enumerate() {
            let modifier = &mut mods[idx];
            let padding = modifier.get_padding(self, Some(i as f64 + offset));
            let mut width = modifier.get_width(self);
            // VexFlowPatch: a NaN (undefined) width would throw later.
            if width.is_nan() {
                modifier.set_width(10.0);
                width = 10.0;
            }

            x += padding;
            let modifier_x = modifier.get_x();
            if modifier_x > x {
                // VexFlowPatch: keep an x that formatBegModifiers already moved further.
                x = modifier_x;
            } else {
                modifier.set_x(x);
            }
            x += width;

            if padding + width == 0.0 {
                offset -= 1.0;
            }
        }

        // VexFlowPatch: keep a start_x that formatBegModifiers already moved further.
        if x > self.start_x {
            self.set_start_x(x);
        }
        x = self.x + self.width;

        let mut last_barline_idx = 0;
        for (i, &idx) in end_modifiers.iter().enumerate() {
            let modifier = &mut mods[idx];
            last_barline_idx = if modifier.get_category() == "barlines" { i } else { last_barline_idx };

            let mut right = 0.0;
            let mut left = 0.0;
            let mut padding_right = 0.0;
            let mut padding_left = 0.0;
            let or0 = |v: f64| if vex::truthy(v) { v } else { 0.0 };

            if let Some(layout_metrics) = modifier.get_layout_metrics() {
                if i != 0 {
                    right = or0(layout_metrics.x_max);
                    padding_right = or0(layout_metrics.padding_right);
                }
                left = or0(-layout_metrics.x_min);
                padding_left = or0(layout_metrics.padding_left);

                if i == end_modifiers.len() - 1 {
                    padding_left = 0.0;
                }
            } else {
                padding_right = or0(modifier.get_padding(self, Some((i - last_barline_idx) as f64)));
                if i != 0 {
                    right = or0(modifier.get_width(self));
                }
                if i == 0 {
                    left = or0(modifier.get_width(self));
                }
            }
            x -= padding_right;
            x -= right;

            modifier.set_x(x);

            x -= left;
            x -= padding_left;
        }

        self.end_x = if end_modifiers.len() == 1 { self.x + self.width } else { x };
        self.formatted = true;

        mods.truncate(n);
        self.modifiers = mods;
    }

    /// Draws the lines, the modifiers and the measure number.
    pub fn draw(&mut self, ctx: &mut dyn RenderContext) -> &mut Self {
        self.element.set_rendered(true);

        if !self.formatted {
            self.format();
        }

        let num_lines = self.options.num_lines;
        let width = self.width;
        let x = self.x;

        let style = self.get_style();
        let mut line = 0.0;
        while line < num_lines {
            let y = self.get_y_for_line(line);

            Element::apply_style(ctx, Some(&style));
            if self.options.line_config[line as usize].visible {
                ctx.begin_path();
                ctx.move_to(x, y);
                ctx.line_to(x + width, y);
                ctx.stroke();
            }
            Element::restore_style(ctx, Some(&style));
            line += 1.0;
        }

        for i in 0..self.modifiers.len() {
            let x_shift = self.get_modifier_x_shift(i);
            let mut mods = std::mem::take(&mut self.modifiers);
            mods[i].apply_style(ctx);
            mods[i].draw(self, x_shift, ctx);
            mods[i].restore_style(ctx);
            self.modifiers = mods;
        }

        if self.measure > 0.0 {
            ctx.save();
            ctx.set_font(&self.font.family, self.font.size, Some(&self.font.weight));
            let measure = vex::js_number_to_string(self.measure);
            let text_width = ctx.measure_text(&measure).width;
            let y = self.get_y_for_top_text(0.0) + 3.0;
            ctx.fill_text(&measure, self.x - text_width / 2.0, y);
            ctx.restore();
        }
        self
    }

    /// Simple barlines for backward compatibility; also draws the stave's beginning bar.
    pub fn draw_vertical(&self, ctx: &mut dyn RenderContext, x: f64, is_double: bool) {
        self.draw_vertical_fixed(ctx, self.x + x, is_double);
    }

    pub fn draw_vertical_fixed(&self, ctx: &mut dyn RenderContext, x: f64, is_double: bool) {
        let top_line = self.get_y_for_line(0.0);
        let bottom_line = self.get_y_for_line(self.options.num_lines - 1.0);
        if is_double {
            ctx.fill_rect(x - 3.0, top_line, 1.0, bottom_line - top_line + 1.0);
        }
        ctx.fill_rect(x, top_line, 1.0, bottom_line - top_line + 1.0);
    }

    pub fn draw_vertical_bar(&self, ctx: &mut dyn RenderContext, x: f64) {
        self.draw_vertical_bar_fixed(ctx, self.x + x);
    }

    pub fn draw_vertical_bar_fixed(&self, ctx: &mut dyn RenderContext, x: f64) {
        let top_line = self.get_y_for_line(0.0);
        let bottom_line = self.get_y_for_line(self.options.num_lines - 1.0);
        ctx.fill_rect(x, top_line, 1.0, bottom_line - top_line + 1.0);
    }

    pub fn get_config_for_lines(&self) -> &[LineConfig] {
        &self.options.line_config
    }

    pub fn set_config_for_line(&mut self, line_number: f64, line_config: LineConfig) -> vex::Result<&mut Self> {
        if line_number >= self.options.num_lines || line_number < 0.0 {
            return Err(vex::RuntimeError::new(
                "StaveConfigError",
                "The line number must be within the range of the number of lines in the Stave.",
            ));
        }
        self.options.line_config[line_number as usize] = line_config;
        Ok(self)
    }

    /// `None` entries keep the current configuration of that line.
    pub fn set_config_for_lines(&mut self, lines_configuration: &[Option<LineConfig>]) -> vex::Result<&mut Self> {
        if lines_configuration.len() as f64 != self.options.num_lines {
            return Err(vex::RuntimeError::new(
                "StaveConfigError",
                "The length of the lines configuration array must match the number of lines in the Stave",
            ));
        }
        let configs = lines_configuration
            .iter()
            .enumerate()
            .map(|(i, c)| c.unwrap_or(self.options.line_config[i]))
            .collect();
        self.options.line_config = configs;
        Ok(self)
    }
}

fn is_barline_type(m: &StaveModifier, type_: BarlineType) -> bool {
    matches!(&m.kind, StaveModifierKind::Barline(b) if b.type_ == type_)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// From `tests/stave_tests.js` "StaveModifiers SortByCategory".
    #[test]
    fn sort_by_category() {
        let mut stave = Stave::new(0.0, 0.0, 300.0, StaveOptions::default());
        stave.modifiers.clear();
        let mods = vec![
            Clef::new("treble", None, None),
            Clef::new("alto", None, None),
            Clef::new("bass", None, None),
            TimeSignature::new(Some("C"), None, None).unwrap(),
            TimeSignature::new(Some("C|"), None, None).unwrap(),
            TimeSignature::new(Some("9/8"), None, None).unwrap(),
            KeySignature::new("G", None, None),
            KeySignature::new("F", None, None),
            KeySignature::new("D", None, None),
            Barline::new(BarlineType::Single),
            Barline::new(BarlineType::Double),
            Barline::new(BarlineType::None),
        ];
        let (clef0, clef1, clef2, time0, time1, time2, key0, key1, key2, bar0, bar1, bar2) =
            (0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11);
        let order0 = [("barlines", 0.0), ("clefs", 1.0), ("keysignatures", 2.0), ("timesignatures", 3.0)];
        let order1 = [("timesignatures", 0.0), ("keysignatures", 1.0), ("barlines", 2.0), ("clefs", 3.0)];
        let check = |mut arr: Vec<usize>, expected: Vec<usize>, order: &[(&str, f64)]| {
            Stave::sort_by_category(&mut arr, &mods, order);
            assert_eq!(arr, expected);
        };
        check(
            vec![bar0, bar1, clef0, clef1, key0, key1, time0, time1],
            vec![bar0, bar1, clef0, clef1, key0, key1, time0, time1],
            &order0,
        );
        check(
            vec![time0, time1, key0, key1, bar0, bar1, clef0, clef1],
            vec![time0, time1, key0, key1, bar0, bar1, clef0, clef1],
            &order1,
        );
        check(
            vec![bar0, bar1, clef0, clef1, key0, key1, time0, time1],
            vec![time0, time1, key0, key1, bar0, bar1, clef0, clef1],
            &order1,
        );
        check(
            vec![bar0, clef0, key0, time0, key1, time1, clef1, bar1, time2, clef2, bar2, key2],
            vec![bar0, bar1, bar2, clef0, clef1, clef2, key0, key1, key2, time0, time1, time2],
            &order0,
        );
        check(
            vec![bar2, clef2, key2, time0, key0, time2, clef1, bar1, time1, clef0, bar0, key1],
            vec![time0, time2, time1, key2, key0, key1, bar2, bar1, bar0, clef2, clef1, clef0],
            &order1,
        );
    }

    #[test]
    fn line_geometry() {
        let stave = Stave::new(10.0, 10.0, 300.0, StaveOptions::default());
        assert_eq!(stave.get_y_for_note(0.0), 100.0);
        assert_eq!(stave.get_y_for_line(5.0), 100.0);
        assert_eq!(stave.get_y_for_line(0.0), 50.0);
        assert_eq!(stave.get_y_for_line(4.0), 90.0);
    }

    #[test]
    fn line_configuration() {
        let mut stave = Stave::new(10.0, 10.0, 300.0, StaveOptions::default());
        stave
            .set_config_for_lines(&[
                Some(LineConfig { visible: false }),
                None,
                Some(LineConfig { visible: false }),
                Some(LineConfig { visible: true }),
                Some(LineConfig { visible: false }),
            ])
            .unwrap();
        let v: Vec<bool> = stave.get_config_for_lines().iter().map(|c| c.visible).collect();
        assert_eq!(v, [false, true, false, true, false]);
        assert!(stave.set_config_for_line(5.0, LineConfig { visible: true }).is_err());
        assert!(stave.set_config_for_lines(&[None]).is_err());
    }
}
