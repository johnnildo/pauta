//! Port of `src/Common/Enums/TextAlignment.ts` (OSMD 1.9.7). The commented-out
//! `TextAlignment` helper class is not ported.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TextAlignmentEnum {
    LeftTop,
    LeftCenter,
    LeftBottom,
    CenterTop,
    CenterCenter,
    CenterBottom,
    RightTop,
    RightCenter,
    RightBottom,
}
