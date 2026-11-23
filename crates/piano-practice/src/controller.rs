//! The app without its window: the loaded score and its practice session, MIDI note input,
//! toolbar and keyboard actions, and the texts the window shows (`app.rs` draws them). The TS
//! counterpart is the wiring in `src/renderer/app.ts`.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use pauta::score::{Score, ScoreOptions};
use pauta_viewer::viewer::note_name;

use crate::clock::{Clock, RealClock};
use crate::debug_log;
use crate::midi::MidiMessage;
use crate::midi_input::{NoteEvent, note_event};
use crate::pauta_score_adapter::{Mark, PautaScoreAdapter, measure_numbers};
use crate::practice_session::{PracticeSession, PracticeStatus, SessionEvent, SessionOptions, pitch_name};
use crate::score_adapter::{GREEN, ScoreAdapter};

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
    /// The measure with this printed number (a pickup is 0).
    GoToMeasure(i64),
}

pub struct Loaded {
    pub session: PracticeSession<PautaScoreAdapter>,
    pub path: PathBuf,
    /// Cursor positions where measures start.
    pub measure_starts: Vec<usize>,
    /// The printed number of each measure in `measure_starts`.
    pub measure_numbers: Vec<i64>,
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
}

pub struct Controller {
    clock: Rc<RealClock>,
    options: SessionOptions,
    pub loaded: Option<Loaded>,
    /// The status line's state when no session event says more (load errors, "Ready").
    message: String,
    result: String,
    result_is_wrong: bool,
    last_correct: u32,
}

impl Controller {
    pub fn new(clock: Rc<RealClock>, options: SessionOptions) -> Controller {
        Controller {
            clock,
            options,
            loaded: None,
            message: "Choose a piece in the library".to_string(),
            result: String::new(),
            result_is_wrong: false,
            last_correct: 0,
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
            let flats = score.key_signature_fifths() < 0;
            let clock: Rc<dyn crate::clock::Clock> = self.clock.clone();
            let mut session = PracticeSession::new(PautaScoreAdapter::new(score), clock, self.options.clone());
            session.set_measures(measure_starts.clone(), measure_numbers.clone());
            Ok::<_, String>(Loaded { session, path: path.to_path_buf(), measure_starts, measure_numbers, flats })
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

    pub fn action(&mut self, action: Action) {
        use crate::score_adapter::Direction;
        let Some(l) = &mut self.loaded else { return };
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
                None
            }
            Action::StartStop => {
                debug_log::line(&format!("[app] Start at position {}", position + 1));
                s.start_at_cursor();
                self.result.clear();
                self.last_correct = 0;
                None
            }
            Action::Restart => {
                debug_log::line("[app] Restart");
                s.start();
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
        };
        if let Some(to) = target {
            debug_log::line(&format!("[app] {action:?}: to position {}", to + 1));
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
        let Some(l) = &mut self.loaded else { return };
        match event {
            NoteEvent::On { at, .. } => l.session.note_on(pitch, at),
            NoteEvent::Off { at, .. } => l.session.note_off(pitch, at),
        }
        self.collect();
    }

    /// Hands due clock timers (the chord window) to the session.
    pub fn fire_timers(&mut self) {
        let Some(l) = &mut self.loaded else { return };
        let session = &mut l.session;
        self.clock.fire_due(|id| {
            session.on_timer(id);
        });
        self.collect();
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
                        self.result = format!("Complete! Correct: {correct}, Incorrect: {incorrect}");
                        self.result_is_wrong = false;
                    }
                }
                SessionEvent::WrongNotes { pitches, .. } => {
                    let names: Vec<String> = pitches.iter().map(|&p| note_name(p, l.flats)).collect();
                    self.result = format!("wrong: {}", names.join(" "));
                    self.result_is_wrong = true;
                }
                SessionEvent::TimingFeedback { .. } => {}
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
                title: "Piano Practice".to_string(),
                start_label: "Start".to_string(),
                state: self.message.clone(),
                result: self.result.clone(),
                result_is_wrong: self.result_is_wrong,
                ..ViewState::default()
            };
        };
        let s = &l.session;
        let total = l.last_measure();
        let state = match s.status {
            PracticeStatus::Idle => self.message.clone(),
            PracticeStatus::Waiting => format!("Practising   ✓ {}   ✗ {}", s.correct_count, s.incorrect_count),
            PracticeStatus::Complete => format!("Complete   ✓ {}   ✗ {}", s.correct_count, s.incorrect_count),
        };
        let name = l.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        ViewState {
            title: format!("{name} — Piano Practice"),
            start_label: if s.status == PracticeStatus::Waiting { "Stop" } else { "Start" }.to_string(),
            can_start: true,
            can_navigate: true,
            position: format!("Measure {} / {total}", l.measure_of(s.current_position)),
            state,
            result: self.result.clone(),
            result_is_wrong: self.result_is_wrong,
        }
    }
}
