//! Port of `src/MusicalScore/Exceptions.ts` (OSMD 1.9.7).

use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MusicSheetReadingException {
    pub message: String,
}

impl MusicSheetReadingException {
    pub fn new(message: impl Into<String>) -> Self {
        MusicSheetReadingException { message: message.into() }
    }

    /// `new MusicSheetReadingException(message, e)`: appends the inner error's text.
    pub fn with_inner(message: impl Into<String>, e: &dyn fmt::Display) -> Self {
        MusicSheetReadingException { message: format!("{} {e}", message.into()) }
    }
}

impl fmt::Display for MusicSheetReadingException {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for MusicSheetReadingException {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArgumentOutOfRangeException {
    pub message: String,
}

impl ArgumentOutOfRangeException {
    pub fn new(message: impl Into<String>) -> Self {
        ArgumentOutOfRangeException { message: message.into() }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InvalidEnumArgumentException {
    pub message: String,
}

impl InvalidEnumArgumentException {
    pub fn new(message: impl Into<String>) -> Self {
        InvalidEnumArgumentException { message: message.into() }
    }
}
