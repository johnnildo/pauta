//! Port of `src/renderer/practice-engine.ts`: chord evaluation and ornament sequences.

use indexmap::{IndexMap, IndexSet};

use crate::score_adapter::OrnamentEnum;

#[derive(Clone, Debug, PartialEq)]
pub enum EvalResult {
    /// Only tolerated pitches: nothing to do.
    Ignored,
    Incorrect {
        wrong_pitches: Vec<i32>,
    },
    Partial {
        matched: usize,
        total: usize,
    },
    Matched,
}

#[derive(Clone, Copy, Debug)]
pub struct PracticeState<'a> {
    pub expected_pitches: &'a IndexSet<i32>,
    pub matched_notes: &'a IndexSet<i32>,
    /// Ornament alternative pitch → the pitch it stands for.
    pub trill_upper_to_base: &'a IndexMap<i32, i32>,
    pub tolerated_pitches: &'a IndexSet<i32>,
}

/// The ornaments played as a note sequence: trill, turn, inverted turn, mordent, inverted mordent
/// (TS `ORNAMENT_TYPES_WITH_SEQUENCE`; the delayed turns are not).
pub fn has_sequence(ornament: OrnamentEnum) -> bool {
    matches!(
        ornament,
        OrnamentEnum::Trill
            | OrnamentEnum::Turn
            | OrnamentEnum::InvertedTurn
            | OrnamentEnum::Mordent
            | OrnamentEnum::InvertedMordent
    )
}

// --- Scale / pitch helpers ---

/// The pitch classes of the major scale with this many sharps (> 0) or flats (< 0).
pub fn build_scale(key_sig_fifths: i32) -> [bool; 12] {
    let mut scale = [false; 12];
    for pc in [0, 2, 4, 5, 7, 9, 11] {
        scale[pc] = true;
    }
    const SHARP_ORDER: [usize; 7] = [5, 0, 7, 2, 9, 4, 11]; // F C G D A E B
    const FLAT_ORDER: [usize; 7] = [11, 4, 9, 2, 7, 0, 5]; // B E A D G C F
    if key_sig_fifths > 0 {
        for &pc in SHARP_ORDER.iter().take(key_sig_fifths as usize) {
            scale[pc] = false;
            scale[(pc + 1) % 12] = true;
        }
    } else if key_sig_fifths < 0 {
        for &pc in FLAT_ORDER.iter().take(key_sig_fifths.unsigned_abs() as usize) {
            scale[pc] = false;
            scale[(pc + 11) % 12] = true;
        }
    }
    scale
}

pub fn get_upper_diatonic_pitch(midi_pitch: i32, key_sig_fifths: i32) -> i32 {
    let scale = build_scale(key_sig_fifths);
    let pc = midi_pitch.rem_euclid(12);
    (1..=12).find(|i| scale[((pc + i) % 12) as usize]).map_or(midi_pitch + 2, |i| midi_pitch + i)
}

pub fn get_lower_diatonic_pitch(midi_pitch: i32, key_sig_fifths: i32) -> i32 {
    let scale = build_scale(key_sig_fifths);
    let pc = midi_pitch.rem_euclid(12);
    (1..=12).find(|i| scale[((pc - i + 12) % 12) as usize]).map_or(midi_pitch - 2, |i| midi_pitch - i)
}

/// The TS tests' old name for [`get_upper_diatonic_pitch`].
pub fn get_upper_trill_pitch(midi_pitch: i32, key_sig_fifths: i32) -> i32 {
    get_upper_diatonic_pitch(midi_pitch, key_sig_fifths)
}

// --- Ornament sequences ---

#[derive(Clone, Debug, PartialEq)]
pub struct OrnamentSequence {
    /// MIDI pitches in order; step 0 is the written note, played with the chord.
    pub sequence: Vec<i32>,
    pub base_pitch: i32,
    /// Trills tolerate extra alternation after completion.
    pub is_trill: bool,
}

pub fn get_ornament_sequence(ornament: OrnamentEnum, base_pitch: i32, key_sig_fifths: i32) -> Option<OrnamentSequence> {
    let upper = get_upper_diatonic_pitch(base_pitch, key_sig_fifths);
    let lower = get_lower_diatonic_pitch(base_pitch, key_sig_fifths);
    let (sequence, is_trill) = match ornament {
        OrnamentEnum::Trill => (vec![base_pitch, upper, base_pitch], true),
        OrnamentEnum::Turn => (vec![base_pitch, upper, base_pitch, lower], false),
        OrnamentEnum::InvertedTurn => (vec![base_pitch, lower, base_pitch, upper], false),
        OrnamentEnum::Mordent => (vec![base_pitch, lower, base_pitch], false),
        OrnamentEnum::InvertedMordent => (vec![base_pitch, upper, base_pitch], false),
        OrnamentEnum::DelayedTurn | OrnamentEnum::DelayedInvertedTurn => return None,
    };
    Some(OrnamentSequence { sequence, base_pitch, is_trill })
}

// --- Legacy helpers (tolerance) ---

pub fn add_ornament_alternatives(trill_upper_to_base: &mut IndexMap<i32, i32>, base_pitch: i32) {
    for offset in [-2, -1, 1, 2] {
        trill_upper_to_base.insert(base_pitch + offset, base_pitch);
    }
}

pub fn set_tolerated_from_ornament(tolerated_pitches: &mut IndexSet<i32>, trill_upper_to_base: &IndexMap<i32, i32>) {
    for (&upper, &base) in trill_upper_to_base {
        tolerated_pitches.insert(upper);
        tolerated_pitches.insert(base);
    }
}

// --- Chord evaluation ---

pub fn evaluate_chord_window(played_pitches: &IndexSet<i32>, state: PracticeState) -> EvalResult {
    if state.expected_pitches.is_empty() {
        return EvalResult::Ignored;
    }

    // tolerated pitches don't count unless also expected here
    let relevant: Vec<i32> = played_pitches
        .iter()
        .copied()
        .filter(|p| !state.tolerated_pitches.contains(p) || state.expected_pitches.contains(p))
        .collect();
    if relevant.is_empty() {
        return EvalResult::Ignored;
    }

    let mut wrong_pitches = Vec::new();
    let mut new_matched = state.matched_notes.clone();
    for pitch in relevant {
        if state.expected_pitches.contains(&pitch) {
            new_matched.insert(pitch);
        } else if let Some(&base) = state.trill_upper_to_base.get(&pitch) {
            new_matched.insert(base);
        } else {
            wrong_pitches.push(pitch);
        }
    }

    if !wrong_pitches.is_empty() {
        return EvalResult::Incorrect { wrong_pitches };
    }
    if state.expected_pitches.iter().all(|p| new_matched.contains(p)) {
        return EvalResult::Matched;
    }
    EvalResult::Partial { matched: new_matched.len(), total: state.expected_pitches.len() }
}
