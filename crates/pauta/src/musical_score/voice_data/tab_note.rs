//! Port of `src/MusicalScore/VoiceData/TabNote.ts` (OSMD 1.9.7): the extra fields of a
//! tab note, stored in [`Note::tab`](super::note::Note::tab).

#[derive(Clone, Debug, PartialEq)]
pub struct Bend {
    pub bendalter: f64,
    pub direction: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TabNote {
    /// The string to play on (violin string numbers exist too, elsewhere).
    pub string_number_tab: f64,
    pub fret_number: f64,
    pub bend_array: Vec<Bend>,
    pub vibrato_stroke: bool,
}

impl TabNote {
    pub fn new(string_number: f64, fret_number: f64, bend_array: Vec<Bend>, vibrato_stroke: bool) -> TabNote {
        TabNote { string_number_tab: string_number, fret_number, bend_array, vibrato_stroke }
    }

    pub fn has_tab_effects(&self) -> bool {
        !self.bend_array.is_empty() || self.vibrato_stroke
    }
}
