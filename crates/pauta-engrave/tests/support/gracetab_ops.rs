//! Ops on grace note groups, note sub-groups, clef notes and tab: `GraceNoteGroup`,
//! `NoteSubGroup`, `ClefNote`, `TabNote`, `Bend`, `Vibrato`, `Formatter.FormatAndDrawTab`, and
//! formatting to a stave that has a context (TabNotes measure their frets with it).
//!
//! Listed before note_ops so the TabNote/ClefNote methods and the modifier methods of these
//! kinds are handled here; everything else falls through.

use pauta_engrave::bend::{Bend, BendPhrase};
use pauta_engrave::clefnote::ClefNote;
use pauta_engrave::formatter::{FormatAndDrawOptions, FormatOptions, Formatter};
use pauta_engrave::gracenotegroup::GraceNoteGroup;
use pauta_engrave::modifier::{ModifierKind, Position};
use pauta_engrave::note::{Note, NoteKind};
use pauta_engrave::notesubgroup::NoteSubGroup;
use pauta_engrave::render_context::RenderContext;
use pauta_engrave::tabnote::{Fret, TabNote, TabPosition, TabStruct};
use pauta_engrave::vex::truthy;
use pauta_engrave::vf::{ModifierId, NoteId, StaveId, VoiceId};
use pauta_engrave::vibrato::Vibrato;
use pauta_engrave::voice::Voice;

use super::{Env, OpError, OpResult, Val, unsupported};

fn arg(args: &[Val], i: usize) -> Val {
    args.get(i).cloned().unwrap_or(Val::Undefined)
}

fn num(v: f64) -> Val {
    Val::Num(v)
}

/// JS truthiness of an argument.
fn truthy_val(v: &Val) -> bool {
    match v {
        Val::Undefined | Val::Null => false,
        Val::Bool(b) => *b,
        Val::Num(n) => truthy(*n),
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

fn fret(v: &Val) -> Result<Fret, OpError> {
    Ok(match v {
        Val::Num(n) => Fret::Num(*n),
        Val::Str(s) => Fret::Str(s.clone()),
        _ => return unsupported("fret"),
    })
}

fn fret_val(f: &Fret) -> Val {
    match f {
        Fret::Num(n) => num(*n),
        Fret::Str(s) => Val::Str(s.clone()),
    }
}

fn tab_struct(v: &Val) -> Result<TabStruct, OpError> {
    let mut t = TabStruct::default();
    let Val::Obj(kv) = v else { return unsupported("tab struct") };
    for (k, v) in kv {
        match k.as_str() {
            "positions" => {
                let Val::Arr(ps) = v else { return unsupported("positions") };
                for p in ps {
                    let str_ = p.field("str").ok_or_else(|| OpError::Unsupported("position str".into()))?.num()?;
                    let f = fret(p.field("fret").ok_or_else(|| OpError::Unsupported("position fret".into()))?)?;
                    t.positions.push(TabPosition { str_, fret: f });
                }
            }
            "duration" => t.duration = v.str()?.to_string(),
            "type" => t.type_ = v.opt_str()?.map(str::to_string),
            "dots" => t.dots = v.opt_num()?,
            "stem_direction" => t.stem_direction = v.opt_num()?,
            _ => return unsupported(format!("tab struct key {k}")),
        }
    }
    Ok(t)
}

fn phrase(v: &Val) -> Result<Vec<BendPhrase>, OpError> {
    let Val::Arr(items) = v else { return unsupported("bend phrase") };
    items
        .iter()
        .map(|p| {
            let type_ = p.field("type").ok_or_else(|| OpError::Unsupported("phrase type".into()))?.num()?;
            let text = p.field("text").map(|t| t.str().map(str::to_string)).transpose()?.unwrap_or_default();
            let mut b = BendPhrase::new(type_, &text);
            if let Some(w) = p.field("width") {
                b.width = Some(w.num()?);
            }
            Ok(b)
        })
        .collect()
}

pub fn construct(env: &mut Env, cls: &str, args: &[Val]) -> Option<OpResult> {
    let a = |i| arg(args, i);
    let r = (|| -> OpResult {
        Ok(match cls {
            "GraceNoteGroup" => {
                let notes = note_ids(&a(0))?;
                let m = GraceNoteGroup::new(&mut env.vf, &notes, truthy_val(&a(1)))?;
                Val::Modifier(env.vf.add_modifier(m))
            }
            "NoteSubGroup" => {
                let notes = note_ids(&a(0))?;
                let m = NoteSubGroup::new(&mut env.vf, &notes)?;
                Val::Modifier(env.vf.add_modifier(m))
            }
            "ClefNote" => Val::Note(env.vf.add_note(ClefNote::new(a(0).str()?, a(1).opt_str()?, a(2).opt_str()?)?)),
            "TabNote" => Val::Note(env.vf.add_note(TabNote::new(tab_struct(&a(0))?, truthy_val(&a(1)))?)),
            "Bend" => {
                let p = match a(2) {
                    Val::Undefined | Val::Null => None,
                    v => Some(phrase(&v)?),
                };
                Val::Modifier(env.vf.add_modifier(Bend::new(a(0).opt_str()?, truthy_val(&a(1)), p)))
            }
            "Vibrato" => Val::Modifier(env.vf.add_modifier(Vibrato::new())),
            _ => return Err(OpError::Unsupported(String::new())),
        })
    })();
    match r {
        Err(OpError::Unsupported(s)) if s.is_empty() => None,
        r => Some(r),
    }
}

fn tab_call(env: &mut Env, id: NoteId, method: &str, args: &[Val]) -> Option<OpResult> {
    let a = |i| arg(args, i);
    let this = Val::Note(id);
    let r = (|| -> OpResult {
        match method {
            "setStave" => {
                let s = stave_id(&a(0))?;
                let Env { vf, ctx, staves_with_context, .. } = env;
                let c: Option<&mut dyn RenderContext> = if staves_with_context.contains(&s) { Some(ctx) } else { None };
                Note::set_stave_ctx(vf, id, s, c);
            }
            "addDot" => {
                TabNote::add_dot(&mut env.vf, id);
            }
            "setGhost" => TabNote::set_ghost(&mut env.vf[id], truthy_val(&a(0))),
            "updateWidth" => TabNote::update_width(&mut env.vf[id]),
            "getPositions" => {
                return Ok(Val::Arr(
                    TabNote::get_positions(&env.vf[id])
                        .iter()
                        .map(|p| Val::Obj(vec![("str".into(), num(p.str_)), ("fret".into(), fret_val(&p.fret))]))
                        .collect(),
                ));
            }
            "getTieRightX" => {
                Note::format_stave(&mut env.vf, id);
                return Ok(num(TabNote::get_tie_right_x(&env.vf[id], &env.vf)));
            }
            "getTieLeftX" => {
                Note::format_stave(&mut env.vf, id);
                return Ok(num(TabNote::get_tie_left_x(&env.vf[id], &env.vf)));
            }
            "getStemY" => {
                let n = &env.vf[id];
                let s = n.stave.ok_or_else(|| OpError::Js("no stave".into()))?;
                return Ok(num(TabNote::get_stem_y(n, &env.vf[s])));
            }
            _ => return Err(OpError::Unsupported(String::new())),
        }
        Ok(this.clone())
    })();
    match r {
        Err(OpError::Unsupported(s)) if s.is_empty() => None,
        r => Some(r),
    }
}

fn clef_note_call(env: &mut Env, id: NoteId, method: &str, args: &[Val]) -> Option<OpResult> {
    let a = |i| arg(args, i);
    let r = (|| -> OpResult {
        match method {
            "setType" => ClefNote::set_type(&mut env.vf[id], a(0).str()?, a(1).opt_str()?, a(2).opt_str()?),
            "getClef" => {
                let c = ClefNote::get_clef(&env.vf[id]);
                return Ok(Val::Obj(vec![
                    ("code".into(), Val::Str(c.code.to_string())),
                    ("line".into(), c.line.map_or(Val::Undefined, num)),
                    ("point".into(), num(c.point)),
                ]));
            }
            _ => return Err(OpError::Unsupported(String::new())),
        }
        Ok(Val::Note(id))
    })();
    match r {
        Err(OpError::Unsupported(s)) if s.is_empty() => None,
        r => Some(r),
    }
}

fn modifier_call(env: &mut Env, id: ModifierId, method: &str, args: &[Val]) -> Option<OpResult> {
    let a = |i| arg(args, i);
    let this = Val::Modifier(id);
    let vf = &mut env.vf;
    let r = (|| -> OpResult {
        match (&vf[id].kind, method) {
            (ModifierKind::GraceNoteGroup(_), "beamNotes") => {
                let notes = match a(0) {
                    Val::Undefined | Val::Null => None,
                    v => Some(note_ids(&v)?),
                };
                GraceNoteGroup::beam_notes(vf, id, notes.as_deref())?;
            }
            (ModifierKind::GraceNoteGroup(_), "getGraceNotes") => {
                return Ok(Val::Arr(GraceNoteGroup::get_grace_notes(vf, id).into_iter().map(Val::Note).collect()));
            }
            (ModifierKind::GraceNoteGroup(_), "preFormat") => GraceNoteGroup::pre_format(vf, id),
            (ModifierKind::NoteSubGroup(_), "preFormat") => NoteSubGroup::pre_format(vf, id),
            (ModifierKind::GraceNoteGroup(_) | ModifierKind::NoteSubGroup(_), "getSpacingFromNextModifier") => {
                return Ok(num(vf[id].get_spacing_from_next_modifier()));
            }
            (ModifierKind::Bend(_), "setFont") => Bend::set_font(&mut vf[id], a(0).str()?),
            (ModifierKind::Bend(_), "getText") => {
                return Ok(Bend::get_text(&vf[id]).map_or(Val::Null, |t| Val::Str(t.to_string())));
            }
            (ModifierKind::Bend(_), "updateWidth") => Bend::update_width(&mut vf[id]),
            (ModifierKind::Vibrato(_), "setHarsh") => Vibrato::set_harsh(&mut vf[id], truthy_val(&a(0))),
            (ModifierKind::Vibrato(_), "setVibratoWidth") => Vibrato::set_vibrato_width(&mut vf[id], a(0).num()?),
            _ => return Err(OpError::Unsupported(String::new())),
        }
        Ok(this.clone())
    })();
    match r {
        Err(OpError::Unsupported(s)) if s.is_empty() => None,
        r => Some(r),
    }
}

/// `formatter.format` / `formatToStave` with `{ stave }` whose stave has a context.
fn formatter_call(env: &mut Env, this: &Val, method: &str, args: &[Val]) -> Option<OpResult> {
    let a = |i| arg(args, i);
    let (voices_arg, opts) = match method {
        "format" => (a(0), a(2)),
        "formatToStave" => (a(0), a(2)),
        _ => return None,
    };
    let stave = match opts.field("stave") {
        Some(Val::Stave(s)) if env.staves_with_context.contains(s) => *s,
        _ => return None,
    };
    let Val::Host(_, rc) = this else { return None };
    let r = (|| -> OpResult {
        let mut options = FormatOptions { align_rests: false, stave: Some(stave) };
        if let Val::Obj(kv) = &opts {
            for (k, v) in kv {
                match k.as_str() {
                    "align_rests" => options.align_rests = matches!(v, Val::Bool(true)),
                    "stave" | "context" => {}
                    _ => return unsupported(format!("format option {k}")),
                }
            }
        }
        let voices = voice_ids(&voices_arg)?;
        let mut b = rc.borrow_mut();
        let f = b.downcast_mut::<Formatter>().expect("formatter");
        let Env { vf, ctx, .. } = env;
        if method == "format" {
            let w = a(1).opt_num()?.unwrap_or(0.0);
            f.format_ctx(vf, &voices, w, options, Some(ctx))?;
        } else {
            f.format_to_stave_ctx(vf, &voices, stave_id(&a(1))?, options, Some(ctx))?;
        }
        Ok(this.clone())
    })();
    Some(r)
}

fn static_call(env: &mut Env, class: &str, method: &str, args: &[Val]) -> Option<OpResult> {
    let a = |i| arg(args, i);
    match (class, method) {
        ("Formatter", "FormatAndDrawTab") => Some((|| -> OpResult {
            let mut o = FormatAndDrawOptions { auto_beam: truthy_val(&a(5)), align_rests: false };
            match a(6) {
                Val::Bool(b) => o.auto_beam = b,
                Val::Obj(_) => {
                    if let Some(v) = a(6).field("auto_beam") {
                        o.auto_beam = truthy_val(v);
                    }
                    if let Some(v) = a(6).field("align_rests") {
                        o.align_rests = truthy_val(v);
                    }
                }
                _ => {}
            }
            let (tabstave, stave) = (stave_id(&a(1))?, stave_id(&a(2))?);
            let (tabnotes, notes) = (note_ids(&a(3))?, note_ids(&a(4))?);
            Formatter::format_and_draw_tab(&mut env.vf, &mut env.ctx, tabstave, stave, &tabnotes, &notes, o)?;
            Ok(Val::Undefined)
        })()),
        _ => None,
    }
}

pub fn call(env: &mut Env, this: &Val, method: &str, args: &[Val]) -> Option<OpResult> {
    match this {
        Val::Note(id) => match env.vf[*id].kind {
            NoteKind::Tab(_) => tab_call(env, *id, method, args),
            NoteKind::Clef(_) => clef_note_call(env, *id, method, args),
            _ => None,
        },
        Val::Modifier(id) => modifier_call(env, *id, method, args),
        Val::Host("Formatter", _) => formatter_call(env, this, method, args),
        Val::Voice(v) if method == "getBoundingBox" => {
            let stave = env.vf[*v].stave?;
            if !env.staves_with_context.contains(&stave) {
                return None;
            }
            let Env { vf, ctx, .. } = env;
            Some(Voice::get_bounding_box_ctx(vf, *v, Some(ctx)).map_err(OpError::from).map(|b| b.map_or(Val::Null, |b| super::note_ops::host("BoundingBox", b))))
        }
        Val::Class(c) => static_call(env, c, method, args),
        _ => None,
    }
}

pub fn get(env: &mut Env, this: &Val, path: &str) -> Option<OpResult> {
    let vf = &env.vf;
    match this {
        Val::Note(id) => match &vf[*id].kind {
            NoteKind::Tab(t) => Some(Ok(match path {
                "positions" => Val::Arr(
                    t.positions
                        .iter()
                        .map(|p| Val::Obj(vec![("str".into(), num(p.str_)), ("fret".into(), fret_val(&p.fret))]))
                        .collect(),
                ),
                "ghost" => Val::Bool(t.ghost),
                "render_options.draw_stem" => Val::Bool(t.render_options.draw_stem),
                "render_options.scale" => num(t.render_options.scale),
                "glyphs" => Val::Arr(
                    t.glyphs
                        .iter()
                        .map(|g| {
                            Val::Obj(vec![
                                ("text".into(), Val::Str(g.glyph.text.clone())),
                                ("code".into(), g.glyph.code.map_or(Val::Null, |c| Val::Str(c.to_string()))),
                                ("width".into(), num(g.glyph.get_width())),
                                ("shift_y".into(), num(g.glyph.shift_y)),
                            ])
                        })
                        .collect(),
                ),
                _ => return None,
            })),
            _ => None,
        },
        Val::Modifier(id) => {
            let m = &vf[*id];
            match (&m.kind, path) {
                (ModifierKind::GraceNoteGroup(g), "spacing") => Some(Ok(g.spacing.map_or(Val::Undefined, num))),
                (ModifierKind::GraceNoteGroup(_) | ModifierKind::NoteSubGroup(_), "preFormatted") => Some(Ok(Val::Bool(match &m.kind {
                    ModifierKind::GraceNoteGroup(g) => g.pre_formatted,
                    ModifierKind::NoteSubGroup(g) => g.pre_formatted,
                    _ => unreachable!(),
                }))),
                (ModifierKind::Bend(b), "phrase") => Some(Ok(Val::Arr(
                    b.phrase
                        .iter()
                        .map(|p| {
                            Val::Obj(vec![
                                ("type".into(), num(p.type_)),
                                ("text".into(), Val::Str(p.text.clone())),
                                ("width".into(), p.width.map_or(Val::Undefined, num)),
                                ("draw_width".into(), num(p.draw_width)),
                            ])
                        })
                        .collect(),
                ))),
                (ModifierKind::Bend(_) | ModifierKind::Vibrato(_), "text_line") => Some(Ok(num(m.text_line))),
                _ => None,
            }
        }
        _ => None,
    }
}

pub fn set(env: &mut Env, this: &Val, path: &str, v: &Val) -> Option<Result<(), OpError>> {
    let vf = &mut env.vf;
    match this {
        Val::Note(id) => {
            let NoteKind::Tab(t) = &mut vf[*id].kind else { return None };
            let r = (|| -> Result<(), OpError> {
                let o = &mut t.render_options;
                match path {
                    "render_options.draw_stem" => o.draw_stem = truthy_val(v),
                    "render_options.draw_dots" => o.draw_dots = truthy_val(v),
                    "render_options.draw_stem_through_stave" => o.draw_stem_through_stave = truthy_val(v),
                    "render_options.y_shift" => o.y_shift = v.num()?,
                    "render_options.scale" => o.scale = v.num()?,
                    "render_options.fretScale" => o.fret_scale = v.opt_num()?,
                    "render_options.font" => o.font = v.str()?.to_string(),
                    "render_options.TabUseXNoteheadAlternativeGlyph" => o.tab_use_x_notehead_alternative_glyph = truthy_val(v),
                    "BackgroundColor" => t.background_color = v.opt_str()?.map(str::to_string),
                    _ => return Err(OpError::Unsupported(String::new())),
                }
                Ok(())
            })();
            match r {
                Err(OpError::Unsupported(s)) if s.is_empty() => None,
                r => Some(r),
            }
        }
        Val::Modifier(id) => match (&mut vf[*id].kind, path) {
            (ModifierKind::GraceNoteGroup(g), "spacing") => Some(v.opt_num().map(|s| g.spacing = s)),
            (ModifierKind::GraceNoteGroup(g), "render_options.slur_y_shift") => Some(v.num().map(|s| g.render_options.slur_y_shift = s)),
            _ => None,
        },
        _ => None,
    }
}

pub fn constant(path: &str) -> Option<Val> {
    Some(num(match path {
        "Bend.UP" => Bend::UP,
        "Bend.DOWN" => Bend::DOWN,
        "Modifier.Position.LEFT" => f64::from(Position::Left as i32),
        "Modifier.Position.RIGHT" => f64::from(Position::Right as i32),
        _ => return None,
    }))
}
