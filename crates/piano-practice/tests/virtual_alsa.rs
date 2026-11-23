//! MIDI through a real ALSA sequencer: a virtual output port created with midir plays notes, and
//! the app's `MidiManager` finds it by name, connects and receives them through its `MidiSink`.
//! Skipped (with a message) where the sequencer cannot be opened, e.g. an ssh session without
//! access to `/dev/snd/seq`.

#![cfg(target_os = "linux")]

use std::time::{Duration, Instant};

use midir::os::unix::VirtualOutput;
use piano_practice::midi::{MidiManager, MidiSink, MidirBackend};

#[test]
fn connects_to_a_virtual_port_and_receives_its_notes() {
    let output = match midir::MidiOutput::new("pp-test-keyboard") {
        Ok(o) => o,
        Err(e) => {
            eprintln!("skipped: no ALSA sequencer ({e})");
            return;
        }
    };
    let mut port = output.create_virtual("pp-virtual-keyboard").expect("virtual port");
    let sink = MidiSink::new(|| {});
    let mut manager = MidiManager::new(MidirBackend::new("pp-test-app"), sink.clone(), Some("pp-virtual".into()));
    let log = manager.poll();
    assert!(manager.connected().is_some_and(|n| n.contains("pp-virtual-keyboard")), "{log:?}");

    let sent = Instant::now();
    port.send(&[0x90, 60, 64]).unwrap();
    port.send(&[0x80, 60, 0]).unwrap();
    let deadline = Instant::now() + Duration::from_secs(2);
    let mut got = Vec::new();
    while got.len() < 2 && Instant::now() < deadline {
        got.extend(sink.drain());
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(got.iter().map(|m| m.data.clone()).collect::<Vec<_>>(), [vec![0x90, 60, 64], vec![0x80, 60, 0]]);
    let now = Instant::now();
    assert!(got.iter().all(|m| m.at <= now && m.at + Duration::from_millis(500) >= sent), "timestamps near the send");

    // the device goes away and comes back
    drop(port);
    manager.poll();
    assert_eq!(manager.connected(), None);
    let output = midir::MidiOutput::new("pp-test-keyboard").unwrap();
    let mut port = output.create_virtual("pp-virtual-keyboard").expect("virtual port");
    manager.poll();
    assert!(manager.connected().is_some());
    port.send(&[0x90, 62, 64]).unwrap();
    let deadline = Instant::now() + Duration::from_secs(2);
    let mut got = Vec::new();
    while got.is_empty() && Instant::now() < deadline {
        got.extend(sink.drain());
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(got.first().map(|m| m.data.clone()), Some(vec![0x90, 62, 64]));
}
