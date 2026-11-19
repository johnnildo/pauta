//! Ops on `Stave` and its modifiers (`Barline`, `Clef`, `KeySignature`, `TimeSignature`).

use std::cell::RefCell;
use std::rc::Rc;

use pauta_engrave::clef::Clef;
use pauta_engrave::element::ElementStyle;
use pauta_engrave::keysignature::KeySignature;
use pauta_engrave::stave::{LineConfig, Stave, StaveOptions};
use pauta_engrave::stavebarline::{Barline, BarlineType};
use pauta_engrave::stavemodifier::{Position, StaveModifier, StaveModifierKind};
use pauta_engrave::textnote::Justification;
use pauta_engrave::timesignature::TimeSignature;
use pauta_engrave::vf::StaveId;

use super::{Env, OpError, OpResult, Val, unsupported};

fn arg(args: &[Val], i: usize) -> Val {
    args.get(i).cloned().unwrap_or(Val::Undefined)
}

fn position(v: &Val) -> Result<Option<Position>, OpError> {
    match v.opt_num()? {
        None => Ok(None),
        Some(n) => Position::from_value(n).map(Some).ok_or_else(|| OpError::Unsupported(format!("position {n}"))),
    }
}

fn barline_type(v: &Val) -> Result<BarlineType, OpError> {
    match v {
        Val::Str(s) => BarlineType::from_type_string(s).ok_or_else(|| OpError::Unsupported(format!("barline {s}"))),
        _ => {
            let n = v.num()?;
            BarlineType::from_value(n).ok_or_else(|| OpError::Unsupported(format!("barline type {n}")))
        }
    }
}

fn detached(m: StaveModifier) -> Val {
    Val::DetachedStaveMod(Rc::new(RefCell::new(Some(m))))
}

fn string_list(v: &Val) -> Result<Option<Vec<String>>, OpError> {
    match v {
        Val::Undefined | Val::Null => Ok(None),
        Val::Arr(a) => a.iter().map(|s| s.str().map(str::to_string)).collect::<Result<_, _>>().map(Some),
        _ => unsupported("expected a string array"),
    }
}

fn stave_options(v: &Val) -> Result<StaveOptions, OpError> {
    merge_stave_options(StaveOptions::default(), v)
}

/// `Vex.Merge(base, v)` for stave options.
pub(super) fn merge_stave_options(mut o: StaveOptions, v: &Val) -> Result<StaveOptions, OpError> {
    let Val::Obj(kv) = v else {
        return if matches!(v, Val::Undefined | Val::Null) { Ok(o) } else { unsupported("stave options") };
    };
    for (k, v) in kv {
        match k.as_str() {
            "vertical_bar_width" => o.vertical_bar_width = v.num()?,
            "glyph_spacing_px" => o.glyph_spacing_px = v.num()?,
            "num_lines" => o.num_lines = v.num()?,
            "fill_style" => o.fill_style = v.str()?.to_string(),
            "left_bar" => o.left_bar = v.bool()?,
            "right_bar" => o.right_bar = v.bool()?,
            "spacing_between_lines_px" => o.spacing_between_lines_px = v.num()?,
            "space_above_staff_ln" => o.space_above_staff_ln = v.num()?,
            "space_below_staff_ln" => o.space_below_staff_ln = v.num()?,
            "top_text_position" => o.top_text_position = v.num()?,
            _ => return unsupported(format!("stave option {k}")),
        }
    }
    Ok(o)
}

fn style(v: &Val) -> Result<ElementStyle, OpError> {
    let mut s = ElementStyle::default();
    let Val::Obj(kv) = v else { return unsupported("style object") };
    for (k, v) in kv {
        match k.as_str() {
            "shadowColor" => s.shadow_color = Some(v.str()?.to_string()),
            "shadowBlur" => s.shadow_blur = Some(v.num()?),
            "fillStyle" => s.fill_style = Some(v.str()?.to_string()),
            "strokeStyle" => s.stroke_style = Some(v.str()?.to_string()),
            "lineWidth" => s.line_width = Some(v.num()?),
            _ => return unsupported(format!("style key {k}")),
        }
    }
    Ok(s)
}

fn line_config(v: &Val) -> Result<Option<LineConfig>, OpError> {
    match v {
        Val::Null | Val::Undefined => Ok(None),
        _ => Ok(Some(LineConfig { visible: v.field("visible").ok_or_else(|| OpError::Js("no visible".into()))?.bool()? })),
    }
}

pub fn construct(_env: &mut Env, cls: &str, args: &[Val]) -> Option<OpResult> {
    let a = |i| arg(args, i);
    let r = (|| -> OpResult {
        Ok(match cls {
            "Stave" => {
                let s = Stave::new(a(0).num()?, a(1).num()?, a(2).num()?, stave_options(&a(3))?);
                return Ok(Val::Stave(_env.vf.add_stave(s)));
            }
            "Barline" => detached(Barline::new(barline_type(&a(0))?)),
            "Clef" => detached(Clef::new(a(0).str()?, a(1).opt_str()?, a(2).opt_str()?)),
            "KeySignature" => detached(KeySignature::new(a(0).str()?, a(1).opt_str()?, string_list(&a(2))?)),
            "TimeSignature" => {
                let validate = match a(2) {
                    Val::Undefined => None,
                    v => Some(v.bool()?),
                };
                detached(TimeSignature::new(a(0).opt_str()?, a(1).opt_num()?, validate)?)
            }
            _ => return Err(OpError::Unsupported(String::new())),
        })
    })();
    match r {
        Err(OpError::Unsupported(s)) if s.is_empty() => None,
        r => Some(r),
    }
}

/// Runs `f` on the modifier with its stave (taken out of the stave's list, as `Stave` does).
pub(super) fn with_mod<R>(env: &mut Env, v: &Val, f: impl FnOnce(&mut StaveModifier, Option<&Stave>) -> R) -> Result<R, OpError> {
    match v {
        Val::StaveMod(s, i) => {
            let stave = &mut env.vf[*s];
            let mut mods = std::mem::take(&mut stave.modifiers);
            let r = f(&mut mods[*i], Some(stave));
            stave.modifiers = mods;
            Ok(r)
        }
        Val::DetachedStaveMod(rc) => {
            let mut b = rc.borrow_mut();
            Ok(f(b.as_mut().expect("detached modifier was moved"), None))
        }
        _ => unsupported("not a stave modifier"),
    }
}

/// Adds a detached modifier value to the stave and rebinds the variables naming it.
fn attach(env: &mut Env, s: StaveId, v: &Val, f: impl FnOnce(StaveModifier, &mut Stave)) -> Result<(), OpError> {
    let Val::DetachedStaveMod(rc) = v else { return unsupported("adding an attached modifier again") };
    let m = rc.borrow_mut().take().expect("detached modifier was moved");
    f(m, &mut env.vf[s]);
    let idx = env.vf[s].modifiers.len() - 1;
    env.rebind(rc, Val::StaveMod(s, idx));
    Ok(())
}

fn stave_call(env: &mut Env, s: StaveId, method: &str, args: &[Val]) -> OpResult {
    let a = |i| arg(args, i);
    let this = Val::Stave(s);
    let num = |v: f64| Ok(Val::Num(v));
    let ctx = &mut env.ctx;
    let stave = &mut env.vf[s];
    match method {
        "draw" => {
            stave.draw(ctx);
        }
        "format" => stave.format(),
        "getYForNote" => return num(stave.get_y_for_note(a(0).num()?)),
        "getYForLine" => return num(stave.get_y_for_line(a(0).num()?)),
        "getLineForY" => return num(stave.get_line_for_y(a(0).num()?)),
        "getYForTopText" => return num(stave.get_y_for_top_text(a(0).num()?)),
        "getYForBottomText" => return num(stave.get_y_for_bottom_text(a(0).num()?)),
        "getYForGlyphs" => return num(stave.get_y_for_glyphs()),
        "getTopLineTopY" => return num(stave.get_top_line_top_y()),
        "getBottomLineBottomY" => return num(stave.get_bottom_line_bottom_y()),
        "getBottomY" => return num(stave.get_bottom_y()),
        "getBottomLineY" => return num(stave.get_bottom_line_y()),
        "getNoteStartX" => return num(stave.get_note_start_x()),
        "getNoteEndX" => return num(stave.get_note_end_x()),
        "getTieStartX" => return num(stave.get_tie_start_x()),
        "getTieEndX" => return num(stave.get_tie_end_x()),
        "getX" => return num(stave.get_x()),
        "getWidth" => return num(stave.get_width()),
        "getHeight" => return num(stave.get_height()),
        "getNumLines" => return num(stave.get_num_lines()),
        "getSpacingBetweenLines" => return num(stave.get_spacing_between_lines()),
        "space" => return num(stave.space(a(0).num()?)),
        "getModifierXShift" => {
            let i = a(0).opt_num()?.unwrap_or(0.0);
            return num(stave.get_modifier_x_shift(i as usize));
        }
        "setNoteStartX" => {
            stave.set_note_start_x(a(0).num()?);
        }
        "setBegBarType" => {
            stave.set_beg_bar_type(barline_type(&a(0))?);
        }
        "setEndBarType" => {
            stave.set_end_bar_type(barline_type(&a(0))?);
        }
        "addClef" => {
            stave.add_clef(a(0).str()?, a(1).opt_str()?, a(2).opt_str()?, position(&a(3))?);
        }
        "addEndClef" => {
            stave.add_end_clef(a(0).str()?, a(1).opt_str()?, a(2).opt_str()?);
        }
        "setClef" => {
            stave.set_clef(a(0).str()?, a(1).opt_str()?, a(2).opt_str()?, position(&a(3))?);
        }
        "setEndClef" => {
            stave.set_end_clef(a(0).str()?, a(1).opt_str()?, a(2).opt_str()?);
        }
        "addTrebleGlyph" => {
            stave.add_treble_glyph();
        }
        "addKeySignature" => {
            stave.add_key_signature(a(0).str()?, a(1).opt_str()?, position(&a(2))?);
        }
        "setKeySignature" => {
            stave.set_key_signature(a(0).str()?, a(1).opt_str()?, position(&a(2))?);
        }
        "setEndKeySignature" => {
            stave.set_end_key_signature(a(0).str()?, a(1).opt_str()?);
        }
        "addTimeSignature" => {
            stave.add_time_signature(a(0).str()?, a(1).opt_num()?, position(&a(2))?)?;
        }
        "addEndTimeSignature" => {
            stave.add_end_time_signature(a(0).str()?, a(1).opt_num()?)?;
        }
        "setTimeSignature" => {
            stave.set_time_signature(a(0).str()?, a(1).opt_num()?, position(&a(2))?)?;
        }
        "setEndTimeSignature" => {
            stave.set_end_time_signature(a(0).str()?, a(1).opt_num()?)?;
        }
        "addModifier" => {
            let pos = position(&a(1))?;
            attach(env, s, &a(0), |m, st| {
                st.add_modifier(m, pos);
            })?;
        }
        "addEndModifier" => {
            attach(env, s, &a(0), |m, st| {
                st.add_end_modifier(m);
            })?;
        }
        "setNumLines" => {
            stave.set_num_lines(a(0).num()?);
        }
        "setWidth" => {
            stave.set_width(a(0).num()?);
        }
        "setX" => {
            stave.set_x(a(0).num()?);
        }
        "setY" => {
            stave.set_y(a(0).num()?);
        }
        "setMeasure" => {
            stave.set_measure(a(0).num()?);
        }
        "setStyle" => {
            stave.element.set_style(style(&a(0))?);
        }
        "setConfigForLine" => {
            let c = line_config(&a(1))?.ok_or_else(|| OpError::Js("missing line config".into()))?;
            stave.set_config_for_line(a(0).num()?, c)?;
        }
        "setConfigForLines" => {
            let Val::Arr(list) = a(0) else { return unsupported("setConfigForLines argument") };
            let configs = list.iter().map(line_config).collect::<Result<Vec<_>, _>>()?;
            stave.set_config_for_lines(&configs)?;
        }
        "getConfigForLines" => {
            let v = stave
                .get_config_for_lines()
                .iter()
                .map(|c| Val::Obj(vec![("visible".into(), Val::Bool(c.visible))]))
                .collect();
            return Ok(Val::Arr(v));
        }
        "drawVertical" => {
            let double = matches!(a(1), Val::Bool(true));
            stave.draw_vertical(ctx, a(0).num()?, double);
        }
        "drawVerticalFixed" => {
            let double = matches!(a(1), Val::Bool(true));
            stave.draw_vertical_fixed(ctx, a(0).num()?, double);
        }
        "drawVerticalBar" => stave.draw_vertical_bar(ctx, a(0).num()?),
        "drawVerticalBarFixed" => stave.draw_vertical_bar_fixed(ctx, a(0).num()?),
        "getBoundingBox" => {
            let b = stave.get_bounding_box();
            return Ok(Val::Obj(vec![
                ("x".into(), Val::Num(b.x)),
                ("y".into(), Val::Num(b.y)),
                ("w".into(), Val::Num(b.w)),
                ("h".into(), Val::Num(b.h)),
            ]));
        }
        "getModifiers" => {
            let cat = a(1);
            let list = stave.get_modifiers(position(&a(0))?, cat.opt_str()?);
            return Ok(Val::Arr(list.into_iter().map(|i| Val::StaveMod(s, i)).collect()));
        }
        "formatBegModifiers" => {
            let Val::Arr(list) = a(0) else { return unsupported("formatBegModifiers argument") };
            let ids = list
                .iter()
                .map(|v| match v {
                    Val::Stave(id) => Ok(*id),
                    _ => unsupported("formatBegModifiers: not a stave"),
                })
                .collect::<Result<Vec<_>, _>>()?;
            Stave::format_beg_modifiers(&mut env.vf, &ids);
        }
        _ => return unsupported(format!("Stave.{method}")),
    }
    Ok(this)
}

fn mod_call(env: &mut Env, this: &Val, method: &str, args: &[Val]) -> OpResult {
    let a = |i| arg(args, i);
    match method {
        "getPosition" => with_mod(env, this, |m, _| Val::Num(f64::from(m.get_position() as i32))),
        "setPosition" => {
            let p = position(&a(0))?.ok_or_else(|| OpError::Unsupported("setPosition(undefined)".into()))?;
            with_mod(env, this, |m, _| {
                m.set_position(p);
            })?;
            Ok(this.clone())
        }
        "getCategory" => with_mod(env, this, |m, _| Val::Str(m.get_category().to_string())),
        "getX" => with_mod(env, this, |m, _| Val::Num(m.get_x())),
        "setX" => {
            let x = a(0).num()?;
            with_mod(env, this, |m, _| {
                m.set_x(x);
            })?;
            Ok(this.clone())
        }
        "setWidth" => {
            let w = a(0).num()?;
            with_mod(env, this, |m, _| {
                m.set_width(w);
            })?;
            Ok(this.clone())
        }
        "setPadding" => {
            let p = a(0).num()?;
            with_mod(env, this, |m, _| {
                m.set_padding(p);
            })?;
            Ok(this.clone())
        }
        "getWidth" | "getPadding" => {
            let index = a(0).opt_num()?;
            with_mod(env, this, |m, st| -> OpResult {
                let needs = matches!(m.kind, StaveModifierKind::KeySignature(_));
                match st {
                    Some(st) => Ok(Val::Num(if method == "getWidth" { m.get_width(st) } else { m.get_padding(st, index) })),
                    // Without a stave: the base-class answers (only the key signature reads it).
                    None if !needs => Ok(Val::Num(if method == "getWidth" {
                        m.width
                    } else if index.is_some_and(|i| i < 2.0) {
                        0.0
                    } else {
                        m.padding
                    })),
                    None => Err(OpError::Js("Can't draw key signature without stave.".into())),
                }
            })?
        }
        "setStyle" => {
            let s = style(&a(0))?;
            with_mod(env, this, |m, _| {
                m.set_style(s);
            })?;
            Ok(this.clone())
        }
        "getType" => with_mod(env, this, |m, _| match &m.kind {
            StaveModifierKind::Barline(b) => Ok(Val::Num(f64::from(b.get_type() as i32))),
            StaveModifierKind::Clef(c) => Ok(Val::Str(c.type_.clone())),
            _ => unsupported("getType"),
        })?,
        "setType" => {
            let v = a(0);
            let (size, annotation) = (a(1), a(2));
            with_mod(env, this, |m, _| -> Result<(), OpError> {
                match &mut m.kind {
                    StaveModifierKind::Barline(_) => Barline::set_type(m, barline_type(&v)?),
                    StaveModifierKind::Clef(c) => {
                        c.set_type(v.str()?, size.opt_str()?, annotation.opt_str()?);
                    }
                    _ => return unsupported("setType"),
                }
                Ok(())
            })??;
            Ok(this.clone())
        }
        "addToStave" => {
            let Val::Stave(s) = a(0) else { return unsupported("addToStave argument") };
            let Val::DetachedStaveMod(rc) = this else { return unsupported("addToStave on an attached modifier") };
            let m = rc.borrow_mut().take().expect("detached modifier was moved");
            if !matches!(m.kind, StaveModifierKind::KeySignature(_)) {
                return unsupported("addToStave on a non key signature");
            }
            KeySignature::add_to_stave(m, &mut env.vf[s]);
            let idx = env.vf[s].modifiers.len() - 1;
            env.rebind(rc, Val::StaveMod(s, idx));
            Ok(this.clone())
        }
        "cancelKey" | "alterKey" | "setKeySig" => {
            let spec = a(0);
            let (b, c) = (a(1), a(2));
            with_mod(env, this, |m, _| -> Result<(), OpError> {
                let StaveModifierKind::KeySignature(k) = &mut m.kind else { return unsupported(method.to_string()) };
                match method {
                    "cancelKey" => {
                        k.cancel_key(spec.str()?);
                    }
                    "alterKey" => {
                        k.alter_key(string_list(&spec)?.unwrap_or_default());
                    }
                    _ => {
                        k.set_key_sig(spec.str()?, b.opt_str()?, string_list(&c)?);
                    }
                }
                Ok(())
            })??;
            Ok(this.clone())
        }
        "setTimeSig" | "parseTimeSpec" => {
            let spec = a(0);
            with_mod(env, this, |m, _| -> OpResult {
                let StaveModifierKind::TimeSignature(t) = &mut m.kind else { return unsupported(method.to_string()) };
                if method == "setTimeSig" {
                    t.set_time_sig(spec.str()?)?;
                } else {
                    t.parse_time_spec(spec.str()?)?;
                }
                Ok(Val::Undefined)
            })?
        }
        _ => unsupported(format!("StaveModifier.{method}")),
    }
}

pub fn call(env: &mut Env, this: &Val, method: &str, args: &[Val]) -> Option<OpResult> {
    match this {
        Val::Stave(s) => Some(stave_call(env, *s, method, args)),
        Val::StaveMod(..) | Val::DetachedStaveMod(_) => Some(mod_call(env, this, method, args)),
        _ => None,
    }
}

pub fn get(env: &mut Env, this: &Val, path: &str) -> Option<OpResult> {
    match this {
        Val::Stave(s) => {
            let st = &env.vf[*s];
            let o = &st.options;
            Some(Ok(match path {
                "x" => Val::Num(st.x),
                "y" => Val::Num(st.y),
                "width" => Val::Num(st.width),
                "height" => Val::Num(st.height),
                "start_x" => Val::Num(st.start_x),
                "end_x" => Val::Num(st.end_x),
                "formatted" => Val::Bool(st.formatted),
                "measure" => Val::Num(st.measure),
                "clef" => Val::Str(st.clef.clone()),
                "endClef" => st.end_clef.clone().map_or(Val::Undefined, Val::Str),
                "options.num_lines" => Val::Num(o.num_lines),
                "options.bottom_text_position" => Val::Num(o.bottom_text_position),
                "options.spacing_between_lines_px" => Val::Num(o.spacing_between_lines_px),
                "modifiers.length" => Val::Num(st.modifiers.len() as f64),
                _ => return Some(unsupported(format!("Stave.{path}"))),
            }))
        }
        Val::StaveMod(..) | Val::DetachedStaveMod(_) => Some(
            with_mod(env, this, |m, _| {
                Ok(match path {
                    "x" => Val::Num(m.x),
                    "width" => Val::Num(m.width),
                    "padding" => Val::Num(m.padding),
                    "hidden" => Val::Bool(m.hidden),
                    "position" => Val::Num(f64::from(m.position as i32)),
                    _ => return unsupported(format!("StaveModifier.{path}")),
                })
            })
            .and_then(|r| r),
        ),
        _ => None,
    }
}

pub fn set(env: &mut Env, this: &Val, path: &str, v: &Val) -> Option<Result<(), OpError>> {
    match this {
        Val::Stave(s) => {
            let st = &mut env.vf[*s];
            Some((|| {
                match path {
                    "clef" => st.clef = v.str()?.to_string(),
                    "options.line_config" => {
                        let Val::Arr(list) = v else { return unsupported("line_config") };
                        st.options.line_config = list
                            .iter()
                            .map(|c| line_config(c)?.ok_or_else(|| OpError::Js("null line config".into())))
                            .collect::<Result<_, _>>()?;
                    }
                    _ => return unsupported(format!("Stave.{path} (set)")),
                }
                Ok(())
            })())
        }
        Val::StaveMod(..) | Val::DetachedStaveMod(_) => Some(
            with_mod(env, this, |m, _| {
                match path {
                    "padding" => m.padding = v.num()?,
                    "hidden" => m.hidden = v.bool()?,
                    "x" => m.x = v.num()?,
                    _ => return unsupported(format!("StaveModifier.{path} (set)")),
                }
                Ok(())
            })
            .and_then(|r| r),
        ),
        _ => None,
    }
}

pub fn constant(path: &str) -> Option<Val> {
    let category = match path {
        "TimeSignature.CATEGORY" => Some(pauta_engrave::timesignature::TimeSignature::CATEGORY),
        "KeySignature.CATEGORY" => Some(pauta_engrave::keysignature::KeySignature::CATEGORY),
        "Clef.CATEGORY" => Some(pauta_engrave::clef::Clef::CATEGORY),
        "Barline.CATEGORY" => Some(pauta_engrave::stavebarline::Barline::CATEGORY),
        _ => None,
    };
    if let Some(c) = category {
        return Some(Val::Str(c.to_string()));
    }
    let (class, rest) = path.split_once('.')?;
    let v = match (class, rest) {
        ("Barline", t) => {
            use BarlineType::*;
            let t = match t.strip_prefix("type.")? {
                "SINGLE" => Single,
                "DOUBLE" => Double,
                "END" => End,
                "REPEAT_BEGIN" => RepeatBegin,
                "REPEAT_END" => RepeatEnd,
                "REPEAT_BOTH" => RepeatBoth,
                "NONE" => None,
                "DOUBLE_HEAVY" => DoubleHeavy,
                _ => return Option::None,
            };
            t as i32
        }
        ("StaveModifier" | "Modifier", p) => {
            use Position::*;
            let p = match p.strip_prefix("Position.")? {
                "LEFT" => Left,
                "RIGHT" => Right,
                "ABOVE" => Above,
                "BELOW" => Below,
                "BEGIN" if class == "StaveModifier" => Begin,
                "END" if class == "StaveModifier" => End,
                _ => return None,
            };
            p as i32
        }
        ("TextNote", j) => match j.strip_prefix("Justification.")? {
            "LEFT" => Justification::Left as i32,
            "CENTER" => Justification::Center as i32,
            "RIGHT" => Justification::Right as i32,
            _ => return None,
        },
        _ => return None,
    };
    Some(Val::Num(f64::from(v)))
}
