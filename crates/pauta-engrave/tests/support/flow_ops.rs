//! Ops on `Glyph` and the `Vex.Flow` table functions (tables.js).

use std::cell::RefCell;
use std::rc::Rc;

use pauta_engrave::glyph::Glyph;
use pauta_engrave::tables;

use super::{Env, OpResult, Val, unsupported};

fn arg(args: &[Val], i: usize) -> Val {
    args.get(i).cloned().unwrap_or(Val::Undefined)
}

fn opt(v: Option<f64>) -> Val {
    v.map_or(Val::Undefined, Val::Num)
}

fn opt_s(v: Option<&str>) -> Val {
    v.map_or(Val::Undefined, |s| Val::Str(s.to_string()))
}

pub fn construct(_env: &mut Env, cls: &str, args: &[Val]) -> Option<OpResult> {
    match cls {
        "Glyph" => Some((|| -> OpResult {
            let g = Glyph::try_new(arg(args, 0).str()?, arg(args, 1).num()?)?;
            Ok(Val::Glyph(Rc::new(RefCell::new(g))))
        })()),
        _ => None,
    }
}

fn flow_call(method: &str, args: &[Val]) -> OpResult {
    let a = |i| arg(args, i);
    Ok(match method {
        "keyProperties" => {
            let octave_shift = match a(2) {
                Val::Obj(_) => a(2).field("octave_shift").map(|v| v.num()).transpose()?,
                _ => None,
            };
            let p = tables::key_properties(a(0).str()?, a(1).opt_str()?, octave_shift)?;
            let mut o = vec![
                ("key".into(), Val::Str(p.key)),
                ("octave".into(), Val::Num(p.octave)),
                ("line".into(), Val::Num(p.line)),
                ("int_value".into(), opt(p.int_value)),
                (
                    "accidental".into(),
                    match p.accidental {
                        None => Val::Undefined,
                        Some(None) => Val::Null,
                        Some(Some(s)) => Val::Str(s),
                    },
                ),
                ("code".into(), opt_s(p.code.as_deref())),
                ("stroke".into(), Val::Num(p.stroke)),
                ("shift_right".into(), opt(p.shift_right)),
                ("displaced".into(), Val::Bool(p.displaced)),
            ];
            for (k, v) in [
                ("stem_up_x_offset", p.stem_up_x_offset),
                ("stem_down_x_offset", p.stem_down_x_offset),
                ("stem_up_y_offset", p.stem_up_y_offset),
                ("stem_down_y_offset", p.stem_down_y_offset),
                ("stem_up_y_shift", p.stem_up_y_shift),
                ("stem_down_y_shift", p.stem_down_y_shift),
            ] {
                if v.is_some() {
                    o.push((k.into(), opt(v)));
                }
            }
            Val::Obj(o)
        }
        "keySignature" => Val::Arr(
            tables::key_signature(a(0).str()?)?
                .into_iter()
                .map(|k| Val::Obj(vec![("type".into(), Val::Str(k.type_)), ("line".into(), Val::Num(k.line))]))
                .collect(),
        ),
        "durationToTicks" => opt(tables::duration_to_ticks(a(0).str()?)?),
        "sanitizeDuration" => Val::Str(tables::sanitize_duration(a(0).str()?)?),
        "durationToNumber" => Val::Num(tables::duration_to_number(a(0).str()?)?),
        "clefProperties" => Val::Obj(vec![("line_shift".into(), Val::Num(tables::clef_properties(a(0).str()?)?.line_shift))]),
        "parseNoteDurationString" => match tables::parse_note_duration_string(a(0).str()?) {
            None => Val::Null,
            Some(d) => Val::Obj(vec![
                ("duration".into(), Val::Str(d.duration)),
                ("dots".into(), Val::Num(d.dots as f64)),
                ("type".into(), Val::Str(d.type_)),
            ]),
        },
        "textWidth" => Val::Num(tables::text_width(a(0).str()?)),
        _ => return unsupported(format!("VF.{method}")),
    })
}

pub fn call(_env: &mut Env, this: &Val, method: &str, args: &[Val]) -> Option<OpResult> {
    match this {
        Val::Class(c) if c.is_empty() => Some(flow_call(method, args)),
        Val::Class(c) if c == "Glyph" && method == "renderGlyph" => Some((|| -> OpResult {
            if !matches!(arg(args, 0), Val::Ctx) {
                return unsupported("renderGlyph without ctx");
            }
            let (x, y, point) = (arg(args, 1).num()?, arg(args, 2).num()?, arg(args, 3).num()?);
            Glyph::render_glyph(&mut _env.ctx, x, y, point, arg(args, 4).str()?);
            Ok(Val::Undefined)
        })()),
        Val::Glyph(g) => Some(match method {
            "getMetrics" => {
                let m = g.borrow().get_metrics();
                Ok(Val::Obj(vec![
                    ("x_min".into(), Val::Num(m.x_min)),
                    ("x_max".into(), Val::Num(m.x_max)),
                    ("width".into(), Val::Num(m.width)),
                    ("height".into(), Val::Num(m.height)),
                ]))
            }
            "render" => (|| -> OpResult {
                if !matches!(arg(args, 0), Val::Ctx) {
                    return unsupported("render without ctx");
                }
                g.borrow_mut().render(&mut _env.ctx, arg(args, 1).num()?, arg(args, 2).num()?);
                Ok(Val::Undefined)
            })(),
            _ => unsupported(format!("Glyph.{method}")),
        }),
        _ => None,
    }
}

pub fn get(_env: &mut Env, this: &Val, path: &str) -> Option<OpResult> {
    let Val::Glyph(g) = this else { return None };
    let g = g.borrow();
    Some(Ok(match path {
        "scale" => Val::Num(g.scale),
        "bbox.x" => Val::Num(g.bbox.x),
        "bbox.y" => Val::Num(g.bbox.y),
        "bbox.w" => Val::Num(g.bbox.w),
        "bbox.h" => Val::Num(g.bbox.h),
        _ => return Some(unsupported(format!("Glyph.{path}"))),
    }))
}
