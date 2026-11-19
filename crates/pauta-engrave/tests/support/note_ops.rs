//! Ops on notes and formatting: `StaveNote`, `GraceNote`, `GhostNote`, `NoteHead`,
//! `Accidental`, `Dot`, `TickContext`, `ModifierContext`, `Voice`, `Formatter`, and the
//! `Fraction` / `BoundingBox` values they return.

use std::cell::RefCell;
use std::rc::Rc;

use pauta_engrave::accidental::Accidental;
use pauta_engrave::boundingbox::BoundingBox;
use pauta_engrave::dot::Dot;
use pauta_engrave::element::ElementStyle;
use pauta_engrave::formatter::{FormatAndDrawOptions, FormatOptions, Formatter};
use pauta_engrave::fraction::Fraction;
use pauta_engrave::ghostnote::GhostNote;
use pauta_engrave::gracenote::GraceNote;
use pauta_engrave::modifier::{Modifier, ModifierKind, Position};
use pauta_engrave::modifiercontext::ModifierContext;
use pauta_engrave::note::{FormatterMetrics, Note, NoteKind, NoteStruct};
use pauta_engrave::notehead::{NoteHead, NoteHeadOptions};
use pauta_engrave::stavenote::{NoteHeadBounds, StaveNote};
use pauta_engrave::tables::{self, KeyProps, VoiceTime};
use pauta_engrave::tickcontext::TickContext;
use pauta_engrave::vf::{NoteId, StaveId, VoiceId};
use pauta_engrave::voice::{Mode, Voice};

use super::{Env, OpError, OpResult, Val, unsupported};

fn arg(args: &[Val], i: usize) -> Val {
    args.get(i).cloned().unwrap_or(Val::Undefined)
}

fn obj(kv: Vec<(&str, Val)>) -> Val {
    Val::Obj(kv.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}

fn num(v: f64) -> Val {
    Val::Num(v)
}

fn opt_num(v: Option<f64>) -> Val {
    v.map_or(Val::Undefined, Val::Num)
}

pub fn host<T: 'static>(class: &'static str, v: T) -> Val {
    Val::Host(class, Rc::new(RefCell::new(Box::new(v))))
}

fn with_host<T: 'static, R>(v: &Val, f: impl FnOnce(&mut T) -> R) -> Option<R> {
    let Val::Host(_, rc) = v else { return None };
    let mut b = rc.borrow_mut();
    b.downcast_mut::<T>().map(f)
}

fn style(v: &Val) -> Result<Option<ElementStyle>, OpError> {
    let mut s = ElementStyle::default();
    let Val::Obj(kv) = v else {
        return if matches!(v, Val::Undefined | Val::Null) { Ok(None) } else { unsupported("style object") };
    };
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
    Ok(Some(s))
}

fn style_val(s: Option<&ElementStyle>) -> Val {
    let Some(s) = s else { return Val::Undefined };
    let mut kv = Vec::new();
    if let Some(v) = &s.shadow_color {
        kv.push(("shadowColor", Val::Str(v.clone())));
    }
    if let Some(v) = s.shadow_blur {
        kv.push(("shadowBlur", num(v)));
    }
    if let Some(v) = &s.fill_style {
        kv.push(("fillStyle", Val::Str(v.clone())));
    }
    if let Some(v) = &s.stroke_style {
        kv.push(("strokeStyle", Val::Str(v.clone())));
    }
    if let Some(v) = s.line_width {
        kv.push(("lineWidth", num(v)));
    }
    obj(kv)
}

fn strings(v: &Val) -> Result<Vec<String>, OpError> {
    match v {
        Val::Arr(a) => a.iter().map(|s| s.str().map(str::to_string)).collect(),
        _ => unsupported("expected a string array"),
    }
}

fn note_struct(v: &Val) -> Result<NoteStruct, OpError> {
    let mut n = NoteStruct::default();
    let Val::Obj(kv) = v else { return unsupported("note struct") };
    for (k, v) in kv {
        match k.as_str() {
            "keys" => n.keys = Some(strings(v)?),
            "duration" => n.duration = v.str()?.to_string(),
            "type" => n.type_ = v.opt_str()?.map(str::to_string),
            "dots" => n.dots = v.opt_num()?,
            "duration_override" => {
                n.duration_override = with_host::<Fraction, _>(v, |f| *f);
                if n.duration_override.is_none() {
                    return unsupported("duration_override");
                }
            }
            "align_center" => n.align_center = v.bool()?,
            "clef" => n.clef = v.opt_str()?.map(str::to_string),
            "octave_shift" => n.octave_shift = v.opt_num()?,
            "auto_stem" => n.auto_stem = v.bool()?,
            "stem_direction" => n.stem_direction = v.opt_num()?,
            "glyph_font_scale" => n.glyph_font_scale = v.opt_num()?,
            "stroke_px" => n.stroke_px = v.opt_num()?,
            "slash" => n.slash = matches!(v, Val::Bool(true)),
            _ => return unsupported(format!("note struct key {k}")),
        }
    }
    Ok(n)
}

fn head_options(v: &Val) -> Result<NoteHeadOptions, OpError> {
    let mut h = NoteHeadOptions::default();
    let Val::Obj(kv) = v else { return unsupported("note head options") };
    for (k, v) in kv {
        match k.as_str() {
            "duration" => h.duration = v.str()?.to_string(),
            "note_type" => h.note_type = v.opt_str()?.map(str::to_string),
            "displaced" => h.displaced = v.bool()?,
            "stem_direction" => h.stem_direction = v.opt_num()?,
            "custom_glyph_code" => h.custom_glyph_code = v.opt_str()?.map(str::to_string),
            "glyph_font_scale" => h.glyph_font_scale = v.opt_num()?,
            "x_shift" => h.x_shift = v.opt_num()?,
            "line" => h.line = v.opt_num()?,
            "x" => h.x = v.opt_num()?,
            "y" => h.y = v.opt_num()?,
            "index" => h.index = v.opt_num()?,
            "style" => h.style = style(v)?,
            _ => return unsupported(format!("note head option {k}")),
        }
    }
    Ok(h)
}

fn voice_time(v: &Val) -> Result<Voice, OpError> {
    Ok(match v {
        Val::Undefined | Val::Null => Voice::new(tables::TIME4_4),
        Val::Str(s) => Voice::from_time_string(s),
        Val::Obj(kv) => {
            let mut t = VoiceTime { num_beats: 4.0, beat_value: 4.0, resolution: tables::RESOLUTION };
            for (k, v) in kv {
                let n = match v {
                    Val::Str(s) => pauta_engrave::vex::js_number(s),
                    _ => v.num()?,
                };
                match k.as_str() {
                    "num_beats" => t.num_beats = n,
                    "beat_value" => t.beat_value = n,
                    "resolution" => t.resolution = n,
                    _ => return unsupported(format!("voice time key {k}")),
                }
            }
            Voice::new(t)
        }
        _ => return unsupported("voice time"),
    })
}

fn note_id(v: &Val) -> Result<NoteId, OpError> {
    match v {
        Val::Note(n) => Ok(*n),
        _ => unsupported(format!("expected a note, got {}", v.describe())),
    }
}

fn note_ids(v: &Val) -> Result<Vec<NoteId>, OpError> {
    match v {
        Val::Arr(a) => a.iter().map(note_id).collect(),
        _ => unsupported("expected a note array"),
    }
}

fn voice_ids(v: &Val) -> Result<Vec<VoiceId>, OpError> {
    match v {
        Val::Arr(a) => a
            .iter()
            .map(|v| match v {
                Val::Voice(id) => Ok(*id),
                _ => unsupported("expected a voice"),
            })
            .collect(),
        _ => unsupported("expected a voice array"),
    }
}

fn stave_id(v: &Val) -> Result<StaveId, OpError> {
    match v {
        Val::Stave(s) => Ok(*s),
        _ => unsupported(format!("expected a stave, got {}", v.describe())),
    }
}

fn opt_stave(v: &Val) -> Result<Option<StaveId>, OpError> {
    match v {
        Val::Undefined | Val::Null => Ok(None),
        _ => stave_id(v).map(Some),
    }
}

fn position(v: &Val) -> Result<Position, OpError> {
    match v {
        Val::Str(s) => Position::from_string(s).ok_or_else(|| OpError::Unsupported(format!("position {s}"))),
        _ => {
            let n = v.num()?;
            Position::from_value(n).ok_or_else(|| OpError::Unsupported(format!("position {n}")))
        }
    }
}

fn format_options(v: &Val) -> Result<FormatOptions, OpError> {
    let mut o = FormatOptions::default();
    match v {
        Val::Undefined | Val::Null => {}
        Val::Obj(kv) => {
            for (k, v) in kv {
                match k.as_str() {
                    "align_rests" => o.align_rests = matches!(v, Val::Bool(true)),
                    "stave" => o.stave = opt_stave(v)?,
                    "context" => {}
                    _ => return unsupported(format!("format option {k}")),
                }
            }
        }
        _ => return unsupported("format options"),
    }
    Ok(o)
}

pub fn key_props_val(p: &KeyProps) -> Val {
    let mut o = vec![
        ("key", Val::Str(p.key.clone())),
        ("octave", num(p.octave)),
        ("line", num(p.line)),
        ("int_value", opt_num(p.int_value)),
        (
            "accidental",
            match &p.accidental {
                None => Val::Undefined,
                Some(None) => Val::Null,
                Some(Some(s)) => Val::Str(s.clone()),
            },
        ),
        ("code", p.code.clone().map_or(Val::Undefined, Val::Str)),
        ("stroke", num(p.stroke)),
        ("shift_right", opt_num(p.shift_right)),
        ("displaced", Val::Bool(p.displaced)),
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
            o.push((k, opt_num(v)));
        }
    }
    obj(o)
}

fn bounds_val(b: &NoteHeadBounds) -> Val {
    let n = |v: Option<f64>| v.map_or(Val::Null, Val::Num);
    let f = |v: Option<f64>| v.map_or(Val::Bool(false), Val::Num);
    obj(vec![
        ("y_top", n(b.y_top)),
        ("y_bottom", n(b.y_bottom)),
        ("displaced_x", n(b.displaced_x)),
        ("non_displaced_x", n(b.non_displaced_x)),
        ("highest_line", num(b.highest_line)),
        ("lowest_line", num(b.lowest_line)),
        ("highest_displaced_line", f(b.highest_displaced_line)),
        ("lowest_displaced_line", f(b.lowest_displaced_line)),
        ("highest_non_displaced_line", num(b.highest_non_displaced_line)),
        ("lowest_non_displaced_line", num(b.lowest_non_displaced_line)),
    ])
}

fn formatter_metrics_val(m: &FormatterMetrics) -> Val {
    obj(vec![
        ("freedom", obj(vec![("left", num(m.freedom.left)), ("right", num(m.freedom.right))])),
        ("duration", Val::Str(m.duration.clone())),
        ("iterations", num(m.iterations)),
        ("space", obj(vec![("used", num(m.space.used)), ("mean", num(m.space.mean)), ("deviation", num(m.space.deviation))])),
    ])
}

fn bbox_val(b: Option<BoundingBox>) -> Val {
    b.map_or(Val::Null, |b| host("BoundingBox", b))
}

pub fn construct(env: &mut Env, cls: &str, args: &[Val]) -> Option<OpResult> {
    let a = |i| arg(args, i);
    let r = (|| -> OpResult {
        Ok(match cls {
            "StaveNote" => Val::Note(env.vf.add_note(StaveNote::new(note_struct(&a(0))?)?)),
            "GraceNote" => Val::Note(env.vf.add_note(GraceNote::new(note_struct(&a(0))?)?)),
            "GhostNote" => {
                let n = match a(0) {
                    Val::Str(s) => GhostNote::new(&s)?,
                    v @ Val::Obj(_) => GhostNote::from_struct(note_struct(&v)?)?,
                    _ => return Err(OpError::Js("Ghost note must have valid initialization data".into())),
                };
                Val::Note(env.vf.add_note(n))
            }
            "NoteHead" => Val::Note(env.vf.add_note(NoteHead::new(head_options(&a(0))?)?)),
            "Accidental" => Val::Modifier(env.vf.add_modifier(Accidental::new(a(0).str()?)?)),
            "Dot" => Val::Modifier(env.vf.add_modifier(Dot::new())),
            "TickContext" => Val::TickContext(env.vf.add_tick_context(TickContext::new())),
            "ModifierContext" => Val::ModifierContext(env.vf.add_modifier_context(ModifierContext::new())),
            "Voice" => Val::Voice(env.vf.add_voice(voice_time(&a(0))?)),
            "Formatter" => host("Formatter", Formatter::new()),
            "Fraction" => host("Fraction", Fraction::new(a(0).opt_num()?.unwrap_or(1.0), a(1).opt_num()?.unwrap_or(1.0))),
            "BoundingBox" => host("BoundingBox", BoundingBox::new(a(0).num()?, a(1).num()?, a(2).num()?, a(3).num()?)),
            _ => return Err(OpError::Unsupported(String::new())),
        })
    })();
    match r {
        Err(OpError::Unsupported(s)) if s.is_empty() => None,
        r => Some(r),
    }
}

fn note_call(env: &mut Env, id: NoteId, method: &str, args: &[Val]) -> OpResult {
    let a = |i| arg(args, i);
    let this = Val::Note(id);
    let vf = &mut env.vf;
    let is_stave = vf[id].is_stave_note();
    let need_stave = |what: &str| -> Result<(), OpError> {
        if is_stave { Ok(()) } else { unsupported(format!("{what} on a non-StaveNote")) }
    };
    match method {
        "setStave" => Note::set_stave(vf, id, stave_id(&a(0))?),
        "getStave" => return Ok(vf[id].stave.map_or(Val::Null, Val::Stave)),
        "draw" => Note::draw(vf, id, &mut env.ctx)?,
        "drawWithStyle" => Note::draw_with_style(vf, id, &mut env.ctx)?,
        "preFormat" => Note::pre_format(vf, id),
        "postFormat" => Note::post_format(vf, id),
        "addToModifierContext" => {
            let Val::ModifierContext(mc) = a(0) else { return unsupported("addToModifierContext argument") };
            Note::add_to_modifier_context(vf, id, mc);
        }
        "addAccidental" | "addArticulation" | "addAnnotation" | "addModifier" => {
            let (index, m) = if is_stave { (a(0), a(1)) } else { (a(1), a(0)) };
            let Val::Modifier(m) = m else { return unsupported(format!("{method} argument")) };
            let index = index.opt_num()?.unwrap_or(0.0) as usize;
            Note::add_modifier(vf, id, m, index);
        }
        "addStroke" => {
            let Val::Modifier(m) = a(1) else { return unsupported("addStroke argument") };
            Note::add_stroke(vf, id, a(0).num()? as usize, m);
        }
        "addDot" => {
            need_stave(method)?;
            StaveNote::add_dot(vf, id, a(0).num()? as usize);
        }
        "addDotToAll" => {
            need_stave(method)?;
            StaveNote::add_dot_to_all(vf, id);
        }
        "setStyle" => vf[id].set_style(style(&a(0))?),
        "getStyle" => return Ok(style_val(vf[id].get_style())),
        "setKeyStyle" => {
            need_stave(method)?;
            StaveNote::set_key_style(&mut vf[id], a(0).num()? as usize, style(&a(1))?);
        }
        "setStemStyle" => {
            need_stave(method)?;
            StaveNote::set_stem_style(&mut vf[id], style(&a(0))?);
        }
        "getStemStyle" => return Ok(style_val(StaveNote::get_stem_style(&vf[id]))),
        "setFlagStyle" => StaveNote::set_flag_style(&mut vf[id], style(&a(0))?),
        "setLedgerLineStyle" => StaveNote::set_ledger_line_style(&mut vf[id], style(&a(0))?),
        "setStemDirection" => Note::set_stem_direction(vf, id, a(0).opt_num()?)?,
        "getStemDirection" => return Ok(num(vf[id].get_stem_direction())),
        "setStemLength" => {
            vf[id].set_stem_length(a(0).num()?);
        }
        "getStemLength" => return Ok(num(vf[id].get_stem_length())),
        "getStemExtension" => return Ok(num(vf[id].get_stem_extension())),
        "getStemMinumumLength" => return Ok(num(vf[id].get_stem_minumum_length())),
        "getStemExtents" => {
            let e = vf[id].get_stem_extents();
            return Ok(obj(vec![("topY", num(e.top_y)), ("baseY", num(e.base_y))]));
        }
        "getStemX" => return Ok(num(vf[id].get_stem_x(vf))),
        "getCenterGlyphX" => return Ok(num(vf[id].get_center_glyph_x(vf))),
        "getTicks" => return Ok(host("Fraction", vf[id].get_ticks())),
        "getIntrinsicTicks" => return Ok(num(vf[id].get_intrinsic_ticks())),
        "getNoteType" => return Ok(Val::Str(vf[id].get_note_type().to_string())),
        "getDuration" => return Ok(Val::Str(vf[id].get_duration().to_string())),
        "getCategory" => return Ok(Val::Str(vf[id].get_category().to_string())),
        "getKeys" => {
            need_stave(method)?;
            return Ok(Val::Arr(StaveNote::get_keys(&vf[id]).iter().map(|k| Val::Str(k.clone())).collect()));
        }
        "getKeyProps" => {
            need_stave(method)?;
            return Ok(Val::Arr(StaveNote::get_key_props(&vf[id]).iter().map(key_props_val).collect()));
        }
        "getKeyLine" => return Ok(num(StaveNote::get_key_line(&vf[id], a(0).num()? as usize))),
        "setKeyLine" => StaveNote::set_key_line(vf, id, a(0).num()? as usize, a(1).num()?),
        "getYs" => return Ok(Val::Arr(vf[id].get_ys()?.iter().map(|&y| num(y)).collect())),
        "getX" => return Ok(num(vf[id].get_x(vf))),
        "getAbsoluteX" => {
            Note::format_stave(vf, id);
            return Ok(num(vf[id].get_absolute_x(vf)));
        }
        "getXShift" => return Ok(num(vf[id].get_x_shift())),
        "setXShift" => {
            vf[id].set_x_shift(a(0).num()?);
        }
        "getWidth" => return Ok(num(vf[id].get_width(vf))),
        "getGlyphWidth" => return Ok(num(vf[id].get_glyph_width())),
        "getMetrics" => {
            let m = vf[id].get_metrics(vf);
            return Ok(obj(vec![
                ("width", num(m.width)),
                ("noteWidth", num(m.note_width)),
                ("left_shift", num(m.left_shift)),
                ("modLeftPx", num(m.mod_left_px)),
                ("modRightPx", num(m.mod_right_px)),
                ("extraLeftPx", num(m.extra_left_px)),
                ("extraRightPx", num(m.extra_right_px)),
            ]));
        }
        "getFormatterMetrics" => return Ok(formatter_metrics_val(&vf[id].formatter_metrics)),
        "getBoundingBox" => {
            Note::format_stave(vf, id);
            return Ok(bbox_val(vf[id].get_bounding_box(vf)));
        }
        "getNoteHeadBounds" => {
            need_stave(method)?;
            return Ok(bounds_val(&StaveNote::get_note_head_bounds(&vf[id], vf)));
        }
        "getNoteHeadBeginX" => return Ok(num(StaveNote::get_note_head_begin_x(&vf[id], vf))),
        "getNoteHeadEndX" => return Ok(num(StaveNote::get_note_head_end_x(&vf[id], vf))),
        "getTieRightX" => return Ok(num(StaveNote::get_tie_right_x(&vf[id], vf))),
        "getTieLeftX" => return Ok(num(StaveNote::get_tie_left_x(&vf[id], vf))),
        "getLineNumber" => return Ok(num(vf[id].get_line_number(matches!(a(0), Val::Bool(true))))),
        "getLineForRest" => return Ok(num(vf[id].get_line_for_rest())),
        "getModifierStartXY" => {
            let force = a(2).field("forceFlagRight").is_some_and(|v| matches!(v, Val::Bool(true)));
            let p = vf[id].get_modifier_start_xy(vf, position(&a(0))?, a(1).opt_num()?.unwrap_or(0.0) as usize, force)?;
            return Ok(obj(vec![("x", num(p.x)), ("y", num(p.y))]));
        }
        "getYForTopText" => return Ok(num(vf[id].get_y_for_top_text(vf, a(0).num()?))),
        "getYForBottomText" => return Ok(num(vf[id].get_y_for_bottom_text(vf, a(0).num()?))),
        "isRest" => return Ok(Val::Bool(vf[id].is_rest())),
        "isChord" => return Ok(Val::Bool(StaveNote::is_chord(&vf[id]))),
        "hasStem" => return Ok(Val::Bool(vf[id].has_stem())),
        "hasFlag" => return Ok(Val::Bool(vf[id].has_flag())),
        "isDisplaced" => {
            return Ok(Val::Bool(match &vf[id].kind {
                NoteKind::NoteHead(h) => h.displaced,
                _ => StaveNote::is_displaced(&vf[id]),
            }));
        }
        "getVoiceShiftWidth" => return Ok(num(StaveNote::get_voice_shift_width(&vf[id]))),
        "getAccidentals" => return Ok(Val::Arr(StaveNote::get_accidentals(&vf[id], vf).into_iter().map(Val::Modifier).collect())),
        "getDots" => {
            if is_stave {
                return Ok(Val::Arr(StaveNote::get_dot_modifiers(&vf[id], vf).into_iter().map(Val::Modifier).collect()));
            }
            return Ok(num(vf[id].get_dots()));
        }
        "getModifiers" => return Ok(Val::Arr(vf[id].get_modifiers().iter().map(|&m| Val::Modifier(m)).collect())),
        "getTickContext" => return Ok(vf[id].tick_context.map_or(Val::Null, Val::TickContext)),
        "getModifierContext" => return Ok(vf[id].modifier_context.map_or(Val::Null, Val::ModifierContext)),
        "getVoice" => return Ok(Val::Voice(vf[id].get_voice()?)),
        "setCenterAlignment" => {
            vf[id].set_center_alignment(a(0).bool()?);
        }
        "isCenterAligned" => return Ok(Val::Bool(vf[id].is_center_aligned())),
        "getCenterXShift" => return Ok(num(vf[id].get_center_x_shift())),
        "shouldIgnoreTicks" => return Ok(Val::Bool(vf[id].should_ignore_ticks())),
        "getLine" | "getY" => {
            let NoteKind::NoteHead(h) = &vf[id].kind else { return unsupported(format!("{method} on a note")) };
            return Ok(num(if method == "getLine" { h.line } else { h.y }));
        }
        "autoStem" => {
            need_stave(method)?;
            StaveNote::auto_stem(&mut vf[id])?;
        }
        "reset" => Note::reset(vf, id),
        "buildFlag" => vf[id].build_flag(),
        "calcExtraPx" => StaveNote::calc_extra_px(&mut vf[id]),
        _ => return unsupported(format!("Note.{method}")),
    }
    Ok(this)
}

fn owned_head_call(env: &mut Env, id: NoteId, i: usize, method: &str, args: &[Val]) -> OpResult {
    let vf = &mut env.vf;
    let NoteKind::Stave(s) = &mut vf[id].kind else { return unsupported("note head of a non-StaveNote") };
    let head = s.note_heads.get_mut(i).ok_or_else(|| OpError::Js("no such note head".into()))?;
    let h = NoteHead::head(head);
    Ok(match method {
        "isDisplaced" => Val::Bool(h.is_displaced()),
        "getLine" => num(h.get_line()),
        "getY" => num(h.get_y()),
        "getAbsoluteX" => num(NoteHead::get_absolute_x(head, None)),
        "getWidth" => num(head.width),
        "getStyle" => style_val(head.get_style()),
        "setStyle" => {
            head.element.style = style(&arg(args, 0))?;
            Val::OwnedNoteHead(id, i)
        }
        _ => return unsupported(format!("NoteHead.{method}")),
    })
}

fn modifier_call(env: &mut Env, id: pauta_engrave::vf::ModifierId, method: &str, args: &[Val]) -> OpResult {
    let a = |i| arg(args, i);
    let this = Val::Modifier(id);
    let vf = &mut env.vf;
    match method {
        "setAsCautionary" => {
            if !matches!(vf[id].kind, ModifierKind::Accidental(_)) {
                return unsupported("setAsCautionary on a non-Accidental");
            }
            Accidental::set_as_cautionary(&mut vf[id]);
        }
        "getWidth" => return Ok(num(vf[id].get_width())),
        "setWidth" => {
            vf[id].set_width(a(0).num()?);
        }
        "getCategory" => return Ok(Val::Str(vf[id].get_category().to_string())),
        "getIndex" => return Ok(vf[id].get_index().map_or(Val::Null, |i| num(i as f64))),
        "setIndex" => {
            vf[id].set_index(a(0).num()? as usize);
        }
        "getNote" => return Ok(vf[id].get_note().map_or(Val::Null, Val::Note)),
        "setNote" => Modifier::set_note(vf, id, note_id(&a(0))?),
        "getPosition" => return Ok(num(f64::from(vf[id].get_position() as i32))),
        "setPosition" => {
            vf[id].set_position(position(&a(0))?);
        }
        "setXShift" => vf[id].set_x_shift(a(0).num()?),
        "getXShift" => return Ok(num(vf[id].get_x_shift())),
        "setYShift" => {
            vf[id].set_y_shift(a(0).num()?);
        }
        "setTextLine" => {
            vf[id].set_text_line(a(0).num()?);
        }
        "setDotShiftY" => Dot::set_dot_shift_y(&mut vf[id], a(0).num()?),
        "setStyle" => {
            vf[id].element.style = style(&a(0))?;
        }
        "draw" => Modifier::draw(vf, id, &mut env.ctx)?,
        "drawWithStyle" => Modifier::draw_with_style(vf, id, &mut env.ctx)?,
        "getAttribute" => {
            return Ok(vf[id].element.get_attribute(a(0).str()?).map_or(Val::Undefined, |s| Val::Str(s.to_string())));
        }
        _ => return unsupported(format!("Modifier.{method}")),
    }
    Ok(this)
}

fn tick_context_call(env: &mut Env, tc: pauta_engrave::vf::TickContextId, method: &str, args: &[Val]) -> OpResult {
    let a = |i| arg(args, i);
    let this = Val::TickContext(tc);
    let vf = &mut env.vf;
    match method {
        "addTickable" => {
            TickContext::add_tickable(vf, tc, note_id(&a(0))?);
        }
        "preFormat" => TickContext::pre_format(vf, tc),
        "postFormat" => {
            vf[tc].post_format();
        }
        "setX" => {
            vf[tc].set_x(a(0).num()?);
        }
        "getX" => return Ok(num(vf[tc].get_x())),
        "setXBase" => vf[tc].set_x_base(a(0).num()?),
        "setXOffset" => vf[tc].set_x_offset(a(0).num()?),
        "getXBase" => return Ok(num(vf[tc].get_x_base())),
        "getXOffset" => return Ok(num(vf[tc].get_x_offset())),
        "setPadding" => {
            vf[tc].set_padding(a(0).num()?);
        }
        "getWidth" => return Ok(num(vf[tc].get_width())),
        "getMetrics" => {
            let m = vf[tc].get_metrics();
            return Ok(obj(vec![
                ("width", num(m.width)),
                ("notePx", num(m.note_px)),
                ("extraLeftPx", num(m.extra_left_px)),
                ("extraRightPx", num(m.extra_right_px)),
            ]));
        }
        "getExtraPx" => {
            let e = vf[tc].get_extra_px(vf);
            return Ok(obj(vec![
                ("left", num(e.left)),
                ("right", num(e.right)),
                ("extraLeft", num(e.extra_left)),
                ("extraRight", num(e.extra_right)),
            ]));
        }
        "getMaxTicks" => return Ok(host("Fraction", vf[tc].get_max_ticks())),
        "getMinTicks" => return Ok(vf[tc].get_min_ticks().map_or(Val::Null, |f| host("Fraction", f))),
        "getCurrentTick" => return Ok(host("Fraction", vf[tc].get_current_tick())),
        "setCurrentTick" => {
            let f = with_host::<Fraction, _>(&a(0), |f| *f).ok_or_else(|| OpError::Unsupported("setCurrentTick arg".into()))?;
            vf[tc].set_current_tick(f);
        }
        "getTickables" => return Ok(Val::Arr(vf[tc].get_tickables().iter().map(|&t| Val::Note(t)).collect())),
        "getFormatterMetrics" => return Ok(formatter_metrics_val(&vf[tc].formatter_metrics)),
        _ => return unsupported(format!("TickContext.{method}")),
    }
    Ok(this)
}

fn modifier_context_call(env: &mut Env, mc: pauta_engrave::vf::ModifierContextId, method: &str, args: &[Val]) -> OpResult {
    let a = |i| arg(args, i);
    let this = Val::ModifierContext(mc);
    let vf = &mut env.vf;
    match method {
        "addModifier" => match a(0) {
            Val::Modifier(m) => ModifierContext::add_modifier(vf, mc, m),
            Val::Note(n) => ModifierContext::add_note(vf, mc, n),
            _ => return unsupported("ModifierContext.addModifier argument"),
        },
        "preFormat" => ModifierContext::pre_format(vf, mc),
        "postFormat" => ModifierContext::post_format(vf, mc),
        "getWidth" => return Ok(num(vf[mc].get_width())),
        "getExtraLeftPx" => return Ok(num(vf[mc].get_extra_left_px())),
        "getExtraRightPx" => return Ok(num(vf[mc].get_extra_right_px())),
        "getState" => {
            let s = vf[mc].get_state();
            return Ok(obj(vec![
                ("left_shift", num(s.left_shift)),
                ("right_shift", num(s.right_shift)),
                ("text_line", num(s.text_line)),
                ("top_text_line", num(s.top_text_line)),
            ]));
        }
        "getMetrics" => {
            let m = vf[mc].get_metrics()?;
            return Ok(obj(vec![("width", num(m.width))]));
        }
        _ => return unsupported(format!("ModifierContext.{method}")),
    }
    Ok(this)
}

fn voice_call(env: &mut Env, v: VoiceId, method: &str, args: &[Val]) -> OpResult {
    let a = |i| arg(args, i);
    let this = Val::Voice(v);
    let vf = &mut env.vf;
    match method {
        "addTickable" => Voice::add_tickable(vf, v, note_id(&a(0))?)?,
        "addTickables" => Voice::add_tickables(vf, v, &note_ids(&a(0))?)?,
        "setStrict" => {
            vf[v].set_strict(a(0).bool()?);
        }
        "setMode" => {
            let m = Mode::from_value(a(0).num()?).ok_or_else(|| OpError::Unsupported("voice mode".into()))?;
            vf[v].set_mode(m);
        }
        "getMode" => return Ok(num(f64::from(vf[v].get_mode() as i32))),
        "setStave" => {
            vf[v].set_stave(stave_id(&a(0))?);
        }
        "draw" => {
            if !matches!(a(0), Val::Ctx | Val::Undefined) {
                return unsupported("Voice.draw context");
            }
            Voice::draw(vf, v, &mut env.ctx, opt_stave(&a(1))?)?;
        }
        "preFormat" => Voice::pre_format(vf, v),
        "getBoundingBox" => return Ok(bbox_val(Voice::get_bounding_box(vf, v)?)),
        "getTotalTicks" => return Ok(host("Fraction", vf[v].get_total_ticks())),
        "getTicksUsed" => return Ok(host("Fraction", vf[v].get_ticks_used())),
        "getSmallestTickCount" => return Ok(host("Fraction", vf[v].get_smallest_tick_count())),
        "getResolutionMultiplier" => return Ok(num(vf[v].get_resolution_multiplier())),
        "getActualResolution" => return Ok(num(vf[v].get_actual_resolution())),
        "isComplete" => return Ok(Val::Bool(vf[v].is_complete())),
        "getTickables" => return Ok(Val::Arr(vf[v].get_tickables().iter().map(|&t| Val::Note(t)).collect())),
        "getLargestTickWidth" => return Ok(num(vf[v].get_largest_tick_width())),
        _ => return unsupported(format!("Voice.{method}")),
    }
    Ok(this)
}

fn formatter_call(env: &mut Env, this: &Val, method: &str, args: &[Val]) -> OpResult {
    let a = |i| arg(args, i);
    let Val::Host(_, rc) = this else { unreachable!() };
    let mut b = rc.borrow_mut();
    let f = b.downcast_mut::<Formatter>().expect("formatter");
    let vf = &mut env.vf;
    match method {
        "joinVoices" => {
            f.join_voices(vf, &voice_ids(&a(0))?)?;
        }
        "format" => {
            let w = a(1).opt_num()?.unwrap_or(0.0);
            f.format(vf, &voice_ids(&a(0))?, w, format_options(&a(2))?)?;
        }
        "formatToStave" => {
            f.format_to_stave(vf, &voice_ids(&a(0))?, stave_id(&a(1))?, format_options(&a(2))?)?;
        }
        "preCalculateMinTotalWidth" => {
            let voices = match a(0) {
                Val::Undefined => None,
                v => Some(voice_ids(&v)?),
            };
            return Ok(num(f.pre_calculate_min_total_width(vf, voices.as_deref())?));
        }
        "getMinTotalWidth" => return Ok(num(f.get_min_total_width()?)),
        "createTickContexts" => {
            f.create_tick_contexts(vf, &voice_ids(&a(0))?)?;
        }
        "createModifierContexts" => {
            f.create_modifier_contexts(vf, &voice_ids(&a(0))?)?;
        }
        "preFormat" => {
            let voices = match a(2) {
                Val::Undefined => None,
                v => Some(voice_ids(&v)?),
            };
            f.pre_format(vf, a(0).opt_num()?.unwrap_or(0.0), voices.as_deref(), opt_stave(&a(3))?);
        }
        "postFormat" => {
            f.post_format(vf);
        }
        "evaluate" => {
            f.evaluate(vf);
        }
        "tune" => {
            f.tune(vf);
        }
        "alignRests" => f.align_rests(vf, &voice_ids(&a(0))?, matches!(a(1), Val::Bool(true)))?,
        _ => return unsupported(format!("Formatter.{method}")),
    }
    drop(b);
    Ok(this.clone())
}

fn static_call(env: &mut Env, class: &str, method: &str, args: &[Val]) -> Option<OpResult> {
    let a = |i| arg(args, i);
    let r = (|| -> OpResult {
        match (class, method) {
            ("Formatter", "SimpleFormat") => {
                let x = a(1).opt_num()?.unwrap_or(0.0);
                let padding = a(2).field("paddingBetween").map(|v| v.num()).transpose()?;
                Formatter::simple_format(&mut env.vf, &note_ids(&a(0))?, x, padding);
                Ok(Val::Undefined)
            }
            ("Formatter", "FormatAndDraw") => {
                let mut o = FormatAndDrawOptions::default();
                match a(3) {
                    Val::Bool(b) => o.auto_beam = b,
                    Val::Obj(_) => {
                        o.auto_beam = matches!(a(3).field("auto_beam"), Some(Val::Bool(true)));
                        o.align_rests = matches!(a(3).field("align_rests"), Some(Val::Bool(true)));
                    }
                    _ => {}
                }
                let bb = Formatter::format_and_draw(&mut env.vf, &mut env.ctx, stave_id(&a(1))?, &note_ids(&a(2))?, o)?;
                Ok(bbox_val(bb))
            }
            ("Formatter", "AlignRestsToNotes") => {
                Formatter::align_rests_to_notes(&mut env.vf, &note_ids(&a(0))?, matches!(a(1), Val::Bool(true)), matches!(a(2), Val::Bool(true)));
                Ok(Val::Class("Formatter".into()))
            }
            ("Formatter", "plotDebugging") => {
                let Val::Host(_, rc) = a(1) else { return unsupported("plotDebugging formatter") };
                let b = rc.borrow();
                let f = b.downcast_ref::<Formatter>().expect("formatter");
                Formatter::plot_debugging(&mut env.ctx, f, a(2).num()?, a(3).num()?, a(4).num()?);
                Ok(Val::Undefined)
            }
            ("Note", "plotMetrics") => {
                Note::plot_metrics(&mut env.ctx, &env.vf, note_id(&a(1))?, a(2).num()?);
                Ok(Val::Undefined)
            }
            ("Accidental", "applyAccidentals") => {
                let key = a(1).opt_str()?.map(str::to_string);
                Accidental::apply_accidentals(&mut env.vf, &voice_ids(&a(0))?, key.as_deref())?;
                Ok(Val::Undefined)
            }
            ("TickContext", "getNextContext") => {
                let Val::TickContext(tc) = a(0) else { return unsupported("getNextContext argument") };
                Ok(TickContext::get_next_context(&env.vf, tc).map_or(Val::Undefined, Val::TickContext))
            }
            _ => Err(OpError::Unsupported(String::new())),
        }
    })();
    match r {
        Err(OpError::Unsupported(s)) if s.is_empty() => None,
        r => Some(r),
    }
}

pub fn call(env: &mut Env, this: &Val, method: &str, args: &[Val]) -> Option<OpResult> {
    match this {
        Val::Note(id) => Some(note_call(env, *id, method, args)),
        Val::OwnedNoteHead(id, i) => Some(owned_head_call(env, *id, *i, method, args)),
        Val::Modifier(id) => Some(modifier_call(env, *id, method, args)),
        Val::TickContext(tc) => Some(tick_context_call(env, *tc, method, args)),
        Val::ModifierContext(mc) => Some(modifier_context_call(env, *mc, method, args)),
        Val::Voice(v) => Some(voice_call(env, *v, method, args)),
        Val::Host("Formatter", _) => Some(formatter_call(env, this, method, args)),
        Val::Host("Fraction", _) => {
            let mut f = with_host::<Fraction, _>(this, |f| *f).expect("fraction");
            Some(match method {
                "value" => Ok(num(f.value())),
                "simplify" => {
                    f.simplify();
                    Ok(host("Fraction", f))
                }
                "toString" => Ok(Val::Str(f.to_string())),
                _ => unsupported(format!("Fraction.{method}")),
            })
        }
        Val::Host("BoundingBox", _) => {
            let b = with_host::<BoundingBox, _>(this, |b| *b).expect("bbox");
            Some(match method {
                "getX" => Ok(num(b.get_x())),
                "getY" => Ok(num(b.get_y())),
                "getW" => Ok(num(b.get_w())),
                "getH" => Ok(num(b.get_h())),
                "draw" => {
                    if !matches!(arg(args, 0), Val::Ctx) {
                        return Some(unsupported("BoundingBox.draw without ctx"));
                    }
                    let (x, y) = (arg(args, 1).opt_num().ok().flatten(), arg(args, 2).opt_num().ok().flatten());
                    b.draw(&mut env.ctx, x.unwrap_or(0.0), y.unwrap_or(0.0));
                    Ok(Val::Undefined)
                }
                "mergeWith" => {
                    let Some(other) = with_host::<BoundingBox, _>(&arg(args, 0), |b| *b) else {
                        return Some(unsupported("mergeWith argument"));
                    };
                    with_host::<BoundingBox, _>(this, |b| {
                        b.merge_with(&other, None);
                    });
                    Ok(this.clone())
                }
                _ => unsupported(format!("BoundingBox.{method}")),
            })
        }
        Val::Class(c) => static_call(env, c, method, args),
        _ => None,
    }
}

pub fn get(env: &mut Env, this: &Val, path: &str) -> Option<OpResult> {
    if let (Val::Note(id), Some(rest)) = (this, path.strip_prefix("note_heads."))
        && let Some((i, field)) = rest.split_once('.')
        && let Ok(i) = i.parse::<usize>()
    {
        return get(env, &Val::OwnedNoteHead(*id, i), field);
    }
    let vf = &env.vf;
    match this {
        Val::Note(id) => {
            let n = &vf[*id];
            Some(Ok(match path {
                "note_heads" => match &n.kind {
                    NoteKind::Stave(s) => Val::Arr((0..s.note_heads.len()).map(|i| Val::OwnedNoteHead(*id, i)).collect()),
                    _ => Val::Undefined,
                },
                p if p.starts_with("note_heads.") => {
                    let i: usize = p["note_heads.".len()..].parse().ok()?;
                    Val::OwnedNoteHead(*id, i)
                }
                "width" => num(n.width),
                "x_shift" => num(n.x_shift),
                "ys" => Val::Arr(n.ys.iter().map(|&y| num(y)).collect()),
                "dots" => num(n.dots),
                "duration" => Val::Str(n.duration.clone()),
                "noteType" => Val::Str(n.note_type.clone()),
                "stem_direction" => num(n.stem_direction),
                "renderFlag" => Val::Bool(n.render_flag),
                "preFormatted" => Val::Bool(n.pre_formatted),
                "postFormatted" => Val::Bool(n.post_formatted),
                "extraLeftPx" => num(n.extra_left_px),
                "extraRightPx" => num(n.extra_right_px),
                "left_modPx" => num(n.left_mod_px),
                "right_modPx" => num(n.right_mod_px),
                "center_x_shift" => num(n.center_x_shift),
                "glyph.position" => n.glyph.as_ref().and_then(|g| g.position.clone()).map_or(Val::Undefined, Val::Str),
                "render_options.stave_padding" => num(n.render_options.stave_padding),
                "render_options.glyph_font_scale" => opt_num(n.render_options.glyph_font_scale),
                "paddingRight" => match &n.kind {
                    NoteKind::Stave(s) => num(s.padding_right),
                    _ => Val::Undefined,
                },
                "displaced" => match &n.kind {
                    NoteKind::Stave(s) => Val::Bool(s.displaced),
                    NoteKind::NoteHead(h) => Val::Bool(h.displaced),
                    _ => Val::Undefined,
                },
                "keyProps" => match &n.kind {
                    NoteKind::Stave(s) => Val::Arr(s.key_props.iter().map(key_props_val).collect()),
                    _ => Val::Undefined,
                },
                "attrs.id" => Val::Str(n.element.attrs.id.clone()),
                "attrs.type" => Val::Str(n.element.attrs.type_.clone()),
                "formatterMetrics" => formatter_metrics_val(&n.formatter_metrics),
                _ => return Some(unsupported(format!("Note.{path} (get)"))),
            }))
        }
        Val::OwnedNoteHead(id, i) => {
            let NoteKind::Stave(s) = &vf[*id].kind else { return None };
            let head = s.note_heads.get(*i)?;
            let h = NoteHead::head(head);
            Some(Ok(match path {
                "note_type" => h.note_type.clone().map_or(Val::Undefined, Val::Str),
                "glyph_code" => Val::Str(h.glyph_code.clone()),
                "x" => num(h.x),
                "y" => num(h.y),
                "line" => num(h.line),
                "displaced" => Val::Bool(h.displaced),
                "width" => num(head.width),
                _ => return Some(unsupported(format!("NoteHead.{path} (get)"))),
            }))
        }
        Val::Modifier(id) => {
            let m = &vf[*id];
            Some(Ok(match path {
                "width" => num(m.width),
                "x_shift" => num(m.x_shift),
                "y_shift" => num(m.y_shift),
                "index" => m.index.map_or(Val::Null, |i| num(i as f64)),
                "position" => num(f64::from(m.position as i32)),
                "dot_shiftY" => num(Dot::get_dot_shift_y(m)),
                "type" => match &m.kind {
                    ModifierKind::Accidental(a) => Val::Str(a.type_.clone()),
                    _ => Val::Undefined,
                },
                "cautionary" => match &m.kind {
                    ModifierKind::Accidental(a) => Val::Bool(a.cautionary),
                    _ => Val::Undefined,
                },
                _ => return Some(unsupported(format!("Modifier.{path} (get)"))),
            }))
        }
        Val::TickContext(tc) => {
            let c = &vf[*tc];
            Some(Ok(match path {
                "x" => num(c.x),
                "width" => num(c.width),
                "padding" => num(c.padding),
                "notePx" => num(c.note_px),
                "extraLeftPx" => num(c.extra_left_px),
                "extraRightPx" => num(c.extra_right_px),
                "formatterMetrics" => formatter_metrics_val(&c.formatter_metrics),
                _ => return Some(unsupported(format!("TickContext.{path} (get)"))),
            }))
        }
        Val::ModifierContext(mc) => {
            let c = &vf[*mc];
            Some(Ok(match path {
                "width" => num(c.width),
                "state" => obj(vec![
                    ("left_shift", num(c.state.left_shift)),
                    ("right_shift", num(c.state.right_shift)),
                    ("text_line", num(c.state.text_line)),
                    ("top_text_line", num(c.state.top_text_line)),
                ]),
                _ => return Some(unsupported(format!("ModifierContext.{path} (get)"))),
            }))
        }
        Val::Voice(v) => {
            let voice = &vf[*v];
            Some(Ok(match path {
                "mode" => num(f64::from(voice.mode as i32)),
                "resolutionMultiplier" => num(voice.resolution_multiplier),
                "totalTicks" => host("Fraction", voice.total_ticks),
                "ticksUsed" => host("Fraction", voice.ticks_used),
                _ => return Some(unsupported(format!("Voice.{path} (get)"))),
            }))
        }
        Val::Host("Fraction", _) => {
            let f = with_host::<Fraction, _>(this, |f| *f)?;
            Some(Ok(match path {
                "numerator" => num(f.numerator),
                "denominator" => num(f.denominator),
                _ => return Some(unsupported(format!("Fraction.{path} (get)"))),
            }))
        }
        Val::Host("BoundingBox", _) => {
            let b = with_host::<BoundingBox, _>(this, |b| *b)?;
            Some(Ok(match path {
                "x" => num(b.x),
                "y" => num(b.y),
                "w" => num(b.w),
                "h" => num(b.h),
                _ => return Some(unsupported(format!("BoundingBox.{path} (get)"))),
            }))
        }
        Val::Host("Formatter", rc) => {
            let b = rc.borrow();
            let f = b.downcast_ref::<Formatter>()?;
            Some(Ok(match path {
                "minTotalWidth" => num(f.min_total_width),
                "hasMinTotalWidth" => Val::Bool(f.has_min_total_width),
                "totalCost" => num(f.total_cost),
                "justifyWidth" => num(f.justify_width),
                "lossHistory" => f.loss_history.as_ref().map_or(Val::Undefined, |h| Val::Arr(h.iter().map(|&l| num(l)).collect())),
                "contextGaps.total" => num(f.context_gaps.total),
                "contextGaps.gaps" => Val::Arr(
                    f.context_gaps.gaps.iter().map(|g| obj(vec![("x1", num(g.x1)), ("x2", num(g.x2))])).collect(),
                ),
                "tickContexts.list" => {
                    Val::Arr(f.tick_contexts.as_ref().map_or(Vec::new(), |c| c.list.iter().map(|&t| num(t)).collect()))
                }
                "tickContexts.array" => Val::Arr(
                    f.tick_contexts.as_ref().map_or(Vec::new(), |c| c.array.iter().map(|&t| Val::TickContext(t)).collect()),
                ),
                "tickContexts.resolutionMultiplier" => {
                    f.tick_contexts.as_ref().map_or(Val::Undefined, |c| num(c.resolution_multiplier))
                }
                "totalTicks" => host("Fraction", f.total_ticks),
                _ => return Some(unsupported(format!("Formatter.{path} (get)"))),
            }))
        }
        _ => None,
    }
}

pub fn set(env: &mut Env, this: &Val, path: &str, v: &Val) -> Option<Result<(), OpError>> {
    if let (Val::Note(id), Some(rest)) = (this, path.strip_prefix("note_heads."))
        && let Some((i, field)) = rest.split_once('.')
        && let Ok(i) = i.parse::<usize>()
    {
        return set(env, &Val::OwnedNoteHead(*id, i), field, v);
    }
    let vf = &mut env.vf;
    let r = (|| -> Result<(), OpError> {
        match this {
            Val::Note(id) => {
                let n = &mut vf[*id];
                match path {
                    "stagger_same_whole_notes" => match &mut n.kind {
                        NoteKind::Stave(s) => s.stagger_same_whole_notes = matches!(v, Val::Bool(true)),
                        _ => return unsupported("stagger_same_whole_notes on a non-StaveNote"),
                    },
                    "paddingRight" => match &mut n.kind {
                        NoteKind::Stave(s) => s.padding_right = v.num()?,
                        _ => return unsupported("paddingRight on a non-StaveNote"),
                    },
                    "ledgerLineStyle" => match &mut n.kind {
                        NoteKind::Stave(s) => s.ledger_line_style = style(v)?,
                        _ => return unsupported("ledgerLineStyle on a non-StaveNote"),
                    },
                    "renderFlag" => n.render_flag = v.bool()?,
                    "x_shift" => n.x_shift = v.num()?,
                    "render_options.stave_padding" => n.render_options.stave_padding = v.num()?,
                    _ => return unsupported(format!("Note.{path} (set)")),
                }
            }
            Val::OwnedNoteHead(id, i) => {
                let NoteKind::Stave(s) = &mut vf[*id].kind else { return unsupported("head of a non-StaveNote") };
                let head = s.note_heads.get_mut(*i).ok_or_else(|| OpError::Js("no such note head".into()))?;
                let h = NoteHead::head_mut(head);
                match path {
                    "note_type" => h.note_type = v.opt_str()?.map(str::to_string),
                    "glyph_code" => h.glyph_code = v.str()?.to_string(),
                    _ => return unsupported(format!("NoteHead.{path} (set)")),
                }
            }
            Val::Voice(id) => match path {
                // OSMD's `mvoice.ticksUsed = mvoice.totalTicks` for rest-only measures.
                "ticksUsed" => {
                    let f = with_host::<Fraction, _>(v, |f| *f).ok_or_else(|| OpError::Unsupported("ticksUsed value".into()))?;
                    vf[*id].ticks_used = f;
                }
                _ => return unsupported(format!("Voice.{path} (set)")),
            },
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
        "Stem.UP" | "StaveNote.STEM_UP" => 1.0,
        "Stem.DOWN" | "StaveNote.STEM_DOWN" => -1.0,
        "Voice.Mode.STRICT" => 1.0,
        "Voice.Mode.SOFT" => 2.0,
        "Voice.Mode.FULL" => 3.0,
        "RESOLUTION" => tables::RESOLUTION,
        "DEFAULT_NOTATION_FONT_SCALE" => tables::DEFAULT_NOTATION_FONT_SCALE,
        "GraceNote.SCALE" => GraceNote::SCALE,
        "GraceNote.LEDGER_LINE_OFFSET" => GraceNote::LEDGER_LINE_OFFSET,
        "TIME4_4.num_beats" => 4.0,
        _ => {
            if path == "TIME4_4" {
                return Some(obj(vec![("num_beats", num(4.0)), ("beat_value", num(4.0)), ("resolution", num(tables::RESOLUTION))]));
            }
            return None;
        }
    }))
}
