//! Port of `src/formatter.js` (VexFlow 1.2.93 + OSMD VexFlowPatch). A plain struct owned by
//! the caller; its methods take `&mut Vf`.
//!
//! The render-context arguments (`preFormat`'s `renderingContext`, `format`'s `context`) are
//! gone: they only set the TickContexts' context, which nothing reads. The `*_ctx` variants take
//! the context of the stave the notes are formatted to (JS `stave.context`), which TabNotes
//! measure their frets with.

use std::collections::HashMap;

use crate::beam::Beam;
use crate::boundingbox::BoundingBox;
use crate::fraction::Fraction;
use crate::modifiercontext::ModifierContext;
use crate::note::Note;
use crate::render_context::RenderContext;
use crate::staveconnector::StaveConnector;
use crate::stavenote::StaveNote;
use crate::tables;
use crate::tickcontext::TickContext;
use crate::vex::{self, RuntimeError};
use crate::vf::{ModifierContextId, NoteId, StaveId, TickContextId, Vf, VoiceId};
use crate::voice::{Mode, Voice};

/// What `createContexts` returns: contexts by integer tick (`map`, keyed by the tick's
/// numerator), in creation order (`array`), and the sorted unique ticks (`list`).
#[derive(Clone, Debug, PartialEq)]
pub struct Contexts<T> {
    pub map: Vec<(f64, T)>,
    pub array: Vec<T>,
    pub list: Vec<f64>,
    pub resolution_multiplier: f64,
}

impl<T: Copy> Contexts<T> {
    /// `map[tick]`.
    pub fn get(&self, tick: f64) -> T {
        self.map.iter().find(|(k, _)| *k == tick).map(|(_, v)| *v).expect("formatter.js: no context at tick")
    }
}

/// `{ x1, x2 }` of `contextGaps.gaps`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gap {
    pub x1: f64,
    pub x2: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ContextGaps {
    pub total: f64,
    pub gaps: Vec<Gap>,
}

/// One entry of `durationStats`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DurationStat {
    pub mean: f64,
    pub count: f64,
}

/// The `options` of `format` / `formatToStave`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FormatOptions {
    pub align_rests: bool,
    pub stave: Option<StaveId>,
}

/// The `params` of `FormatAndDraw`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FormatAndDrawOptions {
    pub auto_beam: bool,
    pub align_rests: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Formatter {
    pub min_total_width: f64,
    pub has_min_total_width: bool,
    pub total_ticks: Fraction,
    pub tick_contexts: Option<Contexts<TickContextId>>,
    /// `modiferContexts` (sic).
    pub modifier_contexts: Option<Contexts<ModifierContextId>>,
    pub context_gaps: ContextGaps,
    pub voices: Vec<VoiceId>,
    /// NaN (undefined) until `preFormat` justifies.
    pub justify_width: f64,
    /// `undefined` until `preFormat` justifies.
    pub loss_history: Option<Vec<f64>>,
    pub duration_stats: HashMap<String, DurationStat>,
    /// NaN (undefined) until `evaluate`.
    pub total_cost: f64,
}

impl Default for Formatter {
    fn default() -> Self {
        Formatter::new()
    }
}

/// `lookAhead(notes, restLine, i, compare)`.
fn look_ahead(vf: &Vf, notes: &[NoteId], rest_line: f64, i: usize, compare: bool) -> f64 {
    let mut next_rest_line = rest_line;
    for &n in &notes[i + 1..] {
        let note = &vf[n];
        if !note.is_rest() && !note.should_ignore_ticks() {
            next_rest_line = note.get_line_for_rest();
            break;
        }
    }

    if compare && rest_line != next_rest_line {
        let top = crate::boundingbox::js_max(rest_line, next_rest_line);
        let bot = crate::boundingbox::js_min(rest_line, next_rest_line);
        next_rest_line = vex::mid_line(top, bot);
    }
    next_rest_line
}

/// `createContexts(voices, ContextType, addToContext)`.
fn create_contexts<T: Copy>(
    vf: &mut Vf,
    voices: &[VoiceId],
    mut new_context: impl FnMut(&mut Vf) -> T,
    mut add_to_context: impl FnMut(&mut Vf, NoteId, T),
) -> vex::Result<Contexts<T>> {
    if voices.is_empty() {
        return Err(RuntimeError::new("BadArgument", "No voices to format"));
    }

    let mut resolution_multiplier = 1.0;
    for &voice in voices {
        let v = &vf[voice];
        if v.get_mode() == Mode::Strict && !v.is_complete() {
            return Err(RuntimeError::new("IncompleteVoice", "Voice does not have enough notes."));
        }
        resolution_multiplier = crate::boundingbox::js_max(
            resolution_multiplier,
            Fraction::LCM(resolution_multiplier, v.get_resolution_multiplier()),
        );
    }

    let mut tick_to_context_map: Vec<(f64, T)> = Vec::new();
    let mut tick_list: Vec<f64> = Vec::new();
    let mut contexts: Vec<T> = Vec::new();

    for &voice in voices {
        let mut ticks_used = Fraction::new(0.0, resolution_multiplier);
        let tickables = vf[voice].get_tickables().to_vec();
        for tickable in tickables {
            let integer_ticks = ticks_used.numerator;

            let context = match tick_to_context_map.iter().find(|(k, _)| *k == integer_ticks) {
                Some((_, c)) => *c,
                None => {
                    let c = new_context(vf);
                    contexts.push(c);
                    tick_to_context_map.push((integer_ticks, c));
                    c
                }
            };

            add_to_context(vf, tickable, context);

            tick_list.push(integer_ticks);
            ticks_used.add(vf[tickable].get_ticks());
        }
    }

    let list = vex::sort_and_unique(
        &mut tick_list,
        |a, b| (a - b).partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal),
        |a, b| a == b,
    );
    Ok(Contexts { map: tick_to_context_map, array: contexts, list, resolution_multiplier })
}

impl Formatter {
    /// `Formatter.SimpleFormat(notes, x, { paddingBetween })`: each note in its own contexts,
    /// left to right.
    pub fn simple_format(vf: &mut Vf, notes: &[NoteId], x: f64, padding_between: Option<f64>) {
        let padding_between = padding_between.unwrap_or(10.0);
        let mut x = x;
        for &note in notes {
            let mc = vf.add_modifier_context(ModifierContext::new());
            Note::add_to_modifier_context(vf, note, mc);
            let tick = vf.add_tick_context(TickContext::new());
            TickContext::add_tickable(vf, tick, note);
            TickContext::pre_format(vf, tick);
            let extra = vf[tick].get_extra_px(vf);
            vf[tick].set_x(x + extra.left);
            x = x + vf[tick].get_width() + extra.right + padding_between;
        }
    }

    /// `Formatter.plotDebugging(ctx, formatter, xPos, y1, y2)`.
    pub fn plot_debugging(ctx: &mut dyn RenderContext, formatter: &Formatter, x_pos: f64, y1: f64, y2: f64) {
        let x = x_pos + Note::STAVEPADDING;
        let context_gaps = &formatter.context_gaps;
        let stroke = |ctx: &mut dyn RenderContext, x1: f64, x2: f64, color: &str| {
            ctx.begin_path();
            ctx.set_stroke_style(color);
            ctx.set_fill_style(color);
            ctx.set_line_width(1.0);
            ctx.fill_rect(x1, y1, x2 - x1, y2 - y1);
        };

        ctx.save();
        ctx.set_font("Arial", 8.0, Some(""));

        for gap in &context_gaps.gaps {
            stroke(ctx, x + gap.x1, x + gap.x2, "#aaa");
            ctx.fill_text(&vex::js_number_to_string(vex::js_round(gap.x2 - gap.x1)), x + gap.x1, y2 + 12.0);
        }

        ctx.fill_text(&format!("{}px", vex::js_number_to_string(vex::js_round(context_gaps.total))), x - 20.0, y2 + 12.0);
        ctx.set_fill_style("red");

        let losses: Vec<String> = formatter.loss_history.iter().flatten().map(|&l| vex::js_number_to_string(vex::js_round(l))).collect();
        ctx.fill_text(&format!("Loss: {}", losses.join(",")), x - 20.0, y2 + 22.0);
        ctx.restore();
    }

    /// `Formatter.FormatAndDraw(ctx, stave, notes, params)`: a soft 4/4 voice, formatted to the
    /// stave and drawn. Returns the voice's bounding box.
    pub fn format_and_draw(
        vf: &mut Vf,
        ctx: &mut dyn RenderContext,
        stave: StaveId,
        notes: &[NoteId],
        params: FormatAndDrawOptions,
    ) -> vex::Result<Option<BoundingBox>> {
        let mut v = Voice::new(tables::TIME4_4);
        v.set_mode(Mode::Soft);
        let voice = vf.add_voice(v);
        Voice::add_tickables(vf, voice, notes)?;

        let beams = if params.auto_beam { Beam::apply_and_get_beams(vf, voice, None, None)? } else { Vec::new() };

        let mut formatter = Formatter::new();
        formatter.join_voices(vf, &[voice])?;
        // The stave is assumed to have `ctx` as its context.
        formatter.format_to_stave_ctx(
            vf,
            &[voice],
            stave,
            FormatOptions { align_rests: params.align_rests, stave: Some(stave) },
            Some(&mut *ctx),
        )?;

        vf[voice].set_stave(stave);
        Voice::draw(vf, voice, ctx, Some(stave))?;
        for beam in beams {
            Beam::draw(vf, beam, ctx)?;
        }

        Voice::get_bounding_box_ctx(vf, voice, Some(ctx))
    }

    /// `Formatter.FormatAndDrawTab(ctx, tabstave, stave, tabnotes, notes, autobeam, params)`: tab
    /// and stave notes aligned on two staves, drawn, with a connector between the staves.
    /// `params.auto_beam` is JS `autobeam` merged with `params`.
    #[allow(clippy::too_many_arguments)]
    pub fn format_and_draw_tab(
        vf: &mut Vf,
        ctx: &mut dyn RenderContext,
        tabstave: StaveId,
        stave: StaveId,
        tabnotes: &[NoteId],
        notes: &[NoteId],
        params: FormatAndDrawOptions,
    ) -> vex::Result<()> {
        let mut v = Voice::new(tables::TIME4_4);
        v.set_mode(Mode::Soft);
        let notevoice = vf.add_voice(v);
        Voice::add_tickables(vf, notevoice, notes)?;

        let mut v = Voice::new(tables::TIME4_4);
        v.set_mode(Mode::Soft);
        let tabvoice = vf.add_voice(v);
        Voice::add_tickables(vf, tabvoice, tabnotes)?;

        let beams = if params.auto_beam { Beam::apply_and_get_beams(vf, notevoice, None, None)? } else { Vec::new() };

        let mut formatter = Formatter::new();
        formatter.join_voices(vf, &[notevoice])?.join_voices(vf, &[tabvoice])?;
        formatter.format_to_stave(vf, &[notevoice, tabvoice], stave, FormatOptions { align_rests: params.align_rests, stave: None })?;

        Voice::draw(vf, notevoice, ctx, Some(stave))?;
        Voice::draw(vf, tabvoice, ctx, Some(tabstave))?;
        for beam in beams {
            Beam::draw(vf, beam, ctx)?;
        }

        StaveConnector::new(stave, tabstave).draw(vf, ctx);
        Ok(())
    }

    /// `Formatter.AlignRestsToNotes(notes, alignAllNotes, alignTuplets)`: moves rests (beamed
    /// ones, or all) to the line of the neighbouring notes.
    pub fn align_rests_to_notes(vf: &mut Vf, notes: &[NoteId], align_all_notes: bool, align_tuplets: bool) {
        for (index, &note) in notes.iter().enumerate() {
            if !(vf[note].is_stave_note() && vf[note].is_rest()) {
                continue;
            }
            if vf[note].tuplet.is_some() && !align_tuplets {
                continue;
            }

            let position = vf[note].get_glyph().and_then(|g| g.position.clone()).expect("formatter.js: rest without position");
            let position = position.to_uppercase();
            if position != "R/4" && position != "B/4" {
                continue;
            }

            if align_all_notes || vf[note].beam.is_some() {
                let mut line = StaveNote::get_key_props(&vf[note])[0].line;
                if index == 0 {
                    line = look_ahead(vf, notes, line, index, false);
                    StaveNote::set_key_line(vf, note, 0, line);
                } else if index > 0 && index < notes.len() {
                    let rest_note = &vf[notes[index - 1]];
                    if rest_note.is_rest() && rest_note.is_stave_note() {
                        line = StaveNote::get_key_props(rest_note)[0].line;
                    } else {
                        let rest_line = rest_note.get_line_for_rest();
                        line = look_ahead(vf, notes, rest_line, index, true);
                    }
                    StaveNote::set_key_line(vf, note, 0, line);
                }
            }
        }
    }

    pub fn new() -> Formatter {
        Formatter {
            min_total_width: 0.0,
            has_min_total_width: false,
            total_ticks: Fraction::new(0.0, 1.0),
            tick_contexts: None,
            modifier_contexts: None,
            context_gaps: ContextGaps::default(),
            voices: Vec::new(),
            justify_width: f64::NAN,
            loss_history: None,
            duration_stats: HashMap::new(),
            total_cost: f64::NAN,
        }
    }

    /// `alignRests(voices, alignAllNotes)`.
    pub fn align_rests(&self, vf: &mut Vf, voices: &[VoiceId], align_all_notes: bool) -> vex::Result<()> {
        if voices.is_empty() {
            return Err(RuntimeError::new("BadArgument", "No voices to format rests"));
        }
        for &voice in voices {
            let tickables = vf[voice].get_tickables().to_vec();
            Formatter::align_rests_to_notes(vf, &tickables, align_all_notes, false);
        }
        Ok(())
    }

    /// `preCalculateMinTotalWidth(voices)`.
    pub fn pre_calculate_min_total_width(&mut self, vf: &mut Vf, voices: Option<&[VoiceId]>) -> vex::Result<f64> {
        if self.has_min_total_width {
            return Ok(self.min_total_width);
        }

        if self.tick_contexts.is_none() {
            let voices = voices
                .ok_or_else(|| RuntimeError::new("BadArgument", "'voices' required to run preCalculateMinTotalWidth"))?;
            self.create_tick_contexts(vf, voices)?;
        }

        let contexts = self.tick_contexts.clone().expect("created");
        let mut sum = 0.0;
        for &tick in &contexts.list {
            let context = contexts.get(tick);
            TickContext::pre_format(vf, context);
            sum += vf[context].get_width();
        }
        self.min_total_width = sum;
        self.has_min_total_width = true;
        Ok(self.min_total_width)
    }

    /// `getMinTotalWidth()`.
    pub fn get_min_total_width(&self) -> vex::Result<f64> {
        if !self.has_min_total_width {
            return Err(RuntimeError::new(
                "NoMinTotalWidth",
                "Call 'preCalculateMinTotalWidth' or 'preFormat' before calling 'getMinTotalWidth'",
            ));
        }
        Ok(self.min_total_width)
    }

    /// `createModifierContexts(voices)`.
    pub fn create_modifier_contexts(&mut self, vf: &mut Vf, voices: &[VoiceId]) -> vex::Result<&Contexts<ModifierContextId>> {
        let contexts = create_contexts(
            vf,
            voices,
            |vf| vf.add_modifier_context(ModifierContext::new()),
            Note::add_to_modifier_context,
        )?;
        self.modifier_contexts = Some(contexts);
        Ok(self.modifier_contexts.as_ref().expect("set"))
    }

    /// `createTickContexts(voices)`.
    pub fn create_tick_contexts(&mut self, vf: &mut Vf, voices: &[VoiceId]) -> vex::Result<&Contexts<TickContextId>> {
        let contexts = create_contexts(
            vf,
            voices,
            |vf| vf.add_tick_context(TickContext::new()),
            |vf, tickable, context| {
                TickContext::add_tickable(vf, context, tickable);
            },
        )?;

        for &c in &contexts.array {
            vf[c].t_contexts = contexts.array.clone();
        }

        self.total_ticks = vf[voices[0]].get_ticks_used();
        self.tick_contexts = Some(contexts);
        Ok(self.tick_contexts.as_ref().expect("set"))
    }

    /// `preFormat(justifyWidth, renderingContext, voices, stave)`: lays the tick contexts out
    /// at their minimum widths, then spreads the remaining space by ticks.
    pub fn pre_format(&mut self, vf: &mut Vf, justify_width: f64, voices: Option<&[VoiceId]>, stave: Option<StaveId>) {
        self.pre_format_ctx(vf, justify_width, voices, stave, None);
    }

    /// `preFormat` where `ctx` is the context of `stave` (JS `stave.context`), which TabNotes put
    /// on the stave measure their frets with.
    pub fn pre_format_ctx(
        &mut self,
        vf: &mut Vf,
        justify_width: f64,
        voices: Option<&[VoiceId]>,
        stave: Option<StaveId>,
        mut ctx: Option<&mut dyn RenderContext>,
    ) {
        let contexts = self.tick_contexts.clone().expect("formatter.js preFormat: no tick contexts");
        let context_list = &contexts.list;
        let resolution_multiplier = contexts.resolution_multiplier;

        if let (Some(voices), Some(stave)) = (voices, stave) {
            for &voice in voices {
                vf[voice].set_stave(stave);
                Voice::pre_format_ctx(vf, voice, ctx.as_deref_mut().map(|c| c as &mut dyn RenderContext));
            }
        }

        let mut x = 0.0;
        let mut shift = 0.0;
        let center_x = justify_width / 2.0;
        self.min_total_width = 0.0;

        for &tick in context_list {
            let context = contexts.get(tick);
            TickContext::pre_format(vf, context);

            let width = vf[context].get_width();
            self.min_total_width += width;

            let metrics = vf[context].get_metrics();
            x = x + shift + metrics.extra_left_px;
            vf[context].set_x(x);

            shift = width - metrics.extra_left_px;
        }

        self.min_total_width = x + shift;
        self.has_min_total_width = true;

        if justify_width <= 0.0 {
            return;
        }

        let remaining_x = justify_width - self.min_total_width;
        let mut total_ticks = self.total_ticks.value();
        if total_ticks == 0.0 {
            total_ticks = 1.0;
        }
        let leftover_px_per_tick = remaining_x / (total_ticks * resolution_multiplier);
        let mut space_accum = 0.0;

        for (index, &tick) in context_list.iter().enumerate() {
            let prev_tick = if index > 0 { context_list[index - 1] } else { 0.0 };
            let prev_tick = if vex::truthy(prev_tick) { prev_tick } else { 0.0 };
            let context = contexts.get(tick);
            let tick_space = (tick - prev_tick) * leftover_px_per_tick;

            space_accum += tick_space;
            let cx = vf[context].get_x();
            vf[context].set_x(cx + space_accum);

            let cx = vf[context].get_x();
            for t in vf[context].get_center_aligned_tickables(vf) {
                vf[t].center_x_shift = center_x - cx;
            }
        }

        if context_list.len() == 1 {
            return;
        }

        self.justify_width = justify_width;
        self.loss_history = Some(Vec::new());
        self.evaluate(vf);
    }

    /// `evaluate()`: gaps, freedoms and per-duration spacing statistics; the cost.
    pub fn evaluate(&mut self, vf: &mut Vf) -> &mut Self {
        let justify_width = self.justify_width;
        self.context_gaps = ContextGaps::default();
        let contexts = self.tick_contexts.clone().expect("tick contexts");
        for (index, &tick) in contexts.list.iter().enumerate() {
            if index == 0 {
                continue;
            }
            let prev_tick = contexts.list[index - 1];
            let prev_context = contexts.get(prev_tick);
            let context = contexts.get(tick);
            let prev_metrics = vf[prev_context].get_metrics();

            let inside_right_edge = vf[prev_context].get_x() + prev_metrics.width;
            let inside_left_edge = vf[context].get_x();
            let gap = inside_left_edge - inside_right_edge;
            self.context_gaps.total += gap;
            self.context_gaps.gaps.push(Gap { x1: inside_right_edge, x2: inside_left_edge });

            vf[context].formatter_metrics.freedom.left = gap;
            vf[prev_context].formatter_metrics.freedom.right = gap;
        }

        self.duration_stats = HashMap::new();
        let duration_stats = &mut self.duration_stats;
        let mut update_stats = |duration: String, space: f64| match duration_stats.get_mut(&duration) {
            None => {
                duration_stats.insert(duration, DurationStat { mean: space, count: 1.0 });
            }
            Some(stats) => {
                stats.count += 1.0;
                stats.mean = (stats.mean + space) / 2.0;
            }
        };

        for &voice in &self.voices {
            let notes = vf[voice].get_tickables().to_vec();
            for (i, &note) in notes.iter().enumerate() {
                let mut t = vf[note].get_ticks();
                let duration = t.simplify().to_string();
                let metrics = vf[note].get_metrics(vf);
                let left_note_edge = vf[note].get_x(vf) + metrics.note_width + metrics.mod_right_px + metrics.extra_right_px;
                let space;

                if i < notes.len() - 1 {
                    let right_note = notes[i + 1];
                    let right_metrics = vf[right_note].get_metrics(vf);
                    let right_note_edge = vf[right_note].get_x(vf) - right_metrics.mod_left_px - right_metrics.extra_left_px;

                    space = right_note_edge - left_note_edge;
                    let used = vf[right_note].get_x(vf) - vf[note].get_x(vf);
                    vf[note].formatter_metrics.space.used = used;
                    vf[right_note].formatter_metrics.freedom.left = space;
                } else {
                    space = justify_width - left_note_edge;
                    let used = justify_width - vf[note].get_x(vf);
                    vf[note].formatter_metrics.space.used = used;
                }

                vf[note].formatter_metrics.freedom.right = space;
                let used = vf[note].formatter_metrics.space.used;
                update_stats(duration, used);
            }
        }

        let mut total_deviation = 0.0;
        for &voice in &self.voices {
            let notes = vf[voice].get_tickables().to_vec();
            for note in notes {
                let mut t = vf[note].get_ticks();
                let duration = t.simplify().to_string();
                let stat = self.duration_stats[&duration];
                let metrics = &mut vf[note].formatter_metrics;
                metrics.iterations += 1.0;
                metrics.space.deviation = metrics.space.used - stat.mean;
                metrics.duration = duration;
                metrics.space.mean = stat.mean;

                total_deviation += stat.mean.powi(2);
            }
        }

        self.total_cost = total_deviation.sqrt();
        self.loss_history.as_mut().expect("formatter.js evaluate: lossHistory is undefined").push(self.total_cost);
        self
    }

    /// `tune()`: shifts each context towards its mean spacing, at most 5px, then re-evaluates.
    pub fn tune(&mut self, vf: &mut Vf) -> &mut Self {
        let contexts = self.tick_contexts.clone().expect("tick contexts");
        let list = &contexts.list;

        let mv = |vf: &mut Vf, current: TickContextId, prev: Option<TickContextId>, next: Option<TickContextId>, shift: f64| {
            let x = vf[current].get_x();
            vf[current].set_x(x + shift);
            vf[current].formatter_metrics.freedom.left += shift;
            vf[current].formatter_metrics.freedom.right -= shift;

            if let Some(p) = prev {
                vf[p].formatter_metrics.freedom.right += shift;
            }
            if let Some(n) = next {
                vf[n].formatter_metrics.freedom.left -= shift;
            }
        };

        let mut shift = 0.0;
        for (index, &tick) in list.iter().enumerate() {
            let context = contexts.get(tick);
            let prev_context = if index > 0 { Some(contexts.get(list[index - 1])) } else { None };
            let next_context = if index < list.len() - 1 { Some(contexts.get(list[index + 1])) } else { None };

            mv(vf, context, prev_context, next_context, shift);

            let deviations: Vec<f64> = vf[context].get_tickables().iter().map(|&t| vf[t].formatter_metrics.space.deviation).collect();
            let cost = -deviations.iter().copied().reduce(|a, b| a + b).expect("formatter.js tune: empty tick context");

            if cost > 0.0 {
                shift = -crate::boundingbox::js_min(vf[context].formatter_metrics.freedom.right, cost.abs());
            } else if cost < 0.0 {
                shift = match next_context {
                    Some(n) => crate::boundingbox::js_min(vf[n].formatter_metrics.freedom.right, cost.abs()),
                    None => 0.0,
                };
            }

            let min_shift = crate::boundingbox::js_min(5.0, shift.abs());
            shift = if shift > 0.0 { min_shift } else { -min_shift };
        }

        self.evaluate(vf)
    }

    /// `postFormat()`: the modifier contexts, then the tick contexts.
    pub fn post_format(&mut self, vf: &mut Vf) -> &mut Self {
        if let Some(contexts) = self.modifier_contexts.clone() {
            for &tick in &contexts.list {
                ModifierContext::post_format(vf, contexts.get(tick));
            }
        }
        if let Some(contexts) = self.tick_contexts.clone() {
            for &tick in &contexts.list {
                vf[contexts.get(tick)].post_format();
            }
        }
        self
    }

    /// `joinVoices(voices)`: one ModifierContext per tick across the voices.
    pub fn join_voices(&mut self, vf: &mut Vf, voices: &[VoiceId]) -> vex::Result<&mut Self> {
        self.create_modifier_contexts(vf, voices)?;
        self.has_min_total_width = false;
        Ok(self)
    }

    /// `format(voices, justifyWidth, options)`.
    pub fn format(&mut self, vf: &mut Vf, voices: &[VoiceId], justify_width: f64, options: FormatOptions) -> vex::Result<&mut Self> {
        self.format_ctx(vf, voices, justify_width, options, None)
    }

    /// `format` where `ctx` is the context of `options.stave` (see `pre_format_ctx`).
    pub fn format_ctx(
        &mut self,
        vf: &mut Vf,
        voices: &[VoiceId],
        justify_width: f64,
        options: FormatOptions,
        ctx: Option<&mut dyn RenderContext>,
    ) -> vex::Result<&mut Self> {
        self.voices = voices.to_vec();
        self.align_rests(vf, voices, options.align_rests)?;
        self.create_tick_contexts(vf, voices)?;
        self.pre_format_ctx(vf, justify_width, Some(voices), options.stave, ctx);

        if options.stave.is_some() {
            self.post_format(vf);
        }
        Ok(self)
    }

    /// `formatToStave(voices, stave, options)`: justifies to the stave's note area.
    pub fn format_to_stave(&mut self, vf: &mut Vf, voices: &[VoiceId], stave: StaveId, options: FormatOptions) -> vex::Result<&mut Self> {
        self.format_to_stave_ctx(vf, voices, stave, options, None)
    }

    /// `formatToStave` where `ctx` is the context of `options.stave` (see `pre_format_ctx`).
    pub fn format_to_stave_ctx(
        &mut self,
        vf: &mut Vf,
        voices: &[VoiceId],
        stave: StaveId,
        options: FormatOptions,
        ctx: Option<&mut dyn RenderContext>,
    ) -> vex::Result<&mut Self> {
        let justify_width = vf[stave].get_note_end_x() - vf[stave].get_note_start_x() - 10.0;
        self.format_ctx(vf, voices, justify_width, options, ctx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::note::NoteStruct;

    /// formatter_tests.js "TickContext Building", with StaveNotes for the mock tickables.
    #[test]
    fn builds_tick_contexts_across_voices() {
        let mut vf = Vf::new();
        let voice = |vf: &mut Vf, durations: &[&str]| {
            let v = vf.add_voice(Voice::new(tables::TIME4_4));
            let notes: Vec<NoteId> =
                durations.iter().map(|d| vf.add_note(StaveNote::new(NoteStruct::new(&["c/4"], d)).unwrap())).collect();
            Voice::add_tickables(vf, v, &notes).unwrap();
            (v, notes)
        };
        let (v1, n1) = voice(&mut vf, &["4", "2", "4"]);
        let (v2, n2) = voice(&mut vf, &["2", "4", "4"]);

        let mut formatter = Formatter::new();
        assert_eq!(formatter.create_tick_contexts(&mut vf, &[v1, v2]).unwrap().list.len(), 4);
        let w = formatter.pre_calculate_min_total_width(&mut vf, Some(&[v1, v2])).unwrap();
        assert!(w > 0.0);
        assert_eq!(formatter.get_min_total_width().unwrap(), w);

        formatter.pre_format(&mut vf, 0.0, None, None);
        let x = |vf: &Vf, n: NoteId| vf[n].get_x(vf);
        assert_eq!(x(&vf, n1[0]), x(&vf, n2[0]));
        assert_eq!(x(&vf, n1[2]), x(&vf, n2[2]));
        assert!(x(&vf, n1[1]) < x(&vf, n2[1]));
    }

    #[test]
    fn min_total_width_needs_a_format() {
        assert_eq!(Formatter::new().get_min_total_width().unwrap_err().code, "NoMinTotalWidth");
    }
}
