//! Port of `src/renderer/metronome.ts`: a one-measure countdown, then the beat. Callbacks become
//! [`MetronomeEvent`]s, each carrying the time the tick was scheduled for.
//!
//! DIVERGENCE: TS chains `setTimeout(tick, msPerBeat)` from inside each tick, so every late
//! timer delays all later beats. Here every tick is aimed at its place on the grid laid from
//! `start_countdown` (beat k at start + k · msPerBeat), so lateness does not add up.

use std::rc::Rc;

use crate::clock::{Clock, TimerId, Timestamp, millis};

#[derive(Clone, Debug, PartialEq)]
pub enum MetronomeEvent {
    /// Countdown beats left, `beats_per_measure` down to 1.
    CountdownBeat {
        remaining: u32,
        at: Timestamp,
    },
    /// The countdown is over: `at` is the first beat (TS `onCountdownComplete`), followed by its
    /// `Beat` event.
    CountdownComplete {
        at: Timestamp,
    },
    Beat {
        beat_in_measure: u32,
        beats_per_measure: u32,
        at: Timestamp,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    Idle,
    Countdown { remaining: u32 },
    Beats { beat_number: u32 },
}

pub struct Metronome {
    bpm: f64,
    beats_per_measure: u32,
    clock: Rc<dyn Clock>,
    timer: Option<TimerId>,
    phase: Phase,
    /// The grid's origin (the first countdown beat) and the index of the next tick on it.
    origin: Timestamp,
    next_tick: u32,
    events: Vec<MetronomeEvent>,
}

impl Metronome {
    pub fn new(bpm: f64, beats_per_measure: u32, clock: Rc<dyn Clock>) -> Metronome {
        Metronome {
            bpm,
            beats_per_measure,
            clock,
            timer: None,
            phase: Phase::Idle,
            origin: Timestamp::ZERO,
            next_tick: 0,
            events: Vec::new(),
        }
    }

    pub fn ms_per_beat(&self) -> f64 {
        60000.0 / self.bpm
    }

    /// When beat `beat_index` (1-based, from `start_time`) is due (TS `getExpectedTime`).
    pub fn expected_time(&self, start_time: Timestamp, beat_index: u32) -> Timestamp {
        start_time + millis(f64::from(beat_index.saturating_sub(1)) * self.ms_per_beat())
    }

    pub fn start_countdown(&mut self) {
        self.stop();
        self.origin = self.clock.now();
        self.phase = Phase::Countdown { remaining: self.beats_per_measure };
        self.events.push(MetronomeEvent::CountdownBeat { remaining: self.beats_per_measure, at: self.origin });
        self.next_tick = 1;
        self.schedule_next();
    }

    pub fn stop(&mut self) {
        if let Some(id) = self.timer.take() {
            self.clock.clear_timeout(id);
        }
        self.phase = Phase::Idle;
    }

    /// Handles a timer of this metronome; returns false for timers it does not own.
    pub fn on_timer(&mut self, id: TimerId) -> bool {
        if self.timer != Some(id) {
            return false;
        }
        self.timer = None;
        let at = self.tick_time(self.next_tick);
        self.next_tick += 1;
        match self.phase {
            Phase::Idle => return true,
            Phase::Countdown { remaining } => {
                let remaining = remaining - 1;
                if remaining > 0 {
                    self.phase = Phase::Countdown { remaining };
                    self.events.push(MetronomeEvent::CountdownBeat { remaining, at });
                } else {
                    self.events.push(MetronomeEvent::CountdownComplete { at });
                    self.phase = Phase::Beats { beat_number: 0 };
                    self.beat(at);
                }
            }
            Phase::Beats { .. } => self.beat(at),
        }
        self.schedule_next();
        true
    }

    pub fn events(&self) -> &[MetronomeEvent] {
        &self.events
    }

    pub fn take_events(&mut self) -> Vec<MetronomeEvent> {
        std::mem::take(&mut self.events)
    }

    fn beat(&mut self, at: Timestamp) {
        let Phase::Beats { beat_number } = &mut self.phase else { return };
        *beat_number += 1;
        let beat_in_measure = (*beat_number - 1) % self.beats_per_measure + 1;
        self.events.push(MetronomeEvent::Beat { beat_in_measure, beats_per_measure: self.beats_per_measure, at });
    }

    fn tick_time(&self, k: u32) -> Timestamp {
        self.origin + millis(f64::from(k) * self.ms_per_beat())
    }

    fn schedule_next(&mut self) {
        let delay = self.tick_time(self.next_tick).saturating_duration_since(self.clock.now());
        self.timer = Some(self.clock.set_timeout(delay));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::MockClock;

    fn run(m: &mut Metronome, clock: &MockClock, ms: f64) {
        clock.advance(millis(ms), |id| {
            m.on_timer(id);
        });
    }

    #[test]
    fn countdown_of_one_measure_then_beats() {
        let clock = Rc::new(MockClock::new());
        let mut m = Metronome::new(120.0, 3, clock.clone());
        m.start_countdown();
        run(&mut m, &clock, 2600.0);
        let t = Timestamp::from_ms;
        assert_eq!(
            m.take_events(),
            vec![
                MetronomeEvent::CountdownBeat { remaining: 3, at: t(0.0) },
                MetronomeEvent::CountdownBeat { remaining: 2, at: t(500.0) },
                MetronomeEvent::CountdownBeat { remaining: 1, at: t(1000.0) },
                MetronomeEvent::CountdownComplete { at: t(1500.0) },
                MetronomeEvent::Beat { beat_in_measure: 1, beats_per_measure: 3, at: t(1500.0) },
                MetronomeEvent::Beat { beat_in_measure: 2, beats_per_measure: 3, at: t(2000.0) },
                MetronomeEvent::Beat { beat_in_measure: 3, beats_per_measure: 3, at: t(2500.0) },
            ]
        );
    }

    #[test]
    fn stop_cancels_the_beat() {
        let clock = Rc::new(MockClock::new());
        let mut m = Metronome::new(60.0, 4, clock.clone());
        m.start_countdown();
        run(&mut m, &clock, 1500.0);
        m.stop();
        run(&mut m, &clock, 10000.0);
        assert_eq!(m.events().len(), 2);
        assert_eq!(clock.pending_count(), 0);
    }

    #[test]
    fn expected_time_is_one_beat_per_index() {
        let m = Metronome::new(120.0, 4, Rc::new(MockClock::new()));
        assert_eq!(m.expected_time(Timestamp::from_ms(1000.0), 1), Timestamp::from_ms(1000.0));
        assert_eq!(m.expected_time(Timestamp::from_ms(1000.0), 5), Timestamp::from_ms(3000.0));
        assert_eq!(m.ms_per_beat(), 500.0);
    }
}
