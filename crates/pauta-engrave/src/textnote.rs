//! Port of `src/textnote.js` (VexFlow 1.2.93 + OSMD VexFlowPatch): only
//! `TextNote.Justification`, which `stavetext` and `stringnumber` use. The TextNote class itself
//! is not on OSMD's render path.

pub struct TextNote;

/// `TextNote.Justification`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum Justification {
    Left = 1,
    Center = 2,
    Right = 3,
}

impl Justification {
    pub fn from_value(v: f64) -> Option<Justification> {
        [Justification::Left, Justification::Center, Justification::Right]
            .into_iter()
            .find(|&j| f64::from(j as i32) == v)
    }
}
