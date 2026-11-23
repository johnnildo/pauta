//! Raw MIDI to note events, from `onMidiMessage` in `src/renderer/app.ts`.
//!
//! Velocity is not used (João, 22-Nov-2026): every note-on with velocity > 0 is a note, as in TS;
//! a note-on with velocity 0 is a note-off. The velocity is kept in the event for the log.

use crate::clock::Timestamp;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoteEvent {
    On { pitch: i32, velocity: u8, at: Timestamp },
    Off { pitch: i32, at: Timestamp },
}

/// The note event in a MIDI message received at `at`, if it is one. Other channel messages are
/// ignored.
pub fn note_event(data: &[u8], at: Timestamp) -> Option<NoteEvent> {
    let (&status, &pitch, &velocity) = match data {
        [s, p, v, ..] => (s, p, v),
        _ => return None,
    };
    let kind = status & 0xf0;
    if kind != 0x90 && kind != 0x80 {
        return None;
    }
    let pitch = i32::from(pitch & 0x7f);
    if kind == 0x90 && velocity > 0 {
        Some(NoteEvent::On { pitch, velocity, at })
    } else {
        Some(NoteEvent::Off { pitch, at })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_note_on_and_both_kinds_of_note_off() {
        let at = Timestamp(5);
        assert_eq!(note_event(&[0x91, 60, 70], at), Some(NoteEvent::On { pitch: 60, velocity: 70, at }));
        assert_eq!(note_event(&[0x91, 60, 0], at), Some(NoteEvent::Off { pitch: 60, at }));
        assert_eq!(note_event(&[0x80, 60, 40], at), Some(NoteEvent::Off { pitch: 60, at }));
        assert_eq!(note_event(&[0xb0, 64, 127], at), None);
        assert_eq!(note_event(&[0xf8], at), None);
    }

    #[test]
    fn soft_notes_are_notes() {
        let at = Timestamp(0);
        assert_eq!(note_event(&[0x90, 62, 1], at), Some(NoteEvent::On { pitch: 62, velocity: 1, at }));
        assert_eq!(note_event(&[0x90, 62, 8], at), Some(NoteEvent::On { pitch: 62, velocity: 8, at }));
    }
}
