// Golden cases for the spanners (beam, tuplet, stavetie, tabtie, tabslide, curve, textbracket,
// pedalmarking), adapted from VexFlow's tests and OSMD's call patterns.
//
// VexFlow's tests use Factory and EasyScore; `factory()` below replays what they do with plain
// constructors: EasyScore notes are `new StaveNote({ keys, duration, dots, type, clef,
// auto_stem })` on the factory's last stave, then `setStemDirection`, accidentals and dots;
// `draw()` draws the staves, the voices, then every other element in creation order. Tab-note
// tests are left out until tabnote.js is ported (TabTie and TabSlide run on stave notes here),
// as are the beam tests with annotations and articulations.

export function addCases(add, { R, K, NEW, U, ctx }) {
  const STYLE = (s) => K(`PedalMarking.Styles.${s}`);

  function factory(width = 500, height = 200) {
    let uid = 0;
    const fresh = (p) => `${p}${uid++}`;
    const f = { ops: [], staves: [], voices: [], queue: [], stave: null };

    f.Stave = ({ x = 0, y = 0, width: w } = {}) => {
      const s = fresh("stave");
      f.ops.push(["new", s, "Stave", x, y, w ?? width - 10, { spacing_between_lines_px: 10 }]);
      f.stave = s;
      f.staves.push(s);
      return s;
    };

    f.StaveNote = (struct) => {
      const n = fresh("n");
      f.ops.push(["new", n, "StaveNote", struct]);
      if (f.stave) f.ops.push(["call", n, "setStave", R(f.stave)]);
      return n;
    };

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
    f.StaveTie = ({ from = null, to = null, first_indices = [0], last_indices = [0], text = null, direction }) => {
      const t = fresh("tie");
      f.ops.push(["new", t, "StaveTie",
        { first_note: from ? R(from) : null, last_note: to ? R(to) : null, first_indices, last_indices }, text]);
      if (direction) f.ops.push(["call", t, "setDirection", direction]);
      f.queue.push(t);
      return t;
    };
    f.Curve = (from, to, options = {}) => {
      const c = fresh("curve");
      f.ops.push(["new", c, "Curve", from ? R(from) : null, to ? R(to) : null, options]);
      f.queue.push(c);
      return c;
    };
    f.TextBracket = ({ from, to, text = "", superscript = "", position = 1, line, font }) => {
      const t = fresh("bracket");
      f.ops.push(["new", t, "TextBracket", { start: R(from), stop: R(to), text, superscript, position }]);
      if (line) f.ops.push(["call", t, "setLine", line]);
      if (font) f.ops.push(["call", t, "setFont", font]);
      f.queue.push(t);
      return t;
    };
    f.PedalMarking = (notes, style) => {
      const p = fresh("pedal");
      f.ops.push(["new", p, "PedalMarking", notes.map(R)]);
      f.ops.push(["call", p, "setStyle", STYLE(style.toUpperCase())]);
      f.queue.push(p);
      return p;
    };
    f.format = (voices, stave, options) => {
      const fm = fresh("fmt");
      f.ops.push(["new", fm, "Formatter"]);
      f.ops.push(["call", fm, "joinVoices", voices.map(R)]);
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

  // ------------------------------------------------------------------------- beam_tests.js
  {
    const f = factory();
    const stave = f.Stave();
    const v = f.voice([
      ...f.notes("(cb4 e#4 a4)/2"),
      ...f.beam(f.notes("(cb4 e#4 a4)/8, (d4 f4 a4), (ebb4 g##4 b4), (f4 a4 c5)", { stem: "up" })),
    ], "2/2");
    f.format([v], stave);
    f.draw();
    f.add("beam_simple", "beam_tests.js Simple Beam");
  }
  {
    const f = factory();
    const stave = f.Stave();
    const voices = [
      f.voice([...f.beam(f.notes("f5/8, e5, d5, c5", { stem: "up" })), ...f.beam(f.notes("c5, d5, e5, f5", { stem: "up" }))]),
      f.voice([...f.beam(f.notes("f4/8, e4, d4, c4", { stem: "down" })), ...f.beam(f.notes("c4/8, d4, e4, f4", { stem: "down" }))]),
    ];
    f.format(voices, stave);
    f.draw();
    f.add("beam_multi", "beam_tests.js Multi Beam");
  }
  {
    const f = factory();
    const stave = f.Stave();
    const voices = [
      f.voice([
        ...f.beam(f.notes("f5/16, f5, d5, c5", { stem: "up" })),
        ...f.beam(f.notes("c5/16, d5, f5, e5", { stem: "up" })),
        ...f.notes("f5/2", { stem: "up" }),
      ]),
      f.voice([
        ...f.beam(f.notes("f4/16, e4/16, d4/16, c4/16", { stem: "down" })),
        ...f.beam(f.notes("c4/16, d4/16, f4/16, e4/16", { stem: "down" })),
        ...f.notes("f4/2", { stem: "down" }),
      ]),
    ];
    f.format(voices, stave);
    f.draw();
    f.add("beam_sixteenth", "beam_tests.js Sixteenth Beam");
  }
  {
    const f = factory(600, 200);
    const stave = f.Stave({ y: 20 });
    const voices = [
      f.voice([
        ...f.beam(f.notes("f5/16., f5/32, c5/16., d5/32, c5/16., d5/32", { stem: "up" }), { secondaryBeamBreaks: [1, 3] }),
        ...f.beam(f.notes("f5/16, e5, e5, e5, e5, e5", { stem: "up" }), { secondaryBeamBreaks: [2] }),
      ], "3/4"),
      f.voice([
        ...f.beam(f.notes("f4/32, d4, e4, c4, d4, c4, f4, d4, e4, c4, c4, d4", { stem: "down" }), { secondaryBeamBreaks: [3, 7] }),
        ...f.beam(f.notes("d4/16, f4, d4, e4, e4, e4", { stem: "down" }), { secondaryBeamBreaks: [3] }),
      ], "3/4"),
    ];
    f.format(voices, stave);
    f.draw();
    f.add("beam_break_secondary", "beam_tests.js Break Secondary Beams");
  }
  {
    const f = factory(350, 140);
    const stave = f.Stave({ y: 20 });
    const v = f.voice([
      ...f.beam(f.notes("c4/8, f4/8, d5/8, g5/8", { stem: "up" })),
      ...f.beam(f.notes("d6/8, f5/8, d4/8, g3/8", { stem: "up" })),
    ]);
    f.format([v], stave);
    f.draw();
    f.add("beam_slopey", "beam_tests.js Slopey Beam");
  }
  {
    const f = factory(350, 140);
    const stave = f.Stave({ y: 20 });
    const notes = f.notes("a4/8, b4/8, g4/8, c5/8, f4/8, d5/8, e4/8, e5/8, b4/8, b4/8, g4/8, d5/8");
    const v = f.voice(notes, "6/4");
    const beams = [0, 2, 4, 6, 8, 10].map((i) => f.Beam(notes.slice(i, i + 2), { autoStem: true }));
    f.format([v], stave);
    beams.forEach((b, i) => f.ops.push(["probe", `beam${i}.stem_direction`, b, ".stem_direction"]));
    f.draw();
    f.add("beam_auto_stem", "beam_tests.js Auto-stemmed Beam");
  }
  {
    const f = factory(350, 140);
    const stave = f.Stave({ y: 20 });
    const n1 = f.notes("f5/8, d5/16, c5/16, c5/16, d5/16, e5/8, f5/8, d5/16, c5/16, c5/16, d5/16, e5/8", { stem: "up" });
    const v1 = f.voice(n1);
    const n2 = f.notes("f4/16, e4/8, d4/16, c4/16, d4/8, f4/16, f4/16, e4/8, d4/16, c4/16, d4/8, f4/16", { stem: "down" });
    const v2 = f.voice(n2);
    for (const [a, b] of [[0, 4], [4, 8], [8, 12]]) f.Beam(n1.slice(a, b));
    for (const [a, b] of [[0, 4], [4, 8], [8, 12]]) f.Beam(n2.slice(a, b));
    f.format([v1, v2], stave);
    f.draw();
    f.add("beam_mixed", "beam_tests.js Mixed Beam 1");
  }
  {
    const f = factory(450, 180);
    const stave = f.Stave({ y: 20 });
    const n1 = f.notes("f5/32, d5/16, c5/32, c5/64, d5/128, e5/8, f5/16, d5/32, c5/64, c5/32, d5/16, e5/128", { stem: "up" });
    const v1 = f.voice(n1, "31/64");
    const n2 = f.notes("f4/32, d4/16, c4/32, c4/64, d4/128, e4/8, f4/16, d4/32, c4/64, c4/32, d4/16, e4/128", { stem: "down" });
    const v2 = f.voice(n2, "31/64");
    f.Beam(n1.slice(0, 12));
    f.Beam(n2.slice(0, 12));
    f.format([v1, v2], stave);
    f.draw();
    f.add("beam_mixed2", "beam_tests.js Mixed Beam 2");
  }
  {
    const f = factory();
    const stave = f.Stave();
    const notes = f.notes("d4/8, b3/8., a3/16, a3/8, b3/8., c4/16, d4/8, b3/8, a3/8., a3/16, b3/8., c4/16", { stem: "up" });
    const v = f.voice(notes, "6/4");
    for (const [a, b] of [[0, 4], [4, 8], [8, 12]]) f.Beam(notes.slice(a, b));
    f.format([v], stave);
    f.draw();
    f.add("beam_dotted", "beam_tests.js Dotted Beam");
  }
  {
    const f = factory();
    const stave = f.Stave();
    const notes = f.notes(
      "d4/8, b3/32, c4/16., d4/16., e4/8, c4/64, c4/32, a3/8., b3/32., c4/8, e4/64, b3/16., b3/64, f4/8, e4/8, g4/64, e4/8");
    const v = f.voice(notes, "89/64");
    for (const [a, b] of [[0, 3], [3, 9], [9, 13], [13, 17]]) f.Beam(notes.slice(a, b));
    f.format([v], stave);
    f.draw();
    f.add("beam_partial", "beam_tests.js Partial Beam");
  }
  {
    const f = factory();
    const stave = f.Stave();
    const notes = f.notes("a4/8, b4/8, c4/8, d4/8, g4/8, a4/8, b4/8, c4/8", { stem: "up" });
    const v = f.voice(notes);
    f.Beam(notes.slice(0, 4));
    f.Beam(notes.slice(4, 8));
    f.format([v], stave);
    f.draw();
    f.add("beam_tradeoffs", "beam_tests.js Close Trade-offs Beam");
  }
  {
    const f = factory(450, 180);
    const stave = f.Stave({ y: 20 });
    const notes = f.notes('g4/8, g5/8, c4/8, b5/8, g4/8[stem="down"], a5[stem="down"], b4[stem="down"], c4/8', { stem: "up" });
    const v = f.voice(notes);
    f.Beam(notes.slice(0, 4));
    f.Beam(notes.slice(4, 7));
    f.format([v], stave);
    f.draw();
    f.add("beam_insane", "beam_tests.js Insane Beam");
  }
  {
    const f = factory(450, 180);
    const stave = f.Stave({ y: 20 });
    const v = f.voice(f.beam(f.notes("g4/8, g4, g4, a4", { stem: "up" })), "2/4");
    f.format([v], stave);
    f.draw();
    f.add("beam_lengthy", "beam_tests.js Lengthy Beam");
  }
  {
    const f = factory(450, 180);
    const stave = f.Stave({ y: 20 });
    const notes = f.notes([
      'g4/8[stem="up"],   f4[stem="up"],   d5[stem="up"],   e4[stem="up"]',
      'd5/8[stem="down"], d5[stem="down"], c5[stem="down"], d5[stem="down"]',
    ].join());
    const v = f.voice(notes);
    f.Beam(notes.slice(0, 4));
    f.Beam(notes.slice(4, 8));
    f.format([v], stave, { stave: R(stave) });
    f.draw();
    f.add("beam_outlier", "beam_tests.js Outlier Beam (post-formatted by the formatter)");
  }
  add("beam_errors_too_few", "beam.js constructor: one note", [
    ["new", "n", "StaveNote", { keys: ["c/4"], duration: "8" }],
    ["new", "b", "Beam", [R("n")]],
  ]);
  add("beam_errors_quarter", "beam.js constructor: quarter notes", [
    ["new", "n", "StaveNote", { keys: ["c/4"], duration: "4" }],
    ["new", "m", "StaveNote", { keys: ["d/4"], duration: "8" }],
    ["new", "b", "Beam", [R("n"), R("m")]],
  ]);
  {
    const ops = [];
    for (const t of [U, "c", "4/4", "3/4", "6/8", "2/8", "3/8", "4/8", "5/8", "7/8", "5/4", "9/16", "13/16", "4/16", "2/2", "7/2"]) {
      ops.push(["let", "g", "VF.Beam", "getDefaultBeamGroups", t], ["let", "g0", "g", ".0"]);
      ops.push(["probe", `groups ${JSON.stringify(t)} n`, "g0", ".numerator"]);
      ops.push(["probe", `groups ${JSON.stringify(t)} d`, "g0", ".denominator"]);
    }
    add("beam_default_groups", "Beam.getDefaultBeamGroups", ops);
  }

  // ------------------------------------------------------------ auto_beam_formatting_tests.js
  const autoCase = (name, source, { width = 500, height = 200, line, time = "4/4", stem, stave: staveOpts, timeSig, beams }) => {
    const f = factory(width, height);
    const stave = f.Stave(staveOpts);
    if (timeSig) f.ops.push(["call", stave, "addTimeSignature", timeSig]);
    const v = f.voice(f.notes(line, stem ? { stem } : {}), time);
    beams(f, v);
    f.format([v], stave);
    f.draw();
    f.drawBeams("beams");
    f.add(name, source);
  };
  const apply = (...args) => (f, v) => f.ops.push(["let", "beams", "VF.Beam", "applyAndGetBeams", R(v), ...args]);
  const generate = (config) => (f, v) => {
    f.ops.push(["let", "tickables", v, "getTickables"]);
    f.ops.push(["let", "beams", "VF.Beam", "generateBeams", R("tickables"), config]);
  };
  const probeDirections = (count) => (f, v) => {
    apply()(f, v);
    for (let i = 0; i < count; i++) {
      f.ops.push(["let", `b${i}`, "beams", `.${i}`], ["probe", `beam${i}.stem_direction`, `b${i}`, ".stem_direction"]);
    }
  };

  autoCase("autobeam_simple", "auto_beam_formatting_tests.js Simple Auto Beaming",
    { line: "f5/8, e5, d5, c5/16, c5, d5/8, e5, f5, f5/32, f5, f5, f5", beams: apply() });
  autoCase("autobeam_even_group_stems", "auto_beam_formatting_tests.js Even Group Stem Directions",
    { line: "a4/8, b4, g4, c5, f4, d5, e4, e5, b4, b4, g4, d5", time: "6/4", beams: probeDirections(6) });
  autoCase("autobeam_odd_group_stems", "auto_beam_formatting_tests.js Odd Group Stem Directions", {
    line: "g4/8, b4, d5, c5, f4, d5, e4, g5, g4, b4, g4, d5, a4, c5, a4", time: "15/8",
    beams: (f, v) => {
      apply(null, [NEW("Fraction", 3, 8)])(f, v);
      for (let i = 0; i < 4; i++) f.ops.push(["let", `b${i}`, "beams", `.${i}`], ["probe", `beam${i}.stem_direction`, `b${i}`, ".stem_direction"]);
    },
  });
  autoCase("autobeam_odd_beam_groups", "auto_beam_formatting_tests.js Odd Beam Groups Auto Beaming", {
    line: "f5, e5, d5, c5, c5, d5, e5, f5, f5, f4, f3, f5/16, f5", time: "6/4",
    beams: apply(U, [NEW("Fraction", 2, 8), NEW("Fraction", 3, 8), NEW("Fraction", 1, 8)]),
  });
  autoCase("autobeam_more_simple0", "auto_beam_formatting_tests.js More Simple Auto Beaming 0",
    { line: "c4/8, g4, c5, g5, a5, c4, d4, a5", beams: apply() });
  const restLine = "c5/16, g5, c5, c5/r, c5/r, (c4 e4 g4), d4, a5, c4, g4, c5, b4/r, (c4 e4), b4/r, b4/r, a4";
  autoCase("autobeam_more_simple1", "auto_beam_formatting_tests.js More Simple Auto Beaming 1", { line: restLine, beams: apply() });
  autoCase("autobeam_break_on_rests", "auto_beam_formatting_tests.js Break Beams on Rest",
    { line: restLine, beams: generate({ beam_rests: false }) });
  autoCase("autobeam_all_rests_stemlets", "auto_beam_formatting_tests.js Beam Across All Rests with Stemlets",
    { line: restLine, beams: generate({ beam_rests: true, show_stemlets: true }) });
  autoCase("autobeam_all_rests", "auto_beam_formatting_tests.js Beam Across All Rests",
    { line: restLine, beams: generate({ beam_rests: true }) });
  autoCase("autobeam_middle_rests", "auto_beam_formatting_tests.js Break Beams on Middle Rests Only",
    { line: restLine, beams: generate({ beam_rests: true, beam_middle_only: true }) });
  const maintainLine = [
    'b4/16,            b4,              b4[stem="down"], b4/r',
    'b4/r,             b4[stem="down"], b4,              b4',
    'b4[stem="down"],  b4[stem="down"], b4,              b4/r',
    'b4/32,            b4[stem="down"], b4[stem="down"], b4, b4/16/r, b4',
  ].join(", ");
  autoCase("autobeam_maintain_stems", "auto_beam_formatting_tests.js Maintain Stem Directions", {
    width: 450, line: maintainLine, stem: "up", beams: generate({ beam_rests: false, maintain_stem_directions: true }),
  });
  autoCase("autobeam_maintain_stems_rests", "auto_beam_formatting_tests.js Maintain Stem Directions - Beam Over Rests", {
    width: 450, line: maintainLine, stem: "up", beams: generate({ beam_rests: true, maintain_stem_directions: true }),
  });
  autoCase("autobeam_unbeamable_2_2", "auto_beam_formatting_tests.js Beat group with unbeamable note - 2/2", {
    width: 450, line: "b4/16, b4, b4/4, b4/16, b4", time: "2/4", timeSig: "2/4",
    beams: generate({ groups: [NEW("Fraction", 2, 2)], beam_rests: false, maintain_stem_directions: true }),
  });
  autoCase("autobeam_unbeamable_6_8", "auto_beam_formatting_tests.js Offset beat grouping - 6/8", {
    width: 450, line: "b4/4, b4/4, b4/8, b4/8", time: "6/8", timeSig: "6/8",
    beams: generate({ groups: [NEW("Fraction", 3, 8)], beam_rests: false, maintain_stem_directions: true }),
  });
  for (const [name, source, groups] of [
    ["autobeam_odd_time_default_groups", "Odd Time - Guessing Default Beam Groups", null],
    ["autobeam_custom_groups", "Custom Beam Groups", [
      [NEW("Fraction", 5, 8)],
      [NEW("Fraction", 3, 8), NEW("Fraction", 2, 8)],
      [NEW("Fraction", 7, 16), NEW("Fraction", 2, 16), NEW("Fraction", 4, 16)],
    ]],
  ]) {
    const f = factory(450, 400);
    const specs = [
      [10, "5/4", "c5/8, g5, c5, b4, b4, c4, d4, a5, c4, g4"],
      [150, "5/8", "c5/8, g5, c5, b4, b4"],
      [290, "13/16", "c5/16, g5, c5, b4, b4, c5, g5, c5, b4, b4, c5, b4, b4"],
    ];
    const staves = [];
    const voices = specs.map(([y, time, line]) => {
      const s = f.Stave({ y });
      f.ops.push(["call", s, "addTimeSignature", time]);
      staves.push(s);
      return f.voice(f.notes(line), time);
    });
    voices.forEach((v, i) => {
      if (groups) {
        f.ops.push(["let", `beams${i}`, "VF.Beam", "applyAndGetBeams", R(v), U, groups[i]]);
      } else {
        f.ops.push(["let", `groups${i}`, "VF.Beam", "getDefaultBeamGroups", specs[i][1]]);
        f.ops.push(["let", `beams${i}`, "VF.Beam", "applyAndGetBeams", R(v), U, R(`groups${i}`)]);
      }
    });
    f.ops.push(["new", "fmt", "Formatter"]);
    voices.forEach((v, i) => f.ops.push(["call", "fmt", "formatToStave", [R(v)], R(staves[i])]));
    f.draw();
    for (let i = 0; i < 3; i++) f.drawBeams(`beams${i}`);
    f.add(name, `auto_beam_formatting_tests.js ${source}`);
  }
  {
    const f = factory();
    const stave = f.Stave();
    const v = f.voice([
      ...f.tuplet(f.notes("c4/8, g4, c5")),
      ...f.notes("g5/8, a5"),
      ...f.tuplet(f.notes("a5/16, (c5 e5), a5, d5, a5"), { ratioed: false, notes_occupied: 4 }),
    ], "3/4");
    apply()(f, v);
    f.format([v], stave);
    f.draw();
    f.drawBeams("beams");
    f.add("autobeam_simple_tuplets", "auto_beam_formatting_tests.js Simple Tuplet Auto Beaming");
  }
  {
    const f = factory();
    const stave = f.Stave();
    const v = f.voice([...f.tuplet(f.notes("d4/4, g4, c5")), ...f.notes("g5/16, a5, a5, (c5 e5)")], "3/4");
    apply()(f, v);
    f.format([v], stave);
    f.draw();
    f.drawBeams("beams");
    f.add("autobeam_more_simple_tuplets", "auto_beam_formatting_tests.js More Simple Tuplet Auto Beaming");
  }
  autoCase("autobeam_more_beaming", "auto_beam_formatting_tests.js More Automatic Beaming",
    { line: "c4/8, g4/4, c5/8., g5/16, a5/4, a5/16, (c5 e5)/16, a5/8", time: "9/8", beams: apply() });
  autoCase("autobeam_secondary_breaks", "auto_beam_formatting_tests.js Duration-Based Secondary Beam Breaks", {
    line: ["f5/32, f5, f5, f5, f5/16., f5/32", "f5/16, f5/8, f5/16", "f5/32, f5/16., f5., f5/32", "f5/16., f5/32, f5, f5/16."].join(","),
    beams: generate({ secondary_breaks: "8" }),
  });
  {
    const f = factory();
    const stave = f.Stave();
    const v = f.voice([
      ...f.tuplet(f.notes("e5/16, f5, f5")),
      ...f.tuplet(f.notes("f5/16, f5, c5")),
      ...f.notes("a4/16., f4/32"),
      ...f.tuplet(f.notes("d4/16, d4, d4")),
      ...f.tuplet(f.notes("a5/8, (e5 g5), a5")),
      ...f.tuplet(f.notes("f5/16, f5, f5")),
      ...f.tuplet(f.notes("f5/16, f5, a4")),
    ]);
    generate({ secondary_breaks: "8" })(f, v);
    f.format([v], stave);
    f.draw();
    f.drawBeams("beams");
    f.add("autobeam_secondary_breaks2", "auto_beam_formatting_tests.js Duration-Based Secondary Beam Breaks 2");
  }
  const flatCase = (name, source, { width = 500, height = 200, build, stem, config }) => {
    const f = factory(width, height);
    const stave = f.Stave({ y: 40 });
    const v = f.voice(build(f, stem));
    generate(config)(f, v);
    f.format([v], stave);
    f.draw();
    f.drawBeams("beams");
    f.ops.push(["let", "b0", "beams", ".0"], ["probe", "beam0 offset", "b0", ".render_options.flat_beam_offset"]);
    f.add(name, source);
  };
  flatCase("autobeam_flat_up", "auto_beam_formatting_tests.js Flat Beams Up", {
    build: (f) => [...f.tuplet(f.notes("c4/8, g4, f5")), ...f.notes("d5/8"), ...f.tuplet(f.notes("c5/16, (c4 e4 g4), f4")),
      ...f.notes("d5/8, e5, c4, f5/32, f5, f5, f5")],
    config: { flat_beams: true, stem_direction: 1 },
  });
  flatCase("autobeam_flat_down", "auto_beam_formatting_tests.js Flat Beams Down", {
    width: 450,
    build: (f) => f.notes("c5/64, c5, c5, c5, c5, c5, c5, c5, a5/8, g5, (d4 f4 a4)/16, d4, d5/8, e5, g5, a6/32, a6, a6, g4/64, g4"),
    config: { flat_beams: true, stem_direction: -1 },
  });
  flatCase("autobeam_flat_mixed", "auto_beam_formatting_tests.js Flat Beams Mixed Direction", {
    width: 450,
    build: (f) => f.notes("c5/64, d5, e5, c5, f5, c5, a5, c5, a5/8, g5, (d4 f4 a4)/16, d4, d5/8, e5, c4, a4/32, a4, a4, g4/64, g4"),
    config: { flat_beams: true },
  });
  flatCase("autobeam_flat_up_uniform", "auto_beam_formatting_tests.js Flat Beams Up (uniform)", {
    build: (f) => [...f.tuplet(f.notes("c4/8, g4, g5")), ...f.notes("d5/8, c5/16, (c4 e4 g4), d5/8, e5, c4, f5/32, f5, f5, f5")],
    config: { flat_beams: true, flat_beam_offset: 50, stem_direction: 1 },
  });
  flatCase("autobeam_flat_down_uniform", "auto_beam_formatting_tests.js Flat Beams Down (uniform)", {
    width: 450,
    build: (f) => f.notes("c5/64, c5, c5, c5, c5, c5, c5, c5, a5/8, g5, (e4 g4 b4)/16, e5, d5/8, e5/8, g5/8, a6/32, a6, a6, g4/64, g4"),
    config: { flat_beams: true, flat_beam_offset: 155, stem_direction: -1 },
  });
  flatCase("autobeam_flat_up_bounds", "auto_beam_formatting_tests.js Flat Beams Up Bounds", {
    build: (f) => [...f.tuplet(f.notes("c4/8, g4/8, g5/8")),
      ...f.notes("d5/8, c5/16, (c4 e4 g4)/16, d5/8, e5/8, c4/8, f5/32, f5/32, f5/32, f5/32")],
    config: { flat_beams: true, flat_beam_offset: 60, stem_direction: 1 },
  });
  flatCase("autobeam_flat_down_bounds", "auto_beam_formatting_tests.js Flat Beams Down Bounds", {
    width: 450,
    build: (f) => f.notes(["g5/8, a6/32, a6/32, a6/32, g4/64, g4/64", "c5/64, c5/64, c5/64, c5/64, c5/64, c5/64, c5/64, c5/64, a5/8",
      "g5/8, (e4 g4 b4)/16, e5/16", "d5/8, e5/8"].join(","), { stem: "down" }),
    config: { flat_beams: true, flat_beam_offset: 145, stem_direction: -1 },
  });

  // Formatter.FormatAndDraw with auto_beam.
  for (const [name, params] of [["formatanddraw_autobeam", true], ["formatanddraw_autobeam_align_rests", { auto_beam: true, align_rests: true }]]) {
    const f = factory();
    const stave = f.Stave();
    f.ops.push(["call", stave, "setContext", ctx], ["call", stave, "draw"]);
    const notes = f.notes("c5/8, d5, e5/r, f5, g5/16, a5, b5/r, c6, d4/8, e4/4, f4/8");
    f.ops.push(["let", "bb", "VF.Formatter", "FormatAndDraw", ctx, R(stave), notes.map(R), params]);
    f.ops.push(["probe", "bbox", "bb", "getW"]);
    f.add(name, "formatter.js FormatAndDraw with auto_beam");
  }

  // ------------------------------------------------------------------------- tuplet_tests.js
  const tupletNotes = (f, specs, extra = {}) => specs.map(([keys, duration, more]) =>
    f.StaveNote({ keys: [keys], duration, ...extra, ...(more ?? {}) }));
  const tupletCase = (name, source, { width = 500, height = 200, stave: staveOpts, timeSig, build }) => {
    const f = factory(width, height);
    const stave = f.Stave(staveOpts);
    if (timeSig) f.ops.push(["call", stave, "addTimeSignature", timeSig]);
    const voices = build(f);
    const fm = "tfmt";
    f.ops.push(["new", fm, "Formatter"], ["call", fm, "joinVoices", voices.map(R)], ["call", fm, "formatToStave", voices.map(R), R(stave)]);
    f.draw();
    f.add(name, source);
  };
  const strictVoice = (f, notes, time, strict = true) => {
    const v = f.Voice(time);
    f.ops.push(["call", v, "setStrict", strict], ["call", v, "addTickables", notes.map(R)]);
    return v;
  };
  const UP = { stem_direction: 1 };
  const DOWN = { stem_direction: -1 };
  tupletCase("tuplet_simple", "tuplet_tests.js Simple Tuplet", {
    stave: { x: 10, y: 10, width: 350 }, timeSig: "3/4",
    build: (f) => {
      const n = tupletNotes(f, [["g/4", "4"], ["a/4", "4"], ["b/4", "4"], ["b/4", "8"], ["a/4", "8"], ["g/4", "8"]], UP);
      f.Tuplet(n.slice(0, 3));
      f.Tuplet(n.slice(3, 6));
      return [strictVoice(f, n, { num_beats: 3, beat_value: 4 })];
    },
  });
  tupletCase("tuplet_beamed", "tuplet_tests.js Beamed Tuplet", {
    stave: { x: 10, y: 10, width: 350 }, timeSig: "3/8",
    build: (f) => {
      const n = tupletNotes(f, [["b/4", "16"], ["a/4", "16"], ["g/4", "16"], ["a/4", "8"], ["f/4", "8"], ["a/4", "8"], ["f/4", "8"],
        ["a/4", "8"], ["f/4", "8"], ["g/4", "8"]], UP);
      f.Beam(n.slice(0, 3));
      f.Beam(n.slice(3, 10));
      f.Tuplet(n.slice(0, 3));
      f.Tuplet(n.slice(3, 10));
      return [strictVoice(f, n, { num_beats: 3, beat_value: 8 })];
    },
  });
  tupletCase("tuplet_ratio", "tuplet_tests.js Ratioed Tuplet", {
    stave: { x: 10, y: 10, width: 350 }, timeSig: "4/4",
    build: (f) => {
      const n = tupletNotes(f, [["f/4", "4"], ["a/4", "4"], ["b/4", "4"], ["g/4", "8"], ["e/4", "8"], ["g/4", "8"]], UP);
      f.Beam(n.slice(3, 6));
      f.Tuplet(n.slice(0, 3), { ratioed: true });
      f.Tuplet(n.slice(3, 6), { ratioed: true, notes_occupied: 4 });
      return [strictVoice(f, n)];
    },
  });
  tupletCase("tuplet_bottom", "tuplet_tests.js Bottom Tuplet", {
    width: 350, height: 160, stave: { x: 10, y: 10 }, timeSig: "3/4",
    build: (f) => {
      const n = tupletNotes(f, [["f/4", "4"], ["c/4", "4"], ["g/4", "4"], ["d/5", "8"], ["g/3", "8"], ["b/4", "8"]], DOWN);
      f.Beam(n.slice(3, 6));
      f.Tuplet(n.slice(0, 3), { location: K("Tuplet.LOCATION_BOTTOM") });
      f.Tuplet(n.slice(3, 6), { location: K("Tuplet.LOCATION_BOTTOM") });
      return [strictVoice(f, n, { num_beats: 3, beat_value: 4 })];
    },
  });
  tupletCase("tuplet_bottom_ratio", "tuplet_tests.js Bottom Ratioed Tuplet", {
    width: 350, height: 160, stave: { x: 10, y: 10 }, timeSig: "5/8",
    build: (f) => {
      const n = tupletNotes(f, [["f/4", "4"], ["c/4", "4"], ["d/4", "4"], ["d/5", "8"], ["g/5", "8"], ["b/4", "8"]], DOWN);
      f.Beam(n.slice(3, 6));
      f.Tuplet(n.slice(0, 3), { location: K("Tuplet.LOCATION_BOTTOM"), ratioed: true });
      f.Tuplet(n.slice(3, 6), { location: K("Tuplet.LOCATION_BOTTOM"), notes_occupied: 1 });
      return [strictVoice(f, n, { num_beats: 5, beat_value: 8 })];
    },
  });
  tupletCase("tuplet_awkward", "tuplet_tests.js Awkward Tuplet", {
    width: 370, height: 160, stave: { x: 10, y: 10 },
    build: (f) => {
      const n = tupletNotes(f, [["g/4", "16"], ["b/4", "16"], ["a/4", "16"], ["a/4", "16"], ["g/4", "16"], ["f/4", "16"], ["e/4", "16"],
        ["c/4", "16"], ["g/4", "16"], ["a/4", "16"], ["f/4", "16"], ["e/4", "16"], ["c/4", "8"], ["d/4", "8"], ["e/4", "8"]], UP);
      f.Beam(n.slice(0, 12));
      f.Tuplet(n.slice(0, 12), { notes_occupied: 142, ratioed: true });
      const t = f.Tuplet(n.slice(12, 15), { ratioed: true });
      f.ops.push(["call", t, "setBracketed", true]);
      return [strictVoice(f, n, undefined, false)];
    },
  });
  tupletCase("tuplet_complex", "tuplet_tests.js Complex Tuplet", {
    width: 600, stave: { x: 10, y: 10 }, timeSig: "4/4",
    build: (f) => {
      const n1 = tupletNotes(f, [["b/4", "8d"], ["a/4", "16"], ["g/4", "8"], ["a/4", "16"], ["b/4", "16r"], ["g/4", "32"], ["f/4", "32"],
        ["g/4", "32"], ["f/4", "32"], ["a/4", "16"], ["f/4", "8"], ["b/4", "8"], ["a/4", "8"], ["g/4", "8"], ["b/4", "8"], ["a/4", "8"]], UP);
      f.ops.push(["call", n1[0], "addDotToAll"]);
      const n2 = tupletNotes(f, [["c/4", "4"], ["c/4", "4"], ["c/4", "4"], ["c/4", "4"]], DOWN);
      f.Beam(n1.slice(0, 3));
      f.Beam(n1.slice(5, 9));
      f.Beam(n1.slice(11, 16));
      f.Tuplet(n1.slice(0, 3));
      f.Tuplet(n1.slice(3, 11), { num_notes: 7, notes_occupied: 4, ratioed: false });
      f.Tuplet(n1.slice(11, 16), { notes_occupied: 4 });
      return [strictVoice(f, n1), strictVoice(f, n2)];
    },
  });
  for (const [name, source, specs] of [
    ["tuplet_mixed_top", "Mixed Stem Direction Tuplet", [["a/4", 1], ["c/6", -1], ["a/4", 1], ["f/5", 1], ["a/4", -1], ["c/6", -1]]],
    ["tuplet_mixed_bottom", "Mixed Stem Direction Bottom Tuplet", [["f/3", 1], ["a/5", -1], ["a/4", 1], ["f/3", 1], ["a/4", -1], ["c/4", -1]]],
  ]) {
    tupletCase(name, `tuplet_tests.js ${source}`, {
      stave: { x: 10, y: 10 },
      build: (f) => {
        const n = specs.map(([k, d]) => f.StaveNote({ keys: [k], stem_direction: d, duration: "4" }));
        for (const i of [0, 2, 4]) f.Tuplet(n.slice(i, i + 2), { notes_occupied: 3 });
        return [strictVoice(f, n, undefined, false)];
      },
    });
  }
  tupletCase("tuplet_nested", "tuplet_tests.js Nested Tuplets", {
    stave: { x: 10, y: 10 }, timeSig: "4/4",
    build: (f) => {
      const n = tupletNotes(f, [["b/4", "4"], ["a/4", "4"], ["g/4", "16"], ["a/4", "16"], ["f/4", "16"], ["a/4", "16"], ["g/4", "16"],
        ["b/4", "2"]], UP);
      f.Beam(n.slice(2, 7));
      const outer = f.Tuplet(n.slice(0, 7), { notes_occupied: 2, num_notes: 3 });
      const inner = f.Tuplet(n.slice(2, 7), { notes_occupied: 4, num_notes: 5 });
      f.ops.push(["probe", "outer nested", outer, "getNestedTupletCount"], ["probe", "inner nested", inner, "getNestedTupletCount"]);
      return [strictVoice(f, n)];
    },
  });
  tupletCase("tuplet_single", "tuplet_tests.js Single Tuplets", {
    stave: { x: 10, y: 10 }, timeSig: "4/4",
    build: (f) => {
      const n = tupletNotes(f, [["c/4", "4"], ["d/4", "8"], ["e/4", "8"], ["f/4", "8"], ["g/4", "8"], ["a/4", "2"], ["b/4", "4"]], UP);
      f.Beam(n.slice(1, 4));
      f.Tuplet(n.slice(0, -1), { num_notes: 4, notes_occupied: 3, ratioed: true, bracketed: true });
      f.Tuplet(n.slice(0, 1), { num_notes: 3, notes_occupied: 2, ratioed: true });
      f.Tuplet(n.slice(1, 4), { num_notes: 3, notes_occupied: 2 });
      f.Tuplet(n.slice(4, 5), { num_notes: 3, notes_occupied: 2, ratioed: true, bracketed: true });
      return [strictVoice(f, n, { num_beats: 4, beat_value: 4 })];
    },
  });
  add("tuplet_logic", "tuplet.js options, setNotesOccupied, detach, setTupletLocation", [
    ["new", "a", "StaveNote", { keys: ["c/4"], duration: "8" }],
    ["new", "b", "StaveNote", { keys: ["e/4"], duration: "8" }],
    ["new", "c", "StaveNote", { keys: ["g/4"], duration: "8" }],
    ["new", "t", "Tuplet", [R("a"), R("b"), R("c")], { beats_occupied: 4 }],
    ["probe", "count", "t", "getNoteCount"],
    ["probe", "occupied", "t", "getNotesOccupied"],
    ["probe", "ratioed", "t", ".ratioed"],
    ["probe", "bracketed", "t", ".bracketed"],
    ["let", "ticks", "a", "getTicks"],
    ["probe", "ticks", "ticks", "value"],
    ["call", "t", "setNotesOccupied", 2],
    ["let", "ticks2", "a", "getTicks"],
    ["probe", "ticks after", "ticks2", "value"],
    ["call", "t", "detach"],
    ["let", "ticks3", "a", "getTicks"],
    ["probe", "ticks detached", "ticks3", "value"],
    ["call", "t", "setTupletLocation", 0],
    ["probe", "location", "t", ".location"],
    ["call", "t", "setTupletLocation", 2],
  ]);
  add("tuplet_no_notes", "tuplet.js constructor: no notes", [["new", "t", "Tuplet", []]]);

  // ------------------------------------------------------------------------ stavetie_tests.js
  const tieCase = (name, source, line, stem, setup) => {
    const f = factory(300);
    const stave = f.Stave();
    const notes = f.notes(line, { stem });
    const v = f.voice(notes);
    setup(f, notes, stave);
    f.format([v], stave);
    f.draw();
    f.add(name, source);
  };
  const line1 = "(cb4 e#4 a4)/2, (d4 e4 f4)";
  tieCase("stavetie_simple", "stavetie_tests.js Simple StaveTie", line1, "down",
    (f, n) => f.StaveTie({ from: n[0], to: n[1], first_indices: [0, 1], last_indices: [0, 1] }));
  tieCase("stavetie_chord", "stavetie_tests.js Chord StaveTie", "(d4 e4 f4)/2, (cn4 f#4 a4)", "down",
    (f, n) => f.StaveTie({ from: n[0], to: n[1], first_indices: [0, 1, 2], last_indices: [0, 1, 2] }));
  tieCase("stavetie_stem_up", "stavetie_tests.js Stem Up StaveTie", "(d4 e4 f4)/2, (cn4 f#4 a4)", "up",
    (f, n) => f.StaveTie({ from: n[0], to: n[1], first_indices: [0, 1, 2], last_indices: [0, 1, 2] }));
  tieCase("stavetie_no_end", "stavetie_tests.js No End Note", line1, "down", (f, n, s) => {
    f.ops.push(["call", s, "addEndClef", "treble"]);
    f.StaveTie({ from: n[1], to: null, first_indices: [2], last_indices: [2], text: "slow." });
  });
  tieCase("stavetie_no_start", "stavetie_tests.js No Start Note", line1, "down", (f, n, s) => {
    f.ops.push(["call", s, "addClef", "treble"]);
    f.StaveTie({ from: null, to: n[0], first_indices: [2], last_indices: [2], text: "H" });
  });
  tieCase("stavetie_direction_down", "stavetie_tests.js Set Direction Down", line1, "down",
    (f, n) => f.StaveTie({ from: n[0], to: n[1], first_indices: [0, 1], last_indices: [0, 1], direction: K("Stem.DOWN") }));
  tieCase("stavetie_direction_up", "stavetie_tests.js Set Direction Up", line1, "down",
    (f, n) => f.StaveTie({ from: n[0], to: n[1], first_indices: [0, 1], last_indices: [0, 1], direction: K("Stem.UP") }));
  add("stavetie_errors", "stavetie.js setNotes: no notes", [["new", "t", "StaveTie", {}]]);
  add("stavetie_bad_indices", "stavetie.js setNotes: index sizes differ", [
    ["new", "n", "StaveNote", { keys: ["c/4"], duration: "4" }],
    ["new", "t", "StaveTie", { first_note: R("n"), first_indices: [0, 1], last_indices: [0] }],
  ]);

  // --------------------------------------------- tabtie_tests.js / tabslide_tests.js on stave notes
  tieCase("tabtie_stave_notes", "tabtie_tests.js Simple TabTie, Hammerons, Pulloffs (stave notes)", "(c4 e4)/4, (d4 f4), g4, a4", "down", (f, n) => {
    f.ops.push(["new", "tt", "TabTie", { first_note: R(n[0]), last_note: R(n[1]), first_indices: [0, 1], last_indices: [0, 1] }]);
    f.ops.push(["let", "h", "VF.TabTie", "createHammeron", { first_note: R(n[1]), last_note: R(n[2]), first_indices: [0], last_indices: [0] }]);
    f.ops.push(["let", "p", "VF.TabTie", "createPulloff", { first_note: R(n[2]), last_note: R(n[3]) }]);
    f.ops.push(["new", "e", "TabTie", { first_note: R(n[3]) }, "E"]);
    f.queue.push("tt", "h", "p", "e");
  });
  tieCase("tabslide_stave_notes", "tabslide_tests.js Slide Up, Slide Down (stave notes; font family given)", "c4/4, e4, d4, f4", "up", (f, n) => {
    const font = { family: "Times", size: 10, style: "bold italic" };
    f.ops.push(["let", "up", "VF.TabSlide", "createSlideUp", { first_note: R(n[0]), last_note: R(n[1]) }], ["call", "up", "setFont", font]);
    f.ops.push(["let", "down", "VF.TabSlide", "createSlideDown", { first_note: R(n[1]), last_note: R(n[2]) }], ["call", "down", "setFont", font]);
    f.ops.push(["new", "s", "TabSlide", { first_note: R(n[2]), last_note: R(n[3]) }, 1], ["call", "s", "setFont", font]);
    f.queue.push("up", "down", "s");
  });

  // --------------------------------------------------------------------------- curve_tests.js
  const curveCase = (name, source, g1, g2, setup) => {
    const f = factory(350, 200);
    const stave = f.Stave({ y: 50 });
    const notes = [...f.beam(f.notes(...g1)), ...f.beam(f.notes(...g2))];
    setup(f, notes);
    const v = f.voice(notes, "4/4");
    f.format([v], stave);
    f.draw();
    f.add(name, source);
  };
  curveCase("curve_simple", "curve_tests.js Simple Curve", ["c4/8, f5, d5, g5", { stem: "up" }], ["d6/8, f5, d5, g5", { stem: "down" }],
    (f, n) => {
      f.Curve(n[0], n[3], { cps: [{ x: 0, y: 10 }, { x: 0, y: 50 }] });
      f.Curve(n[4], n[7], { cps: [{ x: 0, y: 10 }, { x: 0, y: 20 }] });
    });
  curveCase("curve_rounded", "curve_tests.js Rounded Curve", ["c5/8, f4, d4, g5", { stem: "up" }], ["d5/8, d6, d6, g5", { stem: "down" }],
    (f, n) => {
      f.Curve(n[0], n[3], { x_shift: -10, y_shift: 30, cps: [{ x: 0, y: 20 }, { x: 0, y: 50 }] });
      f.Curve(n[4], n[7], { cps: [{ x: 0, y: 50 }, { x: 0, y: 50 }] });
    });
  curveCase("curve_thick_thin", "curve_tests.js Thick Thin Curves", ["c5/8, f4, d4, g5", { stem: "up" }], ["d5/8, d6, d6, g5", { stem: "down" }],
    (f, n) => {
      f.Curve(n[0], n[3], { thickness: 10, x_shift: -10, y_shift: 30, cps: [{ x: 0, y: 20 }, { x: 0, y: 50 }] });
      f.Curve(n[4], n[7], { thickness: 0, cps: [{ x: 0, y: 50 }, { x: 0, y: 50 }] });
    });
  curveCase("curve_top", "curve_tests.js Top Curve", ["c5/8, f4, d4, g5", { stem: "up" }], ["d5/8, d6, d6, g5", { stem: "down" }],
    (f, n) => {
      f.Curve(n[0], n[7], { x_shift: -3, y_shift: 10, position: K("Curve.Position.NEAR_TOP"), position_end: K("Curve.Position.NEAR_HEAD"),
        cps: [{ x: 0, y: 20 }, { x: 40, y: 80 }] });
    });

  // ---------------------------------------------------------------------- textbracket_tests.js
  {
    const f = factory(550);
    const stave = f.Stave();
    const notes = f.notes("c4/4, c4, c4, c4, c4", { stem: "up" });
    const v = f.voice(notes, "5/4");
    f.TextBracket({ from: notes[0], to: notes[4], text: "15", superscript: "va", position: "top" });
    f.TextBracket({ from: notes[0], to: notes[4], text: "8", superscript: "vb", position: "bottom", line: 3 });
    f.format([v], stave);
    f.draw();
    f.add("textbracket_simple", "textbracket_tests.js Simple TextBracket");
  }
  {
    const f = factory(550);
    const stave = f.Stave();
    const notes = f.notes("c4/4, c4, c4, c4, c4", { stem: "up" });
    const v = f.voice(notes, "5/4");
    f.TextBracket({ from: notes[0], to: notes[1], text: "Cool notes", superscript: "", position: "top" });
    const t1 = f.TextBracket({ from: notes[2], to: notes[4], text: "Testing", position: "top", superscript: "superscript",
      font: { family: "Arial", size: 15, weight: "" } });
    const b0 = f.TextBracket({ from: notes[0], to: notes[1], text: "8", superscript: "vb", position: "bottom", line: 3, font: { size: 30 } });
    const b1 = f.TextBracket({ from: notes[2], to: notes[4], text: "Not cool notes", superscript: " super uncool", position: "bottom", line: 4 });
    f.ops.push(
      ["set", t1, "render_options.line_width", 2],
      ["set", t1, "render_options.show_bracket", false],
      ["set", b0, "render_options.underline_superscript", false],
      ["call", b0, "setDashed", false],
      ["set", b1, "render_options.bracket_height", 40],
      ["call", b1, "setDashed", true, [2, 2]],
    );
    f.format([v], stave);
    f.draw();
    f.add("textbracket_styles", "textbracket_tests.js TextBracket Styles");
  }

  // ---------------------------------------------------------------------- pedalmarking_tests.js
  const pedalCase = (name, source, make) => {
    const f = factory(550, 200);
    const stave0 = f.Stave({ width: 250 });
    f.ops.push(["call", stave0, "addTrebleGlyph"]);
    const n0 = f.notes('b4/4, b4, b4, b4[stem="down"]', { stem: "up" });
    const v0 = f.voice(n0);
    f.format([v0], stave0);
    const stave1 = f.Stave({ width: 260, x: 250 });
    const n1 = f.notes("c4/4, c4, c4, c4", { stem: "up" });
    const v1 = f.voice(n1);
    f.format([v1], stave1);
    make(f, n0, n1);
    f.draw();
    f.add(name, source);
  };
  for (const style of ["text", "bracket", "mixed"]) {
    pedalCase(`pedal_simple_${style}`, `pedalmarking_tests.js Simple Pedal (${style})`,
      (f, n0, n1) => f.PedalMarking([n0[0], n0[2], n0[3], n1[3]], style));
  }
  for (const style of ["bracket", "mixed"]) {
    pedalCase(`pedal_release_depress_${style}`, `pedalmarking_tests.js Release and Depress on Same Note (${style})`,
      (f, n0, n1) => f.PedalMarking([n0[0], n0[3], n0[3], n1[1], n1[1], n1[3]], style));
  }
  pedalCase("pedal_custom_text1", "pedalmarking_tests.js Custom Text 1", (f, n0, n1) => {
    const p = f.PedalMarking([n0[0], n1[3]], "text");
    f.ops.push(["call", p, "setCustomText", "una corda", "tre corda"]);
  });
  pedalCase("pedal_custom_text2", "pedalmarking_tests.js Custom Text 2", (f, n0, n1) => {
    const p = f.PedalMarking([n0[0], n1[3]], "mixed");
    f.ops.push(["call", p, "setCustomText", "Sost. Ped."]);
  });
  pedalCase("pedal_static_creators", "PedalMarking.createSustain / createSostenuto / createUnaCorda", (f, n0, n1) => {
    f.ops.push(["let", "p0", "VF.PedalMarking", "createSustain", [R(n0[0]), R(n0[1])]], ["call", "p0", "setStyle", STYLE("BRACKET")]);
    f.ops.push(["let", "p1", "VF.PedalMarking", "createSostenuto", [R(n0[2]), R(n1[0])]], ["call", "p1", "setLine", 2]);
    f.ops.push(["let", "p2", "VF.PedalMarking", "createUnaCorda", [R(n1[1]), R(n1[3])]], ["call", "p2", "setLine", 4]);
    f.ops.push(["new", "p3", "PedalMarking", [R(n1[2]), R(n1[3])]]);
    f.queue.push("p0", "p1", "p2", "p3");
  });

  // ------------------------------------------------------------------------- OSMD call patterns
  // VexFlowMeasure.finalizeBeams: beams with autoStem from the wanted stem direction, secondary
  // breaks, grace beams (smaller), coloured beams, flat beams with OSMD's offsets; drawn after the
  // voices like VexFlowMeasure.draw.
  for (const flat of [false, true]) {
    const f = factory(600, 220);
    const stave = f.Stave({ y: 30 });
    f.ops.push(["call", stave, "addClef", "treble"], ["call", stave, "addTimeSignature", "4/4"]);
    const a = f.notes("g4/16, b4, d5, f5");
    const b = f.notes("e5/8, c5", { stem: "down" });
    const c = f.notes("a4/32, b4, c5, d5, e5/16, f5");
    const d = f.notes("c5/8., d5/16");
    const g = f.notes("d4/16, e4, f4, g4");
    const v = f.voice([...a, ...b, ...c, ...d, ...g], "5/4");
    const beams = [f.Beam(a, { autoStem: true }), f.Beam(b), f.Beam(c, { autoStem: true, secondaryBeamBreaks: [3] }),
      f.Beam(d, { autoStem: true }), f.Beam(g, { autoStem: true })];
    f.ops.push(["set", beams[1], "render_options.beam_width", 3], ["set", beams[1], "render_options.partial_beam_length", 4]);
    f.ops.push(["call", beams[4], "setStyle", { fillStyle: "#FF0000", strokeStyle: "#FF0000" }]);
    if (flat) {
      for (const bm of beams) {
        f.ops.push(["set", bm, "render_options.flat_beams", true], ["set", bm, "render_options.flat_beam_offset", 20],
          ["set", bm, "render_options.flat_beam_offset_per_beam", 10]);
      }
    }
    f.format([v], stave);
    f.draw();
    beams.forEach((bm, i) => f.ops.push(["probe", `beam${i} slope`, bm, ".slope"], ["probe", `beam${i} dir`, bm, ".stem_direction"]));
    f.add(flat ? "osmd_beams_flat" : "osmd_beams", "VexFlowMeasure.finalizeBeams" + (flat ? " with FlatBeams" : ""));
  }
  // VexFlowMeasure.autoBeamNotes: generateBeams with OSMD's AutoBeamOptions, then flat options.
  for (const flat of [false, true]) {
    const f = factory(600, 200);
    const stave = f.Stave({ y: 30 });
    const notes = f.notes("c5/8, d5, e5/16, f5, g5/8, a4/8, b4/r, c5, d5/16, e5", { stem: "up" });
    const v = f.voice(notes);
    f.ops.push(["let", "beams", "VF.Beam", "generateBeams", notes.map(R), {
      beam_middle_only: false, beam_rests: true, maintain_stem_directions: false, groups: [NEW("Fraction", 1, 4)] }]);
    if (flat) {
      f.ops.push(["each", "beams", ".render_options.flat_beams", true], ["each", "beams", ".render_options.flat_beam_offset", 20],
        ["each", "beams", ".render_options.flat_beam_offset_per_beam", 10]);
    }
    f.format([v], stave);
    f.draw();
    f.drawBeams("beams");
    f.add(flat ? "osmd_autobeam_flat" : "osmd_autobeam", "VexFlowMeasure.autoBeamNotes" + (flat ? " with FlatBeams" : ""));
  }
  // VexFlowMeasure.finalizeTuplets + draw: OSMD's options, RenderTupletNumber.
  {
    const f = factory(600, 220);
    const stave = f.Stave({ y: 40 });
    const n = [
      ...f.notes("c5/8, d5, e5", { stem: "up" }),
      ...f.notes("f4/8, g4, a4", { stem: "down" }),
      ...f.notes("b4/4, c5, d5", { stem: "up" }),
      ...f.notes("e5/16, f5, g5, a5, b5", { stem: "down" }),
      ...f.notes("c5/8, b4, a4", { stem: "up" }),
    ];
    f.Beam(n.slice(0, 3), { autoStem: true });
    f.Beam(n.slice(3, 6), { autoStem: true });
    f.Beam(n.slice(9, 14), { autoStem: true });
    const osmd = (notes, opts) => f.Tuplet(notes, { y_offset: 0, ...opts });
    const t = [
      osmd(n.slice(0, 3), { bracketed: false, location: K("Tuplet.LOCATION_TOP"), notes_occupied: 2, num_notes: 3, ratioed: false }),
      osmd(n.slice(3, 6), { bracketed: true, location: K("Tuplet.LOCATION_BOTTOM"), notes_occupied: 2, num_notes: 3, ratioed: false }),
      osmd(n.slice(6, 9), { bracketed: true, location: K("Tuplet.LOCATION_TOP"), notes_occupied: 2, num_notes: 3, ratioed: true }),
      osmd(n.slice(9, 14), { bracketed: false, location: K("Tuplet.LOCATION_TOP"), notes_occupied: 4, num_notes: 5, ratioed: false }),
      osmd(n.slice(14, 17), { bracketed: true, location: K("Tuplet.LOCATION_TOP"), notes_occupied: 2, num_notes: 3, ratioed: false }),
    ];
    const v = f.Voice({ num_beats: 6, beat_value: 4 });
    f.ops.push(["call", v, "setMode", K("Voice.Mode.SOFT")], ["call", v, "addTickables", n.map(R)]);
    f.ops.push(["set", t[3], "RenderTupletNumber", false], ["set", t[4], "RenderTupletNumber", false], ["set", t[0], "RenderTupletNumber", true]);
    f.format([v], stave);
    f.draw();
    f.add("osmd_tuplets", "VexFlowMeasure.finalizeTuplets with RenderTupletNumber, location, bracketed, ratioed");
  }
  // VexFlowMusicSheetCalculator.handleTie: ties by index, with a direction, and split at a
  // system break (first note only / last note only).
  {
    const f = factory(600, 260);
    const s1 = f.Stave({ y: 20, width: 280 });
    const a = f.notes("(c4 e4 g4)/4, (c4 e4 g4), (d4 f4)/2", { stem: "up" });
    const va = f.voice(a);
    f.format([va], s1);
    const s2 = f.Stave({ x: 290, y: 20, width: 280 });
    const b = f.notes("(d4 f4)/2, a4/4, a4");
    const vb = f.voice(b);
    f.format([vb], s2);
    f.StaveTie({ from: a[0], to: a[1], first_indices: [2], last_indices: [2], direction: -1 });
    f.StaveTie({ from: a[0], to: a[1], first_indices: [0], last_indices: [0], direction: 1 });
    f.StaveTie({ from: a[2], first_indices: [1] });
    f.StaveTie({ to: b[0], last_indices: [1] });
    f.StaveTie({ from: b[1], to: b[2] });
    f.draw();
    f.add("osmd_ties", "VexFlowMusicSheetCalculator.handleTie: indices, setDirection, split ties");
  }
  // VexFlowOctaveShift.getTextBracket: 8va / 15ma above, 8vb / 15mb below; open-ended when the
  // shift continues on the next system.
  {
    const f = factory(600, 260);
    const stave = f.Stave({ y: 60 });
    const notes = f.notes("c6/4, d6, e6, f6, c4, b3, a3, g3", { stem: "up" });
    const v = f.voice(notes, "8/4");
    for (const [i, j, text, sup, pos, open] of [[0, 1, "8", "va", 1, false], [2, 3, "15", "ma", 1, true], [4, 5, "8", "vb", -1, false],
      [6, 7, "15", "mb", -1, true], [7, 7, "8", "va", 1, false]]) {
      const t = f.TextBracket({ from: notes[i], to: notes[j], text, superscript: sup, position: pos });
      if (open) f.ops.push(["set", t, "render_options.show_bracket", false]);
    }
    f.format([v], stave);
    f.draw();
    f.add("osmd_octave_shift", "VexFlowOctaveShift.getTextBracket");
  }
  // VexFlowPedal.getPedalMarking: [start, end] with setEndStave, every style, custom text,
  // EndsStave (no end note), BeginsStave, ChangeBegin/ChangeEnd.
  {
    const f = factory(700, 400);
    const pedal = (notes, endStave, style, { line = -3, depress, release, endsStave, beginsStave, change = [false, false] } = {}) => {
      const p = `pedal${f.queue.length}`;
      f.ops.push(["new", p, "PedalMarking", notes.map((n) => (n ? R(n) : U))]);
      f.ops.push(["call", p, "setEndStave", R(endStave)]);
      f.ops.push(["call", p, "setStyle", STYLE(style)]);
      f.ops.push(["call", p, "setLine", line]);
      f.ops.push(["call", p, "setCustomText", depress ?? U, release ?? U]);
      if (endsStave) f.ops.push(["set", p, "EndsStave", true]);
      if (beginsStave) f.ops.push(["set", p, "BeginsStave", true]);
      f.ops.push(["set", p, "ChangeBegin", change[0]], ["set", p, "ChangeEnd", change[1]]);
      f.queue.push(p);
    };
    const rows = [];
    for (let r = 0; r < 3; r++) {
      const s = f.Stave({ x: 10, y: 20 + r * 120, width: 330 });
      f.ops.push(["call", s, "setEndBarType", K("Barline.type.DOUBLE")]);
      const notes = f.notes("c4/4, e4, g4, c5", { stem: "up" });
      const v = f.voice(notes);
      f.format([v], s);
      const s2 = f.Stave({ x: 340, y: 20 + r * 120, width: 330 });
      const notes2 = f.notes("d4/4, f4, a4, d5", { stem: "down" });
      const v2 = f.voice(notes2);
      f.format([v2], s2);
      rows.push({ s, s2, notes, notes2 });
    }
    const [r0, r1, r2] = rows;
    pedal([r0.notes[0], r0.notes[2]], r0.s, "TEXT", { endsStave: false });
    pedal([r0.notes[3], r0.notes2[1]], r0.s2, "BRACKET");
    pedal([r0.notes2[2], r0.notes2[3]], r0.s2, "MIXED", { depress: "Sost.", release: "*" });
    pedal([r1.notes[0], r1.notes[1]], r1.s, "MIXED_OPEN_END", { line: -2 });
    pedal([r1.notes[2], undefined], r1.s, "BRACKET_OPEN_BEGIN", { endsStave: true, beginsStave: true });
    pedal([r1.notes2[0], r1.notes2[2]], r1.s2, "BRACKET_OPEN_END", { change: [true, false] });
    pedal([r1.notes2[3], undefined], r1.s2, "BRACKET_OPEN_BOTH", { endsStave: true });
    pedal([r2.notes[0], r2.notes[3]], r2.s, "BRACKET", { change: [true, true] });
    pedal([r2.notes2[0], r2.notes2[3]], r2.s2, "BRACKET", { endsStave: true, change: [false, true] });
    pedal([r2.notes2[1], undefined], r2.s2, "MIXED", { endsStave: true, line: -1 });
    f.draw();
    f.add("osmd_pedals", "VexFlowPedal.getPedalMarking in all styles");
  }
  // VexFlowSlur.createVexFlowCurve: `new VF.Curve(start, end, undefined)`, also split.
  {
    const f = factory(500, 200);
    const stave = f.Stave({ y: 50 });
    const notes = f.notes("c5/4, e5, g4, (c4 e4)", { stem: "up" });
    const v = f.voice(notes);
    for (const [from, to] of [[notes[0], notes[1]], [notes[2], notes[3]], [notes[1], null], [null, notes[2]]]) {
      const c = `curve${f.queue.length}`;
      f.ops.push(["new", c, "Curve", from ? R(from) : null, to ? R(to) : null, U]);
      f.queue.push(c);
    }
    f.format([v], stave);
    f.draw();
    f.add("osmd_curves", "VexFlowSlur.createVexFlowCurve (default options), partial curves");
  }
}
