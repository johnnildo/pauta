//! pauta-engrave: port of the VexFlow 1.2.93 subset OSMD draws with (OSMD's VexFlowPatch applied).
//! Drawing goes through a backend-agnostic render context, not SVG.
//!
//! Every module of the scope (PORT-PLAN.md) is declared here; modules still marked
//! `TODO(port)` are stubs holding the placeholder types the arena (`vf`) needs.

pub mod fonts;
pub mod fraction;
pub mod render_context;
pub mod text_measurer;
pub mod vex;

pub mod boundingbox;
pub mod boundingboxcomputation;
pub mod element;
pub mod glyph;
pub mod music;
pub mod recording_context;
#[cfg(feature = "raster")]
pub mod raster_context;
pub mod renderer;
pub mod tables;
pub mod textnote;
pub mod vf;

pub mod clef;
pub mod keysignature;
pub mod stave;
pub mod stavebarline;
pub mod stavemodifier;
pub mod timesignature;

pub mod staveconnector;
pub mod staverepetition;
pub mod stavesection;
pub mod stavetempo;
pub mod stavetext;
pub mod stavevolta;
pub mod multimeasurerest;

pub mod clefnote;
pub mod formatter;
pub mod ghostnote;
pub mod gracenote;
pub mod modifiercontext;
pub mod note;
pub mod notehead;
pub mod stavenote;
pub mod stem;
pub mod stemmablenote;
pub mod tickable;
pub mod tickcontext;
pub mod voice;

pub mod accidental;
pub mod annotation;
pub mod articulation;
pub mod bend;
pub mod dot;
pub mod frethandfinger;
pub mod gracenotegroup;
pub mod modifier;
pub mod notesubgroup;
pub mod ornament;
pub mod stringnumber;
pub mod strokes;
pub mod tremolo;
pub mod vibrato;

pub mod beam;
pub mod curve;
pub mod pedalmarking;
pub mod stavetie;
pub mod textbracket;
pub mod tuplet;

pub mod tabnote;
pub mod tabslide;
pub mod tabstave;
pub mod tabtie;
