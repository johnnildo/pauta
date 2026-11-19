//! Port of `src/MusicalScore/Graphical/SystemLinesEnum.ts` (OSMD 1.9.7).

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SystemLinesEnum {
    /// `bar-style` regular
    SingleThin = 0,
    /// light-light
    DoubleThin = 1,
    /// light-heavy (end)
    ThinBold = 2,
    /// repeat forward
    BoldThinDots = 3,
    /// repeat backward
    DotsThinBold = 4,
    /// repeat both
    DotsBoldBoldDots = 5,
    None = 6,
    Dotted = 7,
    Dashed = 8,
    /// heavy
    Bold = 9,
    /// heavy-light
    BoldThin = 10,
    /// heavy-heavy
    DoubleBold = 11,
    Tick = 12,
    Short = 13,
}

pub struct SystemLinesEnumHelper;

impl SystemLinesEnumHelper {
    pub fn xml_barline_style_to_system_lines_enum(xml_value: &str) -> SystemLinesEnum {
        match xml_value {
            "dotted" => SystemLinesEnum::Dotted,
            "dashed" => SystemLinesEnum::Dashed,
            "heavy" => SystemLinesEnum::Bold,
            "light-light" => SystemLinesEnum::DoubleThin,
            "light-heavy" => SystemLinesEnum::ThinBold,
            "heavy-light" => SystemLinesEnum::BoldThin,
            "heavy-heavy" => SystemLinesEnum::DoubleBold,
            "tick" => SystemLinesEnum::Tick,
            "short" => SystemLinesEnum::Short,
            "none" => SystemLinesEnum::None,
            _ => SystemLinesEnum::SingleThin,
        }
    }
}
