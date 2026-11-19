// Replays VexFlow's Factory and EasyScore (factory.js, easyscore.js) with plain constructors, for
// golden cases adapted from tests written against them. Staves get the context when created (as
// Factory does; TabNote.setStave measures its frets with it), notes go on the last stave, and
// `draw()` draws the staves, then the voices, then the render queue (beams, tuplets, connectors)
// in creation order. Not in tools/golden/cases/ itself: that folder's files are case files.

export function makeFactory(add, { R, K, NEW, ctx }, width = 500, height = 200) {
  let uid = 0;
  const fresh = (p) => `${p}${uid++}`;
  const f = { ops: [], staves: [], voices: [], queue: [], stave: null, fresh };

  const stave = (cls, spacing, { x = 0, y = 0, width: w, options } = {}) => {
    const s = fresh("stave");
    f.ops.push(["new", s, cls, x, y, w ?? width - 10, options ?? { spacing_between_lines_px: spacing }]);
    f.ops.push(["call", s, "setContext", ctx]);
    f.stave = s;
    f.staves.push(s);
    return s;
  };
  f.Stave = (params) => stave("Stave", 10, params);
  f.TabStave = (params) => stave("TabStave", 13, params);

  const note = (cls, prefix) => (struct) => {
    const n = fresh(prefix);
    f.ops.push(["new", n, cls, struct]);
    if (f.stave) f.ops.push(["call", n, "setStave", R(f.stave)]);
    return n;
  };
  f.StaveNote = note("StaveNote", "n");
  f.TabNote = note("TabNote", "t");
  f.GhostNote = note("GhostNote", "g");

  // EasyScore `notes(line, options)`.
  f.notes = (line, options = {}) => {
    const defaults = { clef: "treble", stem: "auto", ...options };
    let rolling = "8";
    const re = /^(?:\(([^)]*)\)|(\S+?))(?:\/([0-9whq]+))?(?:\/?([rRsSxX]))?(\.*)(?:\[(.*)\])?$/;
    const noteRe = /^([a-gA-G])(bbs|bb|bss|bs|b|db|d|##|#|n|\+\+-|\+-|\+\+|\+|k|o)?([0-9]+)$/;
    return line.split(",").map((s) => s.trim()).filter((s) => s.length).map((piece) => {
      const m = re.exec(piece);
      if (!m) throw new Error("bad piece " + piece);
      const chord = (m[1] ?? m[2]).trim().split(/\s+/).map((k) => {
        const n = noteRe.exec(k);
        if (!n) throw new Error("bad note " + k);
        return { key: n[1], accid: n[2], octave: n[3] };
      });
      if (m[3]) rolling = m[3];
      const opts = { ...defaults };
      if (m[6]) for (const kv of m[6].split(",")) {
        const [k, v] = kv.split("=").map((x) => x.trim());
        opts[k] = v.replace(/^["']|["']$/g, "");
      }
      const struct = { keys: chord.map((c) => `${c.key}/${c.octave}`), duration: rolling, dots: m[5].length, clef: opts.clef,
        auto_stem: opts.stem.toLowerCase() === "auto" };
      if (m[4]) struct.type = m[4];
      const n = f.StaveNote(struct);
      if (!struct.auto_stem) f.ops.push(["call", n, "setStemDirection", opts.stem.toLowerCase() === "up" ? 1 : -1]);
      chord.forEach((c, i) => {
        if (c.accid) f.ops.push(["call", n, "addAccidental", i, NEW("Accidental", c.accid)]);
      });
      for (let i = 0; i < struct.dots; i++) f.ops.push(["call", n, "addDotToAll"]);
      return n;
    });
  };

  f.Voice = (time) => {
    const v = fresh("voice");
    f.ops.push(["new", v, "Voice", time ?? "4/4"]);
    f.voices.push(v);
    return v;
  };
  f.voice = (notes, time) => {
    const v = f.Voice(time);
    f.ops.push(["call", v, "addTickables", notes.map(R)]);
    return v;
  };

  f.Beam = (notes, { autoStem = false, secondaryBeamBreaks = [] } = {}) => {
    const b = fresh("beam");
    f.ops.push(["new", b, "Beam", notes.map(R), autoStem]);
    f.ops.push(["call", b, "breakSecondaryAt", secondaryBeamBreaks]);
    f.queue.push(b);
    return b;
  };
  f.beam = (notes, options) => {
    f.Beam(notes, options);
    return notes;
  };
  f.Tuplet = (notes, options = {}) => {
    const t = fresh("tuplet");
    f.ops.push(["new", t, "Tuplet", notes.map(R), options]);
    f.queue.push(t);
    return t;
  };
  f.tuplet = (notes, options) => {
    f.Tuplet(notes, options);
    return notes;
  };
  f.StaveConnector = (top, bottom, type = "double") => {
    const c = fresh("conn");
    f.ops.push(["new", c, "StaveConnector", R(top), R(bottom)], ["call", c, "setType", type]);
    f.queue.push(c);
    return c;
  };

  // Note modifiers built by the factory; each returns the env name of the new modifier.
  const modifier = (ops) => {
    const m = fresh("m");
    f.ops.push(...ops(m));
    return m;
  };
  f.Annotation = ({ text = "p", vJustify = "below", hJustify = "center", fontFamily = "Times", fontSize = 14,
    fontWeight = "bold italic" } = {}) => modifier((m) => [["new", m, "Annotation", text], ["call", m, "setJustification", hJustify],
    ["call", m, "setVerticalJustification", vJustify], ["call", m, "setFont", fontFamily, fontSize, fontWeight]]);
  f.Articulation = ({ type = "a.", position = "above" } = {}) =>
    modifier((m) => [["new", m, "Articulation", type], ["call", m, "setPosition", position]]);
  f.Fingering = ({ number = "0", position = "left" } = {}) =>
    modifier((m) => [["new", m, "FretHandFinger", number], ["call", m, "setPosition", position]]);
  f.StringNumber = ({ number = "0", position = "left" } = {}) =>
    modifier((m) => [["new", m, "StringNumber", number], ["call", m, "setPosition", position]]);
  f.Accidental = ({ type }) => modifier((m) => [["new", m, "Accidental", type]]);
  // `note.method(...args)` where args may name modifiers built above.
  f.call = (target, method, ...args) => {
    f.ops.push(["call", target, method, ...args]);
    return target;
  };

  // `vf.Formatter().joinVoices(g1).joinVoices(g2)...formatToStave(voices, stave, options)`.
  f.format = (voices, stave, options, joins = [voices]) => {
    const fm = fresh("fmt");
    f.ops.push(["new", fm, "Formatter"]);
    for (const j of joins) f.ops.push(["call", fm, "joinVoices", j.map(R)]);
    f.ops.push(["call", fm, "formatToStave", voices.map(R), R(stave), ...(options ? [options] : [])]);
  };
  f.draw = () => {
    for (const s of f.staves) f.ops.push(["call", s, "setContext", ctx], ["call", s, "draw"]);
    for (const v of f.voices) f.ops.push(["call", v, "draw", ctx]);
    for (const e of f.queue) f.ops.push(["call", e, "setContext", ctx], ["call", e, "draw"]);
    f.staves = [];
    f.voices = [];
    f.queue = [];
  };
  // Beams returned by Beam.generateBeams / applyAndGetBeams (an array bound to `name`), drawn
  // after `draw()` as the tests do.
  f.drawBeams = (name) => f.ops.push(["each", name, "setContext", ctx], ["each", name, "draw"]);
  f.add = (name, source) => add(name, source, f.ops, { width, height });
  return f;
}
