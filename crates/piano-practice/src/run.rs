//! A run through a piece, for the practice timer and the library's counts. The clock starts on
//! the first note after Start. A run is a full one when it began at the first position, never
//! jumped forward or looped, and reached the end; going back to fix a bar keeps it full, and
//! wrong notes are counted, not disqualifying.

use crate::clock::Timestamp;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunOutcome {
    /// The furthest point played so far, in whole percent of the bars.
    Furthest(u32),
    /// A full run: how long it took and the wrong attempts in it.
    Full { ms: u64, wrong: u32 },
}

/// The timer's reading.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RunClock {
    pub elapsed_ms: u64,
    /// The run can still be a full one.
    pub full: bool,
    /// Not yet completed or stopped.
    pub running: bool,
}

#[derive(Debug, Default)]
pub struct RunTracker {
    /// Start pressed and the run not over.
    active: bool,
    full: bool,
    started: Option<Timestamp>,
    ended: Option<Timestamp>,
    furthest: u32,
    outcomes: Vec<RunOutcome>,
}

impl RunTracker {
    /// Start pressed; `from_start` when at the first position with no loop.
    pub fn begin(&mut self, from_start: bool) {
        let outcomes = std::mem::take(&mut self.outcomes);
        *self = RunTracker { active: true, full: from_start, outcomes, ..RunTracker::default() };
    }

    /// A forward jump or a loop: no longer a full run.
    pub fn spoil(&mut self) {
        self.full = false;
    }

    /// A note played while practising.
    pub fn note(&mut self, at: Timestamp) {
        if self.active && self.started.is_none() {
            self.started = Some(at);
        }
    }

    /// Playing reached `percent` of the bars.
    pub fn reached(&mut self, percent: u32) {
        if self.started.is_some() && percent > self.furthest {
            self.furthest = percent;
            self.outcomes.push(RunOutcome::Furthest(percent));
        }
    }

    /// The end of the piece was reached at `at` with `wrong` wrong attempts.
    pub fn complete(&mut self, at: Timestamp, wrong: u32) {
        if !self.active {
            return;
        }
        self.reached(100);
        self.active = false;
        let Some(started) = self.started else { return };
        self.ended = Some(at);
        if self.full {
            let ms = at.saturating_duration_since(started).as_millis() as u64;
            self.outcomes.push(RunOutcome::Full { ms, wrong });
        }
    }

    /// Practice stopped at `at`: the clock stops.
    pub fn stop(&mut self, at: Timestamp) {
        if self.active && self.started.is_some() {
            self.ended = Some(at);
        }
        self.active = false;
    }

    /// The timer at `now`; none before the run's first note.
    pub fn clock(&self, now: Timestamp) -> Option<RunClock> {
        let started = self.started?;
        let end = self.ended.unwrap_or(now);
        let elapsed_ms = end.saturating_duration_since(started).as_millis() as u64;
        Some(RunClock { elapsed_ms, full: self.full, running: self.ended.is_none() })
    }

    pub fn take_outcomes(&mut self) -> Vec<RunOutcome> {
        std::mem::take(&mut self.outcomes)
    }
}

/// `m:ss`, or `h:mm:ss` from an hour.
pub fn format_ms(ms: u64) -> String {
    let s = ms / 1000;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(ms: f64) -> Timestamp {
        Timestamp::from_ms(ms)
    }

    #[test]
    fn a_full_run_from_the_first_note_to_the_end() {
        let mut r = RunTracker::default();
        r.begin(true);
        assert_eq!(r.clock(t(0.0)), None, "no clock before the first note");
        r.note(t(1000.0));
        r.reached(50);
        assert_eq!(r.clock(t(3500.0)), Some(RunClock { elapsed_ms: 2500, full: true, running: true }));
        r.complete(t(61_000.0), 2);
        assert_eq!(r.take_outcomes(), [RunOutcome::Furthest(50), RunOutcome::Furthest(100), RunOutcome::Full { ms: 60_000, wrong: 2 }]);
        assert_eq!(r.clock(t(99_000.0)).unwrap().elapsed_ms, 60_000, "the clock stops at the end");
    }

    #[test]
    fn partway_jumped_or_stopped_runs_are_not_full() {
        let mut r = RunTracker::default();
        r.begin(false);
        r.note(t(0.0));
        r.complete(t(5000.0), 0);
        assert_eq!(r.take_outcomes(), [RunOutcome::Furthest(100)]);

        r.begin(true);
        r.note(t(0.0));
        r.spoil();
        r.complete(t(5000.0), 0);
        assert!(!r.take_outcomes().iter().any(|o| matches!(o, RunOutcome::Full { .. })));

        r.begin(true);
        r.note(t(0.0));
        r.reached(30);
        r.stop(t(2000.0));
        r.complete(t(5000.0), 0);
        assert_eq!(r.take_outcomes(), [RunOutcome::Furthest(30)]);
        assert_eq!(r.clock(t(9000.0)), Some(RunClock { elapsed_ms: 2000, full: true, running: false }));
    }

    #[test]
    fn times() {
        assert_eq!(format_ms(0), "0:00");
        assert_eq!(format_ms(252_900), "4:12");
        assert_eq!(format_ms(3_725_000), "1:02:05");
    }
}
