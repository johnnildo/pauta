//! Port of `src/MusicalScore/Graphical/GraphicalMusicPage.ts` (OSMD 1.9.7): only
//! `PagePlacementEnum`, which `EngravingRules` needs; the `GraphicalMusicPage` class is left
//! to the layout stream.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PagePlacementEnum {
    Down,
    Right,
    RightDown,
}
