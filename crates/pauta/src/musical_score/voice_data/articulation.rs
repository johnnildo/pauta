//! Port of `src/MusicalScore/VoiceData/Articulation.ts` (OSMD 1.9.7).

use crate::musical_score::voice_data::expressions::abstract_expression::PlacementEnum;
use crate::musical_score::voice_data::voice_entry::ArticulationEnum;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Articulation {
    /// Undefined by default, so placement is unrestricted.
    pub placement: Option<PlacementEnum>,
    pub articulation_enum: ArticulationEnum,
}

impl Articulation {
    pub fn new(articulation_enum: ArticulationEnum, placement: Option<PlacementEnum>) -> Articulation {
        Articulation { placement, articulation_enum }
    }

    pub fn equals(&self, other: &Articulation) -> bool {
        other.articulation_enum == self.articulation_enum && other.placement == self.placement
    }
}
