//! Port of `src/MusicalScore/VoiceData/Voice.ts` (OSMD 1.9.7). A `LinkedVoice` is a voice
//! with [`Voice::master`] set (see `linked_voice.rs`).

use crate::musical_score::ix::*;

#[derive(Clone, Debug)]
pub struct Voice {
    pub voice_entries: Vec<VoiceEntryIx>,
    pub parent: InstrumentIx,
    pub visible: bool,
    pub audible: bool,
    pub following: bool,
    /// The MusicXML `<voice>` number, unique per instrument. `f64` because OSMD's
    /// `parseInt` can yield NaN.
    voice_id: f64,
    pub volume: f64,
    /// `LinkedVoice.Master`.
    pub master: Option<VoiceIx>,
}

impl Voice {
    pub fn new(parent: InstrumentIx, voice_id: f64) -> Voice {
        Voice {
            voice_entries: Vec::new(),
            parent,
            visible: true,
            audible: true,
            following: true,
            voice_id,
            volume: 1.0,
            master: None,
        }
    }

    pub fn voice_id(&self) -> f64 {
        self.voice_id
    }
}
