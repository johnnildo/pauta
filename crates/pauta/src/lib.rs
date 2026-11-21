//! pauta: port of OpenSheetMusicDisplay 1.9.7. Module paths mirror OSMD's `src/` folders.
//! `skia` is the part of Skia (Chrome 158) the headless canvas rasterises with. `score` is not a
//! port: it is pauta's interaction API (cursor, notes, colours, overlays) on top of the port.
//! See PORT-PLAN.md at the workspace root.

pub mod common;
pub mod musical_score;
pub mod open_sheet_music_display;
pub mod score;
pub mod skia;
