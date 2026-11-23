//! MIDI input through midir (ALSA sequencer on Linux, WinMM on Windows), in place of the TS app's
//! Web MIDI: pick a port (a real device before "Midi Through"), connect, and reconnect when the
//! device goes away and comes back, by polling the port list ([`MidiManager::poll`]).
//!
//! midir calls back on its own thread. The callback stamps each message with the time it was
//! played ([`TimestampMapper`]: midir's timestamp, not the time the UI gets to it) and queues it
//! in a [`MidiSink`], whose `wake` asks the UI thread to drain it. The practice session only ever
//! runs on the UI thread.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// A MIDI message and when it was played.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MidiMessage {
    pub data: Vec<u8>,
    pub at: Instant,
}

/// Where MIDI messages wait for the UI thread. Cloned into midir's callback; tests push into it
/// directly, as the callback does.
#[derive(Clone)]
pub struct MidiSink {
    queue: Arc<Mutex<VecDeque<MidiMessage>>>,
    wake: Arc<dyn Fn() + Send + Sync>,
}

impl MidiSink {
    /// `wake` runs on the pushing thread after each message (the app posts a drain to the UI
    /// event loop).
    pub fn new(wake: impl Fn() + Send + Sync + 'static) -> MidiSink {
        MidiSink { queue: Arc::default(), wake: Arc::new(wake) }
    }

    pub fn push(&self, data: &[u8], at: Instant) {
        self.queue.lock().unwrap_or_else(|e| e.into_inner()).push_back(MidiMessage { data: data.to_vec(), at });
        (self.wake)();
    }

    pub fn drain(&self) -> Vec<MidiMessage> {
        self.queue.lock().unwrap_or_else(|e| e.into_inner()).drain(..).collect()
    }
}

/// Maps midir's timestamps (µs from a backend-specific origin: the ALSA queue's start, WinMM's
/// `midiInStart`) onto `Instant`s. The origin is anchored so that no message is played after it
/// arrived: the anchor moves earlier whenever a message would land in the future, so it settles
/// on the smallest delivery delay seen. A message more than a second late re-anchors (an origin
/// that jumped, e.g. a queue restarted).
#[derive(Default)]
pub struct TimestampMapper {
    origin: Option<Instant>,
}

const MAX_LATE: Duration = Duration::from_secs(1);

impl TimestampMapper {
    pub fn map(&mut self, timestamp_us: u64, arrived: Instant) -> Instant {
        let offset = Duration::from_micros(timestamp_us);
        let fresh = arrived.checked_sub(offset);
        let origin = match (self.origin, fresh) {
            (Some(o), Some(f)) if f < o => f,
            (Some(o), Some(f)) if o + offset + MAX_LATE < arrived => f.max(o),
            (Some(o), _) => o,
            (None, Some(f)) => f,
            (None, None) => arrived,
        };
        self.origin = Some(origin);
        (origin + offset).min(arrived)
    }
}

/// The TS rule: the first port that is not "Midi Through", else the first port. With `wanted`,
/// only ports whose name contains it (any case) count.
pub fn choose_port(names: &[String], wanted: Option<&str>) -> Option<usize> {
    let candidates: Vec<usize> = (0..names.len())
        .filter(|&i| wanted.is_none_or(|w| names[i].to_lowercase().contains(&w.to_lowercase())))
        .collect();
    candidates.iter().copied().find(|&i| !is_through(&names[i])).or(candidates.first().copied())
}

fn is_through(name: &str) -> bool {
    name.to_lowercase().contains("midi through")
}

/// What [`MidiManager`] needs of a MIDI API; [`MidirBackend`] in the app, a fake in tests.
pub trait MidiBackend {
    type Connection;
    fn port_names(&mut self) -> Result<Vec<String>, String>;
    fn connect(&mut self, name: &str, sink: MidiSink) -> Result<Self::Connection, String>;
}

pub struct MidiManager<B: MidiBackend> {
    backend: B,
    sink: MidiSink,
    wanted: Option<String>,
    connected: Option<(String, B::Connection)>,
    /// Port names at the last poll, to log changes once.
    names: Vec<String>,
    error: Option<String>,
}

impl<B: MidiBackend> MidiManager<B> {
    pub fn new(backend: B, sink: MidiSink, wanted: Option<String>) -> MidiManager<B> {
        MidiManager { backend, sink, wanted, connected: None, names: Vec::new(), error: None }
    }

    pub fn connected(&self) -> Option<&str> {
        self.connected.as_ref().map(|(n, _)| n.as_str())
    }

    /// For the status bar: "USB-MIDI connected" (the ALSA client's name, before the `:`).
    pub fn status(&self) -> String {
        match (&self.connected, &self.error) {
            (Some((name, _)), _) => format!("{} connected", name.split(':').next().unwrap_or(name)),
            (None, Some(e)) => format!("MIDI: {e}"),
            (None, None) => "No MIDI device".to_string(),
        }
    }

    /// Looks at the ports: drops a connection whose port is gone, connects to the preferred port
    /// (switching from "Midi Through" when a real device appears). Returns the log lines.
    pub fn poll(&mut self) -> Vec<String> {
        let mut log = Vec::new();
        let names = match self.backend.port_names() {
            Ok(names) => {
                self.error = None;
                names
            }
            Err(e) => {
                if self.error.as_ref() != Some(&e) {
                    log.push(format!("[midi] Unavailable: {e}"));
                }
                self.error = Some(e);
                if let Some((name, _)) = self.connected.take() {
                    log.push(format!("[midi] Disconnected: {name}"));
                }
                return log;
            }
        };
        if names != self.names {
            for n in names.iter().filter(|n| !self.names.contains(n)) {
                log.push(format!("[midi] Found input: {n}"));
            }
            self.names = names.clone();
        }
        if let Some((name, _)) = &self.connected
            && !names.contains(name)
        {
            log.push(format!("[midi] Disconnected: {name}"));
            self.connected = None;
        }
        let Some(choice) = choose_port(&names, self.wanted.as_deref()) else { return log };
        let choice = &names[choice];
        let switch = match &self.connected {
            None => true,
            Some((name, _)) => name != choice && is_through(name) && !is_through(choice),
        };
        if switch {
            if let Some((name, _)) = self.connected.take() {
                log.push(format!("[midi] Leaving {name} for {choice}"));
            }
            match self.backend.connect(choice, self.sink.clone()) {
                Ok(conn) => {
                    log.push(format!("[midi] Connected to: {choice}"));
                    self.connected = Some((choice.clone(), conn));
                }
                Err(e) => {
                    log.push(format!("[midi] Connecting to {choice} failed: {e}"));
                    self.error = Some(format!("{choice}: {e}"));
                }
            }
        }
        log
    }
}

/// midir. One `MidiInput` lists the ports; each connection takes a new one (midir's `connect`
/// consumes it).
pub struct MidirBackend {
    client_name: String,
    scanner: Option<midir::MidiInput>,
}

impl MidirBackend {
    pub fn new(client_name: &str) -> MidirBackend {
        MidirBackend { client_name: client_name.to_string(), scanner: None }
    }

    fn input(&self) -> Result<midir::MidiInput, String> {
        let mut input = midir::MidiInput::new(&self.client_name).map_err(|e| e.to_string())?;
        // sysex, clock and active sensing (pianos send it every 300 ms) are not notes
        input.ignore(midir::Ignore::All);
        Ok(input)
    }
}

impl MidiBackend for MidirBackend {
    type Connection = midir::MidiInputConnection<()>;

    fn port_names(&mut self) -> Result<Vec<String>, String> {
        if self.scanner.is_none() {
            self.scanner = Some(self.input()?);
        }
        let scanner = self.scanner.as_ref().expect("set above");
        Ok(scanner.ports().iter().filter_map(|p| scanner.port_name(p).ok()).collect())
    }

    fn connect(&mut self, name: &str, sink: MidiSink) -> Result<Self::Connection, String> {
        let input = self.input()?;
        let port = input
            .ports()
            .into_iter()
            .find(|p| input.port_name(p).ok().as_deref() == Some(name))
            .ok_or_else(|| "port gone".to_string())?;
        let mut mapper = TimestampMapper::default();
        input
            .connect(
                &port,
                "piano-practice-in",
                move |timestamp_us, data, _| {
                    let at = mapper.map(timestamp_us, Instant::now());
                    sink.push(data, at);
                },
                (),
            )
            .map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(ns: &[&str]) -> Vec<String> {
        ns.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn prefers_a_real_device_over_midi_through() {
        let ports = names(&["Midi Through:Midi Through Port-0 14:0", "Digital Piano:Digital Piano MIDI 1 20:0"]);
        assert_eq!(choose_port(&ports, None), Some(1));
        assert_eq!(choose_port(&ports[..1], None), Some(0));
        assert_eq!(choose_port(&[], None), None);
        assert_eq!(choose_port(&ports, Some("through")), Some(0));
        assert_eq!(choose_port(&ports, Some("PIANO")), Some(1));
        assert_eq!(choose_port(&ports, Some("nothing")), None);
    }

    #[test]
    fn timestamps_are_anchored_to_the_earliest_delivery() {
        let t0 = Instant::now() + Duration::from_secs(10);
        let ms = |n: u64| Duration::from_millis(n);
        let mut m = TimestampMapper::default();
        // first message delivered 5 ms after it was played: the origin is off by 5 ms...
        assert_eq!(m.map(1_000_000, t0 + ms(1005)), t0 + ms(1005));
        // ...until a faster delivery corrects it
        assert_eq!(m.map(2_000_000, t0 + ms(2001)), t0 + ms(2001));
        // a message handled late (UI busy) keeps the time it was played
        assert_eq!(m.map(3_000_000, t0 + ms(3200)), t0 + ms(3001));
        // never after it arrived
        assert!(m.map(4_000_000, t0 + ms(3990)) <= t0 + ms(3990));
        // an origin jump re-anchors
        assert_eq!(m.map(10_000, t0 + ms(9000)), t0 + ms(9000));
    }

    #[derive(Default)]
    struct FakeBackend {
        ports: Vec<String>,
        connects: Vec<String>,
        fail: Option<String>,
    }

    impl MidiBackend for &mut FakeBackend {
        type Connection = String;
        fn port_names(&mut self) -> Result<Vec<String>, String> {
            match &self.fail {
                Some(e) => Err(e.clone()),
                None => Ok(self.ports.clone()),
            }
        }
        fn connect(&mut self, name: &str, _sink: MidiSink) -> Result<String, String> {
            self.connects.push(name.to_string());
            Ok(name.to_string())
        }
    }

    #[test]
    fn reconnects_when_the_device_comes_back() {
        let mut fake = FakeBackend::default();
        let piano = "Digital Piano:Digital Piano MIDI 1 20:0".to_string();
        let through = "Midi Through:Midi Through Port-0 14:0".to_string();
        {
            let mut m = MidiManager::new(&mut fake, MidiSink::new(|| {}), None);
            assert!(m.poll().is_empty());
            assert_eq!(m.status(), "No MIDI device");
        }
        fake.ports = vec![through.clone()];
        let mut m = MidiManager::new(&mut fake, MidiSink::new(|| {}), None);
        let log = m.poll();
        assert_eq!(m.connected(), Some(through.as_str()));
        assert!(log.iter().any(|l| l.starts_with("[midi] Connected to: Midi Through")), "{log:?}");
        assert!(m.poll().is_empty(), "nothing changed, nothing logged");

        // the piano is switched on: leave Midi Through for it
        m.backend.ports.push(piano.clone());
        m.poll();
        assert_eq!(m.connected(), Some(piano.as_str()));
        // switched off: back to Midi Through
        m.backend.ports.retain(|p| p != &piano);
        let log = m.poll();
        assert!(log.iter().any(|l| l.contains("Disconnected: Digital Piano")), "{log:?}");
        assert_eq!(m.connected(), Some(through.as_str()));
        // on again
        m.backend.ports.push(piano.clone());
        m.poll();
        assert_eq!(m.status(), "Digital Piano connected");
        // the sequencer goes away
        m.backend.fail = Some("no sequencer".to_string());
        m.poll();
        assert_eq!(m.status(), "MIDI: no sequencer");
        assert_eq!(fake.connects, [through.clone(), piano.clone(), through, piano]);
    }

    #[test]
    fn the_sink_hands_messages_over_from_another_thread() {
        let woken = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let w = woken.clone();
        let sink = MidiSink::new(move || {
            w.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        });
        let s = sink.clone();
        let at = Instant::now();
        std::thread::spawn(move || {
            s.push(&[0x90, 60, 64], at);
            s.push(&[0x80, 60, 0], at);
        })
        .join()
        .unwrap();
        let got = sink.drain();
        assert_eq!(got.len(), 2);
        assert_eq!(got[0], MidiMessage { data: vec![0x90, 60, 64], at });
        assert_eq!(woken.load(std::sync::atomic::Ordering::SeqCst), 2);
        assert!(sink.drain().is_empty());
    }
}
