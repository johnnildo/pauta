//! Port of `src/renderer/practice-session.ts`, practice mode: chord window, partial-match
//! feedback, ties, ornaments, grace notes, tolerance, navigation and counting, plus the timing
//! feedback of `enableTiming(.., autoAdvance = false)`.
//!
//! Left out on purpose: sight-reading's beat-driven cursor (`autoAdvance`, `scheduleAutoAdvance`,
//! the acceptance window in `noteOn`, the debounce flush before the beat). Slice 3 rebuilds it
//! from timestamped input (APP-PLAN.md, "Known timing bugs"); `TimingOptions::auto_advance` and
//! `timing_window_ms` are accepted but do nothing yet.
//!
//! Callbacks become [`SessionEvent`]s, collected until the owner takes them; the TS console lines
//! (`[P3] [practice] ...`) are collected the same way for the debug log ([`PracticeSession::take_log`]).
//! Note input carries the event's timestamp; practice mode only uses it for the timing feedback.
//!
//! DIVERGENCE: a score whose last positions are rests or tied continuations completes; the TS
//! session stays `waiting` at the end with nothing expected (see `finish_if_at_end`).
//!
//! DIVERGENCE (APP-PLAN bug 11): notes of a chord window that come after the notes completing
//! the current position are handed on to the next position, at once when they come (see
//! `note_on`, `on_chord_window_closed`, `hand_on`); a window closes at the latest
//! `max_chord_window_ms` after its first note.

//!
//! DIVERGENCE (APP-PLAN bug 14): `start` and `jump_to` drop the open chord window.
//!
//! DIVERGENCE (João, 22-Nov-2026, lag): the chord window's deadline is taken from the notes'
//! event times, not from when they were handled, and a window whose notes complete the position
//! closes `hand_on_gap_ms` after the completing note instead of a full debounce after the last
//! (see `window_deadline`). TS restarted the debounce from handling time on every note.
//!
//! DIVERGENCE (João, 22-Nov-2026): `jump_to` moves the cursor while stopped too (TS only while
//! practising), and [`PracticeSession::start_at_cursor`] starts from the cursor; `start` still
//! starts from the beginning, as TS.
//!
//! DIVERGENCE (João, 22-Nov-2026): a completed trill's pitches stay tolerated at the next
//! position, as TS, and on while the trilled note sounds, but no longer (see `SustainedTrill`).
//!
//! Not in TS (João, 23-Nov-2026): bar looping ([`PracticeSession::set_loop`]). Completing the
//! loop's last position jumps back to its first through `jump_to` (so the open chord window and
//! any notes handed on are dropped) and starts a new pass; wrong attempts are counted per pass.

use std::rc::Rc;
use std::time::Duration;

use indexmap::{IndexMap, IndexSet};

use crate::clock::{Clock, TimerId, Timestamp, millis};
use crate::practice_engine::{EvalResult, PracticeState, evaluate_chord_window, get_ornament_sequence, has_sequence};
use crate::score_adapter::{GREEN, ScoreAdapter};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PracticeStatus {
    Idle,
    Waiting,
    Complete,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimingRating {
    Perfect,
    Good,
    Early,
    Late,
    Miss,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SessionEvent {
    StatusChange { status: PracticeStatus, position: usize, correct: u32, incorrect: u32 },
    TimingFeedback { rating: TimingRating, offset_ms: f64 },
    /// A chord window was judged wrong at `position`; `pitches` are the wrong notes (not in TS,
    /// whose UI showed only the counts).
    WrongNotes { position: usize, pitches: Vec<i32> },
    /// The loop's last position was completed and the cursor went back to its first: pass
    /// `pass` (1-based) ended with `wrong` wrong attempts.
    LoopPassed { pass: u32, wrong: u32 },
}

/// A loop over cursor positions: `start` up to `end` (exclusive), `None` for the score's end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LoopRange {
    pub start: usize,
    pub end: Option<usize>,
}

impl LoopRange {
    pub fn contains(&self, position: usize) -> bool {
        position >= self.start && self.end.is_none_or(|e| position < e)
    }
}

/// The passes through a loop: the one being played and the wrong attempts of the earlier ones.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LoopPasses {
    /// The pass being played, from 1.
    pub pass: u32,
    /// Wrong attempts in this pass so far.
    pub wrong: u32,
    /// Wrong attempts of each finished pass, oldest first.
    pub finished: Vec<u32>,
}

#[derive(Clone, Debug)]
pub struct SessionOptions {
    pub chord_debounce_ms: f64,
    /// The longest a chord window stays open, from its first note, however many notes follow.
    /// Rolled chords on João's piano take up to 800 ms, so keep it well above that.
    pub max_chord_window_ms: f64,
    /// Notes less than this after the note that completes a position still belong to its chord
    /// (an extra key struck with it is a wrong chord, a key bouncing is nothing); later ones are
    /// handed on to the next position.
    pub hand_on_gap_ms: f64,
}

impl Default for SessionOptions {
    fn default() -> Self {
        SessionOptions {
            chord_debounce_ms: 100.0,
            max_chord_window_ms: 1500.0,
            hand_on_gap_ms: 40.0,
        }
    }
}

const NOTE_NAMES: [&str; 12] = ["C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"];

/// A pitch as the TS log writes it: `Eb4`.
pub fn pitch_name(p: i32) -> String {
    format!("{}{}", NOTE_NAMES[p.rem_euclid(12) as usize], p.div_euclid(12) - 1)
}

pub fn pitch_names(ps: impl IntoIterator<Item = i32>) -> String {
    ps.into_iter().map(pitch_name).collect::<Vec<_>>().join(", ")
}

/// TS `splitByStaff`: `L:[F3, D4] R:[Eb5]`.
fn split_by_staff(pitches: impl IntoIterator<Item = i32>, staff_map: &IndexMap<i32, usize>) -> String {
    let (mut treble, mut bass, mut unknown) = (Vec::new(), Vec::new(), Vec::new());
    for p in pitches {
        match staff_map.get(&p) {
            Some(0) => treble.push(p),
            Some(1) => bass.push(p),
            _ => unknown.push(p),
        }
    }
    let mut parts = Vec::new();
    if !bass.is_empty() {
        parts.push(format!("L:[{}]", pitch_names(bass)));
    }
    if !treble.is_empty() {
        parts.push(format!("R:[{}]", pitch_names(treble)));
    }
    if !unknown.is_empty() {
        parts.push(format!("?:[{}]", pitch_names(unknown)));
    }
    parts.join(" ")
}

/// TS `enableTiming(bpm, beatsPerMeasure, toleranceMs = 200, autoAdvance = true, timingWindowMs = 100)`.
#[derive(Clone, Debug)]
pub struct TimingOptions {
    pub bpm: f64,
    pub beats_per_measure: u32,
    pub tolerance_ms: f64,
    /// Sight-reading: not implemented (slice 3).
    pub auto_advance: bool,
    /// Sight-reading: not implemented (slice 3).
    pub timing_window_ms: f64,
}

impl Default for TimingOptions {
    fn default() -> Self {
        TimingOptions {
            bpm: 0.0,
            beats_per_measure: 4,
            tolerance_ms: 200.0,
            auto_advance: true,
            timing_window_ms: 100.0,
        }
    }
}

#[derive(Clone, Debug)]
struct Timing {
    options: TimingOptions,
    practice_start_time: Timestamp,
    /// The beat the cursor is at, 1-based.
    current_beat_index: u32,
}

/// The pitches a completed trill keeps tolerated: at the next position, and on until the cursor
/// reaches `end_beats`.
#[derive(Clone, Debug, PartialEq)]
struct SustainedTrill {
    pitches: IndexSet<i32>,
    /// Score time the trilled note ends: its position's time plus its duration, in beats.
    end_beats: f64,
}

/// An ornament or a run of grace notes being played step by step.
#[derive(Clone, Debug, PartialEq)]
pub struct OrnamentState {
    pub sequence: Vec<i32>,
    pub step: usize,
    /// Ornaments: the other pitches of the chord. Grace notes: the main notes, expected after the
    /// sequence.
    pub chord_pitches: Vec<i32>,
    /// Chord pitches already played (they may come at any step).
    pub matched_chord_pitches: IndexSet<i32>,
    /// The written ornament note, or the first grace note.
    pub base_pitch: i32,
    pub is_trill: bool,
    pub is_grace: bool,
    /// Score time the ornament's note ends, in beats.
    pub end_beats: f64,
}

pub struct PracticeSession<S: ScoreAdapter> {
    pub status: PracticeStatus,
    pub expected_pitches: IndexSet<i32>,
    pub matched_notes: IndexSet<i32>,
    pub green_pitches: IndexSet<i32>,
    pub currently_held: IndexSet<i32>,
    pub correct_count: u32,
    pub incorrect_count: u32,
    pub current_position: usize,
    pub wrong_notes: IndexSet<i32>,
    /// Pitches of the open chord window in arrival order, duplicates kept.
    pub note_on_buffer: Vec<i32>,
    /// When the first note of the open chord window was played.
    pub note_on_timestamp: Timestamp,
    pub trill_upper_to_base: IndexMap<i32, i32>,
    pub tolerated_pitches: IndexSet<i32>,
    pub ornament_state: Option<OrnamentState>,

    score: S,
    clock: Rc<dyn Clock>,
    chord_debounce: Duration,
    max_chord_window: Duration,
    hand_on_gap: Duration,
    /// Cursor positions where measures start, and the measures' printed numbers, for the log.
    measure_starts: Vec<usize>,
    measure_numbers: Vec<i64>,
    sustained_trill: Option<SustainedTrill>,
    debounce_timer: Option<TimerId>,
    /// Clock time the open chord window opened, and of its last note.
    window_opened: Timestamp,
    last_note_arrival: Timestamp,
    /// The event timestamps of `note_on_buffer`, while they are in step with it.
    note_on_times: Vec<Timestamp>,
    timing: Option<Timing>,
    events: Vec<SessionEvent>,
    log: Vec<String>,
    /// Pitch → staff of the notes at the cursor, for the log.
    staff_map: IndexMap<i32, usize>,
    loop_range: Option<LoopRange>,
    passes: LoopPasses,
    /// `incorrect_count` when the current pass began.
    pass_start_incorrect: u32,
    /// The last advance went back to the loop's start: what the window had left goes nowhere.
    wrapped: bool,
    /// Inside the jump back, so that a loop of nothing but rests cannot go round for ever.
    wrapping: bool,
}

impl<S: ScoreAdapter> PracticeSession<S> {
    pub fn new(score: S, clock: Rc<dyn Clock>, options: SessionOptions) -> PracticeSession<S> {
        PracticeSession {
            status: PracticeStatus::Idle,
            expected_pitches: IndexSet::new(),
            matched_notes: IndexSet::new(),
            green_pitches: IndexSet::new(),
            currently_held: IndexSet::new(),
            correct_count: 0,
            incorrect_count: 0,
            current_position: 0,
            wrong_notes: IndexSet::new(),
            note_on_buffer: Vec::new(),
            note_on_timestamp: Timestamp::ZERO,
            trill_upper_to_base: IndexMap::new(),
            tolerated_pitches: IndexSet::new(),
            ornament_state: None,
            score,
            clock,
            chord_debounce: millis(options.chord_debounce_ms),
            max_chord_window: millis(options.max_chord_window_ms.max(options.chord_debounce_ms)),
            hand_on_gap: millis(options.hand_on_gap_ms),
            measure_starts: Vec::new(),
            measure_numbers: Vec::new(),
            sustained_trill: None,
            debounce_timer: None,
            window_opened: Timestamp::ZERO,
            last_note_arrival: Timestamp::ZERO,
            note_on_times: Vec::new(),
            timing: None,
            events: Vec::new(),
            log: Vec::new(),
            staff_map: IndexMap::new(),
            loop_range: None,
            passes: LoopPasses::default(),
            pass_start_incorrect: 0,
            wrapped: false,
            wrapping: false,
        }
    }

    // --- Loop (not in TS) ---

    /// Loops over `range`. Pass 1 starts now; a cursor outside the loop jumps to its start.
    pub fn set_loop(&mut self, range: LoopRange) {
        self.loop_range = Some(range);
        self.passes = LoopPasses { pass: 1, ..LoopPasses::default() };
        self.pass_start_incorrect = self.incorrect_count;
        let end = range.end.map_or("the end".to_string(), |e| format!("position {e}"));
        self.log(format!("Loop set: position {} up to {end}", range.start + 1));
        if !range.contains(self.current_position) {
            self.jump_to(range.start);
        }
    }

    /// Stops looping; practice carries on from where it is.
    pub fn clear_loop(&mut self) {
        if self.loop_range.take().is_some() {
            self.passes = LoopPasses::default();
            self.log("Loop cleared");
        }
    }

    pub fn loop_range(&self) -> Option<LoopRange> {
        self.loop_range
    }

    /// The loop's passes, while a loop is set.
    pub fn loop_passes(&self) -> Option<LoopPasses> {
        self.loop_range?;
        let mut passes = self.passes.clone();
        passes.wrong = self.incorrect_count.saturating_sub(self.pass_start_incorrect);
        Some(passes)
    }

    /// Whether moving on from `from` to the cursor's position left the loop at its end.
    fn loop_end_crossed(&self, from: usize) -> bool {
        let Some(range) = self.loop_range else { return false };
        range.contains(from) && (!range.contains(self.current_position) || self.score.is_cursor_at_end())
    }

    /// Ends the pass and jumps back to the loop's start.
    fn wrap_loop(&mut self) {
        let Some(range) = self.loop_range else { return };
        let wrong = self.incorrect_count.saturating_sub(self.pass_start_incorrect);
        let pass = self.passes.pass;
        self.passes.finished.push(wrong);
        self.passes.pass += 1;
        self.pass_start_incorrect = self.incorrect_count;
        self.events.push(SessionEvent::LoopPassed { pass, wrong });
        self.log(format!("Loop pass {pass} done ({wrong} wrong), back to position {}", range.start + 1));
        self.wrapped = true;
        self.wrapping = true;
        // a new pass starts clean: jump_to takes the loop's green notes off
        self.jump_to(range.start);
        self.wrapping = false;
    }

    /// The log lines since the last call, in the TS format without the time.
    pub fn take_log(&mut self) -> Vec<String> {
        std::mem::take(&mut self.log)
    }

    /// The cursor positions where measures start (`Score::measure_starts`) and the measures'
    /// printed numbers, so that log lines name the measure as well as the position: `[P12 M4]`.
    /// Without numbers, measures are counted from 1.
    pub fn set_measures(&mut self, starts: Vec<usize>, numbers: Vec<i64>) {
        self.measure_starts = starts;
        self.measure_numbers = numbers;
    }

    fn log(&mut self, message: impl AsRef<str>) {
        let measure = match self.measure_starts.partition_point(|&s| s <= self.current_position) {
            0 => String::new(),
            m => format!(" M{}", self.measure_numbers.get(m - 1).copied().unwrap_or(m as i64)),
        };
        self.log.push(format!("[P{}{measure}] [practice] {}", self.current_position + 1, message.as_ref()));
    }

    /// Drops the open chord window, unjudged.
    fn drop_chord_window(&mut self) {
        self.note_on_buffer.clear();
        self.note_on_times.clear();
        if let Some(id) = self.debounce_timer.take() {
            self.clock.clear_timeout(id);
        }
    }

    pub fn score(&self) -> &S {
        &self.score
    }

    pub fn score_mut(&mut self) -> &mut S {
        &mut self.score
    }

    pub fn events(&self) -> &[SessionEvent] {
        &self.events
    }

    pub fn take_events(&mut self) -> Vec<SessionEvent> {
        std::mem::take(&mut self.events)
    }

    pub fn enable_timing(&mut self, options: TimingOptions) {
        self.timing = Some(Timing { options, practice_start_time: Timestamp::ZERO, current_beat_index: 0 });
    }

    /// Called when the countdown is over and the first beat is at `at`.
    pub fn mark_practice_start(&mut self, at: Timestamp) {
        if let Some(t) = &mut self.timing {
            t.practice_start_time = at;
            t.current_beat_index = 1;
        }
    }

    // --- Public API ---

    /// Starts from the beginning (TS `start`).
    pub fn start(&mut self) {
        self.begin(true);
    }

    /// Starts from the cursor's position, or from the beginning when the cursor is at the end.
    /// Not in TS, whose Start always went back to the beginning.
    pub fn start_at_cursor(&mut self) {
        let at_end = self.score.is_cursor_at_end();
        self.begin(at_end);
    }

    fn begin(&mut self, from_beginning: bool) {
        self.status = PracticeStatus::Waiting;
        self.correct_count = 0;
        self.incorrect_count = 0;
        self.matched_notes.clear();
        self.green_pitches.clear();
        self.currently_held.clear();
        self.wrong_notes.clear();
        // DIVERGENCE (bug 14): TS clears the buffer but leaves the debounce timer running.
        self.drop_chord_window();
        self.trill_upper_to_base.clear();
        self.tolerated_pitches.clear();
        self.sustained_trill = None;
        self.ornament_state = None;
        self.score.remove_all_wrong_note_overlays();
        self.score.render();
        self.score.cursor_show();
        if let Some(range) = self.loop_range {
            // with a loop, Start and Restart begin at the loop's first position, pass 1
            self.walk_to(range.start);
            self.passes = LoopPasses { pass: 1, ..LoopPasses::default() };
            self.pass_start_incorrect = 0;
            self.log(format!("Started at the loop, position {}", self.current_position + 1));
        } else if from_beginning {
            self.current_position = 0;
            self.score.cursor_reset();
            self.log.push("[practice] Started".to_string());
        } else {
            self.log(format!("Started at position {}", self.current_position + 1));
        }
        self.update_expected_notes();
        self.finish_if_at_end();
        self.notify_status();
    }

    /// Moves the cursor to `position` (TS `jumpTo`; callers clamp below 0 themselves). While
    /// stopped it only moves the cursor; a completed session becomes idle, to start from there.
    /// Going back takes the green and red marks off from the new position on, so the notes to
    /// replay are black again; the ones before it stay green.
    pub fn jump_to(&mut self, position: usize) {
        // DIVERGENCE: TS returns unless practising.
        if self.status == PracticeStatus::Complete {
            self.status = PracticeStatus::Idle;
        }
        let back = position < self.current_position;
        self.walk_to(position);
        if back {
            // DIVERGENCE: TS keeps the colours; João wants the replayed ones wiped (23-Nov-2026)
            self.score.clear_colours_from_cursor();
        }

        // DIVERGENCE (bug 14): TS keeps the open chord window, so notes played just before the
        // jump are judged at the new position.
        self.drop_chord_window();
        self.log(format!("Jumped to position {}", self.current_position + 1));
        self.matched_notes.clear();
        self.green_pitches.clear();
        self.wrong_notes.clear();
        self.score.remove_all_wrong_note_overlays();
        self.ornament_state = None;
        self.tolerated_pitches.clear();
        self.sustained_trill = None;
        self.trill_upper_to_base.clear();
        self.update_expected_notes();
        self.score.scroll_cursor_into_view();
        self.notify_status();
    }

    /// Moves the score's cursor to `position` (or the end), nothing else.
    fn walk_to(&mut self, position: usize) {
        if position > self.current_position {
            while self.current_position < position && !self.score.is_cursor_at_end() {
                self.score.cursor_next();
                self.current_position += 1;
            }
        } else if position < self.current_position {
            // the cursor only moves forward: reset and walk, hidden to skip its per-step updates
            self.score.cursor_hide();
            self.score.cursor_reset();
            self.current_position = 0;
            while self.current_position < position && !self.score.is_cursor_at_end() {
                self.score.cursor_next();
                self.current_position += 1;
            }
            self.score.cursor_show();
        }
    }

    pub fn stop(&mut self) {
        self.status = PracticeStatus::Idle;
        self.drop_chord_window();
        self.ornament_state = None;
        self.score.remove_all_wrong_note_overlays();
        self.log.push("[practice] Stopped".to_string());
        self.notify_status();
    }

    /// A note-on at `at`, the MIDI event's own time on the session clock. Velocity is not used
    /// (João, 22-Nov-2026): any note-on with velocity > 0 is a note, as in TS.
    pub fn note_on(&mut self, pitch: i32, at: Timestamp) {
        if self.status != PracticeStatus::Waiting {
            return;
        }

        self.currently_held.insert(pitch);
        let now = self.clock.now();
        if self.note_on_buffer.is_empty() {
            self.note_on_timestamp = at;
            self.window_opened = now;
            self.note_on_times.clear();
        }
        if self.note_on_times.len() == self.note_on_buffer.len() {
            self.note_on_times.push(at);
        }
        self.note_on_buffer.push(pitch);
        self.last_note_arrival = now;

        // instant green for correct notes
        if self.expected_pitches.contains(&pitch) {
            self.score.color_note_by_pitch(pitch, GREEN);
            self.green_pitches.insert(pitch);
        } else if let Some(&base) = self.trill_upper_to_base.get(&pitch) {
            self.score.color_note_by_pitch(base, GREEN);
            self.green_pitches.insert(base);
        }

        if let Some(id) = self.debounce_timer.take() {
            self.clock.clear_timeout(id);
        }
        // DIVERGENCE (bug 11): once notes come after the ones completing this position, nothing
        // can change its result: judge it now and hand the rest on, so a fast passage is credited
        // as it is played.
        if self.ornament_state.is_none()
            && self.completing_prefix(&self.note_on_buffer, &self.note_on_times).is_some_and(|n| n < self.note_on_buffer.len())
        {
            self.on_chord_window_closed();
            return;
        }
        self.debounce_timer = Some(self.clock.set_timeout(self.window_deadline().saturating_duration_since(now)));
    }

    /// When the open chord window closes. DIVERGENCE (lag): a complete position closes
    /// `hand_on_gap` after its completing note (an extra key within the gap still makes it
    /// wrong), anything else `chord_debounce` after its last note, both from the notes' event
    /// times (handling lags them by the UI thread's work). DIVERGENCE (bug 11): never later than
    /// `max_chord_window` after the window opened; TS restarts the full debounce on every note,
    /// so a steady stream (a fast trill) never closes it.
    fn window_deadline(&self) -> Timestamp {
        let times = &self.note_on_times;
        let in_step = times.len() == self.note_on_buffer.len() && !times.is_empty();
        let last = if in_step { times[times.len() - 1] } else { self.last_note_arrival };
        let mut deadline = last + self.chord_debounce;
        if in_step
            && self.ornament_state.is_none()
            && let Some(k) = self.completing_note(&self.note_on_buffer)
        {
            deadline = deadline.min(times[k] + self.hand_on_gap.min(self.chord_debounce));
        }
        deadline.min(self.window_opened + self.max_chord_window)
    }

    pub fn note_off(&mut self, pitch: i32, _at: Timestamp) {
        if self.status != PracticeStatus::Waiting {
            return;
        }

        self.currently_held.shift_remove(&pitch);

        // unconfirmed partial matches lose their green on release
        if self.green_pitches.shift_remove(&pitch) {
            self.score.color_note_by_pitch(pitch, "");
        }
        if self.wrong_notes.shift_remove(&pitch) {
            self.score.remove_wrong_note_overlay(pitch);
        }
    }

    /// Handles a timer of this session; returns false for timers it does not own.
    pub fn on_timer(&mut self, id: TimerId) -> bool {
        if self.debounce_timer != Some(id) {
            return false;
        }
        self.debounce_timer = None;
        self.on_chord_window_closed();
        true
    }

    // --- Internal ---

    fn practice_state(&self) -> PracticeState<'_> {
        PracticeState {
            expected_pitches: &self.expected_pitches,
            matched_notes: &self.matched_notes,
            trill_upper_to_base: &self.trill_upper_to_base,
            tolerated_pitches: &self.tolerated_pitches,
        }
    }

    fn os(&self) -> &OrnamentState {
        self.ornament_state.as_ref().expect("ornament state set")
    }

    fn os_mut(&mut self) -> &mut OrnamentState {
        self.ornament_state.as_mut().expect("ornament state set")
    }

    fn update_expected_notes(&mut self) {
        loop {
            self.expected_pitches.clear();
            self.trill_upper_to_base.clear();
            self.ornament_state = None;
            self.end_sustained_trill();

            let notes = self.score.notes_at_cursor();
            self.staff_map = notes.iter().filter(|n| !n.is_rest).map(|n| (n.midi_pitch, n.staff_index)).collect();
            for note in &notes {
                if note.is_rest || note.is_tied_continuation {
                    continue;
                }
                self.expected_pitches.insert(note.midi_pitch);
            }

            // one ornament per position
            for note in &notes {
                if note.is_rest || note.is_tied_continuation {
                    continue;
                }
                let Some(ornament) = note.ornament.filter(|&o| has_sequence(o)) else { continue };
                let key_sig = self.score.key_signature_fifths();
                let Some(seq) = get_ornament_sequence(ornament, note.midi_pitch, key_sig) else { continue };

                let chord_pitches: Vec<i32> =
                    self.expected_pitches.iter().copied().filter(|&p| p != note.midi_pitch).collect();

                // step 0 expects only the ornament note; the chord may come at any step
                self.expected_pitches.clear();
                self.expected_pitches.insert(seq.sequence[0]);

                // later steps (±1 for neighbours) and the chord are accepted early, not flagged
                for &sp in &seq.sequence[1..] {
                    self.trill_upper_to_base.insert(sp, sp);
                    if sp != seq.base_pitch {
                        self.trill_upper_to_base.insert(sp - 1, sp);
                        self.trill_upper_to_base.insert(sp + 1, sp);
                    }
                }
                for &cp in &chord_pitches {
                    self.trill_upper_to_base.insert(cp, cp);
                }
                self.log(format!(
                    "Ornament sequence: [{}], isTrill={}",
                    pitch_names(seq.sequence.iter().copied()),
                    seq.is_trill
                ));
                self.ornament_state = Some(OrnamentState {
                    sequence: seq.sequence,
                    step: 0,
                    chord_pitches,
                    matched_chord_pitches: IndexSet::new(),
                    base_pitch: seq.base_pitch,
                    is_trill: seq.is_trill,
                    is_grace: false,
                    end_beats: self.score.cursor_timestamp_beats() + note.duration_beats,
                });
                break;
            }

            // grace notes: one step per grace note, then the main notes
            if self.ornament_state.is_none() {
                let grace_sequence: Vec<i32> =
                    notes.iter().filter(|n| n.is_grace && !n.is_rest).map(|n| n.midi_pitch).collect();
                if !grace_sequence.is_empty() {
                    let main_pitches: Vec<i32> = notes
                        .iter()
                        .filter(|n| !n.is_grace && !n.is_rest && !n.is_tied_continuation)
                        .map(|n| n.midi_pitch)
                        .collect();

                    self.expected_pitches.clear();
                    self.expected_pitches.insert(grace_sequence[0]);

                    // later grace notes and the main notes may come in the same window
                    for &p in &grace_sequence[1..] {
                        self.trill_upper_to_base.insert(p, p);
                    }
                    for &p in &main_pitches {
                        self.trill_upper_to_base.insert(p, p);
                    }
                    self.log(format!(
                        "Grace notes: [{}] then main: [{}]",
                        pitch_names(grace_sequence.iter().copied()),
                        pitch_names(main_pitches.iter().copied())
                    ));
                    self.ornament_state = Some(OrnamentState {
                        base_pitch: grace_sequence[0],
                        sequence: grace_sequence,
                        step: 0,
                        chord_pitches: main_pitches,
                        matched_chord_pitches: IndexSet::new(),
                        is_trill: false,
                        is_grace: true,
                        end_beats: self.score.cursor_timestamp_beats(),
                    });
                }
            }

            if !self.expected_pitches.is_empty() {
                let expected = split_by_staff(self.expected_pitches.iter().copied(), &self.staff_map);
                self.log(format!("Expected: {expected}"));
            }

            // positions of only tied continuations or rests pass by themselves
            if self.expected_pitches.is_empty()
                && self.status == PracticeStatus::Waiting
                && !self.score.is_cursor_at_end()
            {
                self.log("All notes are tied continuations/rests, auto-advancing");
                let from = self.current_position;
                self.score.cursor_next();
                self.current_position += 1;
                if self.loop_end_crossed(from) && !self.wrapping {
                    self.wrap_loop();
                    return;
                }
                continue;
            }
            return;
        }
    }

    /// Stops tolerating a completed trill's pitches once the cursor is at or after the trilled
    /// note's end.
    fn end_sustained_trill(&mut self) {
        let Some(t) = &self.sustained_trill else { return };
        if self.score.cursor_timestamp_beats() < t.end_beats - 1e-9 {
            return;
        }
        let t = self.sustained_trill.take().expect("checked above");
        self.tolerated_pitches.retain(|p| !t.pitches.contains(p));
        self.log(format!("Trill over, no longer tolerating [{}]", pitch_names(t.pitches.iter().copied())));
    }

    /// DIVERGENCE: TS leaves the session waiting at the end when the last positions were skipped
    /// as rests or tied continuations; it can never complete then.
    fn finish_if_at_end(&mut self) {
        if self.status == PracticeStatus::Waiting && self.expected_pitches.is_empty() && self.score.is_cursor_at_end() {
            self.status = PracticeStatus::Complete;
        }
    }

    /// Expects the current ornament step (1+): TS `setupOrnamentStep`.
    fn set_up_ornament_step(&mut self) {
        let Some(os) = &self.ornament_state else { return };
        let step = os.step;
        let step_pitch = os.sequence[step];

        self.expected_pitches.clear();
        self.trill_upper_to_base.clear();
        self.matched_notes.clear();
        self.expected_pitches.insert(step_pitch);

        // ornament neighbours take ±1; grace notes must be exact
        if !os.is_grace && step_pitch != os.base_pitch {
            self.trill_upper_to_base.insert(step_pitch - 1, step_pitch);
            self.trill_upper_to_base.insert(step_pitch + 1, step_pitch);
        }

        // the player may still hold the chord and the earlier steps
        self.tolerated_pitches.extend(os.chord_pitches.iter().copied());
        self.tolerated_pitches.extend(os.sequence[..step].iter().copied());
    }

    /// How many of the window's notes belong to the current position, when the first of them
    /// complete it: up to the completing note, and the notes less than `hand_on_gap` after it.
    /// `None` while the position is not complete.
    fn completing_prefix(&self, note_buffer: &[i32], times: &[Timestamp]) -> Option<usize> {
        let k = self.completing_note(note_buffer)?;
        if times.len() != note_buffer.len() {
            return Some(k + 1);
        }
        let until = times[k] + self.hand_on_gap;
        Some(k + 1 + times[k + 1..].iter().take_while(|&&t| t < until).count())
    }

    /// The index of the note that completes the current position, if the window's notes do.
    fn completing_note(&self, note_buffer: &[i32]) -> Option<usize> {
        let mut seen = IndexSet::new();
        note_buffer.iter().enumerate().find_map(|(k, &p)| {
            seen.insert(p);
            (evaluate_chord_window(&seen, self.practice_state()) == EvalResult::Matched).then_some(k)
        })
    }

    fn on_chord_window_closed(&mut self) {
        // ornaments need the buffer with its duplicates
        let mut note_buffer = std::mem::take(&mut self.note_on_buffer);
        let mut note_times = std::mem::take(&mut self.note_on_times);
        self.wrapped = false;

        if self.expected_pitches.is_empty() {
            return;
        }

        // ornament steps 1+ (until the sequence is done; a missing chord then goes through the
        // normal evaluation)
        if let Some(os) = &self.ornament_state
            && os.step > 0
            && os.step < os.sequence.len()
        {
            let played = pitch_names(note_buffer.iter().copied());
            let (step, expecting) = (os.step, pitch_name(os.sequence[os.step]));
            self.log(format!("Ornament window: played [{played}], step {step}, expecting {expecting}"));
            self.process_ornament_window(&note_buffer);
            return;
        }

        // DIVERGENCE (bug 11): TS judges the whole window against this position, so the first
        // note of the next position, played within the debounce, makes a wrong chord. What comes
        // after the notes that complete this position is handed on to the next one instead,
        // as TS already does after the last step of an ornament.
        let mut leftovers = Vec::new();
        let mut leftover_times = Vec::new();
        if self.ornament_state.is_none()
            && let Some(n) = self.completing_prefix(&note_buffer, &note_times)
        {
            leftovers = note_buffer.split_off(n);
            if note_times.len() > n {
                leftover_times = note_times.split_off(n);
            }
        }
        let played_pitches: IndexSet<i32> = note_buffer.iter().copied().collect();
        // for the lag between the last key and the judgement (the cursor moves right after)
        let judged = match note_times.last() {
            Some(&t) if note_times.len() == note_buffer.len() => {
                format!(" | judged {:.0} ms after the last note", self.clock.now().ms_since(t))
            }
            _ => String::new(),
        };

        let result = evaluate_chord_window(&played_pitches, self.practice_state());
        let played = split_by_staff(played_pitches.iter().copied(), &self.staff_map);
        let expected = split_by_staff(self.expected_pitches.iter().copied(), &self.staff_map);
        self.log(format!("Played: {played} | Expected: {expected}{judged}"));
        if result == EvalResult::Ignored {
            self.log("Only tolerated pitches, ignoring");
            return;
        }

        // matched pitches count even when wrong ones came with them
        for &pitch in &played_pitches {
            if self.tolerated_pitches.contains(&pitch) && !self.expected_pitches.contains(&pitch) {
                continue;
            }
            if self.expected_pitches.contains(&pitch) {
                self.matched_notes.insert(pitch);
                self.score.color_note_by_pitch(pitch, GREEN);
            } else if let Some(&base) = self.trill_upper_to_base.get(&pitch) {
                self.matched_notes.insert(base);
                self.score.color_note_by_pitch(base, GREEN);
            }
        }

        match result {
            EvalResult::Incorrect { wrong_pitches } => {
                self.incorrect_count += 1;
                self.log(format!(
                    "Incorrect (count={}), wrong: [{}]",
                    self.incorrect_count,
                    pitch_names(wrong_pitches.iter().copied())
                ));
                self.flag_wrong_notes(&wrong_pitches);
                self.matched_notes.clear();
                self.notify_status();
                return;
            }
            EvalResult::Matched => match &self.ornament_state {
                Some(os) if os.step >= os.sequence.len() => {
                    // the sequence was done; the chord is now complete too
                    let chord: IndexSet<i32> = os.chord_pitches.iter().copied().collect();
                    self.os_mut().matched_chord_pitches = chord;
                    self.on_ornament_complete();
                }
                Some(_) => self.on_ornament_step_matched(&note_buffer),
                None => {
                    self.correct_count += 1;
                    self.log(format!("All matched (count={}), advancing", self.correct_count));
                    self.score.color_all_notes_at_cursor(GREEN);
                    self.advance_cursor();
                    self.hand_on(leftovers, leftover_times);
                }
            },
            EvalResult::Partial { matched, total } => {
                self.log(format!("Partial ({matched}/{total}), not advancing"));
            }
            EvalResult::Ignored => {}
        }

        // windows don't accumulate: the next attempt starts afresh
        self.matched_notes.clear();
    }

    /// Opens a chord window at the new position with the notes that came after the ones that
    /// completed the last position. They count as played now: correct ones turn green at once,
    /// and the window closes when the debounce after its last note runs out, so notes still
    /// coming join it.
    fn hand_on(&mut self, leftovers: Vec<i32>, times: Vec<Timestamp>) {
        if leftovers.is_empty() || self.status != PracticeStatus::Waiting || self.wrapped {
            return;
        }
        self.note_on_times = if times.len() == leftovers.len() { times } else { Vec::new() };
        self.note_on_buffer = leftovers;
        if let Some(&first) = self.note_on_times.first() {
            self.note_on_timestamp = first;
        }
        let now = self.clock.now();
        self.window_opened = now;
        for p in self.note_on_buffer.clone() {
            if self.expected_pitches.contains(&p) {
                self.score.color_note_by_pitch(p, GREEN);
                self.green_pitches.insert(p);
            } else if let Some(&base) = self.trill_upper_to_base.get(&p) {
                self.score.color_note_by_pitch(base, GREEN);
                self.green_pitches.insert(base);
            }
        }
        self.log(format!("Handed on to this position: [{}]", pitch_names(self.note_on_buffer.clone())));
        // notes after the ones completing this position too: nothing can change its result
        if self.ornament_state.is_none()
            && self
                .completing_prefix(&self.note_on_buffer, &self.note_on_times)
                .is_some_and(|n| n < self.note_on_buffer.len())
        {
            self.on_chord_window_closed();
            return;
        }
        self.debounce_timer = Some(self.clock.set_timeout(self.window_deadline().saturating_duration_since(now)));
    }

    fn flag_wrong_notes(&mut self, wrong_pitches: &[i32]) {
        self.events.push(SessionEvent::WrongNotes { position: self.current_position, pitches: wrong_pitches.to_vec() });
        for &pitch in wrong_pitches {
            self.wrong_notes.insert(pitch);
            self.score.show_wrong_note_overlay(pitch);
        }
        // keys released before the window closed lose their overlay at once
        for &pitch in wrong_pitches {
            if !self.currently_held.contains(&pitch) {
                self.wrong_notes.shift_remove(&pitch);
                self.score.remove_wrong_note_overlay(pitch);
            }
        }
    }

    /// A chord window during ornament steps 1+, consuming as many steps as it can.
    fn process_ornament_window(&mut self, pitch_array: &[i32]) {
        let mut wrong_pitches = Vec::new();
        let mut only_tolerated = true;
        let chord_set: IndexSet<i32> = self.os().chord_pitches.iter().copied().collect();

        for &pitch in pitch_array {
            let os = self.ornament_state.as_mut().expect("ornament state set");
            if os.step >= os.sequence.len() {
                break;
            }

            // a chord pitch is accepted at any step
            if chord_set.contains(&pitch) && !os.matched_chord_pitches.contains(&pitch) {
                os.matched_chord_pitches.insert(pitch);
                self.score.color_note_by_pitch(pitch, GREEN);
                only_tolerated = false;
                continue;
            }

            let step_pitch = os.sequence[os.step];
            let is_step_match = pitch == step_pitch || self.trill_upper_to_base.get(&pitch) == Some(&step_pitch);

            if is_step_match {
                self.tolerated_pitches.insert(step_pitch);
                os.step += 1;
                only_tolerated = false;

                if os.step >= os.sequence.len() {
                    // what came after the last step goes on to the next position
                    let ornament_pitches: IndexSet<i32> = os.sequence.iter().copied().collect();
                    let is_grace = os.is_grace;
                    // TS `pitchArray.indexOf(pitch)`: the first occurrence, not this one
                    let first = pitch_array.iter().position(|&p| p == pitch).expect("pitch is in the array");
                    let remaining: Vec<i32> = pitch_array[first + 1..]
                        .iter()
                        .copied()
                        .filter(|p| {
                            if ornament_pitches.contains(p) {
                                return false;
                            }
                            // grace: the chord pitches are the main notes, still to come
                            if is_grace {
                                return true;
                            }
                            // ornament: the chord was matched already
                            !chord_set.contains(p) && !self.tolerated_pitches.contains(p)
                        })
                        .collect();

                    self.on_ornament_complete();

                    if !remaining.is_empty() && !self.wrapped {
                        self.note_on_buffer = remaining;
                        self.debounce_timer = Some(self.clock.set_timeout(Duration::ZERO));
                    }
                    return;
                }
                self.set_up_ornament_step_tolerance();
            } else if self.tolerated_pitches.contains(&pitch) {
            } else {
                only_tolerated = false;
                wrong_pitches.push(pitch);
            }
        }

        if only_tolerated {
            return;
        }
        if !wrong_pitches.is_empty() {
            self.incorrect_count += 1;
            self.log(format!(
                "Incorrect during ornament (count={}), wrong: [{}]",
                self.incorrect_count,
                pitch_names(wrong_pitches.iter().copied())
            ));
            self.flag_wrong_notes(&wrong_pitches);
            self.notify_status();
        }
    }

    /// Tolerance for the current ornament step, expecting its pitch: TS `setupOrnamentStepTolerance`.
    fn set_up_ornament_step_tolerance(&mut self) {
        let Some(os) = &self.ornament_state else { return };
        let step_pitch = os.sequence[os.step];

        self.trill_upper_to_base.clear();
        if !os.is_grace && step_pitch != os.base_pitch {
            self.trill_upper_to_base.insert(step_pitch - 1, step_pitch);
            self.trill_upper_to_base.insert(step_pitch + 1, step_pitch);
        }
        self.expected_pitches.clear();
        self.expected_pitches.insert(step_pitch);
    }

    fn on_ornament_step_matched(&mut self, note_buffer: &[i32]) {
        let os = self.os_mut();
        os.step += 1;

        if os.step >= os.sequence.len() {
            self.on_ornament_complete();
            if !note_buffer.is_empty() && !self.wrapped {
                self.note_on_buffer = note_buffer.to_vec();
                self.debounce_timer = Some(self.clock.set_timeout(Duration::ZERO));
            }
            return;
        }

        // the rest of the window may hold the next steps
        self.set_up_ornament_step();
        let os = self.os();
        let previous = os.sequence[os.step - 1];
        let chord = os.chord_pitches.clone();
        self.tolerated_pitches.extend(chord);
        self.tolerated_pitches.insert(previous);
        self.process_ornament_window(note_buffer);
    }

    fn on_ornament_complete(&mut self) {
        let os = self.ornament_state.clone().expect("ornament state set");

        self.tolerated_pitches.clear();
        self.sustained_trill = None;

        if os.is_grace {
            // grace notes done: now the main notes
            self.ornament_state = None;
            self.expected_pitches.clear();
            self.trill_upper_to_base.clear();
            self.matched_notes.clear();
            self.expected_pitches.extend(os.chord_pitches.iter().copied());
            self.tolerated_pitches.extend(os.sequence.iter().copied());
            self.log(format!("Grace notes complete, expecting main: [{}]", pitch_names(os.chord_pitches.clone())));
            return;
        }

        let missing_chord: Vec<i32> =
            os.chord_pitches.iter().copied().filter(|p| !os.matched_chord_pitches.contains(p)).collect();
        if !missing_chord.is_empty() {
            // sequence done, chord not: wait for it, tolerating more ornament notes
            self.expected_pitches.clear();
            self.trill_upper_to_base.clear();
            self.matched_notes.clear();
            self.expected_pitches.extend(missing_chord);
            for &p in &os.sequence {
                self.tolerated_pitches.extend([p, p - 1, p + 1]);
            }
            let len = os.sequence.len();
            self.os_mut().step = len;
            self.log(format!("Ornament done, waiting for chord: [{}]", pitch_names(self.expected_pitches.clone())));
            return;
        }

        self.correct_count += 1;
        self.log(format!("Ornament complete (count={}), advancing", self.correct_count));

        if os.is_trill {
            for &p in &os.sequence {
                self.tolerated_pitches.extend([p, p - 1, p + 1]);
            }
        }

        self.ornament_state = None;
        self.score.color_all_notes_at_cursor(GREEN);
        self.advance_cursor();

        // DIVERGENCE: TS keeps these tolerated until the next ornament or jump, wherever that is.
        // Here they last at the next position, as TS, and on while the trilled note sounds (the
        // player trills on under the next positions' notes). Set after the advance, so that the
        // next position keeps them even when the trilled note ends there.
        if os.is_trill && !self.wrapped {
            self.sustained_trill = Some(SustainedTrill {
                pitches: os.sequence.iter().flat_map(|&p| [p, p - 1, p + 1]).collect(),
                end_beats: os.end_beats,
            });
        }
    }

    fn evaluate_timing(&mut self) {
        let Some(t) = &mut self.timing else { return };
        if t.options.bpm == 0.0 {
            return;
        }
        let ms_per_beat = 60000.0 / t.options.bpm;
        let expected_ms =
            t.practice_start_time.as_ms() + f64::from(t.current_beat_index.saturating_sub(1)) * ms_per_beat;
        let offset_ms = self.note_on_timestamp.as_ms() - expected_ms;

        let rating = if offset_ms.abs() <= 50.0 {
            TimingRating::Perfect
        } else if offset_ms.abs() <= t.options.tolerance_ms {
            TimingRating::Good
        } else if offset_ms < 0.0 {
            TimingRating::Early
        } else {
            TimingRating::Late
        };
        t.current_beat_index += 1;
        self.events.push(SessionEvent::TimingFeedback { rating, offset_ms });
    }

    fn advance_cursor(&mut self) {
        self.evaluate_timing();
        let from = self.current_position;
        self.score.cursor_next();
        self.current_position += 1;
        self.matched_notes.clear();
        self.green_pitches.clear();
        self.wrong_notes.clear();
        self.score.remove_all_wrong_note_overlays();

        if self.loop_end_crossed(from) {
            self.wrap_loop();
            return;
        }
        if self.score.is_cursor_at_end() {
            self.status = PracticeStatus::Complete;
            self.notify_status();
            return;
        }

        self.status = PracticeStatus::Waiting;
        self.update_expected_notes();
        self.finish_if_at_end();
        self.score.scroll_cursor_into_view();
        self.notify_status();
    }

    fn notify_status(&mut self) {
        self.events.push(SessionEvent::StatusChange {
            status: self.status,
            position: self.current_position,
            correct: self.correct_count,
            incorrect: self.incorrect_count,
        });
    }
}
