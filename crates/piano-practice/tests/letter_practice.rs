//! Port of `test/letter-practice.test.ts`, plus the TS app's sequence for one seed.

use piano_practice::letter_practice::{LetterEvent, LetterPractice};

// C4=60, D4=62, E4=64, F4=65, G4=67, A4=69, B4=71
fn pitch_of(letter: char) -> i32 {
    match letter {
        'C' => 60,
        'D' => 62,
        'E' => 64,
        'F' => 65,
        'G' => 67,
        'A' => 69,
        'B' => 71,
        _ => panic!("not a letter: {letter}"),
    }
}

fn setup(count: usize, seed: u32) -> LetterPractice {
    let mut practice = LetterPractice::new();
    practice.start(count, Some(seed));
    practice
}

/// The letter of the last `LetterChange` (TS `getLetter()`).
fn letter(p: &LetterPractice) -> char {
    p.events()
        .iter()
        .rev()
        .find_map(|e| match e {
            LetterEvent::LetterChange { letter, .. } => Some(*letter),
            _ => None,
        })
        .expect("a letter was shown")
}

fn is_complete(p: &LetterPractice) -> bool {
    p.events().iter().any(|e| matches!(e, LetterEvent::Complete { .. }))
}

mod letter_practice {
    use super::*;

    #[test]
    fn starts_with_a_letter_displayed() {
        let p = setup(5, 42);
        assert!("CDEFGAB".contains(letter(&p)));
        assert!(matches!(p.events()[0], LetterEvent::LetterChange { .. }));
    }

    #[test]
    fn correct_note_advances_to_next_letter() {
        let mut p = setup(3, 42);
        let first = letter(&p);
        p.note_on(pitch_of(first));
        assert_ne!(letter(&p), first);
    }

    #[test]
    fn wrong_note_does_not_advance() {
        let mut p = setup(3, 42);
        let first = letter(&p);
        let wrong = if first == 'C' { 'D' } else { 'C' };
        p.note_on(pitch_of(wrong));
        assert_eq!(letter(&p), first);
        assert!(p.events().iter().any(|e| matches!(e, LetterEvent::Wrong { .. })));
    }

    #[test]
    fn accepts_any_octave_of_the_correct_note() {
        let mut p = setup(3, 42);
        let first = letter(&p);
        p.note_on(pitch_of(first) - 24); // octave 2
        assert_ne!(letter(&p), first);
    }

    #[test]
    fn accepts_sharps_flats_as_the_base_note() {
        let mut p = setup(3, 42);
        let first = letter(&p);
        // C# as C, D# as D, ... (E and B have no sharp above them)
        let sharp = match first {
            'C' => 61,
            'D' => 63,
            'E' => 64,
            'F' => 66,
            'G' => 68,
            'A' => 70,
            _ => 71,
        };
        p.note_on(sharp);
        assert_ne!(letter(&p), first);
    }

    #[test]
    fn completes_after_all_letters_played() {
        let mut p = setup(3, 42);
        for _ in 0..3 {
            p.note_on(pitch_of(letter(&p)));
        }
        assert!(is_complete(&p));
    }

    #[test]
    fn same_seed_produces_same_sequence() {
        let (mut s1, mut s2) = (setup(5, 123), setup(5, 123));
        let (mut letters1, mut letters2) = (Vec::new(), Vec::new());
        for _ in 0..5 {
            letters1.push(letter(&s1));
            s1.note_on(pitch_of(letter(&s1)));
            letters2.push(letter(&s2));
            s2.note_on(pitch_of(letter(&s2)));
        }
        assert_eq!(letters1, letters2);
    }

    #[test]
    fn no_consecutive_duplicate_letters() {
        let mut p = setup(20, 42);
        let mut prev = None;
        for i in 0..20 {
            let l = letter(&p);
            assert_ne!(Some(l), prev, "duplicate at position {i}");
            prev = Some(l);
            p.note_on(pitch_of(l));
        }
    }
}

#[test]
fn seed_gives_the_ts_apps_sequence() {
    // node, TS LetterPractice.start(8, 123)
    let mut p = setup(8, 123);
    let mut letters = String::new();
    while let Some(l) = p.current_letter() {
        letters.push(l);
        p.note_on(pitch_of(l));
    }
    assert_eq!(letters, "ADFDEABA");
}
