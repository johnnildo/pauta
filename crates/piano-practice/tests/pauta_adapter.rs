//! `PracticeSession` on `PautaScoreAdapter` over the four fixtures, mirroring what the TS
//! integration tests (`test/integration/{electron,ornaments,chords,ties}.test.ts`) check through
//! Electron: note sequences, ornaments, grace notes, chords, and ties against phrasing slurs.

use std::path::PathBuf;
use std::rc::Rc;

use piano_practice::clock::{Clock, MockClock, millis};
use piano_practice::pauta_score_adapter::PautaScoreAdapter;
use piano_practice::practice_session::{PracticeSession, SessionOptions};
use piano_practice::score_adapter::{OrnamentEnum, ScoreAdapter};

use pauta::score::{Score, ScoreOptions};

/// A pitched note under the cursor: pitch, ornament, grace.
type Pitched = (i32, Option<OrnamentEnum>, bool);

struct Harness {
    session: PracticeSession<PautaScoreAdapter>,
    clock: Rc<MockClock>,
}

fn load(name: &str) -> Harness {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("../../tests/fixtures/{name}.musicxml"));
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let score = Score::load(&bytes, &ScoreOptions::default()).unwrap_or_else(|e| panic!("{name}: {e}"));
    let clock = Rc::new(MockClock::new());
    let mut session = PracticeSession::new(PautaScoreAdapter::new(score), clock.clone(), SessionOptions::default());
    session.start();
    Harness { session, clock }
}

impl Harness {
    /// Plays the notes in one chord window and lets it close (the TS tests' `noteOn` + `wait`).
    fn play(&mut self, pitches: &[i32]) {
        for &p in pitches {
            let at = self.clock.now();
            self.session.note_on(p, at);
        }
        let session = &mut self.session;
        self.clock.advance(millis(150.0), |id| {
            session.on_timer(id);
        });
    }

    /// One note after another, each in its own window.
    fn play_each(&mut self, pitches: &[i32]) {
        for &p in pitches {
            self.play(&[p]);
        }
    }

    fn release(&mut self, pitch: i32) {
        let at = self.clock.now();
        self.session.note_off(pitch, at);
    }

    fn jump_to(&mut self, position: usize) {
        self.session.jump_to(position);
    }

    fn expected(&self) -> Vec<i32> {
        let mut e: Vec<i32> = self.session.expected_pitches.iter().copied().collect();
        e.sort();
        e
    }

    /// The pitched notes under the cursor, sorted by pitch.
    fn notes(&self) -> Vec<Pitched> {
        let mut notes: Vec<_> = self
            .session
            .score()
            .notes_at_cursor()
            .into_iter()
            .filter(|n| !n.is_rest)
            .map(|n| (n.midi_pitch, n.ornament, n.is_grace))
            .collect();
        notes.sort_by_key(|n| n.0);
        notes
    }

    fn counts(&self) -> (u32, u32) {
        (self.session.correct_count, self.session.incorrect_count)
    }

    fn overlays(&self) -> usize {
        self.session.score().score().wrong_note_overlays().count()
    }
}

// Pitches: Bb4=70, G5=79, Eb2=39, Eb5=75
mod test_score {
    use super::*;

    #[test]
    fn notes_advance_and_chord_needs_all_notes_in_one_window() {
        let mut h = load("test-score");
        assert_eq!(h.expected(), [70]);

        h.play(&[70]);
        assert_eq!((h.counts(), h.session.current_position), ((1, 0), 1));
        assert_eq!(h.expected(), [39, 79]);

        h.play(&[79]);
        assert_eq!(h.counts(), (1, 0));
        h.release(79);

        h.play(&[79, 39]);
        assert_eq!((h.counts(), h.session.current_position), ((2, 0), 2));
        // a note with an accidental
        assert_eq!(h.expected(), [75]);
    }

    #[test]
    fn wrong_note_shows_an_overlay_until_released() {
        let mut h = load("test-score");
        h.play(&[71]);
        assert_eq!((h.counts(), h.session.current_position), ((0, 1), 0));
        assert_eq!(h.overlays(), 1);
        h.release(71);
        assert_eq!(h.overlays(), 0);
    }
}

// Eb major: F5=77, G5=79, C5=72, D5=74, Bb4=70, Eb5=75, Eb2=39, Ab3=56, D4=62, Bb3=58, Eb4=63, G4=67
mod ornaments_score {
    use super::*;
    use OrnamentEnum::*;

    #[test]
    fn key_and_ornament_positions() {
        let mut h = load("ornaments-score");
        assert_eq!(h.session.score().key_signature_fifths(), -3);
        let cases: [(usize, Vec<Pitched>); 9] = [
            (0, vec![(77, Some(InvertedMordent), false)]),
            // chord notes with duration 0 in the fixture read as grace notes, in OSMD too
            (4, vec![(56, None, false), (62, None, true), (77, Some(InvertedMordent), false)]),
            (8, vec![(72, Some(Turn), false)]),
            (12, vec![(58, None, false), (63, None, true), (67, None, true), (72, Some(Turn), false)]),
            (16, vec![(75, Some(Trill), false)]),
            (20, vec![(39, None, false), (75, Some(Trill), false)]),
            (24, vec![(75, None, true), (79, None, false)]),
            (28, vec![(39, None, false), (67, None, true), (70, None, true), (75, None, false)]),
            (32, vec![(72, Some(Mordent), false)]),
        ];
        for (position, notes) in cases {
            h.jump_to(position);
            assert_eq!(h.session.current_position, position);
            assert_eq!(h.notes(), notes, "position {position}");
        }
    }

    #[test]
    fn inverted_mordent_solo_and_with_a_wrong_note() {
        let mut h = load("ornaments-score");
        h.play(&[77]);
        assert!(h.session.ornament_state.is_some());
        h.play_each(&[79, 77]);
        assert_eq!(h.counts(), (1, 0));
        assert_eq!(h.session.ornament_state, None);

        let mut h = load("ornaments-score");
        h.play_each(&[77, 60]);
        assert_eq!(h.counts(), (0, 1));
        assert!(h.session.ornament_state.is_some());
        h.release(60);
        h.play_each(&[79, 77]);
        assert_eq!(h.counts(), (1, 1));
    }

    #[test]
    fn inverted_mordent_with_chord() {
        let mut h = load("ornaments-score");
        h.jump_to(4);
        h.play(&[77, 56, 62]);
        assert!(h.session.ornament_state.is_some());
        h.play_each(&[79, 77]);
        assert_eq!(h.counts(), (1, 0));
    }

    #[test]
    fn turns_with_and_without_chord_and_neighbour_tolerance() {
        let mut h = load("ornaments-score");
        h.jump_to(8);
        h.play_each(&[72, 74, 72, 70]);
        assert_eq!(h.counts(), (1, 0));

        h.jump_to(8);
        h.play_each(&[72, 73, 72, 71]);
        assert_eq!(h.counts(), (2, 0));

        h.jump_to(12);
        h.play(&[72, 58, 63, 67]);
        h.play_each(&[74, 72, 70]);
        assert_eq!(h.counts(), (3, 0));
    }

    #[test]
    fn trills_tolerate_extra_alternation() {
        let mut h = load("ornaments-score");
        h.jump_to(16);
        h.play_each(&[75, 77, 75]);
        assert_eq!(h.counts(), (1, 0));
        h.play_each(&[77, 75, 77]);
        assert_eq!(h.counts(), (1, 0));

        h.jump_to(20);
        h.play(&[75, 39]);
        h.play_each(&[77, 75]);
        assert_eq!(h.counts(), (2, 0));
    }

    #[test]
    fn grace_notes_sequential_exact_and_in_one_window() {
        let mut h = load("ornaments-score");
        h.jump_to(24);
        h.play(&[75]);
        assert_eq!(h.counts(), (0, 0));
        h.play(&[79]);
        assert_eq!(h.counts(), (1, 0));

        h.jump_to(24);
        h.play(&[74]);
        assert_eq!(h.counts(), (1, 1));

        h.jump_to(28);
        h.play_each(&[67, 70]);
        assert_eq!(h.counts(), (1, 1));
        h.play(&[75, 39]);
        assert_eq!(h.counts(), (2, 1));

        h.jump_to(28);
        h.play(&[67, 70, 75, 39]);
        assert_eq!(h.counts(), (3, 1));
    }

    #[test]
    fn mordent_does_not_tolerate_extra_notes() {
        let mut h = load("ornaments-score");
        h.jump_to(32);
        h.play_each(&[72, 70, 72]);
        assert_eq!(h.counts(), (1, 0));
        h.play(&[70]);
        assert!(h.session.incorrect_count > 0);
    }
}

// C3=48, E3=52, G3=55, B3=59, D4=62, C4=60, C5=72, E5=76, G5=79
mod chords_score {
    use super::*;

    #[test]
    fn chord_positions_and_their_pitches() {
        let mut h = load("chords-score");
        assert_eq!(h.expected(), [48, 72, 76, 79]);
        h.jump_to(4);
        assert_eq!(h.expected(), [55, 59, 62, 79]);
        h.jump_to(8);
        assert_eq!(h.expected(), [48, 52, 55, 76, 79]);
    }

    #[test]
    fn treble_chord_with_bass_needs_every_note() {
        let mut h = load("chords-score");
        h.play(&[72, 76, 79]);
        assert_eq!((h.counts(), h.session.current_position), ((0, 0), 0));
        h.play(&[72, 76, 79, 48]);
        assert_eq!((h.counts(), h.session.current_position), ((1, 0), 1));
    }

    #[test]
    fn bass_chord_with_one_wrong_note() {
        let mut h = load("chords-score");
        h.jump_to(4);
        h.play(&[55, 59, 62]);
        assert_eq!((h.counts(), h.session.current_position), ((0, 0), 4));
        h.play(&[55, 60, 79]);
        assert_eq!(h.counts(), (0, 1));
        assert_eq!(h.overlays(), 1);
        h.play(&[79, 55, 59, 62]);
        assert_eq!(h.counts(), (1, 1));
    }

    #[test]
    fn both_hands_chords() {
        let mut h = load("chords-score");
        h.jump_to(8);
        h.play(&[76, 79]);
        h.play(&[48, 52, 55]);
        assert_eq!(h.counts(), (0, 0));
        h.play(&[76, 79, 48, 52, 54]);
        assert_eq!(h.counts(), (0, 1));
        h.play(&[76, 79, 48, 52, 55]);
        assert_eq!(h.counts(), (1, 1));
    }
}

// Eb5=75, F5=77
mod ties_score {
    use super::*;

    #[test]
    fn tie_written_as_adjacent_slur_is_skipped() {
        let mut h = load("ties-score");
        assert!(h.expected().contains(&75));
        h.play(&[75]);
        assert_eq!((h.counts(), h.session.current_position), ((1, 0), 1));
        // position 1 holds the tied Eb5 and a new D3: only D3 is to be played
        assert_eq!(h.expected(), [50]);
    }

    #[test]
    fn phrasing_slur_between_same_pitches_is_not_a_tie() {
        let mut h = load("ties-score");
        h.jump_to(4);
        assert!(h.expected().contains(&75));
        h.play(&[75]);
        assert!(h.expected().contains(&77));
        h.play(&[77]);
        assert!(h.expected().contains(&75), "slur end must be played");
        h.play(&[75]);
        assert_eq!(h.counts(), (3, 0));
    }
}

/// João's nocturne, repaired on 22-Nov-2026 with trill marks on the F5s of MusicXML measures 7, 15
/// and 23. A MuseScore user's score, so not in the repo: `$PIANO_PRACTICE_NOCTURNE` or
/// `~/Documents/piano-scores/library/chopin-nocturne-op9-no2.musicxml`; skipped when missing.
mod nocturne {
    use super::*;
    use piano_practice::pauta_score_adapter::measure_numbers;

    fn load_nocturne() -> Option<(Harness, Vec<usize>, Vec<i64>)> {
        let path = std::env::var_os("PIANO_PRACTICE_NOCTURNE").map(PathBuf::from).or_else(|| {
            std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Documents/piano-scores/library/chopin-nocturne-op9-no2.musicxml"))
        })?;
        let Ok(bytes) = std::fs::read(&path) else {
            eprintln!("skipped: no nocturne at {}", path.display());
            return None;
        };
        let mut score = Score::load(&bytes, &ScoreOptions::default()).expect("the nocturne loads");
        let starts = score.measure_starts().to_vec();
        let numbers = measure_numbers(&mut score);
        let clock = Rc::new(MockClock::new());
        let mut session = PracticeSession::new(PautaScoreAdapter::new(score), clock.clone(), SessionOptions::default());
        session.set_measures(starts.clone(), numbers.clone());
        session.start();
        Some((Harness { session, clock }, starts, numbers))
    }

    fn measure_start(starts: &[usize], numbers: &[i64], n: i64) -> usize {
        starts[numbers.iter().position(|&m| m == n).expect("measure number")]
    }

    #[test]
    fn the_repaired_f5s_read_as_trills() {
        let Some((mut h, starts, numbers)) = load_nocturne() else { return };
        for m in [7, 15, 23] {
            h.jump_to(measure_start(&starts, &numbers, m));
            let notes = h.notes();
            assert!(notes.contains(&(77, Some(OrnamentEnum::Trill), false)), "measure {m}: {notes:?}");
        }
    }

    // Measure 7: RH F5 (77) dotted quarter, trilled, over LH Bb2 (46), F3 + D4 (53, 62),
    // Bb3 + D4 + Ab4 (58, 62, 68); then grace notes E5 F5 (76, 77) into G5 (79).
    #[test]
    fn trilling_through_measure_7_under_the_left_hand_chords() {
        let Some((mut h, starts, numbers)) = load_nocturne() else { return };
        let start = measure_start(&starts, &numbers, 7);
        h.jump_to(start);
        assert_eq!(h.expected(), [77], "the trill's first note");

        h.play(&[46, 77]);
        h.play_each(&[79, 77]);
        assert_eq!(h.session.current_position, start + 1, "the trill is complete");
        assert_eq!(h.expected(), [53, 62]);
        assert_eq!(h.counts(), (1, 0));

        h.play_each(&[79, 77, 79]);
        h.play(&[77, 53, 62]);
        assert_eq!(h.expected(), [58, 62, 68]);
        h.play_each(&[79, 77, 79, 77]);
        h.play(&[58, 79, 62, 68]);
        h.play_each(&[77, 79]);
        assert_eq!(h.counts(), (3, 0), "no wrong notes while trilling");

        // the trilled note is over: the grace notes
        let notes = h.notes();
        assert!(notes.contains(&(76, None, true)) && notes.contains(&(77, None, true)), "{notes:?}");
        assert_eq!(h.expected(), [76]);
        assert!(!h.session.tolerated_pitches.contains(&80), "the trill's tolerance ended");
        h.play_each(&[76, 77]);
        let main = h.expected();
        assert!(main.contains(&79), "{main:?}");
        h.play(&main);
        assert_eq!(h.counts(), (4, 0));
    }
}
