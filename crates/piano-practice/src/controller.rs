//! The app without its window: the loaded score and its practice session, MIDI note input,
//! toolbar and keyboard actions, and the texts the window shows (`app.rs` draws them). The TS
//! counterpart is the wiring in `src/renderer/app.ts`.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use pauta::score::{Rect, Score, ScoreOptions};
use pauta_viewer::viewer::note_name;

use crate::clock::{Clock, RealClock};
use crate::debug_log;
use crate::letter_practice::{LetterEvent, LetterPractice};
use crate::midi::MidiMessage;
use crate::midi_input::{NoteEvent, note_event};
use crate::pauta_score_adapter::{Mark, PautaScoreAdapter, measure_indices, measure_numbers};
use crate::run::{RunClock, RunOutcome, RunTracker};
use crate::practice_session::{LoopRange, PracticeSession, PracticeStatus, SessionEvent, SessionOptions, pitch_name};
use crate::score_adapter::{GREEN, ScoreAdapter};

/// How many letters a note-recognition round has (TS `letterPractice.start(20, seed)`).
pub const LETTER_ROUND: usize = 20;

/// How far above or below a system's staves a tap still picks one of its bars, in page px.
const BAR_TAP_MARGIN: f64 = 80.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Start from the cursor when idle (from the beginning when complete), stop while
    /// practising (Space, the toolbar).
    StartStop,
    /// Start again from the beginning.
    Restart,
    PreviousPosition,
    NextPosition,
    PreviousMeasure,
    NextMeasure,
    /// Back to the first bar: moves the cursor there when stopped, starts again from it while
    /// practising.
    ToStart,
    /// The measure with this printed number (a pickup is 0).
    GoToMeasure(i64),
    /// The Loop button: choose a loop (tap its first and last bar), or clear the loop set, or
    /// give up choosing.
    Loop,
    /// A bar of the score was tapped: its index in `Loaded::measure_starts`. Picks a loop bar
    /// while a loop is being chosen, else moves the cursor to the bar's start.
    TapBar(usize),
    /// While a loop's last bar is being chosen, the bar under a dragging finger: shown as the
    /// loop's end until the finger lifts (then a `TapBar`).
    ReachBar(usize),
}

/// Choosing a loop's bars on the score.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoopChoice {
    /// Waiting for the tap on the first bar.
    First,
    /// The first bar is tapped (its index in `Loaded::measure_starts`); waiting for the last.
    Last(usize),
}

pub struct Loaded {
    pub session: PracticeSession<PautaScoreAdapter>,
    pub path: PathBuf,
    /// Cursor positions where measures start.
    pub measure_starts: Vec<usize>,
    /// The printed number of each measure in `measure_starts`.
    pub measure_numbers: Vec<i64>,
    /// The sheet's index of each measure in `measure_starts` (`MeasureBox::measure_index`).
    pub measure_indices: Vec<usize>,
    /// The looped bars, first and last, as indices in `measure_starts`.
    pub loop_bars: Option<(usize, usize)>,
    pub loop_choice: Option<LoopChoice>,
    /// The bar under a dragging finger while the last bar is chosen ([`Action::ReachBar`]).
    pub loop_reach: Option<usize>,
    flats: bool,
}

impl Loaded {
    pub fn score(&self) -> &Score {
        self.session.score().score()
    }

    pub fn score_mut(&mut self) -> &mut Score {
        self.session.score_mut().score_mut()
    }

    /// Index in `measure_starts` of the measure a cursor position is in.
    pub fn measure_index_of(&self, position: usize) -> usize {
        self.measure_starts.partition_point(|&s| s <= position).saturating_sub(1)
    }

    /// The printed number of the measure a cursor position is in.
    pub fn measure_of(&self, position: usize) -> i64 {
        self.measure_numbers.get(self.measure_index_of(position)).copied().unwrap_or(0)
    }

    /// The last printed measure number.
    pub fn last_measure(&self) -> i64 {
        self.measure_numbers.last().copied().unwrap_or(0)
    }

    /// Where the measure printed `n` starts: the first measure numbered `n`, else the first
    /// numbered above it, else the last measure.
    pub fn measure_start(&self, n: i64) -> usize {
        let index = self
            .measure_numbers
            .iter()
            .position(|&m| m == n)
            .or_else(|| self.measure_numbers.iter().position(|&m| m > n))
            .unwrap_or(self.measure_numbers.len().saturating_sub(1));
        self.measure_starts.get(index).copied().unwrap_or(0)
    }

    /// Where each bar was drawn: its index in `measure_starts`, its page and its box in page px.
    pub fn bar_boxes(&self) -> Vec<(usize, usize, Rect)> {
        self.score()
            .measure_boxes()
            .into_iter()
            .filter_map(|b| {
                let bar = self.measure_indices.iter().position(|&m| m == b.measure_index)?;
                Some((bar, b.page, b.rect))
            })
            .collect()
    }

    /// The bar under a tap at (`x`, `y`) on page `page` (page px): the nearest bar whose width
    /// takes in `x`, at most [`BAR_TAP_MARGIN`] above or below its staves.
    pub fn bar_at(&self, page: usize, x: f64, y: f64) -> Option<usize> {
        self.bar_boxes()
            .into_iter()
            .filter(|&(_, p, r)| p == page && x >= r.x && x < r.x + r.width)
            .map(|(bar, _, r)| (bar, (r.y - y).max(y - (r.y + r.height)).max(0.0)))
            .filter(|&(_, distance)| distance <= BAR_TAP_MARGIN)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(bar, _)| bar)
    }

    /// The bars shown as the loop, first and last: the loop set, or the one being chosen (from
    /// its first bar to the one under the finger).
    pub fn shown_loop(&self) -> Option<(usize, usize)> {
        match self.loop_choice {
            Some(LoopChoice::Last(first)) => {
                let to = self.loop_reach.unwrap_or(first);
                Some((first.min(to), first.max(to)))
            }
            Some(LoopChoice::First) => None,
            None => self.loop_bars,
        }
    }

    /// The boxes of the bars shown as the loop, to shade: page and box in page px.
    pub fn loop_boxes(&self) -> Vec<(usize, Rect)> {
        let Some((first, last)) = self.shown_loop() else { return Vec::new() };
        self.bar_boxes().into_iter().filter(|&(bar, _, _)| bar >= first && bar <= last).map(|(_, p, r)| (p, r)).collect()
    }

    /// Each bar's box stretched up and down to halfway to the lines above and below
    /// ([`BAR_TAP_MARGIN`] past a page's first and last line), so notes off the staves fall in it.
    pub fn bar_regions(&self) -> Vec<(usize, usize, Rect)> {
        let boxes = self.bar_boxes();
        let mut lines: Vec<(usize, f64, f64)> = boxes.iter().map(|&(_, p, r)| (p, r.y, r.y + r.height)).collect();
        lines.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        lines.dedup_by(|a, b| a.0 == b.0 && (a.1 - b.1).abs() < 1.0);
        boxes
            .into_iter()
            .map(|(bar, page, r)| {
                let i = lines.iter().position(|l| l.0 == page && (l.1 - r.y).abs() < 1.0);
                let above = i.and_then(|i| i.checked_sub(1)).map(|j| lines[j]).filter(|l| l.0 == page);
                let below = i.and_then(|i| lines.get(i + 1)).filter(|l| l.0 == page);
                let top = above.map_or(r.y - BAR_TAP_MARGIN, |l| (l.2 + r.y) / 2.0);
                let bottom = below.map_or(r.y + r.height + BAR_TAP_MARGIN, |l| (r.y + r.height + l.1) / 2.0);
                (bar, page, Rect { y: top, height: bottom - top, ..r })
            })
            .collect()
    }

    /// While a loop is chosen or set, the bars outside it, to grey out: page and region in page px.
    pub fn greyed_regions(&self) -> Vec<(usize, Rect)> {
        if self.loop_choice.is_none() && self.loop_bars.is_none() {
            return Vec::new();
        }
        let shown = self.shown_loop();
        self.bar_regions()
            .into_iter()
            .filter(|&(bar, _, _)| !shown.is_some_and(|(first, last)| bar >= first && bar <= last))
            .map(|(_, p, r)| (p, r))
            .collect()
    }

    fn set_loop(&mut self, first: usize, last: usize) {
        let (first, last) = (first.min(last), first.max(last));
        let start = self.measure_starts.get(first).copied().unwrap_or(0);
        let end = self.measure_starts.get(last + 1).copied();
        debug_log::line(&format!(
            "[app] Loop bars {}–{}",
            self.measure_numbers.get(first).copied().unwrap_or(0),
            self.measure_numbers.get(last).copied().unwrap_or(0)
        ));
        self.loop_bars = Some((first, last));
        self.session.set_loop(LoopRange { start, end });
    }
}

/// What the note-recognition screen shows (TS `letter-container` and the status bar).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LetterView {
    /// The letter to play, or ✓ when the round is done.
    pub letter: String,
    /// The letter is green: the last note was right, or the round is done.
    pub letter_green: bool,
    /// "3 / 20", or "Done! 18/20 correct, 3 mistakes".
    pub progress: String,
    /// "✓", or "✗ You played D, expected E".
    pub feedback: String,
    pub feedback_wrong: bool,
    /// "Correct: 3 | Incorrect: 1".
    pub stats: String,
    /// "Note recognition (seed: 123)".
    pub status: String,
    pub done: bool,
}

/// A note-recognition round and what it shows.
pub struct Letters {
    pub practice: LetterPractice,
    pub view: LetterView,
}

impl Letters {
    /// A new round of [`LETTER_ROUND`] letters; TS picks a random seed and shows it.
    pub fn start(seed: Option<u32>) -> Letters {
        let seed = seed.unwrap_or_else(crate::rng::SeededRng::random_seed);
        let mut practice = LetterPractice::new();
        practice.start(LETTER_ROUND, Some(seed));
        let mut letters = Letters {
            practice,
            view: LetterView {
                status: format!("Note recognition (seed: {seed})"),
                stats: "Correct: 0 | Incorrect: 0".to_string(),
                ..LetterView::default()
            },
        };
        debug_log::line(&format!("[app] Note recognition, seed {seed}"));
        letters.collect();
        letters
    }

    pub fn note_on(&mut self, pitch: i32) {
        self.practice.note_on(pitch);
        self.collect();
    }

    /// TS `onLetterChange`, `onCorrect`, `onWrong`, `onComplete`.
    fn collect(&mut self) {
        let v = &mut self.view;
        for event in self.practice.take_events() {
            match event {
                LetterEvent::LetterChange { letter, index, total } => {
                    v.letter = letter.to_string();
                    v.letter_green = false;
                    v.progress = format!("{} / {total}", index + 1);
                    // DIVERGENCE: TS clears the feedback here, in the same tick as onCorrect
                    // set it, so its ✓ never showed; it now stays until the next note.
                    if index == 0 {
                        v.feedback.clear();
                    }
                }
                LetterEvent::Correct { .. } => {
                    v.letter_green = true;
                    v.feedback = "✓".to_string();
                    v.feedback_wrong = false;
                }
                LetterEvent::Wrong { played, expected } => {
                    v.feedback = format!("✗ You played {played}, expected {expected}");
                    v.feedback_wrong = true;
                }
                LetterEvent::Complete { correct, incorrect, total } => {
                    v.letter = "✓".to_string();
                    v.letter_green = true;
                    v.progress = format!("Done! {correct}/{total} correct, {incorrect} mistakes");
                    v.feedback.clear();
                    v.done = true;
                    debug_log::line(&format!("[app] Note recognition done: {correct}/{total}, {incorrect} mistakes"));
                }
            }
        }
        // DIVERGENCE: TS showed the counts only at the start and the end of a round.
        let p = self.practice.progress();
        v.stats = format!("Correct: {} | Incorrect: {}", p.correct, p.incorrect);
    }
}

/// What changed for the window since the last [`Controller::take_changes`].
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Changes {
    /// The green notes or wrong-note ellipses changed (`PautaScoreAdapter::marks`).
    pub marks: bool,
    /// The practice logic asked for the cursor to be scrolled into view.
    pub scroll: bool,
}

/// The texts and button states of the window.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ViewState {
    pub title: String,
    pub start_label: String,
    pub can_start: bool,
    pub can_navigate: bool,
    pub position: String,
    pub state: String,
    pub result: String,
    pub result_is_wrong: bool,
    /// The Loop button is tinted: a loop is being chosen or is set.
    pub loop_active: bool,
    /// What to do next while a loop is chosen, over the score; empty otherwise.
    pub loop_hint: String,
}

pub struct Controller {
    clock: Rc<RealClock>,
    options: SessionOptions,
    pub loaded: Option<Loaded>,
    /// The note-recognition round, while its screen is shown; MIDI notes go to it then.
    pub letters: Option<Letters>,
    /// The status line's state when no session event says more (load errors, "Ready").
    message: String,
    result: String,
    result_is_wrong: bool,
    last_correct: u32,
    run: RunTracker,
}

impl Controller {
    pub fn new(clock: Rc<RealClock>, options: SessionOptions) -> Controller {
        Controller {
            clock,
            options,
            loaded: None,
            letters: None,
            message: "Choose a piece in the library".to_string(),
            result: String::new(),
            result_is_wrong: false,
            last_correct: 0,
            run: RunTracker::default(),
        }
    }

    pub fn clock(&self) -> &Rc<RealClock> {
        &self.clock
    }

    /// Loads a MusicXML or MXL file laid out `container_width` px wide. On failure the score
    /// loaded before stays.
    pub fn load(&mut self, path: &Path, container_width: f64) -> Result<(), String> {
        let result = (|| {
            let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
            let options = ScoreOptions { container_width, ..ScoreOptions::default() };
            let mut score = Score::load(&bytes, &options)?;
            score.cursor_show();
            score.cursor_reset();
            let measure_starts = score.measure_starts().to_vec();
            let measure_numbers = measure_numbers(&mut score);
            let measure_indices = measure_indices(&mut score);
            let flats = score.key_signature_fifths() < 0;
            let clock: Rc<dyn crate::clock::Clock> = self.clock.clone();
            let mut session = PracticeSession::new(PautaScoreAdapter::new(score), clock, self.options.clone());
            session.set_measures(measure_starts.clone(), measure_numbers.clone());
            Ok::<_, String>(Loaded {
                session,
                path: path.to_path_buf(),
                measure_starts,
                measure_numbers,
                measure_indices,
                loop_bars: None,
                loop_choice: None,
                loop_reach: None,
                flats,
            })
        })();
        match result {
            Ok(loaded) => {
                debug_log::line(&format!(
                    "[app] Loaded {} ({} measures, numbered {} to {}, {} page(s))",
                    path.display(),
                    loaded.measure_starts.len(),
                    loaded.measure_numbers.first().copied().unwrap_or(0),
                    loaded.last_measure(),
                    loaded.score().page_count()
                ));
                if let Some(old) = &mut self.loaded {
                    old.session.stop();
                }
                self.loaded = Some(loaded);
                self.run = RunTracker::default();
                self.message = "Score loaded. Press Start to practice.".to_string();
                self.result.clear();
                self.last_correct = 0;
                Ok(())
            }
            Err(e) => {
                let e = format!("{}: {e}", path.display());
                debug_log::line(&format!("[app] Error: failed to load {e}"));
                self.result = format!("Error: {e}");
                self.result_is_wrong = true;
                Err(e)
            }
        }
    }

    /// Stops practising, if practising.
    pub fn stop(&mut self) {
        if self.status() == Some(PracticeStatus::Waiting) {
            self.action(Action::StartStop);
        }
    }

    pub fn status(&self) -> Option<PracticeStatus> {
        self.loaded.as_ref().map(|l| l.session.status)
    }

    /// The printed number of the bar the cursor is in.
    pub fn current_bar(&self) -> Option<i64> {
        self.loaded.as_ref().map(|l| l.measure_of(l.session.current_position))
    }

    /// Starts a note-recognition round (a random seed when `None`), for its screen.
    pub fn start_letters(&mut self, seed: Option<u32>) {
        self.stop();
        self.letters = Some(Letters::start(seed));
    }

    /// Leaves note recognition.
    pub fn stop_letters(&mut self) {
        if let Some(mut letters) = self.letters.take() {
            letters.practice.stop();
        }
    }

    pub fn action(&mut self, action: Action) {
        use crate::score_adapter::Direction;
        let Some(l) = &mut self.loaded else { return };
        match action {
            Action::Loop => {
                l.loop_reach = None;
                if l.loop_choice.take().is_some() {
                    debug_log::line("[app] Loop: choice given up");
                } else if l.loop_bars.take().is_some() {
                    debug_log::line("[app] Loop cleared");
                    l.session.clear_loop();
                } else {
                    debug_log::line("[app] Loop: tap the first bar");
                    l.loop_choice = Some(LoopChoice::First);
                }
                self.collect();
                return;
            }
            Action::TapBar(bar) => {
                match l.loop_choice {
                    Some(LoopChoice::First) => {
                        debug_log::line(&format!("[app] Loop: first bar {}", l.measure_numbers.get(bar).copied().unwrap_or(0)));
                        l.loop_choice = Some(LoopChoice::Last(bar));
                    }
                    Some(LoopChoice::Last(first)) => {
                        l.loop_choice = None;
                        l.loop_reach = None;
                        l.set_loop(first, bar);
                        self.run.spoil();
                    }
                    None => {
                        if let Some(&to) = l.measure_starts.get(bar) {
                            debug_log::line(&format!("[app] Tapped bar {}: to position {}", l.measure_numbers[bar], to + 1));
                            if to > l.session.current_position {
                                self.run.spoil();
                            }
                            l.session.jump_to(to);
                        }
                    }
                }
                self.collect();
                return;
            }
            Action::ReachBar(bar) => {
                if matches!(l.loop_choice, Some(LoopChoice::Last(_))) && l.loop_reach != Some(bar) {
                    l.loop_reach = Some(bar);
                    self.collect();
                }
                return;
            }
            _ => {}
        }
        let goto = match action {
            Action::GoToMeasure(n) => l.measure_start(n),
            _ => 0,
        };
        let s = &mut l.session;
        let waiting = s.status == PracticeStatus::Waiting;
        let position = s.current_position;
        let target = match action {
            Action::StartStop if waiting => {
                debug_log::line("[app] Stop");
                s.stop();
                self.run.stop(self.clock.now());
                None
            }
            Action::StartStop => {
                debug_log::line(&format!("[app] Start at position {}", position + 1));
                s.start_at_cursor();
                self.run.begin(s.current_position == 0 && s.loop_range().is_none());
                self.result.clear();
                self.last_correct = 0;
                None
            }
            Action::ToStart if !waiting => Some(0),
            Action::Restart | Action::ToStart => {
                debug_log::line("[app] Restart");
                s.start();
                self.run.begin(s.loop_range().is_none());
                self.result.clear();
                self.last_correct = 0;
                None
            }
            // DIVERGENCE: TS navigates only while practising; stopped, this moves the cursor
            Action::PreviousPosition => Some(position.saturating_sub(1)),
            Action::NextPosition => Some(position + 1),
            Action::PreviousMeasure => Some(s.score_mut().measure_start_position(position, Direction::Prev)),
            Action::NextMeasure => Some(s.score_mut().measure_start_position(position, Direction::Next)),
            Action::GoToMeasure(_) => Some(goto),
            Action::Loop | Action::TapBar(_) | Action::ReachBar(_) => None,
        };
        if let Some(to) = target {
            debug_log::line(&format!("[app] {action:?}: to position {}", to + 1));
            if to > position {
                self.run.spoil();
            }
            s.jump_to(to);
        }
        self.collect();
    }

    /// A MIDI message from the device (or a test), with the time it was played.
    pub fn midi(&mut self, message: &MidiMessage) {
        let at = self.clock.timestamp_of(message.at);
        let Some(event) = note_event(&message.data, at) else { return };
        let (pitch, line) = match event {
            NoteEvent::On { pitch, velocity, .. } => (pitch, format!("ON  {} ({pitch}) vel={velocity}", pitch_name(pitch))),
            NoteEvent::Off { pitch, .. } => (pitch, format!("OFF {} ({pitch})", pitch_name(pitch))),
        };
        let lag = self.clock.now().ms_since(at);
        debug_log::line(&format!("[midi] {line} lag={lag:.1}ms"));
        // as TS: while note recognition is on, its screen takes the note-ons
        if let Some(letters) = &mut self.letters {
            if let NoteEvent::On { .. } = event {
                letters.note_on(pitch);
            }
            return;
        }
        let Some(l) = &mut self.loaded else { return };
        match event {
            NoteEvent::On { at, .. } => {
                if l.session.status == PracticeStatus::Waiting {
                    self.run.note(at);
                }
                l.session.note_on(pitch, at);
            }
            NoteEvent::Off { at, .. } => l.session.note_off(pitch, at),
        }
        self.track_play();
        self.collect();
    }

    /// Hands due clock timers (the chord window) to the session.
    pub fn fire_timers(&mut self) {
        let Some(l) = &mut self.loaded else { return };
        let session = &mut l.session;
        self.clock.fire_due(|id| {
            session.on_timer(id);
        });
        self.track_play();
        self.collect();
    }

    /// How far playing (not jumping) has got, for the run.
    fn track_play(&mut self) {
        let Some(l) = &self.loaded else { return };
        if l.session.status == PracticeStatus::Idle || l.measure_starts.is_empty() {
            return;
        }
        let percent = l.measure_index_of(l.session.current_position) * 100 / l.measure_starts.len();
        self.run.reached(percent as u32);
    }

    /// The practice timer: none before a run's first note.
    pub fn run_clock(&self) -> Option<RunClock> {
        self.run.clock(self.clock.now())
    }

    /// Full runs and the furthest point played, since the last call.
    pub fn take_run_outcomes(&mut self) -> Vec<RunOutcome> {
        self.run.take_outcomes()
    }

    /// When the next clock timer is due, from now.
    pub fn next_timer_in(&self) -> Option<std::time::Duration> {
        let at = self.clock.next_deadline()?;
        Some(at.saturating_duration_since(self.clock.now()))
    }

    /// Takes the session's events and log lines: status texts, the last result, the log.
    fn collect(&mut self) {
        let Some(l) = &mut self.loaded else { return };
        for line in l.session.take_log() {
            debug_log::line(&line);
        }
        for event in l.session.take_events() {
            match event {
                SessionEvent::StatusChange { status, position, correct, incorrect } => {
                    if correct > self.last_correct {
                        self.result = "correct".to_string();
                        self.result_is_wrong = false;
                    }
                    self.last_correct = correct;
                    let measure = l.measure_of(position);
                    debug_log::line(&format!(
                        "[app] {status:?} at position {} (measure {measure}), correct {correct}, incorrect {incorrect}",
                        position + 1
                    ));
                    if status == PracticeStatus::Complete {
                        self.run.complete(self.clock.now(), incorrect);
                        self.result = format!("Complete! Correct: {correct}, Incorrect: {incorrect}");
                        self.result_is_wrong = false;
                    }
                }
                SessionEvent::WrongNotes { pitches, .. } => {
                    let names: Vec<String> = pitches.iter().map(|&p| note_name(p, l.flats)).collect();
                    self.result = format!("wrong: {}", names.join(" "));
                    self.result_is_wrong = true;
                }
                // the status line's loop text shows the passes
                SessionEvent::LoopPassed { .. } | SessionEvent::TimingFeedback { .. } => {}
            }
        }
    }

    /// Changed marks and a scroll request, since the last call.
    pub fn take_changes(&mut self) -> Changes {
        let Some(l) = &mut self.loaded else { return Changes::default() };
        let adapter = l.session.score_mut();
        Changes { marks: adapter.take_marks_changed(), scroll: adapter.take_scroll_request() }
    }

    /// The marks to draw over the pages.
    pub fn marks(&self) -> Vec<Mark> {
        self.loaded.as_ref().map(|l| l.session.score().marks()).unwrap_or_default()
    }

    /// Lays the score out again for a new width: the cursor goes back to its position and the
    /// session's green notes and red overlays are put back (a layout drops them).
    pub fn relayout(&mut self, container_width: f64) -> Result<(), String> {
        let Some(l) = &mut self.loaded else { return Ok(()) };
        let position = l.session.current_position;
        let score = l.score_mut();
        score.set_container_width(container_width);
        score.render()?;
        score.cursor_show();
        score.cursor_reset();
        for _ in 0..position {
            score.cursor_next();
        }
        let greens: Vec<i32> = l.session.green_pitches.iter().chain(&l.session.matched_notes).copied().collect();
        let wrongs: Vec<i32> = l.session.wrong_notes.iter().copied().collect();
        let adapter = l.session.score_mut();
        adapter.forget_colours();
        for p in greens {
            adapter.color_note_by_pitch(p, GREEN);
        }
        for p in wrongs {
            adapter.show_wrong_note_overlay(p);
        }
        Ok(())
    }

    pub fn view(&self) -> ViewState {
        let Some(l) = &self.loaded else {
            return ViewState {
                title: "Piano practice".to_string(),
                start_label: "Start".to_string(),
                state: self.message.clone(),
                result: self.result.clone(),
                result_is_wrong: self.result_is_wrong,
                ..ViewState::default()
            };
        };
        let s = &l.session;
        let total = l.last_measure();
        let number = |bar: usize| l.measure_numbers.get(bar).copied().unwrap_or(0);
        let state = match (l.loop_choice, l.loop_bars, s.loop_passes()) {
            (Some(LoopChoice::First), ..) => "Tap the first bar".to_string(),
            (Some(LoopChoice::Last(_)), ..) => "Tap the last bar".to_string(),
            (None, Some((first, last)), passes) => {
                let bars = if first == last {
                    format!("Loop bar {}", number(first))
                } else {
                    format!("Loop bars {}–{}", number(first), number(last))
                };
                match passes {
                    Some(p) if s.status == PracticeStatus::Waiting => {
                        let mut text = format!("{bars} · Pass {}: {} wrong", p.pass, p.wrong);
                        if !p.finished.is_empty() {
                            let last: Vec<String> = p.finished.iter().rev().take(3).rev().map(u32::to_string).collect();
                            text.push_str(&format!(" (last {}: {})", last.len(), last.join(", ")));
                        }
                        text
                    }
                    _ => bars,
                }
            }
            _ => match s.status {
                PracticeStatus::Idle => self.message.clone(),
                PracticeStatus::Waiting => format!("Practising · {} right, {} wrong", s.correct_count, s.incorrect_count),
                PracticeStatus::Complete => format!("Complete · {} right, {} wrong", s.correct_count, s.incorrect_count),
            },
        };
        let loop_hint = match (l.loop_choice, l.loop_reach) {
            (Some(LoopChoice::First), _) => {
                "Tap the loop's first bar, then its last.\nOr hold a bar to loop it alone, or hold and drag.".to_string()
            }
            (Some(LoopChoice::Last(first)), None) => {
                format!("Bar {} is the first. Now tap the last bar\n(the same bar again for this bar alone).", number(first))
            }
            (Some(LoopChoice::Last(first)), Some(to)) => {
                format!("Bars {}–{}: lift your finger to loop them.", number(first.min(to)), number(first.max(to)))
            }
            (None, _) => String::new(),
        };
        let name = l.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        ViewState {
            title: format!("{name} — Piano practice"),
            start_label: if s.status == PracticeStatus::Waiting { "Stop" } else { "Start" }.to_string(),
            can_start: true,
            can_navigate: true,
            position: format!("Bar {} / {total}", l.measure_of(s.current_position)),
            state,
            result: self.result.clone(),
            result_is_wrong: self.result_is_wrong,
            loop_active: l.loop_choice.is_some() || l.loop_bars.is_some(),
            loop_hint,
        }
    }
}
