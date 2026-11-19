//! Port of `src/MusicalScore/Graphical/GraphicalObject.ts` and `Clickable.ts` (OSMD 1.9.7).
//!
//! A `GraphicalObject` is anything with a `PositionAndShape` box; every such type here has a
//! `position_and_shape: BoundingBoxIx` field. The box's `dataObject` back link is a
//! [`GraphicalObjectRef`]; `instanceof`/`isInstanceOfClass` tests become `matches!` on it.
//! `Clickable.dataObject` is unused in OSMD and left out.

use crate::musical_score::graphical::ix::*;

/// What a bounding box belongs to (`BoundingBox.DataObject`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GraphicalObjectRef {
    Page(GraphicalMusicPageIx),
    MusicSystem(MusicSystemIx),
    StaffLine(StaffLineIx),
    Measure(GraphicalMeasureIx),
    StaffEntry(GraphicalStaffEntryIx),
    VoiceEntry(GraphicalVoiceEntryIx),
    Note(GraphicalNoteIx),
    Label(GraphicalLabelIx),
    Expression(GraphicalExpressionIx),
    ChordSymbolContainer(GraphicalChordSymbolContainerIx),
    OctaveShift(GraphicalOctaveShiftIx),
    Pedal(GraphicalPedalIx),
    Rectangle(GraphicalRectangleIx),
    SystemLine(SystemLineIx),
    InstrumentBracket(InstrumentBracketIx),
    SelectionStartSymbol,
    SelectionEndSymbol,
    StaffLineActivitySymbol(StaffLineIx),
}
