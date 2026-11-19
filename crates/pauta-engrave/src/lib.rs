//! pauta-engrave: port of the VexFlow 1.2.93 subset OSMD draws with (OSMD's VexFlowPatch applied).
//! Drawing goes through a backend-agnostic render context, not SVG.

pub mod fonts;
pub mod fraction;
pub mod render_context;
pub mod text_measurer;
pub mod vex;
