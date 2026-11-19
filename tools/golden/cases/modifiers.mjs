// Golden cases for the note modifiers articulation, ornament, annotation, tremolo, stringnumber,
// frethandfinger and strokes, adapted from VexFlow's tests (articulation, ornament, annotation,
// stringnumber, strokes, percussion, stavenote) and OSMD's VexFlowConverter / VexFlowMeasure
// call patterns. Factory/EasyScore tests are rewritten with plain constructors (Factory draw
// order: staves and notes in creation order). Beams are left out where the point of the test
// survives without them; tab-note parts are not here (see the port plan).

export function addCases(add, { R, K, NEW, U, ctx }) {
  let uid = 0;
  const fresh = (p) => `${p}${uid++}`;
  const drawStave = (s) => [["call", s, "setContext", ctx], ["call", s, "draw"]];
  const BAR = (t) => K(`Barline.type.${t}`);
  const POS = (p) => K(`Modifier.Position.${p}`);

  // `note[method](index, new Cls(...args).call1().call2())`.
  const mod = (note, index, cls, args, calls = [], method = "addModifier") => {
    const m = fresh("m");
    return [["new", m, cls, ...args], ...calls.map((c) => ["call", m, ...c]), ["call", note, method, index, R(m)]];
  };
  const fad = (stave, notes, params) =>
    ["call", "VF.Formatter", "FormatAndDraw", ctx, R(stave), notes.map(R), ...(params === undefined ? [] : [params])];

  // EasyScore-like notes: "(c4 e4 g4)/4." style specs, with the duration carried over.
  const easyNotes = (specs, opts = {}) => {
    const out = [];
    let dur = "4";
    let dots = 0;
    for (const spec of specs.split(",").map((s) => s.trim())) {
      const m = /^(\(([^)]*)\)|([a-g][#b]*\d))(\/(\d+)(\.*))?(\[stem="(up|down)"\])?$/.exec(spec);
      if (!m) throw new Error("bad spec " + spec);
      const keys = (m[2] ?? m[3]).split(/\s+/).map((k) => `${k.slice(0, -1)}/${k.slice(-1)}`);
      if (m[5]) {
        dur = m[5];
        dots = m[6].length;
      }
      const stem = m[8] ?? opts.stem;
      out.push({ keys, duration: dur, dots, stem });
    }
    return out;
  };
  // Creates the notes of `easyNotes` on `stave` (EasyScore: struct, dots via addDotToAll).
  const makeNotes = (ops, prefix, notes, stave) =>
    notes.map((n, i) => {
      const name = `${prefix}${i}`;
      const struct = { keys: n.keys, duration: n.duration };
      if (n.dots) struct.dots = n.dots;
      if (n.stem === "up") struct.stem_direction = 1;
      else if (n.stem === "down") struct.stem_direction = -1;
      else struct.auto_stem = true;
      ops.push(["new", name, "StaveNote", struct]);
      if (stave) ops.push(["call", name, "setStave", R(stave)]);
      for (let d = 0; d < n.dots; d++) ops.push(["call", name, "addDotToAll"]);
      return name;
    });
  const factoryStave = (s, x, y, width, end, clef) => {
    const ops = [["new", s, "Stave", x, y, width, { spacing_between_lines_px: 10 }]];
    if (end) ops.push(["call", s, "setEndBarType", BAR(end)]);
    if (clef) ops.push(["call", s, "addClef", clef]);
    return ops;
  };
  const voiceFormat = (ops, v, notes, stave, time) => {
    ops.push(["new", v, "Voice", time ?? U], ["call", v, "addTickables", notes.map(R)]);
    const f = fresh("f");
    ops.push(["new", f, "Formatter"], ["call", f, "joinVoices", [R(v)]], ["call", f, "formatToStave", [R(v)], R(stave)]);
  };
  const drawNotes = (ops, notes) => notes.forEach((n) => ops.push(["call", n, "setContext", ctx], ["call", n, "draw"]));
  const probeMc = (ops, n) => {
    const mc = fresh("mc");
    ops.push(["let", mc, n, ".modifierContext"], ["probe", `${n}.mc.state`, mc, "getState"]);
  };

  // ------------------------------------------------------------------ articulation_tests.js
  // A bar of `notes` ([key, duration, stem, [[type, position]...]]): stave drawn, notes built,
  // articulations added, FormatAndDraw.
  const artBar = (ops, s, staveArgs, end, notes) => {
    ops.push(["new", s, "Stave", ...staveArgs]);
    if (end) ops.push(["call", s, "setEndBarType", BAR(end)]);
    ops.push(...drawStave(s));
    const names = notes.map(([key, duration, stem]) => {
      const n = fresh("n");
      ops.push(["new", n, "StaveNote", { keys: [key], duration, stem_direction: stem }]);
      return n;
    });
    notes.forEach(([, , , arts], i) =>
      arts.forEach(([type, pos]) => ops.push(...mod(names[i], 0, "Articulation", [type], [["setPosition", pos]], "addArticulation"))));
    ops.push(fad(s, names));
    return names;
  };
  const four = (keys, stem, sym, positions) => keys.map((k, i) => [k, "q", stem, [[sym, positions[i]]]]);
  for (const [name, sym1, sym2] of [["staccato", "a.", "av"], ["accent", "a>", "a-"], ["marcato", "a^", "a+"],
    ["snap_pizzicato", "ao", "ao"], ["bowing", "a|", "am"]]) {
    const ops = [];
    const n1 = artBar(ops, "s1", [10, 30, 125], null, four(["a/3", "a/4", "c/4", "a/4"], 1, sym1, [4, 4, 3, 3]));
    artBar(ops, "s2", [135, 30, 125], "DOUBLE", four(["c/5", "a/5", "c/5", "a/5"], -1, sym1, [3, 3, 4, 4]));
    artBar(ops, "s3", [260, 30, 125], null, four(["c/4", "a/4", "c/4", "a/4"], 1, sym2, [4, 4, 3, 3]));
    artBar(ops, "s4", [385, 30, 125], "END", four(["c/5", "a/5", "c/5", "a/5"], -1, sym2, [3, 3, 4, 4]));
    probeMc(ops, n1[0]);
    add(`articulation_${name}`, `articulation_tests.js Articulation - ${sym1} / ${sym2}`, ops, { width: 625, height: 195 });
  }
  {
    const ops = [];
    artBar(ops, "s1", [50, 30, 150], null, [["c/4", "q", 1, [["a@a", 3]]], ["a/4", "q", 1, [["a@a", 3]]],
      ["c/4", "q", -1, [["a@u", 4]]], ["a/4", "q", -1, [["a@u", 4]]]]);
    artBar(ops, "s2", [200, 30, 150], "DOUBLE", [["c/5", "q", 1, [["a@a", 3]]], ["a/5", "q", 1, [["a@a", 3]]],
      ["c/5", "q", -1, [["a@u", 4]]], ["a/5", "q", -1, [["a@u", 4]]]]);
    add("articulation_fermata", "articulation_tests.js Articulation - Fermata Above/Below", ops, { width: 400, height: 200 });
  }
  {
    // Inline/Multiple, without the beams (16ths keep their flags).
    const ops = [];
    const up = ["c/4", "d/4", "e/4", "f/4", "g/4", "a/4", "b/4", "c/5"];
    const down = ["d/5", "e/5", "f/5", "g/5", "a/5", "b/5", "c/6", "d/6"];
    const bar1 = [...up.map((k) => [k, "16", 1]), ...down.map((k) => [k, "16", -1])]
      .map(([k, d, s], i) => [k, d, s, [["a.", 4], ["a>", 4], ...(i === 15 ? [["a@u", 4]] : [])]]);
    artBar(ops, "s1", [10, 30, 250], null, bar1);
    const up2 = ["f/3", "g/3", "a/3", "b/3", "c/4", "d/4", "e/4", "f/4"];
    const down2 = ["g/4", "a/4", "b/4", "c/5", "d/5", "e/5", "f/5", "g/5"];
    const bar2 = [...up2.map((k) => [k, "16", 1]), ...down2.map((k) => [k, "16", -1])]
      .map(([k, d, s], i) => [k, d, s, [["a-", 3], ["a^", 3], ...(i === 15 ? [["a@u", 4]] : [])]]);
    artBar(ops, "s2", [260, 30, 250], null, bar2);
    const n3 = artBar(ops, "s3", [510, 30, 75], null, [["c/4", "w", 1, [["a-", 3], ["a>", 3], ["a@a", 3]]]]);
    artBar(ops, "s4", [585, 30, 125], "END", ["c/5", "a/5", "c/5", "a/5"].map((k, i) => [k, "q", -1, [["a-", i > 1 ? 4 : 3]]]));
    probeMc(ops, n3[0]);
    add("articulation_inline_multiple", "articulation_tests.js Articulation - Inline/Multiple (no beams)", ops,
      { width: 725, height: 200 });
  }
  add("articulation_bad_type", "articulation.js: unknown type throws", [["new", "a", "Articulation", "a?"]]);
  add("articulation_left_throws", "articulation.js: draw at a position other than above/below throws", [
    ["new", "s", "Stave", 10, 10, 200], ["new", "n", "StaveNote", { keys: ["c/5"], duration: "q" }],
    ["new", "a", "Articulation", "a."], ["call", "a", "setPosition", "left"], ["call", "n", "addArticulation", 0, R("a")],
    ["call", "VF.Formatter", "FormatAndDraw", ctx, R("s"), [R("n")]],
  ]);
  add("articulation_no_note", "articulation.js: draw without a note throws", [
    ["new", "a", "Articulation", "a."], ["call", "a", "setContext", ctx], ["call", "a", "draw"],
  ]);

  // ------------------------------------------------------------------ ornament_tests.js
  const ornBar = (name, source, staveArgs, size, notes, ornaments, draws = 1) => {
    const ops = [["new", "s", "Stave", ...staveArgs], ...drawStave("s")];
    const names = notes.map(([key, stem]) => {
      const n = fresh("n");
      ops.push(["new", n, "StaveNote", { keys: [key], duration: "4", stem_direction: stem }]);
      return n;
    });
    ornaments.forEach(([i, type, calls]) => ops.push(...mod(names[i], 0, "Ornament", [type], calls ?? [])));
    for (let d = 0; d < draws; d++) ops.push(fad("s", names));
    names.forEach((n, i) => {
      if (i < 4) probeMc(ops, n);
    });
    add(name, source, ops, size);
  };
  const ornTypes = ["mordent", "mordent_inverted", "turn", "turn_inverted", "tr", "upprall", "downprall", "prallup",
    "pralldown", "upmordent", "downmordent", "lineprall", "prallprall"];
  ornBar("ornament_all", "ornament_tests.js Ornaments", [10, 30, 700], { width: 750, height: 195 },
    ornTypes.map(() => ["f/4", 1]), ornTypes.map((t, i) => [i, t]));
  ornBar("ornament_displaced", "ornament_tests.js Ornaments Vertically Shifted", [10, 30, 700], { width: 750, height: 195 },
    ornTypes.map((_, i) => (i < 7 ? ["a/5", -1] : ["a/4", 1])), ornTypes.map((t, i) => [i, t]));
  const delayed = [[0, "turn", [["setDelayed", true]]], [1, "turn_inverted", [["setDelayed", true]]],
    [2, "turn_inverted", [["setDelayed", true]]], [3, "turn", [["setDelayed", true]]]];
  ornBar("ornament_delayed", "ornament_tests.js Ornaments - Delayed turns", [10, 30, 500], { width: 550, height: 195 },
    [0, 1, 2, 3].map(() => ["a/4", 1]), delayed);
  ornBar("ornament_delayed_multiple_draws", "ornament_tests.js Ornaments - Delayed turns, Multiple Draws", [10, 30, 500],
    { width: 550, height: 195 }, [0, 1, 2, 3].map(() => ["a/4", 1]), delayed, 2);
  ornBar("ornament_stacked", "ornament_tests.js Stacked", [10, 30, 500], { width: 550, height: 195 },
    [0, 1, 2, 3].map(() => ["a/4", 1]),
    [[0, "mordent"], [1, "turn_inverted"], [2, "turn"], [3, "turn_inverted"], [0, "turn"], [1, "prallup"], [2, "upmordent"], [3, "lineprall"]]);
  const ua = (t) => ["setUpperAccidental", t];
  const la = (t) => ["setLowerAccidental", t];
  ornBar("ornament_accidentals", "ornament_tests.js With Upper/Lower Accidentals", [10, 60, 600], { width: 650, height: 250 },
    [...Array(11)].map(() => ["f/4", 1]), [
      [0, "mordent", [ua("#"), la("#")]], [1, "turn_inverted", [la("b"), ua("b")]], [2, "turn", [ua("##"), la("##")]],
      [3, "mordent_inverted", [la("db"), ua("db")]], [4, "turn_inverted", [ua("++"), la("++")]], [5, "tr", [ua("n"), la("n")]],
      [6, "prallup", [ua("d"), la("d")]], [7, "lineprall", [ua("db"), la("db")]], [8, "upmordent", [ua("bbs"), la("bbs")]],
      [9, "prallprall", [ua("bb"), la("bb")]], [10, "turn_inverted", [ua("+"), la("+")]],
    ]);
  add("ornament_bad_type", "ornament.js: unknown type throws", [["new", "o", "Ornament", "nope"]]);

  // ------------------------------------------------------------------ annotation_tests.js
  {
    const ops = [["new", "s", "Stave", 10, 10, 450], ["call", "s", "addClef", "treble"], ...drawStave("s")];
    ops.push(["new", "n0", "StaveNote", { keys: ["c/4", "e/4"], duration: "h" }]);
    ops.push(...mod("n0", 0, "Annotation", ["quiet"], [["setFont", "Times", 10, "italic"]], "addAnnotation"));
    ops.push(["new", "n1", "StaveNote", { keys: ["c/4", "e/4", "c/5"], duration: "h" }]);
    ops.push(...mod("n1", 2, "Annotation", ["Allegro"], [["setFont", "Times", 10, "italic"]], "addAnnotation"));
    ops.push(fad("s", ["n0", "n1"]));
    probeMc(ops, "n0");
    add("annotation_standard", "annotation_tests.js Standard Notation Annotation", ops, { width: 500, height: 240 });
  }
  {
    const ops = [["new", "s", "Stave", 10, 10, 300], ["call", "s", "addClef", "treble"], ...drawStave("s")];
    const names = ["f/4", "a/4", "c/5", "e/5"].map((k, i) => {
      ops.push(["new", `n${i}`, "StaveNote", { keys: [k], duration: "w" }]);
      ops.push(...mod(`n${i}`, 0, "Annotation", [k[0].toUpperCase()],
        [["setFont", "Times", 10], ["setVerticalJustification", K("Annotation.VerticalJustify.BOTTOM")]], "addAnnotation"));
      return `n${i}`;
    });
    ops.push(fad("s", names));
    add("annotation_bottom", "annotation_tests.js Bottom Annotation", ops, { width: 500, height: 240 });
  }
  {
    // Bottom Annotations with Beams, without the beam.
    const ops = [["new", "s", "Stave", 10, 10, 300], ["call", "s", "addClef", "treble"], ...drawStave("s")];
    const names = [["a/3", "good"], ["g/3", "even"], ["c/4", "under"], ["d/4", "beam"]].map(([k, t], i) => {
      ops.push(["new", `n${i}`, "StaveNote", { keys: [k], duration: "8" }]);
      ops.push(...mod(`n${i}`, 0, "Annotation", [t], [["setVerticalJustification", K("Annotation.VerticalJustify.BOTTOM")]]));
      return `n${i}`;
    });
    ops.push(fad("s", names));
    add("annotation_bottom_flags", "annotation_tests.js Bottom Annotations with Beams (no beam)", ops, { width: 500, height: 240 });
  }
  for (const [name, stem] of [["stem_up", undefined], ["stem_down", -1]]) {
    const ops = [];
    for (let v = 1; v <= 4; ++v) {
      const s = `s${v}`;
      ops.push(["new", s, "Stave", 10, (v - 1) * 150 + 40, 400], ["call", s, "addClef", "treble"], ...drawStave(s));
      const names = ["c/3", "c/4", "c/5", "c/6"].map((k, i) => {
        const n = fresh("n");
        const struct = { keys: [k], duration: "q" };
        if (stem) struct.stem_direction = stem;
        ops.push(["new", n, "StaveNote", struct]);
        ops.push(...mod(n, 0, "Annotation", ["Text"],
          [["setFont", "Arial", 10], ["setJustification", i + 1], ["setVerticalJustification", v]], "addAnnotation"));
        return n;
      });
      ops.push(fad(s, names));
    }
    add(`annotation_justification_${name}`, `annotation_tests.js Test Justification Annotation ${name}`, ops,
      { width: 650, height: 950 });
  }
  {
    // String justifications and the `undefined` fallback.
    const ops = [["new", "s", "Stave", 10, 10, 400], ...drawStave("s")];
    const specs = [["left", "below"], ["right", "top"], ["centerStem", "centerStem"], ["center", "center"], ["bogus", "bogus"]];
    const names = specs.map(([h, v], i) => {
      ops.push(["new", `n${i}`, "StaveNote", { keys: ["e/4", "g/4"], duration: "8", stem_direction: i % 2 ? -1 : 1 }]);
      ops.push(...mod(`n${i}`, 1, "Annotation", [`J${i}`], [["setJustification", h], ["setVerticalJustification", v]], "addAnnotation"));
      return `n${i}`;
    });
    ops.push(fad("s", names));
    add("annotation_string_justification", "annotation.js JustifyString / VerticalJustifyString", ops, { width: 450, height: 200 });
  }
  add("annotation_no_note", "annotation.js: draw without a note throws", [
    ["new", "a", "Annotation", "x"], ["call", "a", "setContext", ctx], ["call", "a", "draw"],
  ]);

  // ------------------------------------------------------------------ stavenote_tests.js (center aligned)
  const centered = (name, source, struct, addMods) => {
    const ops = [...factoryStave("stave", 10, 10, 350), ["call", "stave", "addClef", "treble"], ["call", "stave", "addTimeSignature", "4/4"]];
    ops.push(["new", "note", "StaveNote", struct], ["call", "note", "setStave", R("stave")]);
    addMods(ops);
    ops.push(["new", "voice", "Voice"], ["call", "voice", "setStrict", false], ["call", "voice", "addTickables", [R("note")]]);
    ops.push(["new", "f", "Formatter"], ["call", "f", "joinVoices", [R("voice")]], ["call", "f", "formatToStave", [R("voice")], R("stave")]);
    ops.push(...drawStave("stave"), ["call", "note", "setContext", ctx], ["call", "note", "draw"]);
    probeMc(ops, "note");
    ops.push(["probe", "absX", "note", "getAbsoluteX"]);
    add(name, source, ops, { width: 400, height: 160 });
  };
  centered("stavenote_center_aligned_fermata", "stavenote_tests.js Center Aligned Note with Articulation",
    { keys: ["b/4"], duration: "1r", align_center: true },
    (ops) => ops.push(...mod("note", 0, "Articulation", ["a@a"], [["setPosition", 3]], "addArticulation")));
  centered("stavenote_center_aligned_annotation", "stavenote_tests.js Center Aligned Note with Annotation",
    { keys: ["b/4"], duration: "1r", align_center: true },
    (ops) => ops.push(...mod("note", 0, "Annotation", ["Whole measure rest"], [["setPosition", 3]], "addAnnotation")));
  centered("stavenote_center_aligned_multi_modifiers", "stavenote_tests.js Center Aligned Note with Multiple Modifiers",
    { keys: ["c/4", "e/4", "g/4"], duration: "4", align_center: true }, (ops) => {
      ops.push(...mod("note", 0, "Annotation", ["Test"], [["setPosition", 3]], "addAnnotation"));
      ops.push(...mod("note", 0, "Stroke", [2], [], "addStroke"));
      ops.push(...mod("note", 1, "Accidental", ["#"], [], "addAccidental"));
      ops.push(...mod("note", 0, "FretHandFinger", ["3"], [["setPosition", POS("LEFT")]]));
      ops.push(...mod("note", 2, "FretHandFinger", ["2"], [["setPosition", POS("LEFT")]]));
      ops.push(...mod("note", 1, "FretHandFinger", ["1"], [["setPosition", POS("RIGHT")]]));
      ops.push(...mod("note", 2, "StringNumber", ["4"], [["setPosition", POS("BELOW")]]));
      ops.push(["call", "note", "addDotToAll"]);
    });

  // ------------------------------------------------------------------ stringnumber_tests.js
  // `vf.StringNumber({ number, position })` / `vf.Fingering(...)`, then the chained calls.
  const sn = (note, index, number, position, calls = []) =>
    mod(note, index, "StringNumber", [number], [["setPosition", position], ...calls]);
  const fg = (note, index, number, position, calls = []) =>
    mod(note, index, "FretHandFinger", [number], [["setPosition", position], ...calls]);
  const acc = (note, index, type, calls = []) => mod(note, index, "Accidental", [type], calls, "addAccidental");
  {
    const ops = [...factoryStave("s1", 0, 0, 300, "DOUBLE", "treble")];
    const a = makeNotes(ops, "a", easyNotes("(c4 e4 g4)/4., (c5 e5 g5)/8, (c4 f4 g4)/4, (c4 f4 g4)/4", { stem: "down" }), "s1");
    ops.push(...sn(a[0], 0, "5", "right"), ...sn(a[0], 1, "4", "left"), ...sn(a[0], 2, "3", "right"));
    ops.push(...acc(a[1], 0, "#"), ...sn(a[1], 0, "5", "below"), ...acc(a[1], 1, "#", [["setAsCautionary"]]),
      ...sn(a[1], 2, "3", "above", [["setLastNote", R(a[3])], ["setLineEndType", K("Renderer.LineEndType.DOWN")]]));
    ops.push(...sn(a[2], 0, "5", "left"), ...sn(a[2], 2, "3", "left"), ...acc(a[2], 1, "#"));
    ops.push(...sn(a[3], 0, "5", "right", [["setOffsetY", 7]]), ...sn(a[3], 1, "4", "right", [["setOffsetY", 6]]),
      ...sn(a[3], 2, "3", "right", [["setOffsetY", -6]]));
    voiceFormat(ops, "v1", a, "s1");
    ops.push(...factoryStave("s2", 300, 0, 300, "DOUBLE"));
    const b = makeNotes(ops, "b", easyNotes("(c4 e4 g4)/4, (c5 e5 g5), (c4 f4 g4), (c4 f4 g4)", { stem: "up" }), "s2");
    ops.push(...sn(b[0], 0, "5", "right"), ...sn(b[0], 1, "4", "left"), ...sn(b[0], 2, "3", "right"));
    ops.push(...acc(b[1], 0, "#"), ...sn(b[1], 0, "5", "below"), ...acc(b[1], 1, "#"),
      ...sn(b[1], 2, "3", "above", [["setLastNote", R(b[3])], ["setDashed", false]]));
    ops.push(...sn(b[2], 2, "3", "left"), ...acc(b[2], 1, "#"));
    ops.push(...sn(b[3], 0, "5", "right", [["setOffsetY", 7]]), ...sn(b[3], 1, "4", "right", [["setOffsetY", 6]]),
      ...sn(b[3], 2, "3", "right", [["setOffsetY", -6]]));
    voiceFormat(ops, "v2", b, "s2");
    ops.push(...factoryStave("s3", 600, 0, 150, "END"));
    const c = makeNotes(ops, "c", easyNotes("(c4 e4 g4 a4)/1."), "s3");
    ops.push(...sn(c[0], 0, "5", "below"), ...sn(c[0], 1, "4", "right"), ...sn(c[0], 2, "3", "left"), ...sn(c[0], 3, "2", "above"));
    voiceFormat(ops, "v3", c, "s3", "6/4");
    ops.push(...drawStave("s1"));
    drawNotes(ops, a);
    ops.push(...drawStave("s2"));
    drawNotes(ops, b);
    ops.push(...drawStave("s3"));
    drawNotes(ops, c);
    probeMc(ops, a[1]);
    probeMc(ops, b[3]);
    add("stringnumber_in_notation", "stringnumber_tests.js String Number In Notation", ops, { width: 775, height: 200 });
  }
  {
    const ops = [...factoryStave("s1", 0, 0, 350, "DOUBLE", "treble")];
    const a = makeNotes(ops, "a", easyNotes("(c4 e4 g4)/4, (c5 e5 g5), (c4 f4 g4), (c4 f4 g4)", { stem: "down" }), "s1");
    ops.push(...fg(a[0], 0, "3", "left"), ...fg(a[0], 1, "2", "left"), ...fg(a[0], 2, "0", "left"));
    ops.push(...acc(a[1], 0, "#"), ...fg(a[1], 0, "3", "left"), ...fg(a[1], 1, "2", "left"), ...acc(a[1], 1, "#"),
      ...fg(a[1], 2, "0", "left"));
    ops.push(...fg(a[2], 0, "3", "below"), ...fg(a[2], 1, "4", "left"), ...sn(a[2], 1, "4", "left"), ...fg(a[2], 2, "0", "above"),
      ...acc(a[2], 1, "#"));
    ops.push(...fg(a[3], 0, "3", "right"), ...sn(a[3], 0, "5", "right", [["setOffsetY", 7]]), ...fg(a[3], 1, "4", "right"),
      ...sn(a[3], 1, "4", "right", [["setOffsetY", 6]]), ...fg(a[3], 2, "0", "right", [["setOffsetY", -5]]),
      ...sn(a[3], 2, "3", "right", [["setOffsetY", -6]]));
    voiceFormat(ops, "v1", a, "s1");
    ops.push(...factoryStave("s2", 350, 0, 350, "END"));
    const b = makeNotes(ops, "b",
      easyNotes('(c4 e4 g4)/4., (c5 e5 g5)/8, (c4 f4 g4)/8, (c4 f4 g4)/4.[stem="down"]', { stem: "up" }), "s2");
    ops.push(...fg(b[0], 0, "3", "right"), ...fg(b[0], 1, "2", "left"), ...sn(b[0], 1, "4", "right"), ...fg(b[0], 2, "0", "above"));
    ops.push(...acc(b[1], 0, "#"), ...fg(b[1], 0, "3", "right"), ...fg(b[1], 1, "2", "left"), ...acc(b[1], 1, "#"),
      ...fg(b[1], 2, "0", "left"));
    ops.push(...fg(b[2], 0, "3", "below"), ...fg(b[2], 1, "2", "left"), ...sn(b[2], 1, "4", "left"), ...fg(b[2], 2, "1", "right"),
      ...acc(b[2], 2, "#"));
    ops.push(...fg(b[3], 0, "3", "right"), ...sn(b[3], 0, "5", "right", [["setOffsetY", 7]]), ...fg(b[3], 1, "4", "right"),
      ...sn(b[3], 1, "4", "right", [["setOffsetY", 6]]), ...fg(b[3], 2, "1", "right", [["setOffsetY", -6]]),
      ...sn(b[3], 2, "3", "right", [["setOffsetY", -6]]));
    voiceFormat(ops, "v2", b, "s2");
    ops.push(...drawStave("s1"));
    drawNotes(ops, a);
    ops.push(...drawStave("s2"));
    drawNotes(ops, b);
    probeMc(ops, a[2]);
    probeMc(ops, b[0]);
    add("frethandfinger_in_notation", "stringnumber_tests.js Fret Hand Finger In Notation", ops, { width: 725, height: 200 });
  }
  {
    // Multi Voice With Strokes, String & Finger Numbers, without the beams.
    const ops = [...factoryStave("s", 0, 0, 690)];
    const a = makeNotes(ops, "a", easyNotes("(c4 e4 g4)/4, (a3 e4 g4), (c4 d4 a4), (c4 d4 a4)", { stem: "up" }), "s");
    ops.push(...mod(a[0], 0, "Stroke", [5], [], "addStroke"), ...fg(a[0], 0, "3", "left"), ...fg(a[0], 1, "2", "left"),
      ...fg(a[0], 2, "0", "left"), ...sn(a[0], 1, "4", "left"), ...sn(a[0], 2, "3", "above"));
    ops.push(...mod(a[1], 0, "Stroke", [6], [], "addStroke"), ...sn(a[1], 1, "4", "right"), ...sn(a[1], 2, "3", "above"),
      ...acc(a[1], 0, "#"), ...acc(a[1], 1, "#"), ...acc(a[1], 2, "#"));
    ops.push(...mod(a[2], 0, "Stroke", [2], [], "addStroke"), ...fg(a[2], 0, "3", "left"), ...fg(a[2], 1, "0", "right"),
      ...sn(a[2], 1, "4", "right"), ...fg(a[2], 2, "1", "left"), ...sn(a[2], 2, "3", "right"));
    ops.push(...mod(a[3], 0, "Stroke", [1], [], "addStroke"), ...sn(a[3], 2, "3", "left"), ...sn(a[3], 1, "4", "right"));
    const b = makeNotes(ops, "b", easyNotes("e3/8, e3, e3, e3, e3, e3, e3, e3", { stem: "down" }), "s");
    ops.push(...fg(b[0], 0, "0", "left"), ...sn(b[0], 0, "6", "below"));
    ops.push(...acc(b[2], 0, "#"));
    ops.push(...fg(b[4], 0, "0", "left"));
    ops.push(...sn(b[4], 0, "6", "left", [["setOffsetX", 15], ["setOffsetY", 18]]));
    ops.push(["new", "va", "Voice"], ["call", "va", "addTickables", a.map(R)]);
    ops.push(["new", "vb", "Voice"], ["call", "vb", "addTickables", b.map(R)]);
    ops.push(["new", "f", "Formatter"], ["call", "f", "joinVoices", [R("va"), R("vb")]],
      ["call", "f", "formatToStave", [R("va"), R("vb")], R("s")]);
    ops.push(...drawStave("s"));
    drawNotes(ops, a);
    drawNotes(ops, b);
    probeMc(ops, a[0]);
    probeMc(ops, a[2]);
    add("stringnumber_multi_voice_strokes", "stringnumber_tests.js Multi Voice With Strokes, String & Finger Numbers (no beams)",
      ops, { width: 700, height: 200 });
  }
  {
    const ops = [...factoryStave("s", 0, 0, 490, "DOUBLE", "treble")];
    const keys = (k5) => ["c/4", "e/4", "g/4", k5, "e/5", "g/5"];
    const names = [[keys("c/5"), 1], [keys("d/5"), 1], [keys("d/5"), -1], [keys("d/5"), -1]].map(([k, stem], i) => {
      ops.push(["new", `n${i}`, "StaveNote", { keys: k, stem_direction: stem, duration: "4" }], ["call", `n${i}`, "setStave", R("s")]);
      return `n${i}`;
    });
    for (const i of [0, 2]) {
      const n = names[i];
      ops.push(...fg(n, 0, "3", "left"), ...acc(n, 0, "#"), ...fg(n, 1, "2", "left"), ...sn(n, 1, "2", "left"), ...acc(n, 1, "#"),
        ...fg(n, 2, "0", "left"), ...acc(n, 2, "#"), ...fg(n, 3, "3", "left"), ...acc(n, 3, "#"), ...fg(n, 4, "2", "right"),
        ...sn(n, 4, "3", "right"), ...acc(n, 4, "#"), ...fg(n, 5, "0", "left"), ...acc(n, 5, "#"));
    }
    for (const i of [1, 3]) for (let k = 0; k < 6; k++) ops.push(...acc(names[i], k, "#"));
    // `vf.Voice().addTickables(notes)` comes after the modifiers.
    voiceFormat(ops, "v", names, "s");
    ops.push(...drawStave("s"));
    drawNotes(ops, names);
    names.forEach((n) => probeMc(ops, n));
    add("stringnumber_complex_measure", "stringnumber_tests.js Complex Measure With String & Finger Numbers", ops,
      { width: 500, height: 240 });
  }

  // ------------------------------------------------------------------ strokes_tests.js
  const stroke = (note, type, opts) => mod(note, 0, "Stroke", opts ? [type, opts] : [type], [], "addStroke");
  {
    const ops = [...factoryStave("s1", 0, 0, 250, "DOUBLE")];
    const a = makeNotes(ops, "a", easyNotes("(a3 e4 a4)/4, (c4 e4 g4), (c4 e4 g4), (c4 e4 g4)", { stem: "up" }), "s1");
    ops.push(...stroke(a[0], 1));
    ops.push(...stroke(a[1], 2), ...acc(a[1], 1, "#"), ...acc(a[1], 2, "#"), ...acc(a[1], 0, "#"));
    ops.push(...stroke(a[2], 1), ...stroke(a[3], 2));
    voiceFormat(ops, "v1", a, "s1");
    ops.push(...factoryStave("s2", 250, 0, 300, "DOUBLE"));
    const b = makeNotes(ops, "b", easyNotes("(c4 d4 g4)/4, (c4 d4 g4), (c4 d4 g4), (c4 d4 a4)", { stem: "up" }), "s2");
    ops.push(...stroke(b[0], 3), ...stroke(b[1], 4), ...stroke(b[2], 5));
    ops.push(...stroke(b[3], 6), ...acc(b[3], 0, "bb"), ...acc(b[3], 1, "bb"), ...acc(b[3], 2, "bb"));
    voiceFormat(ops, "v2", b, "s2");
    ops.push(...drawStave("s1"));
    drawNotes(ops, a);
    ops.push(...drawStave("s2"));
    drawNotes(ops, b);
    probeMc(ops, a[1]);
    probeMc(ops, b[3]);
    add("strokes_brush_roll_rasquedo", "strokes_tests.js Strokes - Brush/Roll/Rasquedo", ops, { width: 600, height: 200 });
  }
  {
    // Arpeggio directionless, without the GraceNoteGroup and the NoteSubGroup (see the next case).
    const ops = [...factoryStave("s1", 100, 0, 500, "DOUBLE")];
    const a = makeNotes(ops, "a", easyNotes("(g4 b4 d5)/4, (g4 b4 d5 g5), (g4 b4 d5 g5), (g4 b4 d5)", { stem: "up" }), "s1");
    ops.push(...stroke(a[0], 7));
    ops.push(...stroke(a[1], 7), ...acc(a[1], 0, "#"), ...acc(a[1], 1, "#"), ...acc(a[1], 2, "#"), ...acc(a[1], 3, "#"));
    ops.push(...stroke(a[2], 7), ...acc(a[2], 1, "b"));
    ops.push(...stroke(a[3], 7));
    voiceFormat(ops, "v1", a, "s1");
    ops.push(...drawStave("s1"));
    drawNotes(ops, a);
    probeMc(ops, a[1]);
    add("strokes_arpeggio_directionless", "strokes_tests.js Strokes - Arpeggio directionless (no grace notes)", ops,
      { width: 700, height: 200 });
  }
  {
    // The full test: a GraceNoteGroup and a NoteSubGroup next to the strokes.
    const ops = [...factoryStave("s1", 100, 0, 500, "DOUBLE")];
    const a = makeNotes(ops, "a", easyNotes("(g4 b4 d5)/4, (g4 b4 d5 g5), (g4 b4 d5 g5), (g4 b4 d5)", { stem: "up" }), "s1");
    const g = [["e/4"], ["f/4"], ["g/4"]].map((keys, i) => {
      ops.push(["new", `g${i}`, "GraceNote", { keys, duration: "32" }], ["call", `g${i}`, "setStave", R("s1")]);
      return `g${i}`;
    });
    ops.push(["new", "ggroup", "GraceNoteGroup", g.map(R), false], ["call", "ggroup", "beamNotes"]);
    ops.push(...stroke(a[0], 7));
    ops.push(...stroke(a[1], 7), ...acc(a[1], 0, "#"), ...acc(a[1], 1, "#"), ...acc(a[1], 2, "#"), ...acc(a[1], 3, "#"));
    ops.push(...stroke(a[2], 7), ...acc(a[2], 1, "b"), ["call", a[2], "addModifier", 0, R("ggroup")]);
    ops.push(...stroke(a[3], 7));
    ops.push(["new", "clefnote", "ClefNote", "treble", "default", "8va"]);
    ops.push(["new", "subgroup", "NoteSubGroup", [R("clefnote")]], ["call", a[3], "addModifier", 0, R("subgroup")]);
    voiceFormat(ops, "v1", a, "s1");
    ops.push(...drawStave("s1"));
    drawNotes(ops, a);
    add("strokes_arpeggio_directionless_grace", "strokes_tests.js Strokes - Arpeggio directionless (without arrows)", ops,
      { width: 700, height: 200 });
  }
  {
    // Multi Voice, without the beams.
    const ops = [...factoryStave("s", 0, 0, 490)];
    const a = makeNotes(ops, "a", easyNotes("(c4 e4 g4)/4, (c4 e4 g4), (c4 d4 a4), (c4 d4 a4)", { stem: "up" }), "s");
    ops.push(...stroke(a[0], 5), ...stroke(a[1], 6), ...acc(a[1], 0, "#"), ...acc(a[1], 2, "#"));
    ops.push(...stroke(a[2], 2), ...stroke(a[3], 1));
    const b = makeNotes(ops, "b", easyNotes("e3/8, e3, e3, e3, e3, e3, e3, e3", { stem: "down" }), "s");
    ops.push(["new", "va", "Voice"], ["call", "va", "addTickables", a.map(R)]);
    ops.push(["new", "vb", "Voice"], ["call", "vb", "addTickables", b.map(R)]);
    ops.push(["new", "f", "Formatter"], ["call", "f", "joinVoices", [R("va"), R("vb")]],
      ["call", "f", "formatToStave", [R("va"), R("vb")], R("s")]);
    ops.push(...drawStave("s"));
    drawNotes(ops, a);
    drawNotes(ops, b);
    probeMc(ops, a[0]);
    add("strokes_multi_voice", "strokes_tests.js Strokes - Multi Voice (no beams)", ops, { width: 500, height: 200 });
  }
  {
    // The notation half of Multi-Voice Notation and Tab: all_voices false vs true.
    const ops = [...factoryStave("s", 0, 0, 390, null, "treble")];
    const a = makeNotes(ops, "a", easyNotes("(g4 b4 e5)/4, (g4 b4 e5), (g4 b4 e5), (g4 b4 e5)", { stem: "up" }), "s");
    ops.push(...stroke(a[0], 3, { all_voices: false }), ...stroke(a[1], 6), ...stroke(a[2], 2, { all_voices: false }),
      ...stroke(a[3], 1));
    const b = makeNotes(ops, "b", easyNotes("g3/4, g3, g3, g3", { stem: "down" }), "s");
    ops.push(["new", "va", "Voice"], ["call", "va", "addTickables", a.map(R)]);
    ops.push(["new", "vb", "Voice"], ["call", "vb", "addTickables", b.map(R)]);
    ops.push(["new", "f", "Formatter"], ["call", "f", "joinVoices", [R("va"), R("vb")]],
      ["call", "f", "formatToStave", [R("va"), R("vb")], R("s")]);
    ops.push(...drawStave("s"));
    drawNotes(ops, a);
    drawNotes(ops, b);
    add("strokes_all_voices", "strokes_tests.js Strokes - Multi-Voice Notation and Tab (notation part)", ops,
      { width: 400, height: 275 });
  }
  add("strokes_no_note", "strokes.js: draw without a note throws", [
    ["new", "st", "Stroke", 1], ["call", "st", "setContext", ctx], ["call", "st", "draw"],
  ]);

  // ------------------------------------------------------------------ percussion_tests.js (tremolo)
  for (const [name, specs] of [
    ["snare2", [["StaveNote", 1, -1], ["GraceNote", 1, -1], ["StaveNote", 3, -1], ["StaveNote", 5, -1]]],
    ["snare3", [["StaveNote", 2, 1], ["GraceNote", 2, 1], ["GraceNote", 3, 1], ["StaveNote", 5, 1]]],
  ]) {
    const ops = [...factoryStave("s", 0, 0, 490), ["call", "s", "addClef", "percussion"]];
    const names = specs.map(([cls, num, stem], i) => {
      ops.push(["new", `n${i}`, cls, { keys: ["c/5"], duration: "4", stem_direction: stem }], ["call", `n${i}`, "setStave", R("s")]);
      ops.push(...mod(`n${i}`, 0, "Tremolo", [num], [], "addArticulation"));
      return `n${i}`;
    });
    voiceFormat(ops, "v", names, "s");
    ops.push(...drawStave("s"));
    drawNotes(ops, names);
    add(`tremolo_percussion_${name}`, `percussion_tests.js Percussion ${name}`, ops, { width: 500, height: 240 });
  }

  // ------------------------------------------------------------------ OSMD call patterns
  {
    // VexFlowConverter.generateArticulations: above for stem down, below for stem up; accents
    // with a slur y shift and getWidth() overridden to 0 (= width 0); staccato, tenuto,
    // fermata on rests (above), marcato; breath marks towards the next note / the stave end.
    const ops = [...factoryStave("s", 10, 40, 480, null, "treble"), ["call", "s", "addTimeSignature", "4/4"]];
    const notes = [
      [{ keys: ["e/4"], duration: "8", stem_direction: 1 }, [["a>", 4, -10, true]]],
      [{ keys: ["c/5"], duration: "8", stem_direction: -1 }, [["a>", 3, 10, true], ["a.", 3]]],
      [{ keys: ["b/4"], duration: "qr" }, [["a@a", 3]]],
      [{ keys: ["g/4", "b/4"], duration: "8", stem_direction: 1 }, [["a-", 4], ["abr", 3, undefined, false, 0.8]]],
      [{ keys: ["d/5"], duration: "8", stem_direction: -1 }, [["a^", 3]]],
      [{ keys: ["f/5"], duration: "q", stem_direction: -1 }, [["am", 3], ["a|", 3]]],
      [{ keys: ["a/4"], duration: "q", stem_direction: 1 }, [["abr", 3, undefined, false, 0.5]]],
    ];
    const names = notes.map(([struct], i) => {
      ops.push(["new", `n${i}`, "StaveNote", struct], ["call", `n${i}`, "setStave", R("s")]);
      return `n${i}`;
    });
    const arts = [];
    notes.forEach(([, list], i) => list.forEach(([type, pos, yShift, zeroWidth, breath]) => {
      const a = fresh("art");
      arts.push(a);
      ops.push(["new", a, "Articulation", type]);
      if (yShift !== undefined) ops.push(["call", a, "setYShift", yShift]);
      if (zeroWidth) ops.push(["call", a, "setWidth", 0]);
      if (breath !== undefined) ops.push(["set", a, "breathMarkDistance", breath]);
      ops.push(["call", a, "setPosition", pos], ["call", names[i], "addModifier", 0, R(a)]);
    }));
    voiceFormat(ops, "v", names, "s", "5/4");
    ops.push(...drawStave("s"));
    drawNotes(ops, names);
    arts.forEach((a) => ops.push(["probe", `${a}.textLine`, a, ".text_line"], ["probe", `${a}.width`, a, "getWidth"]));
    names.forEach((n) => probeMc(ops, n));
    add("osmd_articulations", "VexFlowConverter.generateArticulations call patterns", ops, { width: 520, height: 200 });
  }
  {
    // A whole-measure rest with a fermata (OSMD: center-aligned rest, fermata above) and a breath
    // mark as the last note of a stave without a next tick context.
    const ops = [...factoryStave("s", 10, 40, 300, null, "treble"), ["call", "s", "addTimeSignature", "3/4"]];
    ops.push(["new", "r", "StaveNote", { keys: ["b/4"], duration: "wr", align_center: true }], ["call", "r", "setStave", R("s")]);
    ops.push(...mod("r", 0, "Articulation", ["a@a"], [["setPosition", 3]]));
    ops.push(...mod("r", 0, "Articulation", ["abr"], [["setPosition", 3]]));
    ops.push(["new", "v", "Voice", "3/4"], ["call", "v", "setMode", K("Voice.Mode.SOFT")], ["call", "v", "addTickables", [R("r")]]);
    ops.push(["new", "f", "Formatter"], ["call", "f", "joinVoices", [R("v")]], ["call", "f", "formatToStave", [R("v")], R("s")]);
    ops.push(...drawStave("s"), ["call", "r", "setContext", ctx], ["call", "r", "draw"]);
    probeMc(ops, "r");
    add("osmd_fermata_whole_rest", "OSMD fermata and breath mark on a center-aligned whole-measure rest", ops,
      { width: 350, height: 160 });
  }
  {
    // VexFlowConverter.generateOrnaments: trills, (inverted) mordents, turns, delayed turns, with
    // accidentals above/below; one delayed turn on the last note (no next tick context).
    const ops = [...factoryStave("s", 10, 40, 480, null, "treble")];
    const notes = [
      [{ keys: ["d/5"], duration: "q", stem_direction: -1 }, "tr", false, null, "#"],
      [{ keys: ["e/4"], duration: "q", stem_direction: 1 }, "mordent", false, "b", null],
      [{ keys: ["a/4"], duration: "8", stem_direction: 1 }, "turn_inverted", true, "#", "n"],
      [{ keys: ["c/5", "e/5"], duration: "8", stem_direction: -1 }, "mordent_inverted", false, null, null],
      [{ keys: ["g/4"], duration: "q", stem_direction: 1 }, "turn", true, null, "b"],
    ];
    const names = notes.map(([struct], i) => {
      ops.push(["new", `n${i}`, "StaveNote", struct], ["call", `n${i}`, "setStave", R("s")]);
      return `n${i}`;
    });
    const orns = [];
    notes.forEach(([, type, delayed, below, above], i) => {
      const o = fresh("orn");
      orns.push(o);
      ops.push(["new", o, "Ornament", type], ["call", o, "setDelayed", delayed]);
      if (below) ops.push(["call", o, "setLowerAccidental", below]);
      if (above) ops.push(["call", o, "setUpperAccidental", above]);
      ops.push(["call", o, "setPosition", POS("ABOVE")], ["call", names[i], "addModifier", 0, R(o)]);
    });
    voiceFormat(ops, "v", names, "s");
    ops.push(...drawStave("s"));
    drawNotes(ops, names);
    orns.forEach((o) => ops.push(["probe", `${o}.delayXShift`, o, ".delayXShift"], ["probe", `${o}.textLine`, o, ".text_line"]));
    add("osmd_ornaments", "VexFlowConverter.generateOrnaments call patterns", ops, { width: 520, height: 200 });
  }
  {
    // VexFlowMeasure.createFingerings: FretHandFinger left/right/above/below with x/y offsets;
    // StringNumber above/below for fingerings outside the staff; createStringNumber: classical
    // string numbers (radius 0) above or right.
    const ops = [...factoryStave("s", 10, 40, 480, null, "treble")];
    const names = [
      [{ keys: ["c/4", "e/4", "g/4"], duration: "q", stem_direction: 1 }],
      [{ keys: ["d/5", "f/5"], duration: "q", stem_direction: -1 }],
      [{ keys: ["a/4", "c/5", "e/5"], duration: "q", stem_direction: 1 }],
      [{ keys: ["f/4"], duration: "q", stem_direction: -1 }],
    ].map(([struct], i) => {
      ops.push(["new", `n${i}`, "StaveNote", struct], ["call", `n${i}`, "setStave", R("s")]);
      return `n${i}`;
    });
    ops.push(...fg("n0", 0, "1", POS("LEFT"), [["setOffsetX", 0]]), ...fg("n0", 1, "3", POS("LEFT"), [["setOffsetX", -2]]),
      ...fg("n0", 2, "5", POS("RIGHT"), [["setOffsetX", 3]]));
    ops.push(...fg("n1", 0, "2", POS("ABOVE"), [["setOffsetX", 0], ["setOffsetY", -8]]),
      ...fg("n1", 1, "4", POS("ABOVE"), [["setOffsetX", 0], ["setOffsetY", -16]]));
    ops.push(...sn("n2", 0, "1", POS("BELOW"), [["setOffsetY", 0]]), ...sn("n2", 1, "2", POS("BELOW"), [["setOffsetY", 13.333]]),
      ...fg("n2", 2, "4", POS("BELOW"), [["setOffsetY", 8]]));
    const classical = (index, number, pos, offsetX) => {
      const m = fresh("csn");
      ops.push(["new", m, "StringNumber", number], ["set", m, "radius", 0]);
      if (offsetX !== undefined) ops.push(["call", m, "setOffsetX", offsetX]);
      ops.push(["call", m, "setPosition", POS(pos)], ["call", m, "setOffsetY", -10], ["call", "n3", "addModifier", index, R(m)]);
    };
    classical(0, "II", "ABOVE");
    classical(0, "III", "RIGHT", 13);
    voiceFormat(ops, "v", names, "s");
    ops.push(...drawStave("s"));
    drawNotes(ops, names);
    names.forEach((n) => probeMc(ops, n));
    add("osmd_fingerings", "VexFlowMeasure.createFingerings / createStringNumber call patterns", ops, { width: 520, height: 220 });
  }
  {
    // VexFlowMeasure.createArpeggio: a Stroke per chord with { all_voices }, two voices.
    const ops = [...factoryStave("s", 10, 40, 480, null, "treble")];
    const types = [["ARPEGGIO_DIRECTIONLESS", false], ["BRUSH_UP", false], ["BRUSH_DOWN", true], ["RASQUEDO_UP", false],
      ["RASQUEDO_DOWN", false], ["ROLL_UP", true], ["ROLL_DOWN", false], ["ARPEGGIO_DIRECTIONLESS", true]];
    const chords = [["c/4", "e/4", "g/4"], ["d/4", "f/4", "a/4", "c/5"], ["e/4", "g/4", "b/4"], ["f/4", "a/4", "c/5", "e/5"]];
    const a = types.map(([type, all], i) => {
      const n = `a${i}`;
      ops.push(["new", n, "StaveNote", { keys: chords[i % 4], duration: "8", stem_direction: 1 }], ["call", n, "setStave", R("s")]);
      const st = fresh("st");
      ops.push(["new", st, "Stroke", K(`Stroke.Type.${type}`), { all_voices: all }], ["call", n, "addStroke", 0, R(st)]);
      return n;
    });
    const b = [0, 1, 2, 3].map((i) => {
      const n = `b${i}`;
      ops.push(["new", n, "StaveNote", { keys: ["c/4", "a/3"], duration: "q", stem_direction: -1 }], ["call", n, "setStave", R("s")]);
      return n;
    });
    ops.push(["new", "va", "Voice"], ["call", "va", "addTickables", a.map(R)]);
    ops.push(["new", "vb", "Voice"], ["call", "vb", "addTickables", b.map(R)]);
    ops.push(["new", "f", "Formatter"], ["call", "f", "joinVoices", [R("va"), R("vb")]],
      ["call", "f", "formatToStave", [R("va"), R("vb")], R("s")]);
    ops.push(...drawStave("s"));
    drawNotes(ops, a);
    drawNotes(ops, b);
    a.forEach((n) => probeMc(ops, n));
    add("osmd_arpeggios", "VexFlowMeasure.createArpeggio call patterns (Stroke with all_voices)", ops, { width: 520, height: 200 });
  }
  {
    // VexFlowConverter.StaveNote: single-note tremolos with OSMD's stroke and spacing scales,
    // on stems up and down, on a grace note and with a dotted half.
    const ops = [...factoryStave("s", 10, 40, 480, null, "treble")];
    const specs = [
      ["StaveNote", { keys: ["g/4"], duration: "q", stem_direction: 1 }, 3, 1, 1],
      ["StaveNote", { keys: ["d/5"], duration: "q", stem_direction: -1 }, 2, 0.7, 1.4],
      ["GraceNote", { keys: ["a/4"], duration: "8", stem_direction: 1 }, 1, 1, 1],
      ["StaveNote", { keys: ["c/5", "e/5"], duration: "8", stem_direction: -1 }, 1, 1.2, 0.8],
      ["StaveNote", { keys: ["b/4"], duration: "h", stem_direction: 1 }, 4, 1, 1],
    ];
    const names = specs.map(([cls, struct, num, strokeScale, ySpacing], i) => {
      ops.push(["new", `n${i}`, cls, struct], ["call", `n${i}`, "setStave", R("s")]);
      const t = fresh("trem");
      ops.push(["new", t, "Tremolo", num], ["set", t, "extra_stroke_scale", strokeScale], ["set", t, "y_spacing_scale", ySpacing]);
      ops.push(["call", `n${i}`, "addModifier", 0, R(t)]);
      return `n${i}`;
    });
    ops.push(["new", "v", "Voice"], ["call", "v", "setMode", K("Voice.Mode.SOFT")], ["call", "v", "addTickables", names.map(R)]);
    ops.push(["new", "f", "Formatter"], ["call", "f", "joinVoices", [R("v")]], ["call", "f", "formatToStave", [R("v")], R("s")]);
    ops.push(...drawStave("s"));
    drawNotes(ops, names);
    add("osmd_tremolos", "VexFlowConverter tremolo strokes (extra_stroke_scale, y_spacing_scale)", ops, { width: 520, height: 200 });
  }
  {
    // Lyrics-like annotations under the notes with a font, and chord-symbol-like ones above.
    const ops = [...factoryStave("s", 10, 40, 480, null, "treble")];
    const words = [["Hap-", "C"], ["py", "G7"], ["birth-", "Am"], ["day", "F"], ["to", "C/E"], ["you", "Dm7"]];
    const names = words.map(([lyric, chord], i) => {
      const n = `n${i}`;
      ops.push(["new", n, "StaveNote", { keys: [["g/4", "a/4", "c/5", "b/4", "e/5", "d/4"][i]], duration: i < 2 ? "8" : "q",
        stem_direction: i % 2 ? -1 : 1 }], ["call", n, "setStave", R("s")]);
      ops.push(...mod(n, 0, "Annotation", [lyric], [["setFont", "Times New Roman", 12, ""],
        ["setVerticalJustification", K("Annotation.VerticalJustify.BOTTOM")]], "addAnnotation"));
      ops.push(...mod(n, 0, "Annotation", [chord], [["setFont", "Arial", 11, "bold"], ["setPosition", POS("ABOVE")],
        ["setJustification", K("Annotation.Justify.LEFT")]], "addAnnotation"));
      return n;
    });
    ops.push(["new", "v", "Voice"], ["call", "v", "setMode", K("Voice.Mode.SOFT")], ["call", "v", "addTickables", names.map(R)]);
    ops.push(["new", "f", "Formatter"], ["call", "f", "joinVoices", [R("v")]], ["call", "f", "formatToStave", [R("v")], R("s")]);
    ops.push(...drawStave("s"));
    drawNotes(ops, names);
    names.forEach((n) => probeMc(ops, n));
    add("osmd_lyrics_annotations", "Annotations as lyrics (below, with a font) and chord symbols (above)", ops,
      { width: 520, height: 220 });
  }
}
