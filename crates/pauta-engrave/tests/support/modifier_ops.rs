//! Ops on the note modifiers `Articulation`, `Ornament`, `Annotation`, `Tremolo`,
//! `StringNumber`, `FretHandFinger` and `Stroke`. Methods every modifier has (`setPosition`,
//! `getWidth`, `draw`, ...) are in `note_ops`; these handlers return `None` for them.

use pauta_engrave::annotation::{Annotation, Justify, VerticalJustify};
use pauta_engrave::articulation::Articulation;
use pauta_engrave::frethandfinger::FretHandFinger;
use pauta_engrave::modifier::ModifierKind;
use pauta_engrave::ornament::Ornament;
use pauta_engrave::renderer::LineEndType;
use pauta_engrave::stringnumber::StringNumber;
use pauta_engrave::strokes::{Stroke, StrokeOptions, StrokeType};
use pauta_engrave::tremolo::Tremolo;
use pauta_engrave::vex::js_number_to_string;
use pauta_engrave::vf::ModifierId;

use super::{Env, OpError, OpResult, Val, unsupported};

fn arg(args: &[Val], i: usize) -> Val {
    args.get(i).cloned().unwrap_or(Val::Undefined)
}

/// `'' + v` for the number/text arguments of StringNumber and FretHandFinger.
fn text(v: &Val) -> Result<String, OpError> {
    match v {
        Val::Str(s) => Ok(s.clone()),
        Val::Num(n) => Ok(js_number_to_string(*n)),
        _ => unsupported(format!("expected a string or number, got {}", v.describe())),
    }
}

fn stroke_options(v: &Val) -> Result<StrokeOptions, OpError> {
    match v {
        Val::Undefined | Val::Null => Ok(StrokeOptions::default()),
        Val::Obj(kv) => {
            let mut o = StrokeOptions::default();
            for (k, v) in kv {
                match k.as_str() {
                    "all_voices" => o.all_voices = Some(v.bool()?),
                    _ => return unsupported(format!("stroke option {k}")),
                }
            }
            Ok(o)
        }
        _ => unsupported("stroke options"),
    }
}

pub fn construct(env: &mut Env, cls: &str, args: &[Val]) -> Option<OpResult> {
    let a = |i| arg(args, i);
    let r = (|| -> OpResult {
        let m = match cls {
            "Articulation" => Articulation::new(a(0).str()?)?,
            "Ornament" => Ornament::new(a(0).str()?)?,
            "Annotation" => Annotation::new(&text(&a(0))?),
            "Tremolo" => Tremolo::new(a(0).num()?),
            "StringNumber" => StringNumber::new(&text(&a(0))?),
            "FretHandFinger" => FretHandFinger::new(&text(&a(0))?),
            "Stroke" => {
                let t = a(0).num()?;
                let Some(t) = StrokeType::from_value(t) else { return unsupported(format!("stroke type {t}")) };
                Stroke::new(t, stroke_options(&a(1))?)
            }
            _ => return Err(OpError::Unsupported(String::new())),
        };
        Ok(Val::Modifier(env.vf.add_modifier(m)))
    })();
    match r {
        Err(OpError::Unsupported(s)) if s.is_empty() => None,
        r => Some(r),
    }
}

fn kind_name(k: &ModifierKind) -> &'static str {
    match k {
        ModifierKind::Articulation(_) => "Articulation",
        ModifierKind::Ornament(_) => "Ornament",
        ModifierKind::Annotation(_) => "Annotation",
        ModifierKind::Tremolo(_) => "Tremolo",
        ModifierKind::StringNumber(_) => "StringNumber",
        ModifierKind::FretHandFinger(_) => "FretHandFinger",
        ModifierKind::Stroke(_) => "Stroke",
        _ => "",
    }
}

fn modifier_call(env: &mut Env, id: ModifierId, method: &str, args: &[Val]) -> Option<OpResult> {
    let a = |i| arg(args, i);
    let vf = &mut env.vf;
    let m = &mut vf[id];
    let r = (|| -> Result<(), OpError> {
        match (kind_name(&m.kind), method) {
            ("Ornament", "setDelayed") => Ornament::set_delayed(m, a(0).bool()?),
            ("Ornament", "setUpperAccidental") => Ornament::set_upper_accidental(m, a(0).str()?)?,
            ("Ornament", "setLowerAccidental") => Ornament::set_lower_accidental(m, a(0).str()?)?,
            ("Annotation", "setFont") => {
                let weight = a(2).opt_str()?.map(str::to_string);
                Annotation::set_font(m, a(0).str()?, a(1).num()?, weight.as_deref());
            }
            ("Annotation", "setVerticalJustification") => match a(0) {
                Val::Str(s) => Annotation::set_vertical_justification_str(m, &s),
                v => {
                    let n = v.num()?;
                    let j = [VerticalJustify::Top, VerticalJustify::Center, VerticalJustify::Bottom, VerticalJustify::CenterStem]
                        .into_iter()
                        .find(|&j| f64::from(j as i32) == n);
                    Annotation::set_vertical_justification(m, j.unwrap_or(VerticalJustify::CenterStem));
                }
            },
            ("Annotation", "setJustification") => match a(0) {
                Val::Str(s) => Annotation::set_justification_str(m, &s),
                v => {
                    let n = v.num()?;
                    let j = [Justify::Left, Justify::Center, Justify::Right, Justify::CenterStem]
                        .into_iter()
                        .find(|&j| f64::from(j as i32) == n);
                    Annotation::set_justification(m, j.unwrap_or(Justify::CenterStem));
                }
            },
            ("StringNumber", "setLineEndType") => {
                if let Some(t) = LineEndType::from_value(a(0).num()?) {
                    StringNumber::set_line_end_type(m, t);
                }
            }
            ("StringNumber", "setStringNumber") => StringNumber::set_string_number(m, &text(&a(0))?),
            ("StringNumber", "setOffsetX") => StringNumber::set_offset_x(m, a(0).num()?),
            ("StringNumber", "setOffsetY") => StringNumber::set_offset_y(m, a(0).num()?),
            ("StringNumber", "setDashed") => StringNumber::set_dashed(m, a(0).bool()?),
            ("StringNumber", "setLastNote") => match a(0) {
                Val::Note(n) => StringNumber::set_last_note(m, Some(n)),
                Val::Null | Val::Undefined => StringNumber::set_last_note(m, None),
                _ => return unsupported("setLastNote argument"),
            },
            ("FretHandFinger", "setFretHandFinger") => FretHandFinger::set_fret_hand_finger(m, &text(&a(0))?),
            ("FretHandFinger", "setOffsetX") => FretHandFinger::set_offset_x(m, a(0).num()?),
            ("FretHandFinger", "setOffsetY") => FretHandFinger::set_offset_y(m, a(0).num()?),
            ("Stroke", "addEndNote") => match a(0) {
                Val::Note(n) => Stroke::add_end_note(m, n),
                _ => return unsupported("addEndNote argument"),
            },
            _ => return Err(OpError::Unsupported(String::new())),
        }
        Ok(())
    })();
    match r {
        Ok(()) => Some(Ok(Val::Modifier(id))),
        Err(OpError::Unsupported(s)) if s.is_empty() => None,
        Err(e) => Some(Err(e)),
    }
}

pub fn call(env: &mut Env, this: &Val, method: &str, args: &[Val]) -> Option<OpResult> {
    match this {
        Val::Modifier(id) => modifier_call(env, *id, method, args),
        _ => None,
    }
}

pub fn get(env: &mut Env, this: &Val, path: &str) -> Option<OpResult> {
    if let (Val::Note(n), "modifierContext") = (this, path) {
        return Some(Ok(env.vf[*n].modifier_context.map_or(Val::Null, Val::ModifierContext)));
    }
    let Val::Modifier(id) = this else { return None };
    let m = &env.vf[*id];
    let v = match (&m.kind, path) {
        (_, "text_line") => Val::Num(m.text_line),
        (ModifierKind::Ornament(o), "delayXShift") => o.delay_x_shift.map_or(Val::Undefined, Val::Num),
        (ModifierKind::Tremolo(t), "y_spacing") => Val::Num(t.y_spacing),
        (ModifierKind::Annotation(a), "justification") => Val::Num(f64::from(a.justification as i32)),
        (ModifierKind::Annotation(a), "vert_justification") => Val::Num(f64::from(a.vert_justification as i32)),
        _ => return None,
    };
    Some(Ok(v))
}

pub fn set(env: &mut Env, this: &Val, path: &str, v: &Val) -> Option<Result<(), OpError>> {
    let Val::Modifier(id) = this else { return None };
    let m = &mut env.vf[*id];
    let r = (|| -> Result<(), OpError> {
        match (&mut m.kind, path) {
            (ModifierKind::Articulation(a), "breathMarkDistance") => a.breath_mark_distance = v.num()?,
            (ModifierKind::Tremolo(t), "extra_stroke_scale") => t.extra_stroke_scale = v.num()?,
            (ModifierKind::Tremolo(t), "y_spacing_scale") => t.y_spacing_scale = v.num()?,
            (ModifierKind::StringNumber(s), "radius") => s.radius = v.num()?,
            _ => return Err(OpError::Unsupported(String::new())),
        }
        Ok(())
    })();
    match r {
        Err(OpError::Unsupported(s)) if s.is_empty() => None,
        r => Some(r),
    }
}

pub fn constant(path: &str) -> Option<Val> {
    let (class, rest) = path.split_once('.')?;
    let v = match (class, rest) {
        ("Stroke", t) => (match t.strip_prefix("Type.")? {
            "BRUSH_DOWN" => StrokeType::BrushDown,
            "BRUSH_UP" => StrokeType::BrushUp,
            "ROLL_DOWN" => StrokeType::RollDown,
            "ROLL_UP" => StrokeType::RollUp,
            "RASQUEDO_DOWN" => StrokeType::RasquedoDown,
            "RASQUEDO_UP" => StrokeType::RasquedoUp,
            "ARPEGGIO_DIRECTIONLESS" => StrokeType::ArpeggioDirectionless,
            _ => return None,
        }) as i32,
        ("Annotation", t) => {
            if let Some(j) = t.strip_prefix("Justify.") {
                (match j {
                    "LEFT" => Justify::Left,
                    "CENTER" => Justify::Center,
                    "RIGHT" => Justify::Right,
                    "CENTER_STEM" => Justify::CenterStem,
                    _ => return None,
                }) as i32
            } else {
                (match t.strip_prefix("VerticalJustify.")? {
                    "TOP" => VerticalJustify::Top,
                    "CENTER" => VerticalJustify::Center,
                    "BOTTOM" => VerticalJustify::Bottom,
                    "CENTER_STEM" => VerticalJustify::CenterStem,
                    _ => return None,
                }) as i32
            }
        }
        ("Renderer", t) => (match t.strip_prefix("LineEndType.")? {
            "NONE" => LineEndType::None,
            "UP" => LineEndType::Up,
            "DOWN" => LineEndType::Down,
            _ => return None,
        }) as i32,
        ("Articulation", "INITIAL_OFFSET") => return Some(Val::Num(Articulation::INITIAL_OFFSET)),
        _ => return None,
    };
    Some(Val::Num(f64::from(v)))
}
