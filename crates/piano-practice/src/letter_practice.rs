//! Port of `src/renderer/letter-practice.ts`: note recognition, play the key of the letter shown
//! (any octave; a black key counts as the white key below it). The TS class takes a clock it never
//! uses, so this has none. Callbacks become [`LetterEvent`]s.

use crate::rng::SeededRng;

const NOTE_LETTERS: [char; 7] = ['C', 'D', 'E', 'F', 'G', 'A', 'B'];
const MIDI_TO_LETTER: [char; 12] = ['C', 'C', 'D', 'D', 'E', 'F', 'F', 'G', 'G', 'A', 'A', 'B'];

pub fn midi_to_letter(pitch: i32) -> char {
    MIDI_TO_LETTER[pitch.rem_euclid(12) as usize]
}

#[derive(Clone, Debug, PartialEq)]
pub enum LetterEvent {
    LetterChange { letter: char, index: usize, total: usize },
    Correct { letter: char },
    Wrong { played: char, expected: char },
    Complete { correct: u32, incorrect: u32, total: usize },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Progress {
    pub index: usize,
    pub total: usize,
    pub correct: u32,
    pub incorrect: u32,
}

#[derive(Clone, Debug, Default)]
pub struct LetterPractice {
    letters: Vec<char>,
    index: usize,
    correct_count: u32,
    incorrect_count: u32,
    active: bool,
    events: Vec<LetterEvent>,
}

impl LetterPractice {
    pub fn new() -> LetterPractice {
        LetterPractice::default()
    }

    /// `count` random letters, never the same twice in a row; the same seed gives the TS app's
    /// sequence.
    pub fn start(&mut self, count: usize, seed: Option<u32>) {
        let mut rng = SeededRng::new(seed.unwrap_or_else(SeededRng::random_seed));
        self.letters.clear();
        let mut prev = None;
        for _ in 0..count {
            let letter = loop {
                let l = *rng.pick(&NOTE_LETTERS);
                if Some(l) != prev {
                    break l;
                }
            };
            self.letters.push(letter);
            prev = Some(letter);
        }
        self.index = 0;
        self.correct_count = 0;
        self.incorrect_count = 0;
        self.active = true;
        if let Some(&letter) = self.letters.first() {
            self.events.push(LetterEvent::LetterChange { letter, index: 0, total: count });
        }
    }

    pub fn stop(&mut self) {
        self.active = false;
    }

    pub fn note_on(&mut self, pitch: i32) {
        if !self.active || self.index >= self.letters.len() {
            return;
        }
        let played = midi_to_letter(pitch);
        let expected = self.letters[self.index];
        let total = self.letters.len();

        if played == expected {
            self.correct_count += 1;
            self.events.push(LetterEvent::Correct { letter: played });
            self.index += 1;
            if self.index >= total {
                self.active = false;
                self.events.push(LetterEvent::Complete {
                    correct: self.correct_count,
                    incorrect: self.incorrect_count,
                    total,
                });
            } else {
                self.events.push(LetterEvent::LetterChange {
                    letter: self.letters[self.index],
                    index: self.index,
                    total,
                });
            }
        } else {
            self.incorrect_count += 1;
            self.events.push(LetterEvent::Wrong { played, expected });
        }
    }

    pub fn current_letter(&self) -> Option<char> {
        self.letters.get(self.index).copied()
    }

    pub fn progress(&self) -> Progress {
        Progress {
            index: self.index,
            total: self.letters.len(),
            correct: self.correct_count,
            incorrect: self.incorrect_count,
        }
    }

    pub fn events(&self) -> &[LetterEvent] {
        &self.events
    }

    pub fn take_events(&mut self) -> Vec<LetterEvent> {
        std::mem::take(&mut self.events)
    }
}
