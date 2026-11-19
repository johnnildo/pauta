//! Typed indices into the arenas of [`MusicSheet`](super::music_sheet::MusicSheet).
//!
//! OSMD links its model objects both ways by reference; here every object lives in a `Vec`
//! on the sheet and links are these indices. `Option<NoteIx>` is a nullable reference and
//! index equality is OSMD's reference identity (`===`). The graphical model keeps its own
//! arenas and refers back to the source model through these types.

macro_rules! ix_types {
    ($($(#[$doc:meta])* $name:ident),* $(,)?) => {
        $(
            $(#[$doc])*
            #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
            pub struct $name(pub u32);

            impl $name {
                pub fn new(index: usize) -> Self {
                    Self(u32::try_from(index).expect("arena index fits in u32"))
                }

                pub fn ix(self) -> usize {
                    self.0 as usize
                }
            }
        )*
    };
}

pub(crate) use ix_types;

ix_types!(
    NoteIx,
    VoiceEntryIx,
    SourceStaffEntryIx,
    VerticalContainerIx,
    SourceMeasureIx,
    StaffIx,
    VoiceIx,
    InstrumentIx,
    InstrumentalGroupIx,
    TieIx,
    SlurIx,
    BeamIx,
    TupletIx,
    GlissandoIx,
    ArpeggioIx,
    StaffEntryLinkIx,
    /// An `AbstractNotationInstruction` (clef, key or rhythm).
    InstructionIx,
    RepetitionInstructionIx,
    RepetitionIx,
    TechnicalInstructionIx,
    LyricsEntryIx,
    LyricsWordIx,
    ChordSymbolContainerIx,
    MultiExpressionIx,
    MultiTempoExpressionIx,
    InstantaneousDynamicExpressionIx,
    ContinuousDynamicExpressionIx,
    InstantaneousTempoExpressionIx,
    ContinuousTempoExpressionIx,
    MoodExpressionIx,
    UnknownExpressionIx,
    OctaveShiftIx,
    PedalIx,
);
