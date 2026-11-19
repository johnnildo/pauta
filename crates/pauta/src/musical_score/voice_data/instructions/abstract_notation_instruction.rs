//! Port of `src/MusicalScore/VoiceData/Instructions/AbstractNotationInstruction.ts`
//! (OSMD 1.9.7). The closed set of subclasses (clef, key, rhythm) is [`InstructionKind`].
//! Instructions live in `MusicSheet::instructions`; OSMD shares one instruction object
//! between several staff entries (re-pointing `Parent` each time), which the shared
//! [`InstructionIx`](crate::musical_score::ix::InstructionIx) reproduces.

use crate::musical_score::ix::*;
use crate::musical_score::voice_data::instructions::clef_instruction::ClefInstruction;
use crate::musical_score::voice_data::instructions::key_instruction::KeyInstruction;
use crate::musical_score::voice_data::instructions::rhythm_instruction::RhythmInstruction;

#[derive(Clone, Debug)]
pub struct AbstractNotationInstruction {
    pub parent: Option<SourceStaffEntryIx>,
    pub print_object: bool,
    pub kind: InstructionKind,
}

#[derive(Clone, Debug)]
pub enum InstructionKind {
    Clef(ClefInstruction),
    Key(KeyInstruction),
    Rhythm(RhythmInstruction),
}

impl AbstractNotationInstruction {
    pub fn new(parent: Option<SourceStaffEntryIx>, kind: InstructionKind) -> Self {
        AbstractNotationInstruction { parent, print_object: true, kind }
    }

    pub fn clef(&self) -> Option<&ClefInstruction> {
        match &self.kind {
            InstructionKind::Clef(c) => Some(c),
            _ => None,
        }
    }

    pub fn key(&self) -> Option<&KeyInstruction> {
        match &self.kind {
            InstructionKind::Key(k) => Some(k),
            _ => None,
        }
    }

    pub fn rhythm(&self) -> Option<&RhythmInstruction> {
        match &self.kind {
            InstructionKind::Rhythm(r) => Some(r),
            _ => None,
        }
    }

    pub fn rhythm_mut(&mut self) -> Option<&mut RhythmInstruction> {
        match &mut self.kind {
            InstructionKind::Rhythm(r) => Some(r),
            _ => None,
        }
    }
}
