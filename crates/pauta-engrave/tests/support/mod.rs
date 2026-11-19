//! Interpreter for the golden cases of `tools/golden/vexflow-cases.mjs` (op format documented
//! there) against the port, and comparison with the recorded goldens.
//!
//! Dispatch is a list of handler fns per op kind ([`CONSTRUCTORS`], [`CALLS`], [`GETTERS`],
//! [`SETTERS`], [`CONSTANTS`]); each handler returns `None` for classes or methods it does not
//! know, and an op nobody handles makes the case "unsupported". To support a class, add a
//! module with its handlers and list them here.

#![allow(dead_code)]

mod ctx_ops;
mod flow_ops;
mod gracetab_ops;
mod modifier_ops;
mod note_ops;
mod spanner_ops;
mod stave_ops;
mod staves_ops;

use std::any::Any;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use pauta_engrave::element::Element;
use pauta_engrave::glyph::Glyph;
use pauta_engrave::recording_context::{Arg, Call, RecordingContext};
use pauta_engrave::stavemodifier::{StaveModifier, StaveModifierKind};
use pauta_engrave::vex::{RuntimeError, js_number_to_string};
use pauta_engrave::vf::{BeamId, ModifierContextId, ModifierId, NoteId, StaveId, TickContextId, TupletId, Vf, VoiceId};
use serde_json::Value;

/// A value in the interpreter: plain JSON, or a reference to a port object.
#[derive(Clone)]
pub enum Val {
    Undefined,
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<Val>),
    Obj(Vec<(String, Val)>),
    /// The render context (`ctx`).
    Ctx,
    /// A static target `VF.Class` (`"VF"` alone is the `Vex.Flow` namespace).
    Class(String),
    Stave(StaveId),
    /// A stave modifier owned by a stave, by index into `stave.modifiers`.
    StaveMod(StaveId, usize),
    /// A stave modifier not yet added to a stave.
    DetachedStaveMod(Rc<RefCell<Option<StaveModifier>>>),
    Glyph(Rc<RefCell<Glyph>>),
    Note(NoteId),
    Modifier(ModifierId),
    Voice(VoiceId),
    Beam(BeamId),
    Tuplet(TupletId),
    TickContext(TickContextId),
    ModifierContext(ModifierContextId),
    /// `note.note_heads[i]` of a StaveNote (heads are owned by their note).
    OwnedNoteHead(NoteId, usize),
    /// Any other port object owned by the case (formatter, tie, connector, ...), with its JS
    /// class name.
    Host(&'static str, Rc<RefCell<Box<dyn Any>>>),
}

pub enum OpError {
    /// The interpreter does not know this op yet.
    Unsupported(String),
    /// The port threw (a JS exception in the original).
    Js(String),
}

impl From<RuntimeError> for OpError {
    fn from(e: RuntimeError) -> Self {
        OpError::Js(e.to_string())
    }
}

pub type OpResult = Result<Val, OpError>;

pub fn unsupported<T>(what: impl Into<String>) -> Result<T, OpError> {
    Err(OpError::Unsupported(what.into()))
}

pub struct Env {
    pub vf: Vf,
    pub ctx: RecordingContext,
    pub vars: HashMap<String, Val>,
    /// Staves `setContext` was called on (JS `stave.context`, which TabNote.setStave reads).
    pub staves_with_context: HashSet<StaveId>,
}

impl Env {
    /// Whether JS would find a `stave.context` for these notes: one of their staves had
    /// `setContext` called.
    pub fn notes_have_ctx(&self, notes: &[NoteId]) -> bool {
        notes.iter().any(|&n| self.vf[n].stave.is_some_and(|s| self.staves_with_context.contains(&s)))
    }

    /// The arena and, if `has_ctx`, the context (for the `*_ctx` fns of the port).
    pub fn vf_and_ctx(&mut self, has_ctx: bool) -> (&mut Vf, Option<&mut dyn pauta_engrave::render_context::RenderContext>) {
        let Env { vf, ctx, .. } = self;
        (vf, if has_ctx { Some(ctx) } else { None })
    }
}

pub type Construct = fn(&mut Env, &str, &[Val]) -> Option<OpResult>;
pub type Method = fn(&mut Env, &Val, &str, &[Val]) -> Option<OpResult>;
pub type Getter = fn(&mut Env, &Val, &str) -> Option<OpResult>;
pub type Setter = fn(&mut Env, &Val, &str, &Val) -> Option<Result<(), OpError>>;
pub type Constant = fn(&str) -> Option<Val>;

pub const CONSTRUCTORS: &[Construct] = &[stave_ops::construct, flow_ops::construct, staves_ops::construct, modifier_ops::construct, gracetab_ops::construct, note_ops::construct, spanner_ops::construct];
pub const CALLS: &[Method] = &[ctx_ops::call, spanner_ops::call, staves_ops::call, stave_ops::call, flow_ops::call, modifier_ops::call, gracetab_ops::call, note_ops::call];
pub const GETTERS: &[Getter] = &[spanner_ops::get, staves_ops::get, stave_ops::get, flow_ops::get, modifier_ops::get, gracetab_ops::get, note_ops::get];
pub const SETTERS: &[Setter] = &[spanner_ops::set, staves_ops::set, stave_ops::set, modifier_ops::set, gracetab_ops::set, note_ops::set];
pub const CONSTANTS: &[Constant] = &[stave_ops::constant, staves_ops::constant, modifier_ops::constant, gracetab_ops::constant, note_ops::constant, spanner_ops::constant];

impl Val {
    pub fn num(&self) -> Result<f64, OpError> {
        match self {
            Val::Num(n) => Ok(*n),
            Val::Null | Val::Undefined => Ok(f64::NAN),
            _ => unsupported(format!("expected a number, got {}", self.describe())),
        }
    }

    /// `undefined` (and `null`) as `None`.
    pub fn opt_num(&self) -> Result<Option<f64>, OpError> {
        match self {
            Val::Undefined | Val::Null => Ok(None),
            _ => self.num().map(Some),
        }
    }

    pub fn str(&self) -> Result<&str, OpError> {
        match self {
            Val::Str(s) => Ok(s),
            _ => unsupported(format!("expected a string, got {}", self.describe())),
        }
    }

    pub fn opt_str(&self) -> Result<Option<&str>, OpError> {
        match self {
            Val::Undefined | Val::Null => Ok(None),
            _ => self.str().map(Some),
        }
    }

    pub fn bool(&self) -> Result<bool, OpError> {
        match self {
            Val::Bool(b) => Ok(*b),
            _ => unsupported(format!("expected a boolean, got {}", self.describe())),
        }
    }

    pub fn field(&self, key: &str) -> Option<&Val> {
        match self {
            Val::Obj(kv) => kv.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn describe(&self) -> String {
        match self {
            Val::Undefined => "undefined".into(),
            Val::Null => "null".into(),
            Val::Bool(b) => b.to_string(),
            Val::Num(n) => n.to_string(),
            Val::Str(s) => format!("{s:?}"),
            Val::Arr(_) => "array".into(),
            Val::Obj(_) => "object".into(),
            Val::Ctx => "ctx".into(),
            Val::Class(c) => format!("VF.{c}"),
            Val::Stave(_) => "Stave".into(),
            Val::StaveMod(..) | Val::DetachedStaveMod(_) => "StaveModifier".into(),
            Val::Glyph(_) => "Glyph".into(),
            Val::Note(_) => "Note".into(),
            Val::Modifier(_) => "Modifier".into(),
            Val::Voice(_) => "Voice".into(),
            Val::Beam(_) => "Beam".into(),
            Val::Tuplet(_) => "Tuplet".into(),
            Val::TickContext(_) => "TickContext".into(),
            Val::ModifierContext(_) => "ModifierContext".into(),
            Val::OwnedNoteHead(..) => "NoteHead".into(),
            Val::Host(c, _) => c.to_string(),
        }
    }
}

/// The JS class name of a stave modifier, as the harness's `plain()` prints it.
pub fn stave_modifier_class(m: &StaveModifier) -> &'static str {
    match &m.kind {
        StaveModifierKind::Barline(_) => "Barline",
        StaveModifierKind::Clef(_) => "Clef",
        StaveModifierKind::KeySignature(_) => "KeySignature",
        StaveModifierKind::TimeSignature(_) => "TimeSignature",
        StaveModifierKind::Repetition(_) => "Repetition",
        StaveModifierKind::StaveSection(_) => "StaveSection",
        StaveModifierKind::StaveTempo(_) => "StaveTempo",
        StaveModifierKind::StaveText(_) => "StaveText",
        StaveModifierKind::Volta(_) => "Volta",
    }
}

impl Env {
    /// The harness's `plain()`: class instances become `"<ClassName>"`.
    pub fn plain(&self, v: &Val) -> Arg {
        match v {
            Val::Undefined | Val::Null => Arg::Null,
            Val::Bool(b) => Arg::Bool(*b),
            Val::Num(n) => Arg::from(*n),
            Val::Str(s) => Arg::Str(s.clone()),
            Val::Arr(a) => Arg::Arr(a.iter().map(|v| self.plain(v)).collect()),
            Val::Obj(kv) => Arg::Obj(kv.iter().map(|(k, v)| (k.clone(), self.plain(v))).collect()),
            Val::StaveMod(s, i) => Arg::Str(format!("<{}>", stave_modifier_class(&self.vf[*s].modifiers[*i]))),
            Val::DetachedStaveMod(rc) => {
                Arg::Str(format!("<{}>", rc.borrow().as_ref().map_or("StaveModifier", stave_modifier_class)))
            }
            Val::Ctx => Arg::Str("<SVGContext>".into()),
            // The JS class name is the element's type attribute.
            Val::Note(n) => Arg::Str(format!("<{}>", self.vf[*n].element.attrs.type_)),
            Val::Modifier(m) => Arg::Str(format!("<{}>", self.vf[*m].element.attrs.type_)),
            other => Arg::Str(format!("<{}>", other.describe())),
        }
    }

    /// Replaces every variable bound to the detached modifier `rc` by `to` (after it moved into
    /// a stave: JS keeps referring to the same object).
    pub fn rebind(&mut self, rc: &Rc<RefCell<Option<StaveModifier>>>, to: Val) {
        for v in self.vars.values_mut() {
            if let Val::DetachedStaveMod(r) = v
                && Rc::ptr_eq(r, rc)
            {
                *v = to.clone();
            }
        }
    }

    fn resolve(&mut self, a: &Value) -> OpResult {
        Ok(match a {
            Value::Null => Val::Null,
            Value::Bool(b) => Val::Bool(*b),
            Value::Number(n) => Val::Num(n.as_f64().expect("finite")),
            Value::String(s) => Val::Str(s.clone()),
            Value::Array(a) => Val::Arr(a.iter().map(|v| self.resolve(v)).collect::<Result<_, _>>()?),
            Value::Object(o) => {
                if let Some(Value::String(name)) = o.get("$") {
                    return self.vars.get(name).cloned().ok_or_else(|| OpError::Js(format!("unbound {name}")));
                }
                if o.contains_key("$u") {
                    return Ok(Val::Undefined);
                }
                if let Some(Value::String(path)) = o.get("$c") {
                    for c in CONSTANTS {
                        if let Some(v) = c(path) {
                            return Ok(v);
                        }
                    }
                    return unsupported(format!("constant {path}"));
                }
                if let Some(Value::Array(n)) = o.get("$new") {
                    let cls = n[0].as_str().expect("class name");
                    let args = n[1..].iter().map(|v| self.resolve(v)).collect::<Result<Vec<_>, _>>()?;
                    return self.construct(cls, &args);
                }
                Val::Obj(o.iter().map(|(k, v)| Ok((k.clone(), self.resolve(v)?))).collect::<Result<_, OpError>>()?)
            }
        })
    }

    fn target(&self, t: &str) -> OpResult {
        if t == "VF" {
            return Ok(Val::Class(String::new()));
        }
        if let Some(c) = t.strip_prefix("VF.") {
            return Ok(Val::Class(c.to_string()));
        }
        if t == "ctx" {
            return Ok(Val::Ctx);
        }
        self.vars.get(t).cloned().ok_or_else(|| OpError::Js(format!("no target {t}")))
    }

    pub fn construct(&mut self, cls: &str, args: &[Val]) -> OpResult {
        for c in CONSTRUCTORS {
            if let Some(r) = c(self, cls, args) {
                return r;
            }
        }
        unsupported(format!("new {cls}"))
    }

    pub fn call(&mut self, this: &Val, method: &str, args: &[Val]) -> OpResult {
        if method == "setContext" {
            if let Val::Stave(s) = this {
                self.staves_with_context.insert(*s);
            }
            return Ok(this.clone());
        }
        for c in CALLS {
            if let Some(r) = c(self, this, method, args) {
                return r;
            }
        }
        unsupported(format!("{}.{method}", this.describe()))
    }

    pub fn get(&mut self, this: &Val, path: &str) -> OpResult {
        if let Some((head, rest)) = path.split_once('.')
            && let Val::Obj(_) = this
        {
            let v = this.field(head).cloned().unwrap_or(Val::Undefined);
            return self.get(&v, rest);
        }
        if let Val::Obj(_) = this {
            return Ok(this.field(path).cloned().unwrap_or(Val::Undefined));
        }
        if let (Val::Arr(a), Ok(i)) = (this, path.parse::<usize>()) {
            return Ok(a.get(i).cloned().unwrap_or(Val::Undefined));
        }
        for g in GETTERS {
            if let Some(r) = g(self, this, path) {
                return r;
            }
        }
        unsupported(format!("{}.{path} (get)", this.describe()))
    }

    pub fn set(&mut self, this: &Val, path: &str, v: &Val) -> Result<(), OpError> {
        for s in SETTERS {
            if let Some(r) = s(self, this, path, v) {
                return r;
            }
        }
        unsupported(format!("{}.{path} (set)", this.describe()))
    }

    fn run_op(&mut self, op: &[Value], probes: &mut Vec<(String, Arg)>) -> Result<(), OpError> {
        let kind = op[0].as_str().expect("op kind");
        let s = |i: usize| op[i].as_str().expect("string operand");
        let args = |env: &mut Env, from: usize| op[from..].iter().map(|v| env.resolve(v)).collect::<Result<Vec<_>, _>>();
        match kind {
            "new" => {
                let a = args(self, 3)?;
                let v = self.construct(s(2), &a)?;
                self.vars.insert(s(1).to_string(), v);
            }
            "call" => {
                let t = self.target(s(1))?;
                let a = args(self, 3)?;
                self.call(&t, s(2), &a)?;
            }
            "let" => {
                let t = self.target(s(2))?;
                let v = if let Some(path) = s(3).strip_prefix('.') {
                    self.get(&t, path)?
                } else {
                    let a = args(self, 4)?;
                    self.call(&t, s(3), &a)?
                };
                self.vars.insert(s(1).to_string(), v);
            }
            "set" => {
                let t = self.target(s(1))?;
                let v = self.resolve(&op[3])?;
                self.set(&t, s(2), &v)?;
            }
            "probe" => {
                let t = self.target(s(2))?;
                let m = s(3);
                let v = if let Some(path) = m.strip_prefix('.') {
                    self.get(&t, path)?
                } else {
                    let a = args(self, 4)?;
                    self.call(&t, m, &a)?
                };
                probes.push((s(1).to_string(), self.plain(&v)));
            }
            "each" => {
                let t = self.target(s(1))?;
                let m = s(2);
                let a = args(self, 3)?;
                let Val::Arr(items) = t else { return unsupported("each on a non-array") };
                for item in &items {
                    match m.strip_prefix('.') {
                        Some(path) => self.set(item, path, &a.first().cloned().unwrap_or(Val::Undefined))?,
                        None => {
                            self.call(item, m, &a)?;
                        }
                    }
                }
            }
            _ => return unsupported(format!("op {kind}")),
        }
        Ok(())
    }
}

/// What running a case against the port gave.
pub struct RunResult {
    pub calls: Vec<Call>,
    pub measures: Vec<(String, f64)>,
    pub probes: Vec<(String, Arg)>,
    /// `Err(Unsupported)` stops the run; `Err(Js)` is the port's exception.
    pub error: Option<OpError>,
    pub stopped_at: usize,
}

pub fn run_ops(ops: &[Value]) -> RunResult {
    Element::set_next_id(1000);
    let vars = HashMap::from([("ctx".to_string(), Val::Ctx)]);
    let mut env = Env { vf: Vf::new(), ctx: RecordingContext::new(), vars, staves_with_context: HashSet::new() };
    let mut probes = Vec::new();
    let mut error = None;
    let mut stopped_at = ops.len();
    for (i, op) in ops.iter().enumerate() {
        let op = op.as_array().expect("op is an array");
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| env.run_op(op, &mut probes)));
        let r = match r {
            Ok(r) => r,
            Err(p) => {
                let msg = p
                    .downcast_ref::<String>()
                    .cloned()
                    .or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string()))
                    .unwrap_or_default();
                Err(OpError::Js(format!("panic: {msg}")))
            }
        };
        if let Err(e) = r {
            error = Some(e);
            stopped_at = i;
            break;
        }
    }
    let measures = env.ctx.measures.iter().map(|m| (m.text.clone(), m.width)).collect();
    RunResult { calls: std::mem::take(&mut env.ctx.calls), measures, probes, error, stopped_at }
}

// ---------------------------------------------------------------------------- comparison

pub fn to_arg(v: &Value) -> Arg {
    match v {
        Value::Null => Arg::Null,
        Value::Bool(b) => Arg::Bool(*b),
        Value::Number(n) => Arg::Num(n.as_f64().expect("finite")),
        Value::String(s) => Arg::Str(s.clone()),
        Value::Array(a) => Arg::Arr(a.iter().map(to_arg).collect()),
        Value::Object(o) => Arg::Obj(o.iter().map(|(k, v)| (k.clone(), to_arg(v))).collect()),
    }
}

pub const TOLERANCE: f64 = 1e-2;

pub fn same(a: &Arg, b: &Arg) -> bool {
    match (a, b) {
        (Arg::Num(x), Arg::Num(y)) => (x - y).abs() <= TOLERANCE,
        (Arg::Arr(x), Arg::Arr(y)) => x.len() == y.len() && x.iter().zip(y).all(|(a, b)| same(a, b)),
        (Arg::Obj(x), Arg::Obj(y)) => {
            let keys: Vec<&String> = x.iter().map(|(k, _)| k).chain(y.iter().map(|(k, _)| k)).collect();
            keys.into_iter().all(|k| {
                let get = |o: &Vec<(String, Arg)>| o.iter().find(|(kk, _)| kk == k).map_or(Arg::Null, |(_, v)| v.clone());
                same(&get(x), &get(y))
            })
        }
        _ => a == b,
    }
}

/// Trailing `null` arguments trimmed; `closeGroup` arguments dropped (timesignature.js passes
/// a stray one the context ignores); a number given to `fillText` as its string (SVG prints it,
/// and OSMD passes volta numbers).
pub fn normalize(name: &str, args: &[Arg]) -> (String, Vec<Arg>) {
    let mut args = if name == "closeGroup" { Vec::new() } else { args.to_vec() };
    if name == "fillText"
        && let Some(Arg::Num(n)) = args.first()
    {
        args[0] = Arg::Str(js_number_to_string(*n));
    }
    while args.last() == Some(&Arg::Null) {
        args.pop();
    }
    (name.to_string(), args)
}

pub fn show(c: &(String, Vec<Arg>)) -> String {
    let args: Vec<String> = c.1.iter().map(show_arg).collect();
    format!("[{:?}, {}]", c.0, args.join(", "))
}

pub fn show_arg(a: &Arg) -> String {
    match a {
        Arg::Null => "null".into(),
        Arg::Bool(b) => b.to_string(),
        Arg::Num(n) => n.to_string(),
        Arg::Str(s) => format!("{s:?}"),
        Arg::Arr(a) => format!("[{}]", a.iter().map(show_arg).collect::<Vec<_>>().join(", ")),
        Arg::Obj(o) => format!("{{{}}}", o.iter().map(|(k, v)| format!("{k}: {}", show_arg(v))).collect::<Vec<_>>().join(", ")),
    }
}

pub enum Outcome {
    Matched,
    Mismatched(String),
    Unsupported(String),
}

/// Runs one golden case and compares calls, text measures, probes and the error.
pub fn check_case(golden: &Value) -> Outcome {
    let ops = golden["ops"].as_array().expect("ops");
    let r = run_ops(ops);
    if let Some(OpError::Unsupported(what)) = &r.error {
        return Outcome::Unsupported(format!("op {}: {what}", r.stopped_at));
    }

    let want: Vec<(String, Vec<Arg>)> = golden["calls"]
        .as_array()
        .expect("calls")
        .iter()
        .map(|c| {
            let c = c.as_array().expect("call");
            let args: Vec<Arg> = c[1..].iter().map(to_arg).collect();
            normalize(c[0].as_str().expect("name"), &args)
        })
        .collect();
    let got: Vec<(String, Vec<Arg>)> = r.calls.iter().map(|c| normalize(&c.name, &c.args)).collect();

    for i in 0..want.len().max(got.len()) {
        match (want.get(i), got.get(i)) {
            (Some(w), Some(g)) if w.0 == g.0 && w.1.len() == g.1.len() && w.1.iter().zip(&g.1).all(|(a, b)| same(a, b)) => {}
            (w, g) => {
                let port_error = match &r.error {
                    Some(OpError::Js(e)) => format!(" (port failed at op {}: {e})", r.stopped_at),
                    _ => String::new(),
                };
                return Outcome::Mismatched(format!(
                    "call {i} of {}/{}: want {} got {}{port_error}",
                    want.len(),
                    got.len(),
                    w.map_or("(none)".into(), show),
                    g.map_or("(none)".into(), show)
                ));
            }
        }
    }

    let want_measures = golden["measures"].as_array().map(Vec::as_slice).unwrap_or_default();
    for (i, (w, g)) in want_measures.iter().zip(&r.measures).enumerate() {
        let ww = w["width"].as_f64().unwrap_or(f64::NAN);
        if (ww - g.1).abs() > TOLERANCE {
            return Outcome::Mismatched(format!("measure {i} {:?}: want width {ww} got {}", g.0, g.1));
        }
    }

    let want_probes = golden["probes"].as_array().expect("probes");
    if want_probes.len() != r.probes.len() && golden["error"].is_null() && r.error.is_none() {
        return Outcome::Mismatched(format!("{} probes, want {}", r.probes.len(), want_probes.len()));
    }
    for (w, g) in want_probes.iter().zip(&r.probes) {
        let wv = to_arg(&w[1]);
        if !same(&wv, &g.1) {
            return Outcome::Mismatched(format!("probe {}: want {} got {}", g.0, show_arg(&wv), show_arg(&g.1)));
        }
    }

    match (golden["error"].as_str(), &r.error) {
        (None, None) => Outcome::Matched,
        // Both threw: a match whatever the wording (JS TypeErrors have no port equivalent).
        (Some(_), Some(OpError::Js(_))) => Outcome::Matched,
        (Some(w), None) => Outcome::Mismatched(format!("want error {w:?}, port ran through")),
        (None, Some(OpError::Js(g))) => Outcome::Mismatched(format!("port failed at op {}: {g}", r.stopped_at)),
        (_, Some(OpError::Unsupported(_))) => unreachable!("returned above"),
    }
}
