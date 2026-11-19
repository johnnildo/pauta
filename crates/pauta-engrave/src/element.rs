//! Port of `src/element.js` (VexFlow 1.2.93 + OSMD VexFlowPatch).
//!
//! DIVERGENCE: no render context is stored. JS `this.context`, `setContext`, `getContext`
//! and `checkContext` are gone; every `draw`-like fn takes `ctx: &mut dyn RenderContext`
//! instead, and format-time code that measures text takes it too.
//!
//! Left out: the registry (`Registry`, `onRegister`, `registry.onUpdate`; OSMD never enables
//! it), `attrs.el`, and `drawWithStyle` (each type calls its own `draw`).

use std::cell::Cell;

use crate::boundingbox::BoundingBox;
use crate::render_context::RenderContext;

thread_local! {
    /// `Element.ID`. Every Element constructor bumps it (glyphs, stems and note heads too, also
    /// those built only to measure a width), and the ids end up in `openGroup` calls, so
    /// construction order and count must follow JS exactly.
    static NEXT_ID: Cell<u32> = const { Cell::new(1000) };
}

/// The style object of `setStyle`. `None` is an absent (`undefined`) key.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ElementStyle {
    pub shadow_color: Option<String>,
    pub shadow_blur: Option<f64>,
    pub fill_style: Option<String>,
    pub stroke_style: Option<String>,
    pub line_width: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ElementAttributes {
    pub id: String,
    pub type_: String,
    /// The keys of JS `attrs.classes`, in insertion order.
    pub classes: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Element {
    pub attrs: ElementAttributes,
    pub bounding_box: Option<BoundingBox>,
    pub rendered: bool,
    pub style: Option<ElementStyle>,
}

impl Element {
    /// `Element.newID()`.
    pub fn new_id() -> String {
        NEXT_ID.with(|c| {
            let id = c.get();
            c.set(id + 1);
            format!("auto{id}")
        })
    }

    /// `Element.ID = id` (the golden harness sets 1000 before each case).
    pub fn set_next_id(id: u32) {
        NEXT_ID.with(|c| c.set(id));
    }

    pub fn next_id() -> u32 {
        NEXT_ID.with(Cell::get)
    }

    /// `new Element()`: type `Base`. Subclasses call [`Element::with_type`].
    #[allow(clippy::new_without_default)]
    pub fn new() -> Element {
        Element::with_type("Base")
    }

    /// `super()` followed by the subclass's `setAttribute('type', type_)`.
    pub fn with_type(type_: &str) -> Element {
        Element {
            attrs: ElementAttributes { id: Element::new_id(), type_: type_.to_string(), classes: Vec::new() },
            bounding_box: None,
            rendered: false,
            style: None,
        }
    }

    pub fn set_style(&mut self, style: ElementStyle) -> &mut Self {
        self.style = Some(style);
        self
    }

    pub fn get_style(&self) -> Option<&ElementStyle> {
        self.style.as_ref()
    }

    /// `applyStyle(context, style)`.
    pub fn apply_style(ctx: &mut dyn RenderContext, style: Option<&ElementStyle>) {
        let Some(style) = style else { return };
        ctx.save();
        if let Some(c) = style.shadow_color.as_deref().filter(|s| !s.is_empty()) {
            ctx.set_shadow_color(c);
        }
        if let Some(b) = style.shadow_blur.filter(|&b| crate::vex::truthy(b)) {
            ctx.set_shadow_blur(b);
        }
        if let Some(f) = style.fill_style.as_deref().filter(|s| !s.is_empty()) {
            ctx.set_fill_style(f);
        }
        if let Some(s) = style.stroke_style.as_deref().filter(|s| !s.is_empty()) {
            ctx.set_stroke_style(s);
        }
        if let Some(w) = style.line_width.filter(|&w| crate::vex::truthy(w)) {
            ctx.set_line_width(w);
        }
    }

    /// `restoreStyle(context, style)`.
    pub fn restore_style(ctx: &mut dyn RenderContext, style: Option<&ElementStyle>) {
        if style.is_some() {
            ctx.restore();
        }
    }

    pub fn has_class(&self, class_name: &str) -> bool {
        self.attrs.classes.iter().any(|c| c == class_name)
    }

    pub fn add_class(&mut self, class_name: &str) -> &mut Self {
        if !self.has_class(class_name) {
            self.attrs.classes.push(class_name.to_string());
        }
        self
    }

    pub fn remove_class(&mut self, class_name: &str) -> &mut Self {
        self.attrs.classes.retain(|c| c != class_name);
        self
    }

    pub fn is_rendered(&self) -> bool {
        self.rendered
    }

    pub fn set_rendered(&mut self, rendered: bool) -> &mut Self {
        self.rendered = rendered;
        self
    }

    pub fn get_attributes(&self) -> &ElementAttributes {
        &self.attrs
    }

    /// `getAttribute('id' | 'type')`.
    pub fn get_attribute(&self, name: &str) -> Option<&str> {
        match name {
            "id" => Some(&self.attrs.id),
            "type" => Some(&self.attrs.type_),
            _ => None,
        }
    }

    /// `setAttribute('id' | 'type', value)`.
    pub fn set_attribute(&mut self, name: &str, value: &str) -> &mut Self {
        match name {
            "id" => self.attrs.id = value.to_string(),
            "type" => self.attrs.type_ = value.to_string(),
            _ => panic!("element.js setAttribute: attribute {name} is not ported"),
        }
        self
    }

    pub fn get_bounding_box(&self) -> Option<BoundingBox> {
        self.bounding_box
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_count_up_from_the_counter() {
        Element::set_next_id(1000);
        assert_eq!(Element::new().attrs.id, "auto1000");
        assert_eq!(Element::with_type("Stave").attrs.id, "auto1001");
        assert_eq!(Element::next_id(), 1002);
    }
}
