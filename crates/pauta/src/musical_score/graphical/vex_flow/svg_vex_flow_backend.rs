//! Port of `src/MusicalScore/Graphical/VexFlow/SvgVexFlowBackend.ts` (OSMD 1.9.7): the SVG
//! kind of [`VexFlowBackend`].
//!
//! The direct writes to `SVGContext.attributes`/`state` (text colour and font, `fill-opacity`,
//! line stroke colour) go through `RenderContext::set_attribute`. Left out: the DOM side
//! (`initialize`'s elements, `getSvgElement`, `removeNode`, `free`, `export`), and `clear`'s
//! background colour, which is a style on the SVG element.

use crate::common::data_objects::{PointF2D, RectangleF2D};
use crate::common::enums::FontStyles;
use crate::common::js::js_number_to_string;
use crate::musical_score::graphical::engraving_rules::EngravingRules;
use crate::musical_score::graphical::vex_flow::vex_flow_backend::VexFlowBackend;
use crate::musical_score::graphical::vex_flow::vex_flow_backend::style_for_id;
use crate::musical_score::graphical::vex_flow::vex_flow_converter;

#[allow(clippy::too_many_arguments)]
pub fn render_text(
    backend: &mut VexFlowBackend,
    rules: &EngravingRules,
    font_height: f64,
    font_style: FontStyles,
    text: &str,
    height_in_pixel: f64,
    screen_position: PointF2D,
    color: Option<&str>,
    font_family: Option<&str>,
) {
    let ctx = backend.get_context();
    ctx.save();
    ctx.open_group(Some("text"), None, None);
    if let Some(color) = color.filter(|c| !c.is_empty()) {
        ctx.set_attribute("fill", color);
        ctx.set_attribute("stroke", color);
    }
    let font_family_vex_flow = match font_family {
        Some(f) if !f.is_empty() && f != "default" => f.to_string(),
        _ => rules.default_font_family.clone(),
    };
    ctx.set_font(&font_family_vex_flow, font_height, Some(vex_flow_converter::font_style(font_style)));
    // VexFlow sets the size in pt; OSMD overwrites it with px
    ctx.set_attribute("font-size", &format!("{}px", js_number_to_string(font_height)));
    let (font_weight_vexflow, font_style_vexflow) = match font_style {
        FontStyles::Bold => ("bold", "normal"),
        FontStyles::Italic => ("normal", "italic"),
        FontStyles::BoldItalic => ("bold", "italic"),
        _ => ("normal", "normal"),
    };
    ctx.set_attribute("font-weight", font_weight_vexflow);
    ctx.set_attribute("font-style", font_style_vexflow);
    ctx.fill_text(text, screen_position.x, screen_position.y + height_in_pixel);
    ctx.close_group();
    ctx.restore();
}

pub fn render_rectangle(
    backend: &mut VexFlowBackend,
    rectangle: RectangleF2D,
    style_id: i32,
    color_hex: Option<&str>,
    alpha: f64,
) {
    let ctx = backend.get_context();
    ctx.save();
    ctx.open_group(Some("rect"), None, None);
    match color_hex.filter(|c| !c.is_empty()) {
        Some(c) => ctx.set_attribute("fill", c),
        // an id outside the dictionary (the debug boxes pass their layer) gives `undefined`
        None => {
            if let Some(style) = style_for_id(style_id) {
                ctx.set_attribute("fill", style);
            }
        }
    }
    ctx.set_attribute("fill-opacity", &js_number_to_string(alpha));
    ctx.fill_rect(rectangle.x, rectangle.y, rectangle.width, rectangle.height);
    ctx.restore();
    ctx.set_attribute("fill-opacity", "1");
    ctx.close_group();
}

pub fn render_line(
    backend: &mut VexFlowBackend,
    start: PointF2D,
    stop: PointF2D,
    color: &str,
    line_width: f64,
    id: Option<&str>,
) {
    let ctx = backend.get_context();
    ctx.save();
    ctx.open_group(Some("line"), id, None);
    ctx.begin_path();
    ctx.move_to(start.x, start.y);
    ctx.line_to(stop.x, stop.y);
    ctx.set_attribute("stroke", color);
    ctx.assign_line_width(line_width);
    ctx.stroke();
    ctx.close_group();
    ctx.restore();
}

pub fn render_curve(backend: &mut VexFlowBackend, points: &[PointF2D], start_note_svg_id: Option<&str>) {
    let slur_id = start_note_svg_id.map(|id| format!("{id}-slur"));
    let ctx = backend.get_context();
    ctx.open_group(Some("curve"), slur_id.as_deref(), None);
    ctx.begin_path();
    ctx.move_to(points[0].x, points[0].y);
    ctx.bezier_curve_to(points[1].x, points[1].y, points[2].x, points[2].y, points[3].x, points[3].y);
    ctx.line_to(points[7].x, points[7].y);
    ctx.bezier_curve_to(points[6].x, points[6].y, points[5].x, points[5].y, points[4].x, points[4].y);
    ctx.line_to(points[0].x, points[0].y);
    ctx.close_path();
    ctx.fill();
    ctx.close_group();
}

pub fn render_path(backend: &mut VexFlowBackend, points: &[PointF2D], fill: bool, id: Option<&str>) {
    let ctx = backend.get_context();
    ctx.open_group(Some("path"), id, None);
    ctx.begin_path();
    for (i, point) in points.iter().enumerate() {
        if i == 0 {
            ctx.move_to(point.x, point.y);
        } else {
            ctx.line_to(point.x, point.y);
        }
    }
    ctx.close_path();
    if fill {
        ctx.fill();
    } else {
        ctx.stroke();
    }
    ctx.stroke();
    ctx.close_group();
}
