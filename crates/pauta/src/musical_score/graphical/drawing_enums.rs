//! Port of `src/MusicalScore/Graphical/DrawingEnums.ts` (OSMD 1.9.7).

/// The supported styles to draw a rectangle on the music sheet.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OutlineAndFillStyleEnum {
    BaseWritingColor,
    FollowingCursor,
    AlternativeFollowingCursor,
    PlaybackCursor,
    Highlighted,
    ErrorUnderlay,
    Selected,
    SelectionSymbol,
    DebugColor1,
    DebugColor2,
    DebugColor3,
    SplitScreenDivision,
    GreyTransparentOverlay,
    MarkedArea1,
    MarkedArea2,
    MarkedArea3,
    MarkedArea4,
    MarkedArea5,
    MarkedArea6,
    MarkedArea7,
    MarkedArea8,
    MarkedArea9,
    MarkedArea10,
    Comment1,
    Comment2,
    Comment3,
    Comment4,
    Comment5,
    Comment6,
    Comment7,
    Comment8,
    Comment9,
    Comment10,
}

/// `OUTLINE_AND_FILL_STYLE_DICT`, in insertion order.
pub const OUTLINE_AND_FILL_STYLE_DICT: [(OutlineAndFillStyleEnum, &str); 33] = [
    (OutlineAndFillStyleEnum::BaseWritingColor, "Thistle"),
    (OutlineAndFillStyleEnum::FollowingCursor, "Aqua"),
    (OutlineAndFillStyleEnum::AlternativeFollowingCursor, "Azure"),
    (OutlineAndFillStyleEnum::PlaybackCursor, "Bisque"),
    (OutlineAndFillStyleEnum::Highlighted, "CadetBlue"),
    (OutlineAndFillStyleEnum::ErrorUnderlay, "DarkBlue"),
    (OutlineAndFillStyleEnum::Selected, "DarkGoldenRod"),
    (OutlineAndFillStyleEnum::SelectionSymbol, "BlanchedAlmond"),
    (OutlineAndFillStyleEnum::DebugColor1, "Chartreuse"),
    (OutlineAndFillStyleEnum::DebugColor2, "DarkGreen"),
    (OutlineAndFillStyleEnum::DebugColor3, "DarkOrange"),
    (OutlineAndFillStyleEnum::SplitScreenDivision, "FireBrick"),
    (OutlineAndFillStyleEnum::GreyTransparentOverlay, "DarkSalmon"),
    (OutlineAndFillStyleEnum::MarkedArea1, "DarkSeaGreen"),
    (OutlineAndFillStyleEnum::MarkedArea2, "DarkOrchid"),
    (OutlineAndFillStyleEnum::MarkedArea3, "Aquamarine"),
    (OutlineAndFillStyleEnum::MarkedArea4, "DarkKhaki"),
    (OutlineAndFillStyleEnum::MarkedArea5, "ForestGreen"),
    (OutlineAndFillStyleEnum::MarkedArea6, "AliceBlue"),
    (OutlineAndFillStyleEnum::MarkedArea7, "DeepPink"),
    (OutlineAndFillStyleEnum::MarkedArea8, "Coral"),
    (OutlineAndFillStyleEnum::MarkedArea9, "DarkOliveGreen"),
    (OutlineAndFillStyleEnum::MarkedArea10, "Chocolate"),
    (OutlineAndFillStyleEnum::Comment1, "DodgerBlue"),
    (OutlineAndFillStyleEnum::Comment2, "Blue"),
    (OutlineAndFillStyleEnum::Comment3, "Beige"),
    (OutlineAndFillStyleEnum::Comment4, "Crimson"),
    (OutlineAndFillStyleEnum::Comment5, "Fuchsia"),
    (OutlineAndFillStyleEnum::Comment6, "Brown"),
    (OutlineAndFillStyleEnum::Comment7, "BlanchedAlmond"),
    (OutlineAndFillStyleEnum::Comment8, "CornflowerBlue"),
    (OutlineAndFillStyleEnum::Comment9, "Cornsilk"),
    (OutlineAndFillStyleEnum::Comment10, "DarkGrey"),
];

impl OutlineAndFillStyleEnum {
    /// `OUTLINE_AND_FILL_STYLE_DICT.getValue(style)`.
    pub fn color_name(self) -> &'static str {
        OUTLINE_AND_FILL_STYLE_DICT
            .iter()
            .find(|(style, _)| *style == self)
            .map(|(_, name)| *name)
            .expect("every style is in OUTLINE_AND_FILL_STYLE_DICT")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StyleSets {
    MarkedArea,
    Comment,
}

/// The layers one can draw on (not supported).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GraphicalLayers {
    Background,
    Highlight,
    MeasureError,
    SelectionSymbol,
    Cursor,
    PsiDebug,
    Notes,
    Comment,
    DebugAbove,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NoteState {
    Normal,
    Selected,
    FollowConfirmed,
    QFeedbackNotFound,
    QFeedbackOk,
    QFeedbackPerfect,
    Debug1,
    Debug2,
    Debug3,
}

/// Boomwhacker-like colour set. String enum in OSMD; [`AutoColorSet::as_str`] gives the string.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AutoColorSet {
    C,
    D,
    E,
    F,
    G,
    A,
    B,
    Rest,
}

impl AutoColorSet {
    /// `Object.keys(AutoColorSet)` order.
    pub const VALUES: [AutoColorSet; 8] = [
        AutoColorSet::C,
        AutoColorSet::D,
        AutoColorSet::E,
        AutoColorSet::F,
        AutoColorSet::G,
        AutoColorSet::A,
        AutoColorSet::B,
        AutoColorSet::Rest,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            AutoColorSet::C => "#d82c6b",
            AutoColorSet::D => "#F89D15",
            AutoColorSet::E => "#FFE21A",
            AutoColorSet::F => "#4dbd5c",
            AutoColorSet::G => "#009D96",
            AutoColorSet::A => "#43469d",
            AutoColorSet::B => "#76429c",
            AutoColorSet::Rest => "#000000",
        }
    }
}
