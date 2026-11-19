//! Port of `src/stem.js` (VexFlow 1.2.93 + OSMD VexFlowPatch). Owned by its note
//! (`Note::stem`).
//!
//! `draw` takes the SVG branch (`ctx.stroke({ class, id })`). `id` is the JS property `stem.id`
//! (not the Element id) that `StaveNote` sets.

use crate::element::Element;
use crate::render_context::RenderContext;
use crate::tables;
use crate::vex;

/// The `options` object of `new Stem(options)` / `setOptions`. `None` is an absent key; JS
/// reads every key with `|| default`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StemOptions {
    pub x_begin: Option<f64>,
    pub x_end: Option<f64>,
    pub y_top: Option<f64>,
    pub y_bottom: Option<f64>,
    pub stem_extension: Option<f64>,
    pub stem_direction: Option<f64>,
    pub hide: bool,
    pub is_stemlet: bool,
    pub stemlet_height: Option<f64>,
    pub stem_up_y_offset: Option<f64>,
    pub stem_down_y_offset: Option<f64>,
}

/// `{ topY, baseY }` of `getExtents`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StemExtents {
    pub top_y: f64,
    pub base_y: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Stem {
    pub element: Element,
    /// The JS property `stem.id`, used as the SVG id of the stroke.
    pub id: Option<String>,
    pub x_begin: f64,
    pub x_end: f64,
    pub y_top: f64,
    pub y_bottom: f64,
    pub stem_extension: f64,
    pub stem_direction: f64,
    pub hide: bool,
    pub is_stemlet: bool,
    pub stemlet_height: f64,
    pub render_height_adjustment: f64,
    pub stem_up_y_offset: f64,
    pub stem_down_y_offset: f64,
}

fn or0(v: Option<f64>) -> f64 {
    v.filter(|&v| vex::truthy(v)).unwrap_or(0.0)
}

impl Stem {
    pub const CATEGORY: &'static str = "stem";
    pub const UP: f64 = 1.0;
    pub const DOWN: f64 = -1.0;
    pub const WIDTH: f64 = tables::STEM_WIDTH;
    pub const HEIGHT: f64 = tables::STEM_HEIGHT;

    pub fn new(options: StemOptions) -> Stem {
        let element = Element::with_type("Stem");
        let mut stem = Stem {
            element,
            id: None,
            x_begin: or0(options.x_begin),
            x_end: or0(options.x_end),
            y_top: or0(options.y_top),
            y_bottom: or0(options.y_bottom),
            stem_extension: or0(options.stem_extension),
            stem_direction: or0(options.stem_direction),
            hide: options.hide,
            is_stemlet: options.is_stemlet,
            stemlet_height: or0(options.stemlet_height),
            render_height_adjustment: 0.0,
            stem_up_y_offset: 0.0,
            stem_down_y_offset: 0.0,
        };
        stem.set_options(options.stem_up_y_offset, options.stem_down_y_offset);
        stem
    }

    /// `setOptions({ stem_up_y_offset, stem_down_y_offset })`.
    pub fn set_options(&mut self, stem_up_y_offset: Option<f64>, stem_down_y_offset: Option<f64>) {
        self.stem_up_y_offset = or0(stem_up_y_offset);
        self.stem_down_y_offset = or0(stem_down_y_offset);
    }

    pub fn set_note_head_x_bounds(&mut self, x_begin: f64, x_end: f64) -> &mut Self {
        self.x_begin = x_begin;
        self.x_end = x_end;
        self
    }

    pub fn set_direction(&mut self, direction: f64) {
        self.stem_direction = direction;
    }

    pub fn set_extension(&mut self, ext: f64) {
        self.stem_extension = ext;
    }

    pub fn get_extension(&self) -> f64 {
        self.stem_extension
    }

    pub fn set_y_bounds(&mut self, y_top: f64, y_bottom: f64) {
        self.y_top = y_top;
        self.y_bottom = y_bottom;
    }

    pub fn get_category(&self) -> &'static str {
        Stem::CATEGORY
    }

    pub fn get_height(&self) -> f64 {
        let y_offset = if self.stem_direction == Stem::UP { self.stem_up_y_offset } else { self.stem_down_y_offset };
        ((self.y_bottom - self.y_top) * self.stem_direction) + ((Stem::HEIGHT - y_offset + self.stem_extension) * self.stem_direction)
    }

    pub fn get_extents(&self) -> StemExtents {
        let is_stem_up = self.stem_direction == Stem::UP;
        let stem_height = Stem::HEIGHT + self.stem_extension;
        let (inner, outer) = if is_stem_up {
            (js_min(self.y_top, self.y_bottom), js_max(self.y_top, self.y_bottom))
        } else {
            (js_max(self.y_top, self.y_bottom), js_min(self.y_top, self.y_bottom))
        };
        let stem_tip_y = inner + (stem_height * -self.stem_direction);
        StemExtents { top_y: stem_tip_y, base_y: outer }
    }

    pub fn set_visibility(&mut self, is_visible: bool) -> &mut Self {
        self.hide = !is_visible;
        self
    }

    pub fn set_stemlet(&mut self, is_stemlet: bool, stemlet_height: f64) -> &mut Self {
        self.is_stemlet = is_stemlet;
        self.stemlet_height = stemlet_height;
        self
    }

    pub fn set_style(&mut self, style: Option<crate::element::ElementStyle>) {
        self.element.style = style;
    }

    pub fn get_style(&self) -> Option<&crate::element::ElementStyle> {
        self.element.get_style()
    }

    pub fn draw(&mut self, ctx: &mut dyn RenderContext) {
        self.element.set_rendered(true);
        if self.hide {
            return;
        }

        let stem_direction = self.stem_direction;
        let (stem_x, stem_y) = if stem_direction == Stem::DOWN {
            (self.x_begin, self.y_top + self.stem_down_y_offset)
        } else {
            (self.x_end, self.y_bottom - self.stem_up_y_offset)
        };

        let stem_height = self.get_height();
        let stemlet_y_offset = if self.is_stemlet { stem_height - self.stemlet_height * self.stem_direction } else { 0.0 };

        ctx.save();
        Element::apply_style(ctx, self.element.get_style());
        ctx.begin_path();
        ctx.set_line_width(Stem::WIDTH);
        ctx.move_to(stem_x, stem_y - stemlet_y_offset);
        ctx.line_to(stem_x, stem_y - stem_height - (self.render_height_adjustment * stem_direction));
        ctx.stroke_with_attributes(&vex::prefix("stem"), self.id.as_deref().filter(|s| !s.is_empty()));
        Element::restore_style(ctx, self.element.get_style());
        ctx.restore();
    }
}

/// `Math.min(a, b)` / `Math.max(a, b)` (NaN-propagating).
fn js_min(a: f64, b: f64) -> f64 {
    crate::boundingbox::js_min(a, b)
}

fn js_max(a: f64, b: f64) -> f64 {
    crate::boundingbox::js_max(a, b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extents_follow_the_direction() {
        let mut s = Stem::new(StemOptions { y_top: Some(10.0), y_bottom: Some(30.0), stem_direction: Some(1.0), ..Default::default() });
        assert_eq!(s.get_extents(), StemExtents { top_y: 10.0 - 35.0, base_y: 30.0 });
        s.set_direction(Stem::DOWN);
        assert_eq!(s.get_extents(), StemExtents { top_y: 30.0 + 35.0, base_y: 10.0 });
        assert_eq!(s.get_height(), -20.0 - 35.0);
    }
}
