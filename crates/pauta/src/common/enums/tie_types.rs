//! Port of `src/Common/Enums/TieTypes.ts` (OSMD 1.9.7).

/// String enum in OSMD; [`TieTypes::as_str`] gives the string.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TieTypes {
    Simple,
    Hammeron,
    Pulloff,
    Slide,
    Tapping,
}

impl TieTypes {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Simple => "",
            Self::Hammeron => "H",
            Self::Pulloff => "P",
            Self::Slide => "S",
            Self::Tapping => "T",
        }
    }
}
