//! Port of `src/clock.ts` and `test/mock-clock.ts`.
//!
//! Timers carry no callback: `set_timeout` returns a [`TimerId`], and whoever pumps the clock (the
//! UI event loop through [`RealClock::fire_due`], a test through [`MockClock::advance`]) hands each
//! due id to the components, whose `on_timer` ignores ids they do not own. Single-threaded; the
//! clock is shared as `Rc<dyn Clock>`.

use std::cell::{Cell, RefCell};
use std::ops::Add;
use std::time::{Duration, Instant};

/// A point in time: microseconds since the clock's origin (midir timestamps MIDI events in µs).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Timestamp(pub u64);

impl Timestamp {
    pub const ZERO: Timestamp = Timestamp(0);

    pub fn from_ms(ms: f64) -> Timestamp {
        Timestamp((ms * 1000.0).round().max(0.0) as u64)
    }

    pub fn as_ms(self) -> f64 {
        self.0 as f64 / 1000.0
    }

    /// `self - earlier` in milliseconds; negative when `self` is the earlier one.
    pub fn ms_since(self, earlier: Timestamp) -> f64 {
        (self.0 as f64 - earlier.0 as f64) / 1000.0
    }

    pub fn saturating_duration_since(self, earlier: Timestamp) -> Duration {
        Duration::from_micros(self.0.saturating_sub(earlier.0))
    }
}

impl Add<Duration> for Timestamp {
    type Output = Timestamp;

    fn add(self, d: Duration) -> Timestamp {
        Timestamp(self.0 + d.as_micros() as u64)
    }
}

/// A duration of `ms` milliseconds, rounded to the microsecond.
pub fn millis(ms: f64) -> Duration {
    Duration::from_micros((ms * 1000.0).round().max(0.0) as u64)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TimerId(u64);

pub trait Clock {
    fn now(&self) -> Timestamp;
    fn set_timeout(&self, delay: Duration) -> TimerId;
    fn clear_timeout(&self, id: TimerId);
}

#[derive(Default)]
struct TimerQueue {
    next_id: u64,
    timers: Vec<(TimerId, Timestamp)>,
}

impl TimerQueue {
    fn add(&mut self, fire_at: Timestamp) -> TimerId {
        self.next_id += 1;
        let id = TimerId(self.next_id);
        self.timers.push((id, fire_at));
        id
    }

    fn remove(&mut self, id: TimerId) {
        self.timers.retain(|&(t, _)| t != id);
    }

    /// Removes and returns the earliest timer due at or before `t`; among equal deadlines the one
    /// set first, as the mock's stable sort does.
    fn pop_due(&mut self, t: Timestamp) -> Option<(TimerId, Timestamp)> {
        let (i, _) = self.timers.iter().enumerate().filter(|(_, (_, at))| *at <= t).min_by_key(|(_, (_, at))| *at)?;
        Some(self.timers.remove(i))
    }

    fn next_deadline(&self) -> Option<Timestamp> {
        self.timers.iter().map(|&(_, at)| at).min()
    }
}

/// Wall-clock time from a monotonic origin. The UI loop calls [`RealClock::fire_due`] when
/// [`RealClock::next_deadline`] has passed.
pub struct RealClock {
    origin: Instant,
    queue: RefCell<TimerQueue>,
}

impl Default for RealClock {
    fn default() -> Self {
        RealClock::new()
    }
}

impl RealClock {
    pub fn new() -> RealClock {
        RealClock { origin: Instant::now(), queue: RefCell::default() }
    }

    /// An `Instant` (e.g. when a MIDI event arrived) on this clock's time line.
    pub fn timestamp_of(&self, instant: Instant) -> Timestamp {
        Timestamp(instant.saturating_duration_since(self.origin).as_micros() as u64)
    }

    pub fn next_deadline(&self) -> Option<Timestamp> {
        self.queue.borrow().next_deadline()
    }

    /// Hands every due timer to `on_timer`, earliest first, including timers set meanwhile that
    /// are already due.
    pub fn fire_due(&self, mut on_timer: impl FnMut(TimerId)) {
        loop {
            let due = self.queue.borrow_mut().pop_due(self.now());
            let Some((id, _)) = due else { return };
            on_timer(id);
        }
    }
}

impl Clock for RealClock {
    fn now(&self) -> Timestamp {
        self.timestamp_of(Instant::now())
    }

    fn set_timeout(&self, delay: Duration) -> TimerId {
        let at = self.now() + delay;
        self.queue.borrow_mut().add(at)
    }

    fn clear_timeout(&self, id: TimerId) {
        self.queue.borrow_mut().remove(id);
    }
}

/// Deterministic time for tests: it only moves in [`MockClock::advance`] / [`MockClock::advance_to`],
/// which fire due timers in deadline order, moving `now` to each deadline first.
#[derive(Default)]
pub struct MockClock {
    now: Cell<Timestamp>,
    latency: Duration,
    queue: RefCell<TimerQueue>,
}

impl MockClock {
    pub fn new() -> MockClock {
        MockClock::default()
    }

    /// A clock whose timers fire `latency` after their deadline, like a busy event loop's.
    pub fn with_latency(latency: Duration) -> MockClock {
        MockClock { latency, ..MockClock::default() }
    }

    /// TS `tick(ms)`.
    pub fn advance(&self, d: Duration, on_timer: impl FnMut(TimerId)) {
        self.advance_to(self.now() + d, on_timer);
    }

    /// Fires every timer due at or before `target`, then sets `now` to `target`. Like the TS mock
    /// this also moves time backwards when asked to.
    pub fn advance_to(&self, target: Timestamp, mut on_timer: impl FnMut(TimerId)) {
        loop {
            let due = self.queue.borrow_mut().pop_due(target);
            let Some((id, at)) = due else { break };
            self.now.set(at);
            on_timer(id);
        }
        self.now.set(target);
    }

    pub fn pending_count(&self) -> usize {
        self.queue.borrow().timers.len()
    }
}

impl Clock for MockClock {
    fn now(&self) -> Timestamp {
        self.now.get()
    }

    fn set_timeout(&self, delay: Duration) -> TimerId {
        let at = self.now() + delay + self.latency;
        self.queue.borrow_mut().add(at)
    }

    fn clear_timeout(&self, id: TimerId) {
        self.queue.borrow_mut().remove(id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fires_timers_in_deadline_order_and_chains_due_ones() {
        let clock = MockClock::new();
        let a = clock.set_timeout(millis(20.0));
        let b = clock.set_timeout(millis(10.0));
        let c = clock.set_timeout(millis(10.0));
        let mut fired = Vec::new();
        clock.advance(millis(15.0), |id| {
            fired.push((id, clock.now()));
            if id == b {
                clock.set_timeout(Duration::ZERO);
            }
        });
        assert_eq!(fired.len(), 3);
        assert_eq!(&fired[..2], &[(b, Timestamp::from_ms(10.0)), (c, Timestamp::from_ms(10.0))]);
        assert_eq!(fired[2].1, Timestamp::from_ms(10.0));
        assert_eq!(clock.now(), Timestamp::from_ms(15.0));
        clock.clear_timeout(a);
        assert_eq!(clock.pending_count(), 0);
    }

    #[test]
    fn latency_delays_every_timer() {
        let clock = MockClock::with_latency(millis(7.0));
        clock.set_timeout(millis(10.0));
        let mut at = None;
        clock.advance(millis(100.0), |_| at = Some(clock.now()));
        assert_eq!(at, Some(Timestamp::from_ms(17.0)));
    }
}
