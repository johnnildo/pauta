//! The practice core of piano-practice (the Electron/TypeScript app in
//! `~/repos/Typescript/Desktop/piano-practice`), on pauta. No UI, MIDI or audio: those come with
//! the app shell. See `APP-PLAN.md` at the workspace root.

pub mod clock;
pub mod letter_practice;
pub mod metronome;
pub mod midi_input;
pub mod mock_score_adapter;
pub mod pauta_score_adapter;
pub mod practice_engine;
pub mod practice_session;
pub mod rng;
pub mod score_adapter;
