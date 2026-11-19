//! Port of `src/MusicalScore/Graphical/GraphicalChordSymbolContainer.ts` (OSMD 1.9.7).
//!
//! `MusicSheetCalculator.transposeCalculator` is not set by default in OSMD and has no home in
//! the port yet, so the chord text is computed without one.

use crate::common::data_objects::PointF2D;
use crate::musical_score::graphical::graphical_label::GraphicalLabel;
use crate::musical_score::graphical::graphical_music_sheet::GraphicalMusicSheet;
use crate::musical_score::graphical::graphical_object::GraphicalObjectRef;
use crate::musical_score::graphical::ix::*;
use crate::musical_score::ix::ChordSymbolContainerIx;
use crate::musical_score::label::Label;
use crate::musical_score::voice_data::chord_symbol_container::ChordSymbolContainer;
use crate::musical_score::voice_data::expressions::PlacementEnum;
use crate::musical_score::voice_data::instructions::key_instruction::KeyInstruction;

#[derive(Clone, Debug)]
pub struct GraphicalChordSymbolContainer {
    pub position_and_shape: BoundingBoxIx,
    pub chord_symbol_container: ChordSymbolContainerIx,
    pub graphical_label: GraphicalLabelIx,
}

impl GraphicalChordSymbolContainer {
    /// `new GraphicalChordSymbolContainer(chordSymbolContainer, parent, textHeight, keyInstruction,
    /// transposeHalftones, rules)`.
    pub fn create(
        g: &mut GraphicalMusicSheet,
        chord_symbol_container: ChordSymbolContainerIx,
        parent: BoundingBoxIx,
        text_height: f64,
        key_instruction: Option<&KeyInstruction>,
        transpose_halftones: f64,
    ) -> GraphicalChordSymbolContainerIx {
        let ix = GraphicalChordSymbolContainerIx::new(g.chord_symbol_containers.len());
        let bb = g.boxes.create(Some(GraphicalObjectRef::ChordSymbolContainer(ix)), Some(parent), false);
        let graphical_label =
            Self::calculate_label(g, chord_symbol_container, bb, text_height, transpose_halftones, key_instruction);
        g.chord_symbol_containers.push(GraphicalChordSymbolContainer {
            position_and_shape: bb,
            chord_symbol_container,
            graphical_label,
        });
        ix
    }

    fn calculate_label(
        g: &mut GraphicalMusicSheet,
        chord_symbol_container: ChordSymbolContainerIx,
        bounding_box: BoundingBoxIx,
        text_height: f64,
        transpose_halftones: f64,
        key_instruction: Option<&KeyInstruction>,
    ) -> GraphicalLabelIx {
        let container = g.sheet.chord_symbol_container(chord_symbol_container);
        let text = ChordSymbolContainer::calculate_chord_text(
            container,
            transpose_halftones,
            key_instruction,
            &g.sheet.rules,
            None,
        );
        let rules = &g.sheet.rules;
        let text_alignment = if container.placement == PlacementEnum::Above {
            rules.chord_symbol_text_alignment_top
        } else {
            rules.chord_symbol_text_alignment_bottom
        };
        let x_offset = rules.chord_symbol_relative_x_offset;
        let color_default = rules.default_color_chord_symbol.clone();
        let label = GraphicalLabel::create(g, Label::from_text(text), text_height, text_alignment, Some(bounding_box));
        let lb = g[label].position_and_shape;
        g.boxes[lb].set_relative_position(PointF2D::new(x_offset, 0.0));
        g[label].label.color_default = color_default;
        label
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::data_objects::{AccidentalEnum, NoteEnum, Pitch};
    use crate::common::enums::TextAlignmentEnum;
    use crate::musical_score::graphical::graphical_music_sheet::test_support::empty_graphical_sheet;
    use crate::musical_score::voice_data::chord_symbol_container::ChordSymbolEnum;

    #[test]
    fn label_alignment_follows_placement() {
        let mut g = empty_graphical_sheet();
        let parent = g.boxes.create(None, None, false);
        let root = Some(Pitch::new(NoteEnum::C, 1, AccidentalEnum::None));
        for (placement, alignment) in
            [(PlacementEnum::Above, TextAlignmentEnum::LeftBottom), (PlacementEnum::Below, TextAlignmentEnum::LeftTop)]
        {
            let c = g.sheet.push_chord_symbol_container(ChordSymbolContainer::new(
                root.clone(),
                Some(ChordSymbolEnum::Major),
                None,
                Vec::new(),
                placement,
            ));
            let gc = GraphicalChordSymbolContainer::create(&mut g, c, parent, 2.0, None, 0.0);
            let label = g[g[gc].graphical_label].clone();
            assert_eq!(label.label.text, "C");
            assert_eq!(label.label.text_alignment, alignment);
            assert_eq!(label.label.font_height, Some(2.0));
            let lb = &g.boxes[label.position_and_shape];
            assert_eq!(lb.relative_position(), PointF2D::new(-1.0, 0.0));
            assert_eq!(lb.parent(), Some(g[gc].position_and_shape));
            assert_eq!(g.boxes[g[gc].position_and_shape].parent(), Some(parent));
        }
    }
}
