//! Port of `src/MusicalScore/VoiceData/LinkedVoice.ts` (OSMD 1.9.7): a [`Voice`] with a
//! master voice.

use crate::musical_score::ix::*;
use crate::musical_score::voice_data::voice::Voice;

pub struct LinkedVoice;

impl LinkedVoice {
    pub fn create(parent: InstrumentIx, voice_id: f64, master: VoiceIx) -> Voice {
        let mut voice = Voice::new(parent, voice_id);
        voice.master = Some(master);
        voice
    }
}
