//! Port of `src/renderer.js` (VexFlow 1.2.93 + OSMD VexFlowPatch): only
//! `Renderer.drawDashedLine` and `Renderer.LineEndType`. The rest builds DOM backends, which `RenderContext` replaces.

use crate::boundingbox::{js_max, js_min};
use crate::render_context::RenderContext;

pub struct Renderer;

/// `Renderer.LineEndType`: the leg at the end of a line (StringNumber extensions).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum LineEndType {
    None = 1,
    Up = 2,
    Down = 3,
}

impl LineEndType {
    /// `setLineEndType` ignores values outside NONE..DOWN.
    pub fn from_value(v: f64) -> Option<LineEndType> {
        [LineEndType::None, LineEndType::Up, LineEndType::Down].into_iter().find(|&t| f64::from(t as i32) == v)
    }
}

impl Renderer {
    /// `dash_pattern` `[3, 3]` draws 3 px dashes with 3 px gaps; `[3, 0]` a solid line.
    pub fn draw_dashed_line(
        context: &mut dyn RenderContext,
        from_x: f64,
        from_y: f64,
        to_x: f64,
        to_y: f64,
        dash_pattern: &[f64],
    ) {
        context.begin_path();

        let dx = to_x - from_x;
        let dy = to_y - from_y;
        let angle = dy.atan2(dx);
        let mut x = from_x;
        let mut y = from_y;
        context.move_to(from_x, from_y);
        let mut idx = 0;
        let mut draw = true;
        while !((if dx < 0.0 { x <= to_x } else { x >= to_x }) && (if dy < 0.0 { y <= to_y } else { y >= to_y })) {
            let dash_length = dash_pattern[idx % dash_pattern.len()];
            idx += 1;
            let nx = x + (angle.cos() * dash_length);
            x = if dx < 0.0 { js_max(to_x, nx) } else { js_min(to_x, nx) };
            let ny = y + (angle.sin() * dash_length);
            y = if dy < 0.0 { js_max(to_y, ny) } else { js_min(to_y, ny) };
            if draw {
                context.line_to(x, y);
            } else {
                context.move_to(x, y);
            }
            draw = !draw;
        }

        context.close_path();
        context.stroke();
    }
}
