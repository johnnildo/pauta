//! Raw MIDI to note events, from `onMidiMessage` in `src/renderer/app.ts`, with an optional hard
//! velocity floor.
//!
//! On João's piano a grazed key sends a note-on at velocity 8-13 inside chords, which TS practice
//! mode counts as a wrong note. But notes he means come that soft too (19-Apr log: a chord note
//! at 17, a held C4 at 15, A4 at 8), so the floor that matters is the session's: a soft note
//! counts when it is expected and is dropped only when it is wrong
//! (`SessionOptions::min_wrong_velocity`, default [`DEFAULT_MIN_VELOCITY`]). `NoteInput`'s own
//! `min_velocity` drops note-ons whatever they are; it is 0 (off) by default.

use crate::clock::Timestamp;

/// The velocity below which a wrong note is taken for a grazed key.
pub const DEFAULT_MIN_VELOCITY: u8 = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoteEvent {
    On { pitch: i32, velocity: u8, at: Timestamp },
    Off { pitch: i32, at: Timestamp },
}

#[derive(Clone, Debug)]
pub struct NoteInput {
    pub min_velocity: u8,
    dropped: [bool; 128],
}

impl Default for NoteInput {
    fn default() -> Self {
        NoteInput::new(0)
    }
}

impl NoteInput {
    pub fn new(min_velocity: u8) -> NoteInput {
        NoteInput { min_velocity, dropped: [false; 128] }
    }

    /// The note event in a MIDI message received at `at`, if it is one that counts. Note-on with
    /// velocity 0 is a note-off; other channel messages are ignored.
    pub fn message(&mut self, data: &[u8], at: Timestamp) -> Option<NoteEvent> {
        let (&status, &pitch, &velocity) = match data {
            [s, p, v, ..] => (s, p, v),
            _ => return None,
        };
        let kind = status & 0xf0;
        if kind != 0x90 && kind != 0x80 {
            return None;
        }
        let key = usize::from(pitch & 0x7f);
        let pitch = i32::from(pitch & 0x7f);
        if kind == 0x90 && velocity > 0 {
            if velocity < self.min_velocity {
                self.dropped[key] = true;
                return None;
            }
            self.dropped[key] = false;
            Some(NoteEvent::On { pitch, velocity, at })
        } else if std::mem::take(&mut self.dropped[key]) {
            None
        } else {
            Some(NoteEvent::Off { pitch, at })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_note_on_and_both_kinds_of_note_off() {
        let mut input = NoteInput::new(0);
        let at = Timestamp(5);
        assert_eq!(input.message(&[0x91, 60, 70], at), Some(NoteEvent::On { pitch: 60, velocity: 70, at }));
        assert_eq!(input.message(&[0x91, 60, 0], at), Some(NoteEvent::Off { pitch: 60, at }));
        assert_eq!(input.message(&[0x80, 60, 40], at), Some(NoteEvent::Off { pitch: 60, at }));
        assert_eq!(input.message(&[0xb0, 64, 127], at), None);
        assert_eq!(input.message(&[0xf8], at), None);
    }

    #[test]
    fn drops_soft_keys_and_their_release() {
        let mut input = NoteInput::new(DEFAULT_MIN_VELOCITY);
        let at = Timestamp(0);
        assert_eq!(input.message(&[0x90, 62, 11], at), None);
        assert_eq!(input.message(&[0x80, 62, 0], at), None);
        assert_eq!(input.message(&[0x90, 62, 50], at), Some(NoteEvent::On { pitch: 62, velocity: 50, at }));
        assert_eq!(input.message(&[0x80, 62, 0], at), Some(NoteEvent::Off { pitch: 62, at }));
    }
}
