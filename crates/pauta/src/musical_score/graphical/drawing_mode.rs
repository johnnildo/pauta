//! Port of `src/MusicalScore/Graphical/DrawingMode.ts` (OSMD 1.9.7).

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DrawingMode {
    All,
    NoOverlays,
    Leadsheet,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MusicSymbolDrawingStyle {
    Normal,
    Disabled,
    Selected,
    Clickable,
    PlaybackSymbols,
    FollowSymbols,
    QFeedbackNotFound,
    QFeedbackOk,
    QFeedbackPerfect,
    Debug1,
    Debug2,
    Debug3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PhonicScoreModes {
    Following,
    Midi,
    Manual,
}
