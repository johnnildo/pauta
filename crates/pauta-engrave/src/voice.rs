//! Port of `src/voice.js` (VexFlow 1.2.93 + OSMD VexFlowPatch). Lives in `Vf::voices`.
//! Left out: `voiceGroup` (VoiceGroup is not on OSMD's render path).

use crate::boundingbox::BoundingBox;
use crate::element::Element;
use crate::fraction::Fraction;
use crate::note::Note;
use crate::render_context::RenderContext;
use crate::tables::{self, VoiceTime};
use crate::vex::{self, RuntimeError};
use crate::vf::{NoteId, StaveId, Vf, VoiceId};

/// `Voice.Mode`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum Mode {
    Strict = 1,
    Soft = 2,
    Full = 3,
}

impl Mode {
    pub fn from_value(v: f64) -> Option<Mode> {
        [Mode::Strict, Mode::Soft, Mode::Full].into_iter().find(|&m| f64::from(m as i32) == v)
    }
}

/// A voice in [`crate::vf::Vf::voices`].
#[derive(Clone, Debug, PartialEq)]
pub struct Voice {
    pub element: Element,
    pub time: VoiceTime,
    pub total_ticks: Fraction,
    pub resolution_multiplier: f64,
    pub tickables: Vec<NoteId>,
    pub ticks_used: Fraction,
    pub smallest_tick_count: Fraction,
    pub largest_tick_width: f64,
    pub stave: Option<StaveId>,
    pub mode: Mode,
    pub bounding_box: Option<BoundingBox>,
    pub pre_formatted: bool,
}

impl Voice {
    /// `new Voice(time)` with a time object (`Vex.Merge` onto 4/4 is the caller building it).
    pub fn new(time: VoiceTime) -> Voice {
        let element = Element::with_type("Voice");
        let total_ticks = Fraction::new(time.num_beats * (time.resolution / time.beat_value), 1.0);
        Voice {
            element,
            time,
            total_ticks,
            resolution_multiplier: 1.0,
            tickables: Vec::new(),
            ticks_used: Fraction::new(0.0, 1.0),
            smallest_tick_count: total_ticks,
            largest_tick_width: 0.0,
            stave: None,
            mode: Mode::Strict,
            bounding_box: None,
            pre_formatted: false,
        }
    }

    /// `new Voice("3/4")`: the first `(\d+)/(\d+)` of the string; 4/4 if none.
    pub fn from_time_string(time: &str) -> Voice {
        let b = time.as_bytes();
        for start in 0..b.len() {
            let num_end = start + b[start..].iter().take_while(|c| c.is_ascii_digit()).count();
            if num_end > start && b.get(num_end) == Some(&b'/') {
                let den_end = num_end + 1 + b[num_end + 1..].iter().take_while(|c| c.is_ascii_digit()).count();
                if den_end > num_end + 1 {
                    return Voice::new(VoiceTime {
                        num_beats: vex::js_number(&time[start..num_end]),
                        beat_value: vex::js_number(&time[num_end + 1..den_end]),
                        resolution: tables::RESOLUTION,
                    });
                }
            }
        }
        Voice::new(tables::TIME4_4)
    }

    pub fn get_total_ticks(&self) -> Fraction {
        self.total_ticks
    }

    pub fn get_ticks_used(&self) -> Fraction {
        self.ticks_used
    }

    pub fn get_largest_tick_width(&self) -> f64 {
        self.largest_tick_width
    }

    pub fn get_smallest_tick_count(&self) -> Fraction {
        self.smallest_tick_count
    }

    pub fn get_tickables(&self) -> &[NoteId] {
        &self.tickables
    }

    pub fn get_mode(&self) -> Mode {
        self.mode
    }

    pub fn set_mode(&mut self, mode: Mode) -> &mut Self {
        self.mode = mode;
        self
    }

    pub fn get_resolution_multiplier(&self) -> f64 {
        self.resolution_multiplier
    }

    pub fn get_actual_resolution(&self) -> f64 {
        self.resolution_multiplier * self.time.resolution
    }

    /// `setStave(stave)`: also drops the cached bounding box.
    pub fn set_stave(&mut self, stave: StaveId) -> &mut Self {
        self.stave = Some(stave);
        self.bounding_box = None;
        self
    }

    /// `getBoundingBox()`: computed once (puts every tickable on the voice's stave).
    pub fn get_bounding_box(vf: &mut Vf, voice: VoiceId) -> vex::Result<Option<BoundingBox>> {
        Voice::get_bounding_box_ctx(vf, voice, None)
    }

    /// `getBoundingBox()` where `ctx` is the voice stave's context (see `Note::set_stave_ctx`).
    pub fn get_bounding_box_ctx(vf: &mut Vf, voice: VoiceId, mut ctx: Option<&mut dyn RenderContext>) -> vex::Result<Option<BoundingBox>> {
        if vf[voice].bounding_box.is_none() {
            let stave = vf[voice].stave.ok_or_else(|| RuntimeError::new("NoStave", "Can't get bounding box without stave."))?;
            let mut bounding_box: Option<BoundingBox> = None;
            let tickables = vf[voice].tickables.clone();
            for t in tickables {
                Note::set_stave_ctx(vf, t, stave, ctx.as_deref_mut().map(|c| c as &mut dyn RenderContext));
                Note::format_stave(vf, t);
                let Some(bb) = vf[t].get_bounding_box(vf) else { continue };
                match bounding_box.as_mut() {
                    Some(b) => {
                        b.merge_with(&bb, None);
                    }
                    None => bounding_box = Some(bb),
                }
            }
            vf[voice].bounding_box = bounding_box;
        }
        Ok(vf[voice].bounding_box)
    }

    /// `setStrict(strict)`.
    pub fn set_strict(&mut self, strict: bool) -> &mut Self {
        self.mode = if strict { Mode::Strict } else { Mode::Soft };
        self
    }

    pub fn is_complete(&self) -> bool {
        if self.mode == Mode::Strict || self.mode == Mode::Full {
            self.ticks_used.equals(self.total_ticks)
        } else {
            true
        }
    }

    /// `addTickable(tickable)`: throws `BadArgument` ("Too many ticks.") in strict and full mode.
    pub fn add_tickable(vf: &mut Vf, voice: VoiceId, tickable: NoteId) -> vex::Result<()> {
        if !vf[tickable].should_ignore_ticks() {
            let ticks = vf[tickable].get_ticks();
            let v = &mut vf[voice];
            v.ticks_used.add(ticks);

            if (v.mode == Mode::Strict || v.mode == Mode::Full) && v.ticks_used.greater_than(v.total_ticks) {
                v.ticks_used.subtract(ticks);
                return Err(RuntimeError::new("BadArgument", "Too many ticks."));
            }

            if ticks.less_than(v.smallest_tick_count) {
                v.smallest_tick_count = ticks;
            }

            v.resolution_multiplier = v.ticks_used.denominator;

            let d = v.ticks_used.denominator;
            v.total_ticks.add_n(0.0, d);
        }

        vf[voice].tickables.push(tickable);
        vf[tickable].set_voice(voice);
        Ok(())
    }

    /// `addTickables(tickables)`.
    pub fn add_tickables(vf: &mut Vf, voice: VoiceId, tickables: &[NoteId]) -> vex::Result<()> {
        for &t in tickables {
            Voice::add_tickable(vf, voice, t)?;
        }
        Ok(())
    }

    /// `preFormat()`: puts tickables without a stave on the voice's stave.
    pub fn pre_format(vf: &mut Vf, voice: VoiceId) {
        Voice::pre_format_ctx(vf, voice, None);
    }

    /// `preFormat()` where `ctx` is the voice stave's context (see `Note::set_stave_ctx`).
    pub fn pre_format_ctx(vf: &mut Vf, voice: VoiceId, mut ctx: Option<&mut dyn RenderContext>) {
        if vf[voice].pre_formatted {
            return;
        }
        let stave = vf[voice].stave;
        let tickables = vf[voice].tickables.clone();
        for t in tickables {
            if vf[t].get_stave().is_none() {
                Note::set_stave_ctx(vf, t, stave.expect("voice.js preFormat: tickable and voice without stave"), ctx.as_deref_mut().map(|c| c as &mut dyn RenderContext));
            }
        }
        vf[voice].pre_formatted = true;
    }

    /// `draw(context, stave = this.stave)`. The tickables are put on the stave with `context` as
    /// its context (JS uses `stave.context`, the same one when the stave was drawn with it).
    pub fn draw(vf: &mut Vf, voice: VoiceId, ctx: &mut dyn RenderContext, stave: Option<StaveId>) -> vex::Result<()> {
        vf[voice].element.set_rendered(true);
        let stave = stave.or(vf[voice].stave);
        let mut bounding_box: Option<BoundingBox> = None;
        let tickables = vf[voice].tickables.clone();
        for (i, &t) in tickables.iter().enumerate() {
            if let Some(s) = stave {
                Note::set_stave_ctx(vf, t, s, Some(&mut *ctx));
            }

            if vf[t].get_stave().is_none() {
                return Err(RuntimeError::new("MissingStave", "The voice cannot draw tickables without staves."));
            }
            Note::format_stave(vf, t);

            if i == 0 {
                bounding_box = vf[t].get_bounding_box(vf);
            }

            if i > 0
                && let Some(b) = bounding_box.as_mut()
                && let Some(tickable_bb) = vf[t].get_bounding_box(vf)
            {
                b.merge_with(&tickable_bb, None);
            }

            Note::draw_with_style(vf, t, ctx)?;
        }

        vf[voice].bounding_box = bounding_box;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::note::NoteStruct;
    use crate::stavenote::StaveNote;

    fn notes(vf: &mut Vf, durations: &[&str]) -> Vec<NoteId> {
        durations.iter().map(|d| vf.add_note(StaveNote::new(NoteStruct::new(&["c/4"], d)).unwrap())).collect()
    }

    /// voice_tests.js "Strict Test".
    #[test]
    fn strict_voice_counts_ticks() {
        let mut vf = Vf::new();
        let v = vf.add_voice(Voice::new(tables::TIME4_4));
        let n = notes(&mut vf, &["q", "q", "q"]);
        Voice::add_tickables(&mut vf, v, &n).unwrap();
        assert!(!vf[v].is_complete());
        let last = notes(&mut vf, &["q"]);
        Voice::add_tickable(&mut vf, v, last[0]).unwrap();
        assert!(vf[v].is_complete());
        assert_eq!(vf[v].get_ticks_used().value(), tables::RESOLUTION);
        assert_eq!(vf[v].get_smallest_tick_count().value(), tables::RESOLUTION / 4.0);
        let extra = notes(&mut vf, &["q"]);
        assert_eq!(Voice::add_tickable(&mut vf, v, extra[0]).unwrap_err().code, "BadArgument");
    }

    /// voice_tests.js "Ignore Test" (ticks) and the time string.
    #[test]
    fn soft_voice_and_time_string() {
        let mut vf = Vf::new();
        let v = vf.add_voice(Voice::from_time_string("3/8"));
        assert_eq!(vf[v].get_total_ticks().value(), 3.0 * tables::RESOLUTION / 8.0);
        vf[v].set_mode(Mode::Soft);
        let n = notes(&mut vf, &["h", "h"]);
        Voice::add_tickables(&mut vf, v, &n).unwrap();
        assert!(vf[v].is_complete());
    }
}
