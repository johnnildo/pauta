//! Port of `src/Common/DataObjects/OSMDColor.ts` (OSMD 1.9.7).

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OSMDColor {
    pub alpha: f64,
    pub red: f64,
    pub green: f64,
    pub blue: f64,
}

impl OSMDColor {
    /// The RGB constructor; alpha is 255.
    pub fn new(red: f64, green: f64, blue: f64) -> OSMDColor {
        OSMDColor { alpha: 255.0, red, green, blue }
    }

    pub fn black() -> OSMDColor {
        Self::new(0.0, 0.0, 0.0)
    }

    pub fn deep_sky_blue() -> OSMDColor {
        Self::new(0.0, 191.0, 255.0)
    }

    pub fn green() -> OSMDColor {
        Self::new(20.0, 160.0, 20.0)
    }

    pub fn magenta() -> OSMDColor {
        Self::new(255.0, 0.0, 255.0)
    }

    pub fn orange() -> OSMDColor {
        Self::new(255.0, 128.0, 0.0)
    }

    pub fn red() -> OSMDColor {
        Self::new(240.0, 20.0, 20.0)
    }

    pub fn disabled() -> OSMDColor {
        Self::new(225.0, 225.0, 225.0)
    }

    pub fn dark_blue() -> OSMDColor {
        Self::new(0.0, 0.0, 140.0)
    }

    pub fn debug1() -> OSMDColor {
        Self::new(200.0, 0.0, 140.0)
    }

    pub fn debug2() -> OSMDColor {
        Self::new(100.0, 100.0, 200.0)
    }

    pub fn debug3() -> OSMDColor {
        Self::new(0.0, 50.0, 140.0)
    }
}

impl std::fmt::Display for OSMDColor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "rgb({},{},{},{})", self.red, self.green, self.blue, self.alpha)
    }
}
