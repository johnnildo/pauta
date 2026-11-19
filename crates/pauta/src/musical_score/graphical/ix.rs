//! Typed indices into the arenas of
//! [`GraphicalMusicSheet`](super::graphical_music_sheet::GraphicalMusicSheet).
//!
//! The graphical model links both ways like the source model; each graphical kind lives in
//! a `Vec` on the graphical sheet and these indices are the links. Source-model objects are
//! referred to by [`crate::musical_score::ix`]. `g[ix]` indexes any arena.

use crate::musical_score::ix::ix_types;

ix_types!(
    /// A box in `GraphicalMusicSheet::boxes`.
    BoundingBoxIx,
    GraphicalMusicPageIx,
    MusicSystemIx,
    StaffLineIx,
    GraphicalMeasureIx,
    GraphicalStaffEntryIx,
    GraphicalVoiceEntryIx,
    GraphicalNoteIx,
    GraphicalLabelIx,
    VerticalGraphicalStaffEntryContainerIx,
    GraphicalTieIx,
    GraphicalSlurIx,
    GraphicalGlissandoIx,
    GraphicalLyricEntryIx,
    GraphicalLyricWordIx,
    GraphicalStaffEntryLinkIx,
    GraphicalOctaveShiftIx,
    GraphicalPedalIx,
    /// An `AbstractGraphicalExpression` (any subclass).
    GraphicalExpressionIx,
    GraphicalChordSymbolContainerIx,
    SystemLineIx,
    GraphicalRectangleIx,
    /// A `VexFlowInstrumentBracket` or `VexFlowInstrumentBrace`.
    InstrumentBracketIx,
);
