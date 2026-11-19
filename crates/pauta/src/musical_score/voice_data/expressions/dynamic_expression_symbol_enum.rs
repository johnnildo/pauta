//! Port of `src/MusicalScore/VoiceData/Expressions/DynamicExpressionSymbolEnum.ts` (OSMD 1.9.7).

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DynamicExpressionSymbolEnum {
    P = 0,
    F = 1,
    S = 2,
    Z = 3,
    M = 4,
    R = 5,
}
