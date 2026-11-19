//! Ops on spanners: `Beam`, `Tuplet`, `StaveTie`, `TabTie`, `TabSlide`, `Curve`, `TextBracket`,
//! `PedalMarking`, and the `beam` / `tuplet` links of notes.

use std::cell::RefCell;
use std::rc::Rc;

use pauta_engrave::beam::{Beam, BeamConfig};
use pauta_engrave::curve::{ControlPoint, Curve, CurvePosition, CurveRenderOptions};
use pauta_engrave::element::ElementStyle;
use pauta_engrave::fraction::Fraction;
use pauta_engrave::pedalmarking::{PedalMarking, PedalStyle};
use pauta_engrave::stavetie::{StaveTie, TieFont, TieKind, TieNotes};
use pauta_engrave::tabslide::TabSlide;
use pauta_engrave::tabtie::TabTie;
use pauta_engrave::textbracket::{TextBracket, TextBracketPosition, TextBracketStop};
use pauta_engrave::tuplet::{Tuplet, TupletOptions};
use pauta_engrave::vf::{NoteId, StaveId};

use super::{Env, OpError, OpResult, Val, unsupported};

fn arg(args: &[Val], i: usize) -> Val {
    args.get(i).cloned().unwrap_or(Val::Undefined)
}

fn num(v: f64) -> Val {
    Val::Num(v)
}

fn host<T: 'static>(class: &'static str, v: T) -> Val {
    Val::Host(class, Rc::new(RefCell::new(Box::new(v))))
}

fn with_host<T: 'static, R>(v: &Val, f: impl FnOnce(&mut T) -> R) -> Option<R> {
    let Val::Host(_, rc) = v else { return None };
    let mut b = rc.borrow_mut();
    b.downcast_mut::<T>().map(f)
}

/// JS truthiness of an argument (`!!x`).
fn truthy(v: &Val) -> bool {
    match v {
        Val::Undefined | Val::Null => false,
        Val::Bool(b) => *b,
        Val::Num(n) => pauta_engrave::vex::truthy(*n),
        Val::Str(s) => !s.is_empty(),
        _ => true,
    }
}

fn note_id(v: &Val) -> Result<NoteId, OpError> {
    match v {
        Val::Note(n) => Ok(*n),
        _ => unsupported(format!("expected a note, got {}", v.describe())),
    }
}

fn opt_note(v: &Val) -> Result<Option<NoteId>, OpError> {
    match v {
        Val::Undefined | Val::Null => Ok(None),
        _ => note_id(v).map(Some),
    }
}

fn note_ids(v: &Val) -> Result<Vec<NoteId>, OpError> {
    match v {
        Val::Arr(a) => a.iter().map(note_id).collect(),
        _ => unsupported("expected a note array"),
    }
}

fn stave_id(v: &Val) -> Result<StaveId, OpError> {
    match v {
        Val::Stave(s) => Ok(*s),
        _ => unsupported(format!("expected a stave, got {}", v.describe())),
    }
}

fn nums(v: &Val) -> Result<Vec<f64>, OpError> {
    match v {
        Val::Arr(a) => a.iter().map(Val::num).collect(),
        _ => unsupported("expected a number array"),
    }
}

fn indices(v: &Val) -> Result<Vec<usize>, OpError> {
    Ok(nums(v)?.into_iter().map(|n| n as usize).collect())
}

fn fractions(v: &Val) -> Result<Vec<Fraction>, OpError> {
    match v {
        Val::Arr(a) => a
            .iter()
            .map(|f| with_host::<Fraction, _>(f, |f| *f).ok_or_else(|| OpError::Unsupported("expected a Fraction".into())))
            .collect(),
        _ => unsupported("expected a Fraction array"),
    }
}

fn fields(v: &Val) -> Result<&[(String, Val)], OpError> {
    match v {
        Val::Obj(kv) => Ok(kv),
        _ => unsupported(format!("expected an object, got {}", v.describe())),
    }
}

fn style(v: &Val) -> Result<Option<ElementStyle>, OpError> {
    if matches!(v, Val::Undefined | Val::Null) {
        return Ok(None);
    }
    let mut s = ElementStyle::default();
    for (k, v) in fields(v)? {
        match k.as_str() {
            "shadowColor" => s.shadow_color = v.opt_str()?.map(str::to_string),
            "shadowBlur" => s.shadow_blur = v.opt_num()?,
            "fillStyle" => s.fill_style = v.opt_str()?.map(str::to_string),
            "strokeStyle" => s.stroke_style = v.opt_str()?.map(str::to_string),
            "lineWidth" => s.line_width = v.opt_num()?,
            _ => return unsupported(format!("style key {k}")),
        }
    }
    Ok(Some(s))
}

fn tie_notes(v: &Val) -> Result<TieNotes, OpError> {
    let mut n = TieNotes::default();
    for (k, v) in fields(v)? {
        match k.as_str() {
            "first_note" => n.first_note = opt_note(v)?,
            "last_note" => n.last_note = opt_note(v)?,
            "first_indices" if !matches!(v, Val::Undefined | Val::Null) => n.first_indices = indices(v)?,
            "last_indices" if !matches!(v, Val::Undefined | Val::Null) => n.last_indices = indices(v)?,
            "first_indices" | "last_indices" => {}
            _ => return unsupported(format!("tie notes key {k}")),
        }
    }
    Ok(n)
}

fn tuplet_options(v: &Val) -> Result<TupletOptions, OpError> {
    let mut o = TupletOptions::default();
    if matches!(v, Val::Undefined | Val::Null) {
        return Ok(o);
    }
    for (k, v) in fields(v)? {
        match k.as_str() {
            "num_notes" => o.num_notes = v.opt_num()?,
            "notes_occupied" => o.notes_occupied = v.opt_num()?,
            "beats_occupied" => o.beats_occupied = v.opt_num()?,
            "bracketed" => o.bracketed = Some(truthy(v)),
            "ratioed" => o.ratioed = Some(truthy(v)),
            "location" => o.location = v.opt_num()?,
            "y_offset" => o.y_offset = v.opt_num()?,
            _ => return unsupported(format!("tuplet option {k}")),
        }
    }
    Ok(o)
}

fn beam_config(v: &Val) -> Result<BeamConfig, OpError> {
    let mut c = BeamConfig::default();
    if matches!(v, Val::Undefined | Val::Null) {
        return Ok(c);
    }
    for (k, v) in fields(v)? {
        match k.as_str() {
            "groups" => {
                if !matches!(v, Val::Undefined | Val::Null) {
                    c.groups = fractions(v)?;
                }
            }
            "stem_direction" => c.stem_direction = v.opt_num()?,
            "beam_rests" => c.beam_rests = truthy(v),
            "beam_middle_only" => c.beam_middle_only = truthy(v),
            "show_stemlets" => c.show_stemlets = truthy(v),
            "maintain_stem_directions" => c.maintain_stem_directions = truthy(v),
            "secondary_breaks" => c.secondary_breaks = v.opt_str()?.map(str::to_string),
            "flat_beams" => c.flat_beams = matches!(v, Val::Bool(true)),
            "flat_beam_offset" => c.flat_beam_offset = v.opt_num()?,
            _ => return unsupported(format!("beam config key {k}")),
        }
    }
    Ok(c)
}

fn curve_position(v: &Val) -> Result<CurvePosition, OpError> {
    match v {
        Val::Str(s) => CurvePosition::from_string(s).ok_or_else(|| OpError::Unsupported(format!("curve position {s}"))),
        _ => {
            let n = v.num()?;
            CurvePosition::from_value(n).ok_or_else(|| OpError::Unsupported(format!("curve position {n}")))
        }
    }
}

fn curve_options(v: &Val) -> Result<CurveRenderOptions, OpError> {
    let mut o = CurveRenderOptions::default();
    if matches!(v, Val::Undefined | Val::Null) {
        return Ok(o);
    }
    for (k, v) in fields(v)? {
        match k.as_str() {
            "spacing" => o.spacing = v.num()?,
            "thickness" => o.thickness = v.num()?,
            "x_shift" => o.x_shift = v.num()?,
            "y_shift" => o.y_shift = v.num()?,
            "position" => o.position = curve_position(v)?,
            "position_end" => o.position_end = curve_position(v)?,
            "invert" => o.invert = matches!(v, Val::Bool(true)),
            "cps" => {
                let Val::Arr(a) = v else { return unsupported("cps") };
                o.cps = a
                    .iter()
                    .map(|p| {
                        Ok(ControlPoint {
                            x: p.field("x").cloned().unwrap_or(Val::Undefined).num()?,
                            y: p.field("y").cloned().unwrap_or(Val::Undefined).num()?,
                        })
                    })
                    .collect::<Result<_, OpError>>()?;
            }
            _ => return unsupported(format!("curve option {k}")),
        }
    }
    Ok(o)
}

fn bracket_position(v: &Val) -> Result<TextBracketPosition, OpError> {
    match v {
        Val::Undefined => Ok(TextBracketPosition::Top),
        Val::Str(s) => TextBracketPosition::from_string(s).ok_or_else(|| OpError::Unsupported(format!("text bracket position {s}"))),
        _ => {
            let n = v.num()?;
            TextBracketPosition::from_value(n).ok_or_else(|| OpError::Unsupported(format!("text bracket position {n}")))
        }
    }
}

fn tie_class(v: &Val) -> bool {
    matches!(v, Val::Host("StaveTie" | "TabTie" | "TabSlide", _))
}

pub fn construct(env: &mut Env, cls: &str, args: &[Val]) -> Option<OpResult> {
    let a = |i| arg(args, i);
    let r = (|| -> OpResult {
        Ok(match cls {
            "Beam" => {
                let notes = note_ids(&a(0))?;
                let (vf, ctx) = env.vf_and_ctx(env.notes_have_ctx(&notes));
                Val::Beam(Beam::new_ctx(vf, &notes, truthy(&a(1)), ctx)?)
            }
            "Tuplet" => {
                let notes = match a(0) {
                    Val::Undefined | Val::Null => Vec::new(),
                    v => note_ids(&v)?,
                };
                Val::Tuplet(Tuplet::new(&mut env.vf, &notes, tuplet_options(&a(1))?)?)
            }
            "StaveTie" => host("StaveTie", StaveTie::try_new(tie_notes(&a(0))?, a(1).opt_str()?)?),
            "TabTie" => host("TabTie", TabTie::try_new(tie_notes(&a(0))?, a(1).opt_str()?)?),
            "TabSlide" => host("TabSlide", TabSlide::try_new_from_frets(&env.vf, tie_notes(&a(0))?, a(1).opt_num()?.unwrap_or(f64::NAN))?),
            "Curve" => host("Curve", Curve::try_new(opt_note(&a(0))?, opt_note(&a(1))?, curve_options(&a(2))?)?),
            "TextBracket" => {
                let o = a(0);
                let get = |k: &str| o.field(k).cloned().unwrap_or(Val::Undefined);
                let text = get("text").opt_str()?.unwrap_or("").to_string();
                let superscript = get("superscript").opt_str()?.unwrap_or("").to_string();
                host(
                    "TextBracket",
                    TextBracket::new(
                        note_id(&get("start"))?,
                        TextBracketStop::Note(note_id(&get("stop"))?),
                        &text,
                        &superscript,
                        bracket_position(&get("position"))?,
                    ),
                )
            }
            "PedalMarking" => host("PedalMarking", PedalMarking::new(pedal_notes(&a(0))?)),
            _ => return Err(OpError::Unsupported(String::new())),
        })
    })();
    match r {
        Err(OpError::Unsupported(s)) if s.is_empty() => None,
        r => Some(r),
    }
}

fn pedal_notes(v: &Val) -> Result<Vec<Option<NoteId>>, OpError> {
    match v {
        Val::Arr(a) => a.iter().map(opt_note).collect(),
        _ => unsupported("expected a note array"),
    }
}

fn static_call(env: &mut Env, class: &str, method: &str, args: &[Val]) -> Option<OpResult> {
    let a = |i| arg(args, i);
    let r = (|| -> OpResult {
        let beams = |b: Vec<_>| Val::Arr(b.into_iter().map(Val::Beam).collect());
        Ok(match (class, method) {
            ("Beam", "generateBeams") => {
                let notes = note_ids(&a(0))?;
                let config = beam_config(&a(1))?;
                let (vf, ctx) = env.vf_and_ctx(env.notes_have_ctx(&notes));
                beams(Beam::generate_beams_ctx(vf, &notes, config, ctx)?)
            }
            ("Beam", "applyAndGetBeams") => {
                let Val::Voice(v) = a(0) else { return unsupported("applyAndGetBeams voice") };
                let groups = match a(2) {
                    Val::Undefined | Val::Null => None,
                    g => Some(fractions(&g)?),
                };
                let has_ctx = env.notes_have_ctx(env.vf[v].get_tickables());
                let (vf, ctx) = env.vf_and_ctx(has_ctx);
                beams(Beam::apply_and_get_beams_ctx(vf, v, a(1).opt_num()?, groups.as_deref(), ctx)?)
            }
            ("Beam", "getDefaultBeamGroups") => Val::Arr(
                Beam::get_default_beam_groups(a(0).opt_str()?).into_iter().map(|f| super::note_ops::host("Fraction", f)).collect(),
            ),
            ("TabTie", "createHammeron") => host("TabTie", TabTie::create_hammeron(tie_notes(&a(0))?)),
            ("TabTie", "createPulloff") => host("TabTie", TabTie::create_pulloff(tie_notes(&a(0))?)),
            ("TabSlide", "createSlideUp") => host("TabSlide", TabSlide::create_slide_up(tie_notes(&a(0))?)),
            ("TabSlide", "createSlideDown") => host("TabSlide", TabSlide::create_slide_down(tie_notes(&a(0))?)),
            ("PedalMarking", "createSustain") => host("PedalMarking", PedalMarking::create_sustain(pedal_notes(&a(0))?)),
            ("PedalMarking", "createSostenuto") => host("PedalMarking", PedalMarking::create_sostenuto(pedal_notes(&a(0))?)),
            ("PedalMarking", "createUnaCorda") => host("PedalMarking", PedalMarking::create_una_corda(pedal_notes(&a(0))?)),
            _ => return Err(OpError::Unsupported(String::new())),
        })
    })();
    match r {
        Err(OpError::Unsupported(s)) if s.is_empty() => None,
        r => Some(r),
    }
}

fn beam_call(env: &mut Env, beam: pauta_engrave::vf::BeamId, method: &str, args: &[Val]) -> OpResult {
    let a = |i| arg(args, i);
    let vf = &mut env.vf;
    match method {
        "draw" => Beam::draw(vf, beam, &mut env.ctx)?,
        "postFormat" => Beam::post_format(vf, beam),
        "breakSecondaryAt" => {
            vf[beam].break_secondary_at(&indices(&a(0))?);
        }
        "getNotes" => return Ok(Val::Arr(vf[beam].get_notes().iter().map(|&n| Val::Note(n)).collect())),
        "getBeamCount" => return Ok(num(vf[beam].get_beam_count(vf))),
        "getBeamYToDraw" => return Ok(num(vf[beam].get_beam_y_to_draw(vf))),
        "setStyle" => vf[beam].set_style(style(&a(0))?),
        _ => return unsupported(format!("Beam.{method}")),
    }
    Ok(Val::Beam(beam))
}

fn tuplet_call(env: &mut Env, t: pauta_engrave::vf::TupletId, method: &str, args: &[Val]) -> OpResult {
    let a = |i| arg(args, i);
    let vf = &mut env.vf;
    match method {
        "draw" => Tuplet::draw(vf, t, &mut env.ctx)?,
        "setBracketed" => {
            vf[t].set_bracketed(truthy(&a(0)));
        }
        "setRatioed" => {
            vf[t].set_ratioed(truthy(&a(0)));
        }
        "setTupletLocation" => {
            vf[t].set_tuplet_location(a(0).opt_num()?)?;
        }
        "getNoteCount" => return Ok(num(vf[t].get_note_count())),
        "getNotesOccupied" => return Ok(num(vf[t].get_notes_occupied())),
        "getBeatsOccupied" => return Ok(num(vf[t].get_beats_occupied())),
        "setNotesOccupied" => {
            Tuplet::set_notes_occupied(vf, t, a(0).num()?);
            return Ok(Val::Undefined);
        }
        "getNestedTupletCount" => return Ok(num(vf[t].get_nested_tuplet_count(vf))),
        "getYPosition" => return Ok(num(vf[t].get_y_position(vf))),
        "attach" => Tuplet::attach(vf, t),
        "detach" => Tuplet::detach(vf, t),
        "getNotes" => return Ok(Val::Arr(vf[t].get_notes().iter().map(|&n| Val::Note(n)).collect())),
        _ => return unsupported(format!("Tuplet.{method}")),
    }
    Ok(Val::Tuplet(t))
}

fn host_call(env: &mut Env, this: &Val, method: &str, args: &[Val]) -> Option<OpResult> {
    let a = |i| arg(args, i);
    let Val::Host(class, rc) = this else { return None };
    let class = *class;
    let r = (|| -> OpResult {
        let mut b = rc.borrow_mut();
        let vf = &mut env.vf;
        let ctx = &mut env.ctx;
        if let Some(tie) = b.downcast_mut::<StaveTie>() {
            match method {
                "draw" => {
                    tie.draw(vf, ctx)?;
                    return Ok(Val::Bool(true));
                }
                "setDirection" => {
                    tie.set_direction(a(0).opt_num()?);
                }
                "setFont" => {
                    let o = a(0);
                    let get = |k: &str| o.field(k).cloned().unwrap_or(Val::Undefined);
                    tie.set_font(TieFont {
                        family: get("family").opt_str()?.map(str::to_string),
                        size: get("size").num()?,
                        style: get("style").opt_str()?.unwrap_or("").to_string(),
                    });
                }
                "setNotes" => {
                    tie.set_notes(tie_notes(&a(0))?)?;
                }
                "isPartial" => return Ok(Val::Bool(tie.is_partial())),
                _ => return unsupported(format!("{class}.{method}")),
            }
        } else if let Some(curve) = b.downcast_mut::<Curve>() {
            match method {
                "draw" => {
                    curve.draw(vf, ctx)?;
                    return Ok(Val::Bool(true));
                }
                "setNotes" => {
                    curve.set_notes(opt_note(&a(0))?, opt_note(&a(1))?)?;
                }
                "isPartial" => return Ok(Val::Bool(curve.is_partial())),
                _ => return unsupported(format!("Curve.{method}")),
            }
        } else if let Some(tb) = b.downcast_mut::<TextBracket>() {
            match method {
                "draw" => tb.draw(vf, ctx)?,
                "setDashed" => {
                    let dash = match a(1) {
                        Val::Undefined | Val::Null => None,
                        d => Some(nums(&d)?),
                    };
                    tb.set_dashed(truthy(&a(0)), dash.as_deref());
                }
                "setFont" => {
                    let o = a(0);
                    let get = |k: &str| o.field(k).cloned().unwrap_or(Val::Undefined);
                    tb.set_font(get("family").opt_str()?, get("size").opt_num()?, get("weight").opt_str()?);
                }
                "setLine" => {
                    tb.set_line(a(0).num()?);
                }
                _ => return unsupported(format!("TextBracket.{method}")),
            }
        } else if let Some(p) = b.downcast_mut::<PedalMarking>() {
            match method {
                "draw" => p.draw(vf, ctx)?,
                "setStyle" => {
                    let s = PedalStyle::from_value(a(0).num()?).ok_or_else(|| OpError::Unsupported("pedal style".into()))?;
                    p.set_style(s);
                }
                "setLine" => {
                    p.set_line(a(0).num()?);
                }
                "setCustomText" => {
                    p.set_custom_text(a(0).opt_str()?, a(1).opt_str()?);
                }
                "setEndStave" => p.set_end_stave(vf, stave_id(&a(0))?),
                _ => return unsupported(format!("PedalMarking.{method}")),
            }
        } else {
            return Err(OpError::Unsupported(String::new()));
        }
        Ok(this.clone())
    })();
    match r {
        Err(OpError::Unsupported(s)) if s.is_empty() => None,
        r => Some(r),
    }
}

pub fn call(env: &mut Env, this: &Val, method: &str, args: &[Val]) -> Option<OpResult> {
    match this {
        Val::Beam(b) => Some(beam_call(env, *b, method, args)),
        Val::Tuplet(t) => Some(tuplet_call(env, *t, method, args)),
        Val::Host(..) => host_call(env, this, method, args),
        Val::Class(c) => static_call(env, c, method, args),
        _ => None,
    }
}

pub fn get(env: &mut Env, this: &Val, path: &str) -> Option<OpResult> {
    let vf = &env.vf;
    let r = (|| -> OpResult {
        Ok(match this {
            Val::Note(id) => match path {
                "beam" => vf[*id].beam.map_or(Val::Null, Val::Beam),
                "tuplet" => vf[*id].tuplet.map_or(Val::Null, Val::Tuplet),
                "tupletStack" => Val::Arr(vf[*id].tuplet_stack.iter().map(|&t| Val::Tuplet(t)).collect()),
                _ => return Err(OpError::Unsupported(String::new())),
            },
            Val::Beam(id) => {
                let b = &vf[*id];
                let ro = &b.render_options;
                match path {
                    "stem_direction" => num(b.stem_direction),
                    "slope" => num(b.slope),
                    "y_shift" => num(b.y_shift),
                    "postFormatted" => Val::Bool(b.post_formatted),
                    "beam_count" => num(b.beam_count),
                    "ticks" => num(b.ticks),
                    "notes" => Val::Arr(b.notes.iter().map(|&n| Val::Note(n)).collect()),
                    "render_options.beam_width" => num(ro.beam_width),
                    "render_options.partial_beam_length" => num(ro.partial_beam_length),
                    "render_options.flat_beams" => Val::Bool(ro.flat_beams),
                    "render_options.flat_beam_offset" => num(ro.flat_beam_offset),
                    "render_options.flat_beam_offset_per_beam" => num(ro.flat_beam_offset_per_beam),
                    "render_options.show_stemlets" => Val::Bool(ro.show_stemlets),
                    "render_options.secondary_break_ticks" => num(ro.secondary_break_ticks),
                    _ => return unsupported(format!("Beam.{path} (get)")),
                }
            }
            Val::Tuplet(id) => {
                let t = &vf[*id];
                match path {
                    "location" => num(t.location),
                    "bracketed" => Val::Bool(t.bracketed),
                    "ratioed" => Val::Bool(t.ratioed),
                    "num_notes" => num(t.num_notes),
                    "notes_occupied" => num(t.notes_occupied),
                    "x_pos" => num(t.x_pos),
                    "y_pos" => num(t.y_pos),
                    "width" => num(t.width),
                    "point" => num(t.point),
                    "notes" => Val::Arr(t.notes.iter().map(|&n| Val::Note(n)).collect()),
                    _ => return unsupported(format!("Tuplet.{path} (get)")),
                }
            }
            Val::Host(class, rc) if tie_class(this) => {
                let b = rc.borrow();
                let t = b.downcast_ref::<StaveTie>().expect("tie");
                let ro = &t.render_options;
                let idx = |v: &[usize]| Val::Arr(v.iter().map(|&i| num(i as f64)).collect());
                match path {
                    "first_indices" => idx(&t.first_indices),
                    "last_indices" => idx(&t.last_indices),
                    "direction" => t.direction.map_or(Val::Null, num),
                    "render_options.cp1" => num(ro.cp1),
                    "render_options.cp2" => num(ro.cp2),
                    "render_options.y_shift" => num(ro.y_shift),
                    "slide_direction" => match t.kind {
                        TieKind::Slide { slide_direction } => num(slide_direction),
                        _ => Val::Undefined,
                    },
                    _ => return unsupported(format!("{class}.{path} (get)")),
                }
            }
            Val::Host("PedalMarking", rc) => {
                let b = rc.borrow();
                let p = b.downcast_ref::<PedalMarking>().expect("pedal");
                match path {
                    "style" => p.style.map_or(Val::Undefined, |s| num(f64::from(s as i32))),
                    "line" => num(p.line),
                    "endStaveAddedWidth" => num(p.end_stave_added_width),
                    "startMargin" => num(p.start_margin),
                    "endMargin" => num(p.end_margin),
                    _ => return unsupported(format!("PedalMarking.{path} (get)")),
                }
            }
            _ => return Err(OpError::Unsupported(String::new())),
        })
    })();
    match r {
        Err(OpError::Unsupported(s)) if s.is_empty() => None,
        r => Some(r),
    }
}

pub fn set(env: &mut Env, this: &Val, path: &str, v: &Val) -> Option<Result<(), OpError>> {
    let vf = &mut env.vf;
    let r = (|| -> Result<(), OpError> {
        match this {
            Val::Beam(id) => {
                let ro = &mut vf[*id].render_options;
                match path {
                    "render_options.beam_width" => ro.beam_width = v.num()?,
                    "render_options.partial_beam_length" => ro.partial_beam_length = v.num()?,
                    "render_options.flat_beams" => ro.flat_beams = truthy(v),
                    "render_options.flat_beam_offset" => ro.flat_beam_offset = v.num()?,
                    "render_options.flat_beam_offset_per_beam" => ro.flat_beam_offset_per_beam = v.num()?,
                    "render_options.show_stemlets" => ro.show_stemlets = truthy(v),
                    "render_options.max_slope" => ro.max_slope = v.num()?,
                    "render_options.min_slope" => ro.min_slope = v.num()?,
                    "render_options.slope_iterations" => ro.slope_iterations = v.num()?,
                    "render_options.slope_cost" => ro.slope_cost = v.num()?,
                    "render_options.stemlet_extension" => ro.stemlet_extension = v.num()?,
                    "render_options.min_flat_beam_offset" => ro.min_flat_beam_offset = v.num()?,
                    "render_options.secondary_break_ticks" => ro.secondary_break_ticks = v.num()?,
                    _ => return unsupported(format!("Beam.{path} (set)")),
                }
            }
            Val::Tuplet(id) => match path {
                "RenderTupletNumber" => vf[*id].render_tuplet_number = !matches!(v, Val::Bool(false)),
                "bracketed" => vf[*id].bracketed = truthy(v),
                "ratioed" => vf[*id].ratioed = truthy(v),
                _ => return unsupported(format!("Tuplet.{path} (set)")),
            },
            Val::Host(class, rc) if tie_class(this) => {
                let mut b = rc.borrow_mut();
                let ro = &mut b.downcast_mut::<StaveTie>().expect("tie").render_options;
                match path {
                    "render_options.cp1" => ro.cp1 = v.num()?,
                    "render_options.cp2" => ro.cp2 = v.num()?,
                    "render_options.text_shift_x" => ro.text_shift_x = v.num()?,
                    "render_options.first_x_shift" => ro.first_x_shift = v.num()?,
                    "render_options.last_x_shift" => ro.last_x_shift = v.num()?,
                    "render_options.y_shift" => ro.y_shift = v.num()?,
                    "render_options.tie_spacing" => ro.tie_spacing = v.num()?,
                    _ => return unsupported(format!("{class}.{path} (set)")),
                }
            }
            Val::Host("TextBracket", rc) => {
                let mut b = rc.borrow_mut();
                let ro = &mut b.downcast_mut::<TextBracket>().expect("text bracket").render_options;
                match path {
                    "render_options.dashed" => ro.dashed = truthy(v),
                    "render_options.dash" => ro.dash = nums(v)?,
                    "render_options.color" => ro.color = v.str()?.to_string(),
                    "render_options.line_width" => ro.line_width = v.num()?,
                    "render_options.show_bracket" => ro.show_bracket = truthy(v),
                    "render_options.bracket_height" => ro.bracket_height = v.num()?,
                    "render_options.underline_superscript" => ro.underline_superscript = truthy(v),
                    _ => return unsupported(format!("TextBracket.{path} (set)")),
                }
            }
            Val::Host("PedalMarking", rc) => {
                let mut b = rc.borrow_mut();
                let p = b.downcast_mut::<PedalMarking>().expect("pedal");
                match path {
                    "EndsStave" => p.ends_stave = truthy(v),
                    "BeginsStave" => p.begins_stave = truthy(v),
                    "ChangeBegin" => p.change_begin = truthy(v),
                    "ChangeEnd" => p.change_end = truthy(v),
                    "render_options.bracket_height" => p.render_options.bracket_height = v.num()?,
                    "render_options.text_margin_right" => p.render_options.text_margin_right = v.num()?,
                    "render_options.bracket_line_width" => p.render_options.bracket_line_width = v.num()?,
                    "render_options.glyph_point_size" => p.render_options.glyph_point_size = v.num()?,
                    "render_options.color" => p.render_options.color = v.str()?.to_string(),
                    _ => return unsupported(format!("PedalMarking.{path} (set)")),
                }
            }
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
    Some(num(match path {
        "Tuplet.LOCATION_TOP" => Tuplet::LOCATION_TOP,
        "Tuplet.LOCATION_BOTTOM" => Tuplet::LOCATION_BOTTOM,
        "Tuplet.NESTING_OFFSET" => Tuplet::NESTING_OFFSET,
        "Curve.Position.NEAR_HEAD" => 1.0,
        "Curve.Position.NEAR_TOP" => 2.0,
        "TextBracket.Positions.TOP" => 1.0,
        "TextBracket.Positions.BOTTOM" => -1.0,
        "TabSlide.SLIDE_UP" => TabSlide::SLIDE_UP,
        "TabSlide.SLIDE_DOWN" => TabSlide::SLIDE_DOWN,
        p => {
            let style = p.strip_prefix("PedalMarking.Styles.")?;
            let s = PedalStyle::from_string(&style.to_lowercase())?;
            f64::from(s as i32)
        }
    }))
}
