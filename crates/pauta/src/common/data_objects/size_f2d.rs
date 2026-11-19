//! Port of `src/Common/DataObjects/SizeF2D.ts` (OSMD 1.9.7).

/// The size of a 2D object.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SizeF2D {
    pub width: f64,
    pub height: f64,
}

impl SizeF2D {
    pub fn new(width: f64, height: f64) -> SizeF2D {
        SizeF2D { width, height }
    }
}
