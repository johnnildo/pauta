//! Ops on the other stave modifiers (`Repetition`, `StaveSection`, `StaveTempo`, `StaveText`,
//! `Volta`), the `Stave` methods that create them, `StaveConnector`, `MultiMeasureRest` and
//! `TabStave`. Listed before `stave_ops`, whose handlers claim every stave and modifier method.

use std::any::Any;
use std::cell::RefCell;
use std::rc::Rc;

use pauta_engrave::multimeasurerest::{MultiMeasureRest, MultiMeasureRestRenderOptions};
use pauta_engrave::staveconnector::{ConnectorTextOptions, ConnectorType, StaveConnector};
use pauta_engrave::stavemodifier::{Position, StaveModifier, StaveModifierKind};
use pauta_engrave::staverepetition::{Repetition, RepetitionType};
use pauta_engrave::stavesection::StaveSection;
use pauta_engrave::stavetempo::{StaveTempo, Tempo};
use pauta_engrave::stavetext::{StaveText, StaveTextOptions};
use pauta_engrave::stavevolta::{Volta, VoltaType};
use pauta_engrave::tabstave::TabStave;
use pauta_engrave::textnote::Justification;
use pauta_engrave::vex::js_number_to_string;
use pauta_engrave::vf::StaveId;

use super::stave_ops::{merge_stave_options, with_mod};
use super::{Env, OpError, OpResult, Val, unsupported};

fn arg(args: &[Val], i: usize) -> Val {
    args.get(i).cloned().unwrap_or(Val::Undefined)
}

fn detached(m: StaveModifier) -> Val {
    Val::DetachedStaveMod(Rc::new(RefCell::new(Some(m))))
}

fn host<T: Any>(class: &'static str, v: T) -> Val {
    Val::Host(class, Rc::new(RefCell::new(Box::new(v))))
}

/// `'' + v`: what JS makes of a text argument.
fn text(v: &Val) -> Result<String, OpError> {
    match v {
        Val::Str(s) => Ok(s.clone()),
        Val::Num(n) => Ok(js_number_to_string(*n)),
        Val::Undefined => Ok("undefined".into()),
        _ => unsupported(format!("text argument {}", v.describe())),
    }
}

fn enum_arg<T>(v: &Val, what: &str, from: fn(f64) -> Option<T>) -> Result<T, OpError> {
    let n = v.num()?;
    from(n).ok_or_else(|| OpError::Unsupported(format!("{what} {n}")))
}

fn position(v: &Val) -> Result<Position, OpError> {
    enum_arg(v, "position", Position::from_value)
}

fn stave_id(v: &Val) -> Result<StaveId, OpError> {
    match v {
        Val::Stave(s) => Ok(*s),
        _ => unsupported(format!("expected a stave, got {}", v.describe())),
    }
}

fn tempo(v: &Val) -> Result<Tempo, OpError> {
    let Val::Obj(kv) = v else { return unsupported("tempo object") };
    let mut t = Tempo::default();
    for (k, v) in kv {
        match (k.as_str(), v) {
            (_, Val::Undefined) => {}
            ("name", _) => t.name = Some(text(v)?),
            ("duration", _) => t.duration = Some(text(v)?),
            ("dots", Val::Bool(b)) => t.dots = f64::from(u8::from(*b)),
            ("dots", _) => t.dots = v.num()?,
            ("bpm", _) => t.bpm = Some(v.num()?),
            // Not read by stavetempo.js (the test passes `note` instead of `duration`).
            ("note", _) => {}
            _ => return unsupported(format!("tempo key {k}")),
        }
    }
    Ok(t)
}

fn text_options(v: &Val) -> Result<StaveTextOptions, OpError> {
    let mut o = StaveTextOptions::default();
    let Val::Obj(kv) = v else {
        return if matches!(v, Val::Undefined | Val::Null) { Ok(o) } else { unsupported("stave text options") };
    };
    for (k, v) in kv {
        match k.as_str() {
            "shift_x" => o.shift_x = v.num()?,
            "shift_y" => o.shift_y = v.num()?,
            "justification" => o.justification = enum_arg(v, "justification", Justification::from_value)?,
            _ => return unsupported(format!("stave text option {k}")),
        }
    }
    Ok(o)
}

fn connector_text_options(v: &Val) -> Result<ConnectorTextOptions, OpError> {
    let mut o = ConnectorTextOptions::default();
    let Val::Obj(kv) = v else {
        return if matches!(v, Val::Undefined | Val::Null) { Ok(o) } else { unsupported("connector text options") };
    };
    for (k, v) in kv {
        match k.as_str() {
            "shift_x" => o.shift_x = v.num()?,
            "shift_y" => o.shift_y = v.num()?,
            _ => return unsupported(format!("connector text option {k}")),
        }
    }
    Ok(o)
}

/// The keys of a `{ family, size, weight }` object that `setFont` merges.
type FontParts = (Option<String>, Option<f64>, Option<String>);

fn font_parts(v: &Val) -> Result<FontParts, OpError> {
    let Val::Obj(kv) = v else { return unsupported("font object") };
    let (mut family, mut size, mut weight) = (None, None, None);
    for (k, v) in kv {
        match k.as_str() {
            "family" => family = Some(v.str()?.to_string()),
            "size" => size = Some(v.num()?),
            "weight" => weight = Some(v.str()?.to_string()),
            _ => return unsupported(format!("font key {k}")),
        }
    }
    Ok((family, size, weight))
}

fn multi_rest_options(v: &Val) -> Result<MultiMeasureRestRenderOptions, OpError> {
    let mut o = MultiMeasureRestRenderOptions::default();
    let Val::Obj(kv) = v else {
        return if matches!(v, Val::Undefined | Val::Null) { Ok(o) } else { unsupported("multi-measure rest options") };
    };
    for (k, v) in kv {
        match k.as_str() {
            "show_number" => o.show_number = v.bool()?,
            "number_line" => o.number_line = v.num()?,
            "number_glyph_point" => o.number_glyph_point = v.num()?,
            "padding_left" => o.padding_left = v.num()?,
            "padding_right" => o.padding_right = v.num()?,
            "line" => o.line = v.num()?,
            "spacing_between_lines_px" => o.spacing_between_lines_px = v.num()?,
            "line_thickness" => o.line_thickness = v.num()?,
            "serif_thickness" => o.serif_thickness = v.num()?,
            "use_symbols" => o.use_symbols = v.bool()?,
            "symbol_spacing" => o.symbol_spacing = v.num()?,
            "semibrave_rest_glyph_scale" => o.semibrave_rest_glyph_scale = v.num()?,
            _ => return unsupported(format!("multi-measure rest option {k}")),
        }
    }
    Ok(o)
}

fn constant_value(path: &str) -> Option<f64> {
    let (class, rest) = path.split_once('.')?;
    let t = rest.strip_prefix("type.")?;
    let v = match class {
        "Repetition" => {
            use RepetitionType::*;
            (match t {
                "NONE" => None,
                "CODA_LEFT" => CodaLeft,
                "CODA_RIGHT" => CodaRight,
                "SEGNO_LEFT" => SegnoLeft,
                "SEGNO_RIGHT" => SegnoRight,
                "DC" => Dc,
                "DC_AL_CODA" => DcAlCoda,
                "DC_AL_FINE" => DcAlFine,
                "DS" => Ds,
                "DS_AL_CODA" => DsAlCoda,
                "DS_AL_FINE" => DsAlFine,
                "FINE" => Fine,
                "TO_CODA" => ToCoda,
                _ => return Option::None,
            }) as i32
        }
        "Volta" => {
            use VoltaType::*;
            (match t {
                "NONE" => None,
                "BEGIN" => Begin,
                "MID" => Mid,
                "END" => End,
                "BEGIN_END" => BeginEnd,
                _ => return Option::None,
            }) as i32
        }
        "StaveConnector" => {
            use ConnectorType::*;
            (match t {
                "SINGLE_RIGHT" => SingleRight,
                "SINGLE_LEFT" | "SINGLE" => SingleLeft,
                "DOUBLE" => Double,
                "BRACE" => Brace,
                "BRACKET" => Bracket,
                "BOLD_DOUBLE_LEFT" => BoldDoubleLeft,
                "BOLD_DOUBLE_RIGHT" => BoldDoubleRight,
                "THIN_DOUBLE" => ThinDouble,
                "NONE" => None,
                _ => return Option::None,
            }) as i32
        }
        _ => return None,
    };
    Some(f64::from(v))
}

pub fn constant(path: &str) -> Option<Val> {
    constant_value(path).map(Val::Num)
}

pub fn construct(env: &mut Env, cls: &str, args: &[Val]) -> Option<OpResult> {
    let a = |i| arg(args, i);
    let r = (|| -> OpResult {
        Ok(match cls {
            "Repetition" => {
                detached(Repetition::new(enum_arg(&a(0), "repetition type", RepetitionType::from_value)?, a(1).num()?, a(2).num()?))
            }
            "Volta" => detached(Volta::new(
                enum_arg(&a(0), "volta type", VoltaType::from_value)?,
                &text(&a(1))?,
                a(2).num()?,
                a(3).num()?,
            )),
            "StaveSection" => detached(StaveSection::new(&text(&a(0))?, a(1).num()?, a(2).num()?)),
            "StaveTempo" => detached(StaveTempo::new(tempo(&a(0))?, a(1).num()?, a(2).num()?)),
            "StaveText" => detached(StaveText::new(&text(&a(0))?, position(&a(1))?, text_options(&a(2))?)),
            "StaveConnector" => host("StaveConnector", StaveConnector::new(stave_id(&a(0))?, stave_id(&a(1))?)),
            "MultiMeasureRest" => host("MultiMeasureRest", MultiMeasureRest::new(a(0).num()?, multi_rest_options(&a(1))?)),
            "TabStave" => {
                let o = merge_stave_options(TabStave::default_options(), &a(3))?;
                let s = TabStave::new(a(0).num()?, a(1).num()?, a(2).num()?, o);
                Val::Stave(env.vf.add_stave(s))
            }
            _ => return Err(OpError::Unsupported(String::new())),
        })
    })();
    match r {
        Err(OpError::Unsupported(s)) if s.is_empty() => None,
        r => Some(r),
    }
}

fn stave_call(env: &mut Env, s: StaveId, method: &str, args: &[Val]) -> Option<OpResult> {
    let a = |i| arg(args, i);
    let r = (|| -> Result<(), OpError> {
        let stave = &mut env.vf[s];
        match method {
            "setRepetitionTypeLeft" | "setRepetitionTypeRight" => {
                let t = enum_arg(&a(0), "repetition type", RepetitionType::from_value)?;
                if method == "setRepetitionTypeLeft" {
                    stave.set_repetition_type_left(t, a(1).num()?);
                } else {
                    stave.set_repetition_type_right(t, a(1).num()?);
                }
            }
            "setVoltaType" => {
                let t = enum_arg(&a(0), "volta type", VoltaType::from_value)?;
                stave.set_volta_type(t, &text(&a(1))?, a(2).num()?);
            }
            "setSection" => {
                stave.set_section(&text(&a(0))?, a(1).num()?, a(2).opt_num()?, a(3).opt_num()?);
            }
            "setTempo" => {
                stave.set_tempo(tempo(&a(0))?, a(1).num()?);
            }
            "setText" => {
                stave.set_text(&text(&a(0))?, position(&a(1))?, text_options(&a(2))?);
            }
            "addTabGlyph" if stave.tab => {
                TabStave::add_tab_glyph(stave);
            }
            _ => return Err(OpError::Unsupported(String::new())),
        }
        Ok(())
    })();
    match r {
        Err(OpError::Unsupported(m)) if m.is_empty() => None,
        r => Some(r.map(|()| Val::Stave(s))),
    }
}

fn is_mine(kind: &StaveModifierKind) -> bool {
    matches!(
        kind,
        StaveModifierKind::Repetition(_)
            | StaveModifierKind::StaveSection(_)
            | StaveModifierKind::StaveTempo(_)
            | StaveModifierKind::StaveText(_)
            | StaveModifierKind::Volta(_)
    )
}

fn mod_kind_is_mine(env: &mut Env, this: &Val) -> bool {
    with_mod(env, this, |m, _| is_mine(&m.kind)).unwrap_or(false)
}

fn mod_call(env: &mut Env, this: &Val, method: &str, args: &[Val]) -> Option<OpResult> {
    if !mod_kind_is_mine(env, this) {
        return None;
    }
    let a = |i| arg(args, i);
    let v0 = a(0);
    let r = with_mod(env, this, |m, _| -> Result<(), OpError> {
        match (&mut m.kind, method) {
            (StaveModifierKind::Repetition(r), "setShiftX") => {
                r.set_shift_x(v0.num()?);
            }
            (StaveModifierKind::Repetition(r), "setShiftY") => {
                r.set_shift_y(v0.num()?);
            }
            (StaveModifierKind::StaveSection(s), "setShiftX") => {
                s.set_shift_x(v0.num()?);
            }
            (StaveModifierKind::StaveSection(s), "setShiftY") => {
                s.set_shift_y(v0.num()?);
            }
            (StaveModifierKind::StaveSection(s), "setStaveSection") => {
                s.set_stave_section(&text(&v0)?);
            }
            (StaveModifierKind::StaveTempo(t), "setShiftX") => {
                t.set_shift_x(v0.num()?);
            }
            (StaveModifierKind::StaveTempo(t), "setShiftY") => {
                t.set_shift_y(v0.num()?);
            }
            (StaveModifierKind::StaveTempo(t), "setTempo") => {
                t.set_tempo(tempo(&v0)?);
            }
            (StaveModifierKind::StaveText(t), "setShiftX") => {
                t.set_shift_x(v0.num()?);
            }
            (StaveModifierKind::StaveText(t), "setShiftY") => {
                t.set_shift_y(v0.num()?);
            }
            (StaveModifierKind::StaveText(t), "setStaveText") => {
                t.set_stave_text(&text(&v0)?);
            }
            (StaveModifierKind::StaveText(t), "setText") => t.set_text(&text(&v0)?),
            (StaveModifierKind::StaveText(t), "setFont") => {
                let (family, size, weight) = font_parts(&v0)?;
                t.set_font(family.as_deref(), size, weight.as_deref());
            }
            (StaveModifierKind::Volta(v), "setShiftY") => {
                v.set_shift_y(v0.num()?);
            }
            _ => return Err(OpError::Unsupported(String::new())),
        }
        Ok(())
    });
    match r {
        Ok(Err(OpError::Unsupported(m))) if m.is_empty() => None,
        Ok(r) => Some(r.map(|()| this.clone())),
        Err(e) => Some(Err(e)),
    }
}

fn with_host<T: 'static, R>(v: &Val, f: impl FnOnce(&mut T) -> R) -> Option<R> {
    let Val::Host(_, rc) = v else { return None };
    let mut b = rc.borrow_mut();
    b.downcast_mut::<T>().map(f)
}

fn connector_call(env: &mut Env, this: &Val, method: &str, args: &[Val]) -> Option<OpResult> {
    let Val::Host("StaveConnector", rc) = this else { return None };
    let a = |i| arg(args, i);
    let r = (|| -> Result<(), OpError> {
        let mut b = rc.borrow_mut();
        let c = b.downcast_mut::<StaveConnector>().expect("a StaveConnector");
        match method {
            "setType" => match a(0) {
                Val::Str(s) => {
                    c.set_type_string(&s);
                }
                v => {
                    c.set_type_value(v.num()?);
                }
            },
            "setText" => {
                c.set_text(&text(&a(0))?, connector_text_options(&a(1))?);
            }
            "setFont" => {
                let (family, size, weight) = font_parts(&a(0))?;
                c.set_font(family.as_deref(), size, weight.as_deref());
            }
            "setXShift" => {
                c.set_x_shift(a(0).num()?);
            }
            "draw" => c.draw(&env.vf, &mut env.ctx),
            _ => return unsupported(format!("StaveConnector.{method}")),
        }
        Ok(())
    })();
    Some(r.map(|()| this.clone()))
}

fn multi_rest_call(env: &mut Env, this: &Val, method: &str, args: &[Val]) -> Option<OpResult> {
    let Val::Host("MultiMeasureRest", rc) = this else { return None };
    let a = |i| arg(args, i);
    let r = (|| -> OpResult {
        let mut b = rc.borrow_mut();
        let m = b.downcast_mut::<MultiMeasureRest>().expect("a MultiMeasureRest");
        match method {
            "setStave" => {
                m.set_stave(stave_id(&a(0))?);
            }
            "draw" => m.draw(&mut env.vf, &mut env.ctx),
            "getXs" => {
                let xs = m.get_xs();
                return Ok(Val::Obj(vec![("left".into(), Val::Num(xs.left)), ("right".into(), Val::Num(xs.right))]));
            }
            "getStave" => return Ok(m.get_stave().map_or(Val::Undefined, Val::Stave)),
            _ => return unsupported(format!("MultiMeasureRest.{method}")),
        }
        Ok(this.clone())
    })();
    Some(r)
}

pub fn call(env: &mut Env, this: &Val, method: &str, args: &[Val]) -> Option<OpResult> {
    match this {
        Val::Stave(s) => stave_call(env, *s, method, args),
        Val::StaveMod(..) | Val::DetachedStaveMod(_) => mod_call(env, this, method, args),
        Val::Host("StaveConnector", _) => connector_call(env, this, method, args),
        Val::Host("MultiMeasureRest", _) => multi_rest_call(env, this, method, args),
        _ => None,
    }
}

pub fn get(env: &mut Env, this: &Val, path: &str) -> Option<OpResult> {
    match this {
        Val::StaveMod(..) | Val::DetachedStaveMod(_) => {
            if !mod_kind_is_mine(env, this) {
                return None;
            }
            let r = with_mod(env, this, |m, _| -> Option<Val> {
                let n = |v: f64| Some(Val::Num(v));
                match (&m.kind, path) {
                    (StaveModifierKind::Repetition(r), "x_shift") => n(r.x_shift),
                    (StaveModifierKind::Repetition(r), "y_shift") => n(r.y_shift),
                    (StaveModifierKind::Repetition(r), "symbol_type") => n(f64::from(r.symbol_type as i32)),
                    (StaveModifierKind::Repetition(r), "xShiftAsPercentOfStaveWidth") => {
                        Some(r.x_shift_as_percent_of_stave_width.map_or(Val::Undefined, Val::Num))
                    }
                    (StaveModifierKind::Volta(v), "y_shift") => n(v.y_shift),
                    (StaveModifierKind::Volta(v), "volta") => n(f64::from(v.volta as i32)),
                    (StaveModifierKind::Volta(v), "number") => Some(Val::Str(v.number.clone())),
                    (StaveModifierKind::StaveSection(s), "shift_y") => n(s.shift_y),
                    (StaveModifierKind::StaveSection(s), "font.size") => n(s.font.size),
                    (StaveModifierKind::StaveSection(s), "section") => Some(Val::Str(s.section.clone())),
                    (StaveModifierKind::StaveTempo(t), "shift_x") => n(t.shift_x),
                    (StaveModifierKind::StaveTempo(t), "shift_y") => n(t.shift_y),
                    (StaveModifierKind::StaveTempo(t), "render_options.glyph_font_scale") => {
                        n(t.render_options.glyph_font_scale)
                    }
                    (StaveModifierKind::StaveText(t), "text") => Some(Val::Str(t.text.clone())),
                    (StaveModifierKind::StaveText(t), "font.size") => n(t.font.size),
                    _ => None,
                }
            });
            match r {
                Ok(Some(v)) => Some(Ok(v)),
                Ok(None) => None,
                Err(e) => Some(Err(e)),
            }
        }
        Val::Host("StaveConnector", _) => with_host(this, |c: &mut StaveConnector| -> OpResult {
            Ok(match path {
                "x_shift" => Val::Num(c.x_shift),
                "thickness" => Val::Num(c.thickness),
                "width" => Val::Num(c.width),
                "type" => Val::Num(f64::from(c.type_ as i32)),
                "texts.length" => Val::Num(c.texts.len() as f64),
                "top_stave" => Val::Stave(c.top_stave),
                "bottom_stave" => Val::Stave(c.bottom_stave),
                _ => return unsupported(format!("StaveConnector.{path}")),
            })
        }),
        Val::Host("MultiMeasureRest", _) => with_host(this, |m: &mut MultiMeasureRest| -> OpResult {
            Ok(match path {
                "xs.left" => Val::Num(m.xs.left),
                "xs.right" => Val::Num(m.xs.right),
                "number_of_measures" => Val::Num(m.number_of_measures),
                _ => return unsupported(format!("MultiMeasureRest.{path}")),
            })
        }),
        _ => None,
    }
}

pub fn set(env: &mut Env, this: &Val, path: &str, v: &Val) -> Option<Result<(), OpError>> {
    match this {
        Val::StaveMod(..) | Val::DetachedStaveMod(_) => {
            if !mod_kind_is_mine(env, this) {
                return None;
            }
            let r = with_mod(env, this, |m, _| -> Option<Result<(), OpError>> {
                let num = || v.num();
                Some((|| {
                    match (&mut m.kind, path) {
                        (StaveModifierKind::Repetition(r), "xShiftAsPercentOfStaveWidth") => {
                            r.x_shift_as_percent_of_stave_width = v.opt_num()?;
                        }
                        (StaveModifierKind::Repetition(r), "x_shift") => r.x_shift = num()?,
                        (StaveModifierKind::Repetition(r), "y_shift") => r.y_shift = num()?,
                        (StaveModifierKind::Repetition(r), "font.size") => r.font.size = num()?,
                        (StaveModifierKind::Volta(vo), "y_shift") => vo.y_shift = num()?,
                        (StaveModifierKind::Volta(vo), "font.size") => vo.font.size = num()?,
                        (StaveModifierKind::StaveSection(s), "shift_y") => s.shift_y = num()?,
                        (StaveModifierKind::StaveSection(s), "font.size") => s.font.size = num()?,
                        (StaveModifierKind::StaveTempo(t), "shift_x") => t.shift_x = num()?,
                        (StaveModifierKind::StaveTempo(t), "shift_y") => t.shift_y = num()?,
                        (StaveModifierKind::StaveTempo(t), "font.size") => t.font.size = num()?,
                        (StaveModifierKind::StaveTempo(t), "render_options.glyph_font_scale") => {
                            t.render_options.glyph_font_scale = num()?;
                        }
                        (StaveModifierKind::StaveText(t), "font.size") => t.font.size = num()?,
                        (StaveModifierKind::StaveText(t), "font.family") => t.font.family = v.str()?.to_string(),
                        (StaveModifierKind::StaveText(t), "font.weight") => t.font.weight = v.str()?.to_string(),
                        _ => return Err(OpError::Unsupported(String::new())),
                    }
                    Ok(())
                })())
            });
            match r {
                Ok(Some(Err(OpError::Unsupported(m)))) if m.is_empty() => None,
                Ok(r) => r,
                Err(e) => Some(Err(e)),
            }
        }
        Val::Host("StaveConnector", _) => with_host(this, |c: &mut StaveConnector| -> Result<(), OpError> {
            match path {
                "x_shift" => c.x_shift = v.num()?,
                "thickness" => c.thickness = v.num()?,
                "width" => c.width = v.num()?,
                "font.size" => c.font.size = v.num()?,
                _ => return unsupported(format!("StaveConnector.{path} (set)")),
            }
            Ok(())
        }),
        Val::Host("MultiMeasureRest", _) => with_host(this, |m: &mut MultiMeasureRest| -> Result<(), OpError> {
            match path {
                "render_options.number_line" => m.render_options.number_line = v.num()?,
                "render_options.line" => m.render_options.line = v.num()?,
                _ => return unsupported(format!("MultiMeasureRest.{path} (set)")),
            }
            Ok(())
        }),
        _ => None,
    }
}
