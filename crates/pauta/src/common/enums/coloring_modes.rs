//! Port of `src/Common/Enums/ColoringModes.ts` (OSMD 1.9.7).

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ColoringModes {
    Xml = 0,
    AutoColoring = 1,
    CustomColorSet = 2,
}
