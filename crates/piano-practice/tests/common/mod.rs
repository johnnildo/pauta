//! Test helpers shared by the session tests: the TS tests' `note`/`rest`/`tiedNote`/`setup`.

#![allow(dead_code)]

use std::rc::Rc;

use piano_practice::clock::{Clock, MockClock, millis};
use piano_practice::mock_score_adapter::{MockPosition, MockScoreAdapter};
use piano_practice::practice_session::{PracticeSession, PracticeStatus, SessionEvent, SessionOptions, TimingRating};
use piano_practice::score_adapter::{NoteInfo, OrnamentEnum};

#[allow(unused_imports)]
pub use OrnamentEnum::*;

pub const DEBOUNCE: f64 = 100.0;

pub fn note(midi_pitch: i32) -> NoteInfo {
    NoteInfo {
        midi_pitch,
        is_rest: false,
        is_tied_continuation: false,
        ornament: None,
        staff_index: if midi_pitch >= 60 { 0 } else { 1 },
        is_grace: false,
        duration_beats: 1.0,
    }
}

pub fn rest() -> NoteInfo {
    NoteInfo { midi_pitch: 0, is_rest: true, staff_index: 0, ..note(0) }
}

pub fn tied_note(midi_pitch: i32) -> NoteInfo {
    NoteInfo { is_tied_continuation: true, ..note(midi_pitch) }
}

pub trait NoteExt {
    fn ornament(self, o: OrnamentEnum) -> NoteInfo;
    fn grace(self) -> NoteInfo;
    fn staff(self, staff_index: usize) -> NoteInfo;
    fn beats(self, duration_beats: f64) -> NoteInfo;
}

impl NoteExt for NoteInfo {
    fn ornament(self, o: OrnamentEnum) -> NoteInfo {
        NoteInfo { ornament: Some(o), ..self }
    }
    fn grace(self) -> NoteInfo {
        NoteInfo { is_grace: true, ..self }
    }
    fn staff(self, staff_index: usize) -> NoteInfo {
        NoteInfo { staff_index, ..self }
    }
    fn beats(self, duration_beats: f64) -> NoteInfo {
        NoteInfo { duration_beats, ..self }
    }
}

pub fn pos(notes: &[NoteInfo]) -> MockPosition {
    MockPosition { notes: notes.to_vec(), beat: 0.0 }
}

/// A position at score time `beat`.
pub fn pos_at(beat: f64, notes: &[NoteInfo]) -> MockPosition {
    MockPosition { notes: notes.to_vec(), beat }
}

/// A started session on a mock score and a mock clock.
pub struct Harness {
    pub session: PracticeSession<MockScoreAdapter>,
    pub clock: Rc<MockClock>,
    pub debounce_ms: f64,
}

pub fn setup(positions: Vec<MockPosition>, key_sig_fifths: i32) -> Harness {
    let mut h = setup_unstarted(positions, key_sig_fifths, DEBOUNCE);
    h.session.start();
    h
}

pub fn setup_unstarted(positions: Vec<MockPosition>, key_sig_fifths: i32, debounce_ms: f64) -> Harness {
    let clock = Rc::new(MockClock::new());
    let score = MockScoreAdapter::new(positions, key_sig_fifths);
    let session = PracticeSession::new(score, clock.clone(), SessionOptions { chord_debounce_ms: debounce_ms, ..SessionOptions::default() });
    Harness { session, clock, debounce_ms }
}

impl Harness {
    pub fn note_on(&mut self, pitch: i32) {
        let at = self.clock.now();
        self.session.note_on(pitch, at);
    }

    pub fn note_off(&mut self, pitch: i32) {
        let at = self.clock.now();
        self.session.note_off(pitch, at);
    }

    /// TS `clock.tick(ms)`.
    pub fn tick(&mut self, ms: f64) {
        let session = &mut self.session;
        self.clock.advance(millis(ms), |id| {
            session.on_timer(id);
        });
    }

    /// TS `clock.advanceTo(ms)`.
    pub fn advance_to(&mut self, ms: f64) {
        let session = &mut self.session;
        self.clock.advance_to(piano_practice::clock::Timestamp::from_ms(ms), |id| {
            session.on_timer(id);
        });
    }

    /// Fires the debounce timer and any chained zero-delay timers (TS `flush`).
    pub fn flush(&mut self) {
        self.tick(self.debounce_ms + 1.0);
        while self.clock.pending_count() > 0 {
            self.tick(1.0);
        }
    }

    pub fn score(&self) -> &MockScoreAdapter {
        self.session.score()
    }

    /// The status of the last `StatusChange` (TS `getStatus()`, `idle` before any).
    pub fn last_status(&self) -> PracticeStatus {
        self.session
            .events()
            .iter()
            .rev()
            .find_map(|e| match e {
                SessionEvent::StatusChange { status, .. } => Some(*status),
                _ => None,
            })
            .unwrap_or(PracticeStatus::Idle)
    }

    pub fn timing_feedback(&self) -> Vec<(TimingRating, f64)> {
        self.session
            .events()
            .iter()
            .filter_map(|e| match e {
                SessionEvent::TimingFeedback { rating, offset_ms } => Some((*rating, *offset_ms)),
                _ => None,
            })
            .collect()
    }

    pub fn expected(&self) -> Vec<i32> {
        self.session.expected_pitches.iter().copied().collect()
    }

    pub fn step(&self) -> usize {
        self.session.ornament_state.as_ref().expect("ornament state").step
    }
}
