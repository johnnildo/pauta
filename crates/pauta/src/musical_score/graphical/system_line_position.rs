//! Port of `src/MusicalScore/Graphical/SystemLinePosition.ts` (OSMD 1.9.7).

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SystemLinePosition {
    MeasureBegin,
    MeasureEnd,
}
