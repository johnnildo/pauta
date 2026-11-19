//! Port of `src/Common/Enums/DrawingParametersEnum.ts` (OSMD 1.9.7).

/// String enum in OSMD; [`DrawingParametersEnum::as_str`] gives the string.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DrawingParametersEnum {
    Allon,
    Compact,
    Compacttight,
    Default,
    Leadsheet,
    Preview,
    Thumbnail,
}

impl DrawingParametersEnum {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Allon => "allon",
            Self::Compact => "compact",
            Self::Compacttight => "compacttight",
            Self::Default => "default",
            Self::Leadsheet => "leadsheet",
            Self::Preview => "preview",
            Self::Thumbnail => "thumbnail",
        }
    }
}
