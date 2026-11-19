//! Port of `src/boundingbox.js` (VexFlow 1.2.93 + OSMD VexFlowPatch).

use crate::render_context::RenderContext;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BoundingBox {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl BoundingBox {
    pub fn copy(that: &BoundingBox) -> BoundingBox {
        BoundingBox::new(that.x, that.y, that.w, that.h)
    }

    pub fn new(x: f64, y: f64, w: f64, h: f64) -> BoundingBox {
        BoundingBox { x, y, w, h }
    }

    pub fn get_x(&self) -> f64 {
        self.x
    }
    pub fn get_y(&self) -> f64 {
        self.y
    }
    pub fn get_w(&self) -> f64 {
        self.w
    }
    pub fn get_h(&self) -> f64 {
        self.h
    }
    pub fn set_x(&mut self, x: f64) -> &mut Self {
        self.x = x;
        self
    }
    pub fn set_y(&mut self, y: f64) -> &mut Self {
        self.y = y;
        self
    }
    pub fn set_w(&mut self, w: f64) -> &mut Self {
        self.w = w;
        self
    }
    pub fn set_h(&mut self, h: f64) -> &mut Self {
        self.h = h;
        self
    }

    pub fn r#move(&mut self, x: f64, y: f64) {
        self.x += x;
        self.y += y;
    }

    /// Grows this box to cover `bounding_box` too; draws the result when given a context.
    pub fn merge_with(&mut self, bounding_box: &BoundingBox, ctx: Option<&mut dyn RenderContext>) -> &mut Self {
        let that = bounding_box;

        let new_x = if self.x < that.x { self.x } else { that.x };
        let new_y = if self.y < that.y { self.y } else { that.y };
        let new_w = js_max(self.x + self.w, that.x + that.w) - new_x;
        let new_h = js_max(self.y + self.h, that.y + that.h) - new_y;

        self.x = new_x;
        self.y = new_y;
        self.w = new_w;
        self.h = new_h;

        if let Some(ctx) = ctx {
            self.draw(ctx, 0.0, 0.0);
        }
        self
    }

    /// `draw(ctx, x, y)`; a falsy offset counts as 0.
    pub fn draw(&self, ctx: &mut dyn RenderContext, x: f64, y: f64) {
        let x = if crate::vex::truthy(x) { x } else { 0.0 };
        let y = if crate::vex::truthy(y) { y } else { 0.0 };
        ctx.rect(self.x + x, self.y + y, self.w, self.h);
        ctx.stroke();
    }
}

/// `Math.max` of two numbers (NaN if either is).
pub fn js_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() { f64::NAN } else { a.max(b) }
}

/// `Math.min` of two numbers (NaN if either is).
pub fn js_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() { f64::NAN } else { a.min(b) }
}

/// Ported from `tests/boundingbox_tests.js`.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initialization() {
        let mut bb = BoundingBox::new(4.0, 5.0, 6.0, 7.0);
        assert_eq!((bb.get_x(), bb.get_y(), bb.get_w(), bb.get_h()), (4.0, 5.0, 6.0, 7.0));
        bb.set_x(5.0);
        assert_eq!(bb.get_x(), 5.0);
    }

    #[test]
    fn merging() {
        let cases = [
            ("Intersection", [10.0, 10.0, 10.0, 10.0], [15.0, 20.0, 10.0, 10.0], [10.0, 10.0, 15.0, 20.0]),
            ("1 contains 2", [10.0, 10.0, 30.0, 30.0], [15.0, 15.0, 10.0, 10.0], [10.0, 10.0, 30.0, 30.0]),
            ("2 contains 1", [15.0, 15.0, 10.0, 10.0], [10.0, 10.0, 30.0, 30.0], [10.0, 10.0, 30.0, 30.0]),
        ];
        for (name, a, b, m) in cases {
            let mut bb1 = BoundingBox::new(a[0], a[1], a[2], a[3]);
            bb1.merge_with(&BoundingBox::new(b[0], b[1], b[2], b[3]), None);
            assert_eq!([bb1.x, bb1.y, bb1.w, bb1.h], m, "{name}");
        }
    }
}
