//! Port of `src/tickcontext.js` (VexFlow 1.2.93 + OSMD VexFlowPatch). Lives in
//! `Vf::tick_contexts`. A Tickable in JS; it keeps the Tickable members it uses (`width`,
//! `formatter_metrics`, the format flags) as its own fields.

use crate::element::Element;
use crate::fraction::Fraction;
use crate::note::{FormatterMetrics, Note};
use crate::vex::{self, RuntimeError};
use crate::vf::{NoteId, TickContextId, Vf};

/// What `getExtraPx` returns.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ExtraPx {
    pub left: f64,
    pub right: f64,
    pub extra_left: f64,
    pub extra_right: f64,
}

/// What `getMetrics` returns.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TickContextMetrics {
    pub width: f64,
    pub note_px: f64,
    pub extra_left_px: f64,
    pub extra_right_px: f64,
}

/// A tick context in [`crate::vf::Vf::tick_contexts`].
#[derive(Clone, Debug, PartialEq)]
pub struct TickContext {
    pub element: Element,
    pub width: f64,
    pub pre_formatted: bool,
    pub post_formatted: bool,
    pub ignore_ticks: bool,
    pub formatter_metrics: FormatterMetrics,
    pub current_tick: Fraction,
    pub max_ticks: Fraction,
    pub min_ticks: Option<Fraction>,
    pub padding: f64,
    pub x: f64,
    pub x_base: f64,
    pub x_offset: f64,
    pub tickables: Vec<NoteId>,
    pub note_px: f64,
    pub extra_left_px: f64,
    pub extra_right_px: f64,
    /// `tContexts`: the array of contexts this one belongs to.
    pub t_contexts: Vec<TickContextId>,
}

impl TickContext {
    /// `TickContext.getNextContext(tContext)`.
    pub fn get_next_context(vf: &Vf, tc: TickContextId) -> Option<TickContextId> {
        let contexts = &vf[tc].t_contexts;
        let index = contexts.iter().position(|&c| c == tc);
        let next = index.map_or(0, |i| i + 1);
        contexts.get(next).copied()
    }

    #[allow(clippy::new_without_default)]
    pub fn new() -> TickContext {
        TickContext {
            element: Element::with_type("TickContext"),
            width: 0.0,
            pre_formatted: false,
            post_formatted: false,
            ignore_ticks: false,
            formatter_metrics: FormatterMetrics::default(),
            current_tick: Fraction::new(0.0, 1.0),
            max_ticks: Fraction::new(0.0, 1.0),
            min_ticks: None,
            padding: 3.0,
            x: 0.0,
            x_base: 0.0,
            x_offset: 0.0,
            tickables: Vec::new(),
            note_px: 0.0,
            extra_left_px: 0.0,
            extra_right_px: 0.0,
            t_contexts: Vec::new(),
        }
    }

    pub fn get_x(&self) -> f64 {
        self.x
    }

    pub fn set_x(&mut self, x: f64) -> &mut Self {
        self.x = x;
        self.x_base = x;
        self.x_offset = 0.0;
        self
    }

    pub fn get_x_base(&self) -> f64 {
        self.x_base
    }

    pub fn set_x_base(&mut self, x_base: f64) {
        self.x_base = x_base;
        self.x = x_base + self.x_offset;
    }

    pub fn get_x_offset(&self) -> f64 {
        self.x_offset
    }

    pub fn set_x_offset(&mut self, x_offset: f64) {
        self.x_offset = x_offset;
        self.x = self.x_base + x_offset;
    }

    /// `getWidth()`: with the padding on both sides.
    pub fn get_width(&self) -> f64 {
        self.width + (self.padding * 2.0)
    }

    pub fn set_padding(&mut self, padding: f64) -> &mut Self {
        self.padding = padding;
        self
    }

    pub fn get_max_ticks(&self) -> Fraction {
        self.max_ticks
    }

    pub fn get_min_ticks(&self) -> Option<Fraction> {
        self.min_ticks
    }

    pub fn get_tickables(&self) -> &[NoteId] {
        &self.tickables
    }

    pub fn get_center_aligned_tickables(&self, vf: &Vf) -> Vec<NoteId> {
        self.tickables.iter().copied().filter(|&t| vf[t].is_center_aligned()).collect()
    }

    pub fn get_metrics(&self) -> TickContextMetrics {
        TickContextMetrics {
            width: self.width,
            note_px: self.note_px,
            extra_left_px: self.extra_left_px,
            extra_right_px: self.extra_right_px,
        }
    }

    pub fn get_current_tick(&self) -> Fraction {
        self.current_tick
    }

    pub fn set_current_tick(&mut self, tick: Fraction) {
        self.current_tick = tick;
        self.pre_formatted = false;
    }

    pub fn get_formatter_metrics(&self) -> &FormatterMetrics {
        &self.formatter_metrics
    }

    /// `getExtraPx()`: the widest modifier and displacement px of the tickables.
    pub fn get_extra_px(&self, vf: &Vf) -> ExtraPx {
        let mut left_shift: f64 = 0.0;
        let mut right_shift: f64 = 0.0;
        let mut extra_left_px: f64 = 0.0;
        let mut extra_right_px: f64 = 0.0;
        for &t in &self.tickables {
            let tickable = &vf[t];
            let or0 = |v: f64| if vex::truthy(v) { v } else { 0.0 };
            extra_left_px = crate::boundingbox::js_max(or0(tickable.extra_left_px), extra_left_px);
            extra_right_px = crate::boundingbox::js_max(or0(tickable.extra_right_px), extra_right_px);
            if let Some(mc) = tickable.modifier_context {
                left_shift = crate::boundingbox::js_max(left_shift, vf[mc].state.left_shift);
                right_shift = crate::boundingbox::js_max(right_shift, vf[mc].state.right_shift);
            }
        }
        ExtraPx { left: left_shift, right: right_shift, extra_left: extra_left_px, extra_right: extra_right_px }
    }

    /// `addTickable(tickable)`.
    pub fn add_tickable(vf: &mut Vf, tc: TickContextId, tickable: NoteId) -> &mut TickContext {
        if !vf[tickable].should_ignore_ticks() {
            let ticks = vf[tickable].get_ticks();
            let c = &mut vf[tc];
            c.ignore_ticks = false;

            if ticks.greater_than(c.max_ticks) {
                c.max_ticks = ticks;
            }

            match c.min_ticks {
                None => c.min_ticks = Some(ticks),
                Some(min) if ticks.less_than(min) => c.min_ticks = Some(ticks),
                Some(_) => {}
            }
        }

        vf[tickable].set_tick_context(tc);
        let c = &mut vf[tc];
        c.tickables.push(tickable);
        c.pre_formatted = false;
        c
    }

    /// `preFormat()`. JS never sets `preFormatted` here, so every call runs again (the maxima
    /// only grow).
    pub fn pre_format(vf: &mut Vf, tc: TickContextId) {
        if vf[tc].pre_formatted {
            return;
        }
        let tickables = vf[tc].tickables.clone();
        for t in tickables {
            Note::pre_format(vf, t);
            let metrics = vf[t].get_metrics(vf);
            let c = &mut vf[tc];
            c.extra_left_px = crate::boundingbox::js_max(c.extra_left_px, metrics.extra_left_px + metrics.mod_left_px);
            c.extra_right_px = crate::boundingbox::js_max(c.extra_right_px, metrics.extra_right_px + metrics.mod_right_px);
            c.note_px = crate::boundingbox::js_max(c.note_px, metrics.note_width);
            c.width = c.note_px + c.extra_left_px + c.extra_right_px;
        }
    }

    pub fn post_format(&mut self) -> &mut Self {
        if self.post_formatted {
            return self;
        }
        self.post_formatted = true;
        self
    }

    /// `addTickable(null)` throws `BadArgument`; kept for callers that pass optional notes.
    pub fn add_optional_tickable(vf: &mut Vf, tc: TickContextId, tickable: Option<NoteId>) -> vex::Result<()> {
        let t = tickable.ok_or_else(|| RuntimeError::new("BadArgument", "Invalid tickable added."))?;
        TickContext::add_tickable(vf, tc, t);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::note::NoteStruct;
    use crate::stavenote::StaveNote;

    /// tickcontext_tests.js "Current Tick Test" and "Tracking Test" (logic only).
    #[test]
    fn tracks_ticks_and_widths() {
        let tc = TickContext::new();
        assert_eq!(tc.get_current_tick().value(), 0.0);

        let mut vf = Vf::new();
        let tc = vf.add_tick_context(TickContext::new());
        let notes: Vec<NoteId> = ["4", "8", "2"]
            .iter()
            .map(|d| {
                let mut n = StaveNote::new(NoteStruct::new(&["c/4"], d)).unwrap();
                n.set_extra_left_px(if *d == "8" { 10.0 } else { 0.0 });
                vf.add_note(n)
            })
            .collect();
        for &n in &notes {
            TickContext::add_tickable(&mut vf, tc, n);
        }
        assert_eq!(vf[tc].get_max_ticks().value(), 8192.0);
        assert_eq!(vf[tc].get_min_ticks().unwrap().value(), 2048.0);
        assert_eq!(vf[tc].get_extra_px(&vf).extra_left, 10.0);
        assert_eq!(TickContext::get_next_context(&vf, tc), None);
    }
}
