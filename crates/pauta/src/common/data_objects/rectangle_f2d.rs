//! Port of `src/Common/DataObjects/RectangleF2D.ts` (OSMD 1.9.7).

use super::point_f2d::PointF2D;
use super::size_f2d::SizeF2D;

/// A rectangle on a plane.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RectangleF2D {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl RectangleF2D {
    pub fn new(x: f64, y: f64, width: f64, height: f64) -> RectangleF2D {
        RectangleF2D { x, y, width, height }
    }

    pub fn create_from_location_and_size(location: &PointF2D, size: &SizeF2D) -> RectangleF2D {
        RectangleF2D::new(location.x, location.y, size.width, size.height)
    }

    pub fn location(&self) -> PointF2D {
        PointF2D::new(self.x, self.y)
    }

    pub fn size(&self) -> SizeF2D {
        SizeF2D::new(self.width, self.height)
    }
}
