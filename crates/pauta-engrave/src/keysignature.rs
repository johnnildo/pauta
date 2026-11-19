//! Port of `src/keysignature.js` (VexFlow 1.2.93 + OSMD VexFlowPatch).
//!
//! An invalid key spec throws `BadKeySignature` in JS when the signature is first formatted
//! (inside `Stave.format`/`draw`); nothing catches it, so it panics here.
//!
//! ALIAS: `format` keeps the key's own accidentals in `accList` after the cancelling naturals
//! (`cancelled.concat(accList)` shares the objects), and the alterations and line shifts write
//! through either array. Here both are ranges of the one `acc_list`.

use crate::element::Element;
use crate::glyph::Glyph;
use crate::render_context::RenderContext;
use crate::stave::Stave;
use crate::stavemodifier::{Position, StaveModifier, StaveModifierKind};
use crate::tables::{self, KeyAccidental};
use crate::vex::truthy;

#[derive(Clone, Debug, PartialEq)]
pub struct KeySignature {
    pub key_spec: String,
    pub cancel_key_spec: Option<String>,
    /// Empty strings are the falsy entries JS skips.
    pub alter_key_spec: Option<Vec<String>>,
    pub glyph_font_scale: f64,
    pub glyphs: Vec<Glyph>,
    pub x_positions: Vec<f64>,
    pub padding_forced: bool,
    pub formatted: bool,
    pub acc_list: Vec<KeyAccidental>,
}

fn ks(m: &StaveModifier) -> &KeySignature {
    match &m.kind {
        StaveModifierKind::KeySignature(k) => k,
        _ => unreachable!("not a KeySignature"),
    }
}

fn ks_mut(m: &mut StaveModifier) -> &mut KeySignature {
    match &mut m.kind {
        StaveModifierKind::KeySignature(k) => k,
        _ => unreachable!("not a KeySignature"),
    }
}

impl KeySignature {
    pub const CATEGORY: &'static str = "keysignatures";

    /// `KeySignature.accidentalSpacing[type]` (above, below).
    pub fn accidental_spacing(type_: &str) -> Option<(f64, f64)> {
        Some(match type_ {
            "#" | "##" | "++" | "+" | "+-" | "++-" => (6.0, 4.0),
            "b" | "bb" | "db" | "d" | "bbs" => (4.0, 7.0),
            "n" => (4.0, 1.0),
            "bs" | "bss" => (4.0, 10.0),
            _ => return None,
        })
    }

    /// `new KeySignature(keySpec, cancelKeySpec, alterKeySpec)`.
    #[allow(clippy::new_ret_no_self)]
    pub fn new(key_spec: &str, cancel_key_spec: Option<&str>, alter_key_spec: Option<Vec<String>>) -> StaveModifier {
        let element = Element::with_type("KeySignature");
        let mut payload = KeySignature {
            key_spec: String::new(),
            cancel_key_spec: None,
            alter_key_spec: None,
            glyph_font_scale: 38.0,
            glyphs: Vec::new(),
            x_positions: Vec::new(),
            padding_forced: false,
            formatted: false,
            acc_list: Vec::new(),
        };
        payload.set_key_sig(key_spec, cancel_key_spec, alter_key_spec);
        let mut m = StaveModifier::from_parts(element, StaveModifierKind::KeySignature(Box::new(payload)));
        m.set_position(Position::Begin);
        m
    }

    pub fn get_category(&self) -> &'static str {
        KeySignature::CATEGORY
    }

    /// Adds the glyph for `acc` and the space up to the next accidental.
    pub fn convert_to_glyph(m: &mut StaveModifier, stave: &Stave, acc: &KeyAccidental, next_acc: Option<&KeyAccidental>) {
        let k = ks_mut(m);
        let acc_glyph_data = tables::accidental_codes(&acc.type_)
            .unwrap_or_else(|| panic!("keysignature.js convertToGlyph: no accidental code for {}", acc.type_));
        let mut glyph = Glyph::new(acc_glyph_data.code, k.glyph_font_scale);

        let mut extra_width = 1.0;
        if acc.type_ == "n"
            && let Some(next_acc) = next_acc
            && let Some((above, below)) = KeySignature::accidental_spacing(&next_acc.type_)
        {
            let is_above = next_acc.line >= acc.line;
            extra_width = if is_above { above } else { below };
        }

        StaveModifier::place_glyph_on_line(&mut glyph, stave, acc.line);
        let glyph_width = glyph.get_metrics().width + extra_width;
        k.glyphs.push(glyph);

        let x_position = *k.x_positions.last().expect("format starts it with 0");
        k.x_positions.push(x_position + glyph_width);
        m.width += glyph_width;
    }

    pub fn cancel_key(&mut self, spec: &str) -> &mut Self {
        self.formatted = false;
        self.cancel_key_spec = Some(spec.to_string());
        self
    }

    /// Prepends the naturals that cancel `spec`; returns them with the cancelled type.
    pub fn convert_to_cancel_acc_list(&mut self, spec: &str) -> Option<(Vec<KeyAccidental>, String)> {
        let cancel_acc_list = tables::key_signature(spec).unwrap_or_else(|e| panic!("keysignature.js: {e}"));

        let different_types = !self.acc_list.is_empty()
            && !cancel_acc_list.is_empty()
            && cancel_acc_list[0].type_ != self.acc_list[0].type_;

        let naturals = if different_types {
            cancel_acc_list.len() as f64
        } else {
            cancel_acc_list.len() as f64 - self.acc_list.len() as f64
        };

        if naturals < 1.0 {
            return None;
        }
        let naturals = naturals as usize;

        let mut cancelled = Vec::new();
        for i in 0..naturals {
            let mut index = i;
            if !different_types {
                index = cancel_acc_list.len() - naturals + i;
            }
            cancelled.push(KeyAccidental { type_: "n".to_string(), line: cancel_acc_list[index].line });
        }

        let mut acc_list = cancelled.clone();
        acc_list.append(&mut self.acc_list);
        self.acc_list = acc_list;

        Some((cancelled, cancel_acc_list[0].type_.clone()))
    }

    /// Deprecated in VexFlow: adds itself to `stave` with forced padding.
    pub fn add_to_stave(mut m: StaveModifier, stave: &mut Stave) {
        ks_mut(&mut m).padding_forced = true;
        stave.add_modifier(m, None);
    }

    /// Moves the accidentals' lines from treble positions to `clef`'s.
    pub fn convert_acc_lines(clef: &str, type_: Option<&str>, acc_list: &mut [KeyAccidental]) {
        let mut offset = 0.0;
        let mut custom_lines: Option<[f64; 7]> = None;

        match clef {
            "soprano" => {
                if type_ == Some("#") {
                    custom_lines = Some([2.5, 0.5, 2.0, 0.0, 1.5, -0.5, 1.0]);
                } else {
                    offset = -1.0;
                }
            }
            "mezzo-soprano" => {
                if type_ == Some("b") {
                    custom_lines = Some([0.0, 2.0, 0.5, 2.5, 1.0, 3.0, 1.5]);
                } else {
                    offset = 1.5;
                }
            }
            "alto" => offset = 0.5,
            "tenor" => {
                if type_ == Some("#") {
                    custom_lines = Some([3.0, 1.0, 2.5, 0.5, 2.0, 0.0, 1.5]);
                } else {
                    offset = -0.5;
                }
            }
            "baritone-f" | "baritone-c" => {
                if type_ == Some("b") {
                    custom_lines = Some([0.5, 2.5, 1.0, 3.0, 1.5, 3.5, 2.0]);
                } else {
                    offset = 2.0;
                }
            }
            "bass" | "french" => offset = 1.0,
            _ => {}
        }

        if let Some(custom_lines) = custom_lines {
            for (i, acc) in acc_list.iter_mut().enumerate() {
                acc.line = custom_lines.get(i).copied().unwrap_or(f64::NAN);
            }
        } else if offset != 0.0 {
            for acc in acc_list.iter_mut() {
                acc.line += offset;
            }
        }
    }

    pub fn get_padding(m: &mut StaveModifier, stave: &Stave, index: Option<f64>) -> f64 {
        if !ks(m).formatted {
            KeySignature::format(m, stave);
        }
        let k = ks(m);
        // `index < 2` is false for an undefined index.
        if k.glyphs.is_empty() || (!k.padding_forced && index.is_some_and(|i| i < 2.0)) { 0.0 } else { m.padding }
    }

    pub fn get_width(m: &mut StaveModifier, stave: &Stave) -> f64 {
        if !ks(m).formatted {
            KeySignature::format(m, stave);
        }
        m.width
    }

    pub fn set_key_sig(&mut self, key_spec: &str, cancel_key_spec: Option<&str>, alter_key_spec: Option<Vec<String>>) -> &mut Self {
        self.formatted = false;
        self.key_spec = key_spec.to_string();
        self.cancel_key_spec = cancel_key_spec.map(str::to_string);
        self.alter_key_spec = alter_key_spec;
        self
    }

    pub fn alter_key(&mut self, alter_key_spec: Vec<String>) -> &mut Self {
        self.formatted = false;
        self.alter_key_spec = Some(alter_key_spec);
        self
    }

    pub fn convert_to_alter_acc_list(&mut self, alter_key_spec: &[String]) {
        let max = alter_key_spec.len().min(self.acc_list.len());
        for i in 0..max {
            if !alter_key_spec[i].is_empty() {
                self.acc_list[i].type_ = alter_key_spec[i].clone();
            }
        }
    }

    pub fn format(m: &mut StaveModifier, stave: &Stave) {
        m.width = 0.0;
        let position = m.position;
        let k = ks_mut(m);
        k.glyphs = Vec::new();
        k.x_positions = vec![0.0];
        k.acc_list = tables::key_signature(&k.key_spec).unwrap_or_else(|e| panic!("keysignature.js format: {e}"));
        let first_accidental_type = k.acc_list.first().map(|a| a.type_.clone());
        let mut cancel_acc_list = None;
        if let Some(cancel) = k.cancel_key_spec.clone().filter(|s| !s.is_empty()) {
            cancel_acc_list = k.convert_to_cancel_acc_list(&cancel);
        }
        if let Some(alter) = k.alter_key_spec.clone() {
            k.convert_to_alter_acc_list(&alter);
        }

        if !k.acc_list.is_empty() {
            let end_clef = if position == Position::End { stave.end_clef.as_deref() } else { Some(stave.clef.as_str()) };
            let clef = end_clef.filter(|c| !c.is_empty()).unwrap_or(&stave.clef).to_string();
            let cancelled_len = cancel_acc_list.as_ref().map_or(0, |(c, _)| c.len());
            if let Some((_, type_)) = &cancel_acc_list {
                KeySignature::convert_acc_lines(&clef, Some(type_), &mut k.acc_list[..cancelled_len]);
            }
            KeySignature::convert_acc_lines(&clef, first_accidental_type.as_deref(), &mut k.acc_list[cancelled_len..]);
            let acc_list = k.acc_list.clone();
            for i in 0..acc_list.len() {
                KeySignature::convert_to_glyph(m, stave, &acc_list[i], acc_list.get(i + 1));
            }
        }

        ks_mut(m).formatted = true;
    }

    pub fn draw(m: &mut StaveModifier, stave: &Stave, ctx: &mut dyn RenderContext) {
        if !truthy(m.x) {
            panic!("keysignature.js draw: Can't draw key signature without x.");
        }
        if !ks(m).formatted {
            KeySignature::format(m, stave);
        }
        m.element.set_rendered(true);

        let x0 = m.x;
        let k = ks_mut(m);
        if !k.glyphs.is_empty() {
            ctx.open_group(Some("keysignature"), None, None);
            for i in 0..k.glyphs.len() {
                let x = x0 + k.x_positions[i];
                k.glyphs[i].render_to_stave(ctx, stave, x);
            }
            ctx.close_group();
        }
    }
}
