//! piano-practice, the Electron/TypeScript app in `~/repos/Typescript/Desktop/piano-practice`
//! on pauta (see `APP-PLAN.md` at the workspace root): the practice core (clock, score adapter,
//! practice session, note recognition, metronome) and the app shell (Slint window, MIDI through
//! midir, debug log).

pub mod app;
pub mod clock;
pub mod controller;
pub mod debug_log;
pub mod letter_practice;
pub mod library;
pub mod metronome;
pub mod midi;
pub mod midi_input;
pub mod mock_score_adapter;
pub mod pauta_score_adapter;
pub mod practice_engine;
pub mod practice_session;
pub mod progress;
pub mod rng;
pub mod run;
pub mod score_adapter;
