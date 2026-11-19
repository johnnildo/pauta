//! Port of `src/Common/Enums/FontStyles.ts` (OSMD 1.9.7).

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FontStyles {
    Regular = 0,
    Bold = 1,
    Italic = 2,
    BoldItalic = 3,
    Underlined = 4,
}
