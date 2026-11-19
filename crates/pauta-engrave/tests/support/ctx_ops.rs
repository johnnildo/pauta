//! Ops on `ctx`: calls straight into the `RecordingContext`.

use pauta_engrave::render_context::RenderContext;

use super::{Env, OpResult, Val};

pub fn call(env: &mut Env, this: &Val, method: &str, args: &[Val]) -> Option<OpResult> {
    if !matches!(this, Val::Ctx) {
        return None;
    }
    let a = |i: usize| args.get(i).cloned().unwrap_or(Val::Undefined);
    let ctx = &mut env.ctx;
    let r = (|| -> OpResult {
        match method {
            "setFont" => ctx.set_font(a(0).str()?, a(1).num()?, a(2).opt_str()?),
            "setRawFont" => ctx.set_raw_font(a(0).str()?),
            "setFillStyle" => ctx.set_fill_style(a(0).str()?),
            "setStrokeStyle" => ctx.set_stroke_style(a(0).str()?),
            "setLineWidth" => ctx.set_line_width(a(0).num()?),
            "openGroup" => ctx.open_group(a(0).opt_str()?, a(1).opt_str()?, None),
            "closeGroup" => ctx.close_group(),
            "save" => ctx.save(),
            "restore" => ctx.restore(),
            "beginPath" => ctx.begin_path(),
            "moveTo" => ctx.move_to(a(0).num()?, a(1).num()?),
            "lineTo" => ctx.line_to(a(0).num()?, a(1).num()?),
            "stroke" => ctx.stroke(),
            "fill" => ctx.fill(),
            "fillRect" => ctx.fill_rect(a(0).num()?, a(1).num()?, a(2).num()?, a(3).num()?),
            "fillText" => ctx.fill_text(a(0).str()?, a(1).num()?, a(2).num()?),
            "measureText" => {
                let m = ctx.measure_text(a(0).str()?);
                return Ok(Val::Obj(vec![
                    ("x".into(), Val::Num(m.x)),
                    ("y".into(), Val::Num(m.y)),
                    ("width".into(), Val::Num(m.width)),
                    ("height".into(), Val::Num(m.height)),
                ]));
            }
            _ => return super::unsupported(format!("ctx.{method}")),
        }
        Ok(Val::Undefined)
    })();
    Some(r)
}
