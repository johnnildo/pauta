//! Port of `src/MusicalScore/Graphical/BoundingBox.ts` (OSMD 1.9.7): only `ColDirEnum`,
//! which the source model uses; the `BoundingBox` class belongs to the layout stream.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ColDirEnum {
    Left = 0,
    Right = 1,
    Up = 2,
    Down = 3,
    NotYetDefined = 4,
}
