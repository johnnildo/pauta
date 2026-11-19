// Golden cases for the note and formatting core (stavenote, notehead, stem, dot, accidental,
// tickcontext, modifiercontext, voice, formatter, ghostnote, gracenote), adapted from VexFlow's
// tests and OSMD's call patterns. Factory/EasyScore tests are rewritten with plain
// constructors; parts that need beams, articulations, annotations, tuplets or tab are left
// out (their agents add them).

export function addCases(add, { R, K, NEW, U, ctx }) {
  let uid = 0;
  const fresh = (p) => `${p}${uid++}`;

  // `new VF.StaveNote(struct)` with optional chained calls.
  const sn = (n, struct, ...calls) => [["new", n, "StaveNote", struct], ...calls.map((c) => ["call", n, ...c])];
  const drawStave = (s) => [["call", s, "setContext", ctx], ["call", s, "draw"]];

  // stavenote_tests.js showNote: note on the stave in its own tick context, drawn.
  const showNote = (n, struct, stave, x, bb = false) => {
    const tc = fresh("tc");
    return [
      ["new", n, "StaveNote", struct],
      ["call", n, "setStave", R(stave)],
      ["new", tc, "TickContext"],
      ["call", tc, "addTickable", R(n)],
      ["call", tc, "preFormat"],
      ["call", tc, "setX", x],
      ["call", n, "setContext", ctx],
      ["call", n, "draw"],
      ...(bb ? [["let", `${n}bb`, n, "getBoundingBox"], ["call", `${n}bb`, "draw", ctx]] : []),
    ];
  };
  const probeNote = (n) => [
    ["probe", `${n}.x`, n, "getX"],
    ["probe", `${n}.absX`, n, "getAbsoluteX"],
    ["probe", `${n}.ys`, n, "getYs"],
    ["probe", `${n}.width`, n, "getWidth"],
    ["probe", `${n}.metrics`, n, "getMetrics"],
  ];

  // EasyScore-like: "cb4" -> key "cb/4" plus an Accidental("b").
  const parseKey = (k) => {
    const m = /^([a-g])(bb|b|##|#|n|db|d|\+\+|\+)?(\d)$/.exec(k);
    if (!m) throw new Error("bad key " + k);
    return { key: `${m[1]}${m[2] ?? ""}/${m[3]}`, acc: m[2] };
  };
  // A note as EasyScore builds it: keys with accidentals, stem, dots.
  const esn = (n, keys, duration, { stem, dots = 0, type, clef, stave } = {}) => {
    const parsed = keys.map(parseKey);
    const struct = { keys: parsed.map((p) => p.key), duration };
    if (type) struct.type = type;
    if (clef) struct.clef = clef;
    if (stem === "up") struct.stem_direction = 1;
    else if (stem === "down") struct.stem_direction = -1;
    else struct.auto_stem = true;
    if (dots) struct.dots = dots;
    const ops = [["new", n, "StaveNote", struct]];
    if (stave) ops.push(["call", n, "setStave", R(stave)]);
    parsed.forEach((p, i) => {
      if (p.acc) ops.push(["call", n, "addAccidental", i, NEW("Accidental", p.acc)]);
    });
    for (let d = 0; d < dots; d++) ops.push(["call", n, "addDotToAll"]);
    return ops;
  };
  const voiceOf = (v, notes, time) => [
    ["new", v, "Voice", time ?? U],
    ["call", v, "addTickables", notes.map(R)],
  ];

  // ------------------------------------------------------------------ stavenote_tests.js logic
  {
    const ops = [];
    const durations = ["1/2", "w", "q", "hd", "hdd", "hddd", "hdr", "hddr", "hdddr", "qdh", "qddh", "qdddh", "8dm", "8ddm", "8dddm"];
    durations.forEach((d, i) => {
      ops.push(["new", `n${i}`, "StaveNote", { keys: ["c/4", "e/4", "g/4"], duration: d }]);
      ops.push(["let", `t${i}`, `n${i}`, "getTicks"]);
      ops.push(["probe", `${d} ticks`, `t${i}`, "value"]);
      ops.push(["probe", `${d} type`, `n${i}`, "getNoteType"]);
    });
    const structs = [{ duration: "h", dots: 2 }, { duration: "h", dots: 3, type: "r" }, { duration: "q", dots: 1, type: "h" },
      { duration: "8", dots: 3, type: "m" }];
    structs.forEach((s, i) => {
      ops.push(["new", `m${i}`, "StaveNote", { ...s, keys: ["c/4", "e/4", "g/4"] }]);
      ops.push(["let", `mt${i}`, `m${i}`, "getTicks"]);
      ops.push(["probe", `struct ${i} ticks`, `mt${i}`, "value"]);
      ops.push(["probe", `struct ${i} type`, `m${i}`, "getNoteType"]);
    });
    ops.push(["new", "w", "StaveNote", { keys: ["c/4", "e/4", "g/4"], duration: "w" }]);
    ops.push(["probe", "default stem", "w", "getStemDirection"]);
    [[["c/5", "e/5", "g/5"]], [["e/4", "g/4", "c/5"]], [["c/5"]], [["a/4", "e/5", "g/5"]], [["b/4"]]].forEach(([keys], i) => {
      ops.push(["new", `a${i}`, "StaveNote", { keys, auto_stem: true, duration: "8" }]);
      ops.push(["probe", `autostem ${keys}`, `a${i}`, "getStemDirection"]);
    });
    ops.push(["new", "d", "StaveNote", { keys: ["c/5", "d/5", "g/5"], stem_direction: 1, duration: "4" }]);
    for (const dir of [-1, 1]) {
      for (let i = 0; i < 3; i++) ops.push(["probe", `displaced ${dir} ${i}`, "d", `.note_heads.${i}.displaced`]);
      ops.push(["call", "d", "setStemDirection", dir]);
    }
    for (let i = 0; i < 3; i++) ops.push(["probe", `displaced end ${i}`, "d", `.note_heads.${i}.displaced`]);
    ops.push(["new", "stave", "Stave", 10, 10, 300]);
    ops.push(["new", "c", "StaveNote", { keys: ["c/4", "e/4", "a/4"], duration: "w" }]);
    ops.push(["call", "c", "setStave", R("stave")]);
    ops.push(["probe", "keyProps", "c", "getKeyProps"]);
    ops.push(["probe", "ys", "c", "getYs"]);
    ops.push(["probe", "line top", "c", "getLineNumber", true]);
    ops.push(["probe", "line bottom", "c", "getLineNumber"]);
    ops.push(["probe", "isChord", "c", "isChord"]);
    ops.push(["probe", "headBounds", "c", "getNoteHeadBounds"]);
    ops.push(["probe", "stemExtents", "c", "getStemExtents"]);
    ops.push(["new", "stave2", "Stave", 10, 10, 400]);
    ops.push(["new", "e", "StaveNote", { keys: ["c/4", "e/4", "a/4"], duration: "w" }]);
    ops.push(["call", "e", "setStave", R("stave2")]);
    ops.push(["new", "tc", "TickContext"]);
    ops.push(["call", "tc", "addTickable", R("e")]);
    ops.push(["call", "tc", "preFormat"]);
    ops.push(["call", "tc", "setX", 10]);
    ops.push(["call", "tc", "setPadding", 0]);
    ops.push(["probe", "tc width", "tc", "getWidth"]);
    ops.push(["probe", "tc metrics", "tc", "getMetrics"]);
    ops.push(["probe", "tc extraPx", "tc", "getExtraPx"]);
    add("stavenote_logic", "stavenote_tests.js Tick, Stem, Automatic Stem Direction, Displacement, StaveLine, TickContext", ops);
  }
  add("stavenote_bad_duration", "stavenote_tests.js invalid duration throws", [
    ["new", "n", "StaveNote", { keys: ["c/4", "e/4", "g/4"], duration: "8.7dddm" }],
  ]);
  add("stavenote_bad_type", "stavenote_tests.js invalid type throws", [
    ["new", "n", "StaveNote", { keys: ["c/4", "e/4", "g/4"], duration: "2Z" }],
  ]);
  add("stavenote_unformatted_width", "stavenote_tests.js Width: unformatted note throws", [
    ["new", "n", "StaveNote", { keys: ["c/4", "e/4", "a/4"], duration: "w" }],
    ["probe", "width", "n", "getWidth"],
  ]);

  // ------------------------------------------------------------------ stavenote_tests.js draw
  const drawNotes = (clef, octaveShift, restKey) => {
    const lower = ["c/", "e/", "a/"].map((k) => k + (4 + octaveShift));
    const higher = ["c/", "e/", "a/"].map((k) => k + (5 + octaveShift));
    const notes = [];
    for (const [keys, d] of [[higher, "1/2"], [lower, "w"], [higher, "h"], [lower, "q"], [higher, "8"], [lower, "16"],
      [higher, "32"], [higher, "64"], [higher, "128"]]) notes.push({ clef, keys, duration: d });
    for (const d of ["1/2", "w", "h", "q", "8", "16", "32", "64", "128"]) notes.push({ clef, keys: lower, duration: d, stem_direction: -1 });
    for (const d of ["1/2r", "wr", "hr", "qr", "8r", "16r", "32r", "64r", "128r"]) notes.push({ clef, keys: [restKey], duration: d });
    notes.push({ keys: ["x/4"], duration: "h" });
    return notes;
  };
  for (const [name, clef, os, rest, bb] of [
    ["treble", "treble", 0, "r/4", false], ["alto", "alto", -1, "r/4", false], ["tenor", "tenor", -1, "r/3", false],
    ["bass", "bass", -2, "r/3", false], ["bboxes_treble", "treble", 0, "r/4", true],
  ]) {
    const ops = [["new", "stave", "Stave", 10, 30, 750], ["call", "stave", "addClef", clef], ...drawStave("stave")];
    drawNotes(clef, os, rest).forEach((s, i) => {
      ops.push(...showNote(`n${i}`, s, "stave", (i + 1) * 25, bb));
      if (i % 4 === 0) ops.push(...probeNote(`n${i}`));
    });
    add(`stavenote_draw_${name}`, `stavenote_tests.js StaveNote ${bb ? "BoundingBoxes" : "Draw"} - ${clef}`, ops, { width: 700, height: 180 });
  }
  {
    const ops = [["new", "stave", "Stave", 10, 10, 650], ["call", "stave", "addClef", "bass"], ...drawStave("stave")];
    const notes = [
      { clef: "bass", keys: ["c/3", "e/3", "a/3"], duration: "1/2" }, { clef: "bass", keys: ["c/2", "e/2", "a/2"], duration: "w" },
      { clef: "bass", keys: ["c/3", "e/3", "a/3"], duration: "h" }, { clef: "bass", keys: ["c/2", "e/2", "a/2"], duration: "q" },
      { clef: "bass", keys: ["c/3", "e/3", "a/3"], duration: "8" }, { clef: "bass", keys: ["c/2", "e/2", "a/2"], duration: "16" },
      { clef: "bass", keys: ["c/3", "e/3", "a/3"], duration: "32" },
      ...["h", "q", "8", "16", "32"].map((d) => ({ clef: "bass", keys: ["c/2", "e/2", "a/2"], duration: d, stem_direction: -1 })),
      ...["1/2r", "wr", "hr", "qr", "8r", "16r", "32r"].map((d) => ({ keys: ["r/4"], duration: d })),
      { keys: ["x/4"], duration: "h" },
    ];
    notes.forEach((s, i) => ops.push(...showNote(`n${i}`, s, "stave", (i + 1) * 25)));
    add("stavenote_draw_bass2", "stavenote_tests.js StaveNote Draw - Bass 2", ops, { width: 600, height: 280 });
  }
  {
    const ops = [["new", "stave", "Stave", 10, 10, 650], ...drawStave("stave")];
    const notes = [
      { keys: ["g/3", "a/3", "c/4", "d/4", "e/4"], duration: "1/2" }, { keys: ["g/3", "a/3", "c/4", "d/4", "e/4"], duration: "w" },
      { keys: ["d/4", "e/4", "f/4"], duration: "h" }, { keys: ["f/4", "g/4", "a/4", "b/4"], duration: "q" },
      { keys: ["e/3", "b/3", "c/4", "e/4", "f/4", "g/5", "a/5"], duration: "8" },
      { keys: ["a/3", "c/4", "e/4", "g/4", "a/4", "b/4"], duration: "16" }, { keys: ["c/4", "e/4", "a/4"], duration: "32" },
      { keys: ["c/4", "e/4", "a/4", "a/4"], duration: "64" },
      { keys: ["g/3", "c/4", "d/4", "e/4"], duration: "h", stem_direction: -1 },
      { keys: ["d/4", "e/4", "f/4"], duration: "q", stem_direction: -1 },
      { keys: ["f/4", "g/4", "a/4", "b/4"], duration: "8", stem_direction: -1 },
      { keys: ["c/4", "d/4", "e/4", "f/4", "g/4", "a/4"], duration: "16", stem_direction: -1 },
      { keys: ["b/3", "c/4", "e/4", "a/4", "b/5", "c/6", "e/6"], duration: "32", stem_direction: -1 },
      { keys: ["b/3", "c/4", "e/4", "a/4", "b/5", "c/6", "e/6", "e/6"], duration: "64", stem_direction: -1 },
    ];
    notes.forEach((s, i) => {
      ops.push(...showNote(`n${i}`, s, "stave", (i + 1) * 45));
      ops.push(["probe", `n${i}.headBounds`, `n${i}`, "getNoteHeadBounds"]);
      ops.push(["probe", `n${i}.bboxW`, `n${i}`, "getMetrics"]);
    });
    add("stavenote_displacements", "stavenote_tests.js Displacements", ops, { width: 700, height: 140 });
  }
  {
    const ops = [["new", "stave", "Stave", 10, 10, 280], ...drawStave("stave")];
    const k = ["c/4", "e/4", "a/4"];
    const ds = ["1/2", "w", "h", "q", "8", "16", "32", "64", "128"];
    const notes = [];
    for (const t of ["h", "m"]) {
      for (const d of ds) notes.push({ keys: k, duration: d + t });
      for (const d of ds) notes.push({ keys: k, duration: d + t, stem_direction: -1 });
    }
    notes.forEach((s, i) => ops.push(...showNote(`n${i}`, s, "stave", (i + 1) * 25)));
    add("stavenote_harmonic_muted", "stavenote_tests.js StaveNote Draw - Harmonic And Muted", ops, { width: 300, height: 180 });
  }
  {
    // Without the two beams of the original.
    const ops = [["new", "stave", "Stave", 10, 10, 650], ...drawStave("stave")];
    const ds = ["1/2s", "ws", "hs", "qs", "8s", "16s", "32s", "64s", "128s"];
    const notes = [...ds.map((d) => ({ keys: ["b/4"], duration: d, stem_direction: -1 })),
      ...ds.map((d) => ({ keys: ["b/4"], duration: d, stem_direction: 1 })),
      { keys: ["b/4"], duration: "8s", stem_direction: -1 }, { keys: ["b/4"], duration: "8s", stem_direction: 1 }];
    notes.forEach((s, i) => ops.push(["new", `n${i}`, "StaveNote", s]));
    ops.push(["let", "bb", "VF.Formatter", "FormatAndDraw", ctx, R("stave"), notes.map((_, i) => R(`n${i}`)), false]);
    ops.push(["probe", "bb.x", "bb", "getX"], ["probe", "bb.y", "bb", "getY"], ["probe", "bb.w", "bb", "getW"], ["probe", "bb.h", "bb", "getH"]);
    add("stavenote_slash", "stavenote_tests.js StaveNote Draw - Slash (no beams)", ops, { width: 700, height: 180 });
  }
  // Key, note, stem and flag styles.
  for (const [name, duration, styleCall] of [
    ["key_styles", "q", ["setKeyStyle", 1, { shadowBlur: 15, shadowColor: "blue", fillStyle: "blue" }]],
    ["note_styles", "8", ["setStyle", { shadowBlur: 15, shadowColor: "blue", fillStyle: "blue", strokeStyle: "blue" }]],
    ["stem_styles", "q", ["setStemStyle", { shadowBlur: 15, shadowColor: "blue", fillStyle: "blue", strokeStyle: "blue" }]],
    ["flag_styles", "8", ["setFlagStyle", { shadowBlur: 15, shadowColor: "blue", fillStyle: "blue", strokeStyle: "blue" }]],
  ]) {
    add(`stavenote_${name}`, `stavenote_tests.js StaveNote Draw - ${name}`, [
      ["new", "stave", "Stave", 10, 0, 100],
      ...sn("note", { keys: ["g/4", "bb/4", "d/5"], duration }, ["setStave", R("stave")], ["addAccidental", 1, NEW("Accidental", "b")], styleCall),
      ["new", "tc", "TickContext"],
      ["call", "tc", "addTickable", R("note")],
      ["call", "tc", "preFormat"],
      ["call", "tc", "setX", 25],
      ...drawStave("stave"),
      ["call", "note", "setContext", ctx],
      ["call", "note", "draw"],
      ...probeNote("note"),
    ], { width: 300, height: 280 });
  }
  {
    // stavenote_tests.js "Stave, Ledger Line, Beam, Stem and Flag Styles" without the beams.
    const notes = [
      [["b/4"], -1], [["b/4"], -1], [["b/4"], -1], [["b/4"], -1], [["b/4"], -1], [["b/4"], 1], [["b/4"], 1], [["d/6"], -1],
      [["c/6", "d/6"], -1], [["d/6", "e/6"], -1], [["e/6", "f/6"], -1],
    ];
    const ops = [["new", "stave", "Stave", 10, 10, 380], ["call", "stave", "setStyle", { strokeStyle: "#EEAAEE", lineWidth: 3 }], ...drawStave("stave")];
    notes.forEach(([keys, dir], i) => ops.push(["new", `n${i}`, "StaveNote", { keys, duration: "8", stem_direction: dir }]));
    ops.push(["call", "n0", "setKeyStyle", 0, { fillStyle: "purple" }]);
    ops.push(["call", "n0", "setStemStyle", { strokeStyle: "green" }]);
    ops.push(["call", "n1", "setStemStyle", { strokeStyle: "orange" }]);
    ops.push(["call", "n1", "setKeyStyle", 0, { fillStyle: "darkturquoise" }]);
    ops.push(["call", "n5", "setStyle", { fillStyle: "tomato", strokeStyle: "tomato" }]);
    ops.push(["call", "n9", "setLedgerLineStyle", { fillStyle: "lawngreen", strokeStyle: "lawngreen", lineWidth: 1 }]);
    ops.push(["call", "n9", "setFlagStyle", { fillStyle: "orange", strokeStyle: "orange" }]);
    ops.push(["call", "VF.Formatter", "FormatAndDraw", ctx, R("stave"), notes.map((_, i) => R(`n${i}`)), false]);
    add("stavenote_ledger_stem_flag_styles", "stavenote_tests.js Stave, Ledger Line, Stem and Flag Styles (no beams)", ops, { width: 400, height: 160 });
  }
  // Flag and dot placement: renderNote with a ModifierContext.
  const renderNote = (n, stave, x) => {
    const tc = fresh("tc");
    const mc = fresh("mc");
    return [
      ["call", n, "setStave", R(stave)],
      ["new", mc, "ModifierContext"],
      ["call", n, "addToModifierContext", R(mc)],
      ["new", tc, "TickContext"],
      ["call", tc, "addTickable", R(n)],
      ["call", tc, "preFormat"],
      ["call", tc, "setX", x],
      ["call", n, "setContext", ctx],
      ["call", n, "draw"],
      ["call", "ctx", "save"],
    ];
  };
  for (const [name, specs] of [
    ["up", [["f/4", "4", 1, 1], ["f/4", "8", 1, 1], ["f/4", "16", 1, 1], ["f/4", "32", 1, 1], ["f/4", "64", 1, 1], ["f/4", "128", 1, 2],
      ["g/4", "4", 1, 1], ["g/4", "8", 1, 1], ["g/4", "16", 1, 1], ["g/4", "32", undefined, 1], ["g/4", "64", 1, 1], ["g/4", "128", 1, 2]]],
    ["down", [["e/5", "4", -1, 1], ["e/5", "8", -1, 1], ["e/5", "16", -1, 1], ["e/5", "32", -1, 1], ["e/5", "64", -1, 1], ["e/5", "128", -1, 1],
      ["d/5", "4", -1, 1], ["d/5", "8", -1, 1], ["d/5", "16", -1, 1], ["d/5", "32", -1, 1], ["d/5", "64", -1, 1], ["d/5", "128", -1, 1]]],
  ]) {
    const ops = [["call", "ctx", "setFillStyle", "#221"], ["call", "ctx", "setStrokeStyle", "#221"], ["new", "stave", "Stave", 10, 10, 975]];
    specs.forEach(([key, duration, dir, dots], i) => {
      const s = { keys: [key], duration };
      if (dir !== undefined) s.stem_direction = dir;
      ops.push(["new", `n${i}`, "StaveNote", s]);
      for (let d = 0; d < dots; d++) ops.push(["call", `n${i}`, "addDotToAll"]);
    });
    ops.push(...drawStave("stave"));
    specs.forEach((_, i) => {
      ops.push(...renderNote(`n${i}`, "stave", i * 65));
      if (i % 3 === 0) ops.push(["probe", `n${i}.dotXY`, `n${i}`, "getModifierStartXY", 2, 0, { forceFlagRight: true }]);
    });
    add(`stavenote_dots_flags_${name}`, `stavenote_tests.js Flag and Dot Placement - Stem ${name}`, ops, { width: 800, height: 150 });
  }
  // Center-aligned whole rest (OSMD uses align_center for whole-measure rests).
  add("stavenote_center_aligned_rest", "stavenote_tests.js Center Aligned Note", [
    ["new", "stave", "Stave", 10, 10, 350, { spacing_between_lines_px: 10 }],
    ["call", "stave", "addClef", "treble"],
    ["call", "stave", "addTimeSignature", "4/4"],
    ["new", "note", "StaveNote", { keys: ["b/4"], duration: "1r", align_center: true }],
    ["call", "note", "setStave", R("stave")],
    ["new", "voice", "Voice"],
    ["call", "voice", "setStrict", false],
    ["call", "voice", "addTickables", [R("note")]],
    ["new", "f", "Formatter"],
    ["call", "f", "joinVoices", [R("voice")]],
    ["call", "f", "formatToStave", [R("voice")], R("stave")],
    ...drawStave("stave"),
    ["call", "voice", "draw", ctx],
    ["probe", "absX", "note", "getAbsoluteX"],
    ["probe", "centerShift", "note", "getCenterXShift"],
    ["probe", "x", "note", "getX"],
  ], { width: 400, height: 160 });
  {
    // Multi voice with a custom duration (no beam).
    const ops = [
      ["new", "stave", "Stave", 10, 10, 350],
      ["call", "stave", "addClef", "treble"],
      ["call", "stave", "addTimeSignature", "3/8"],
      ["new", "dur", "Fraction", 3, 8],
      ["new", "r", "StaveNote", { keys: ["c/4"], duration: "1r", align_center: true, duration_override: R("dur") }],
      ["call", "r", "setStave", R("stave")],
    ];
    for (let i = 0; i < 3; i++) ops.push(["new", `b${i}`, "StaveNote", { keys: ["b/4"], duration: "8" }], ["call", `b${i}`, "setStave", R("stave")]);
    ops.push(["call", "b1", "addAccidental", 0, NEW("Accidental", "#")]);
    ops.push(["new", "v0", "Voice", "3/8"], ["call", "v0", "setStrict", false], ["call", "v0", "addTickables", [R("r")]]);
    ops.push(["new", "v1", "Voice", "3/8"], ["call", "v1", "setStrict", false], ["call", "v1", "addTickables", [R("b0"), R("b1"), R("b2")]]);
    ops.push(["new", "f", "Formatter"], ["call", "f", "joinVoices", [R("v0"), R("v1")]], ["call", "f", "formatToStave", [R("v0"), R("v1")], R("stave")]);
    ops.push(...drawStave("stave"), ["call", "v0", "draw", ctx], ["call", "v1", "draw", ctx]);
    ops.push(["let", "t", "r", "getTicks"], ["probe", "rest ticks", "t", "value"], ["probe", "rest x", "r", "getAbsoluteX"]);
    add("stavenote_center_aligned_multivoice", "stavenote_tests.js Center Aligned Note - Multi Voice (no beam)", ops, { width: 400, height: 160 });
  }

  // ------------------------------------------------------------------ notehead_tests.js
  for (const [name, durs, bb] of [["basic", ["4", "1", "2"], false], ["bboxes", ["4", "2", "1"], true]]) {
    const ops = [
      ["new", "stave", "Stave", 10, 0, 250],
      ["call", "stave", "addTrebleGlyph"],
      ...drawStave("stave"),
      ["new", "f", "Formatter"],
      ["new", "voice", "Voice", K("TIME4_4")],
      ["call", "voice", "setStrict", false],
    ];
    const lines = [3, 2.5, 0];
    durs.forEach((d, i) => ops.push(["new", `h${i}`, "NoteHead", { duration: d, line: lines[i] }]));
    ops.push(["call", "voice", "addTickables", [R("h0"), R("h1"), R("h2")]]);
    ops.push(["call", "f", "joinVoices", [R("voice")]], ["call", "f", "formatToStave", [R("voice")], R("stave")]);
    ops.push(["call", "voice", "draw", ctx, R("stave")]);
    if (bb) for (let i = 0; i < 3; i++) ops.push(["let", `b${i}`, `h${i}`, "getBoundingBox"], ["call", `b${i}`, "draw", ctx]);
    for (let i = 0; i < 3; i++) ops.push(["probe", `h${i}.absX`, `h${i}`, "getAbsoluteX"], ["probe", `h${i}.x`, `h${i}`, "getX"]);
    add(`notehead_${name}`, `notehead_tests.js ${bb ? "Bounding Boxes" : "Basic"}`, ops, { width: 450, height: 250 });
  }
  for (const [name, notes] of [
    ["various", [["g/5/d0"], ["g/5/d1"], ["g/5/d2"], ["g/5/d3"], ["x/", "1"], ["g/5/t0", "1"], ["g/5/t1"], ["g/5/t2"], ["g/5/t3"], ["x/", "1"],
      ["g/5/x0", "1"], ["g/5/x1"], ["g/5/x2"], ["g/5/x3"], ["x/", "1"], ["g/5/s1"], ["g/5/s2"], ["x/", "1"], ["g/5/r1"], ["g/5/r2"]]],
    ["drum_chords", [["a/4/d0", "g/5/x3"], ["a/4/x3", "g/5/d0"], ["a/4/d1", "g/5/x2"], ["a/4/x2", "g/5/d1"], ["a/4/d2", "g/5/x1"],
      ["a/4/x1", "g/5/d2"], ["a/4/d3", "g/5/x0"], ["a/4/x0", "g/5/d3"], ["a/4", "g/5/d0"], ["a/4/x3", "g/5"], ["a/4/t0", "g/5/s1"],
      ["a/4/s1", "g/5/t0"], ["a/4/t1", "g/5/s2"], ["a/4/s2", "g/5/t1"], ["a/4/t2", "g/5/r1"], ["a/4/r1", "g/5/t2"], ["a/4/t3", "g/5/r2"],
      ["a/4/r2", "g/5/t3"]].map((k) => [...k, "4"])],
  ]) {
    const ops = [];
    for (let h = 0; h < 2; h++) {
      const stave = `stave${h}`;
      ops.push(["new", stave, "Stave", 10, 10 + h * 120, notes.length * 25 + 75], ["call", stave, "addClef", "percussion"], ...drawStave(stave));
      notes.forEach((spec, i) => {
        let keys;
        let duration;
        if (name === "various") {
          keys = [spec[0]];
          duration = spec[1] ?? "4";
        } else {
          keys = spec.slice(0, -1);
          duration = spec[spec.length - 1];
        }
        ops.push(...showNote(`n${h}_${i}`, { keys, duration, stem_direction: h === 0 ? -1 : 1 }, stave, (i + 1) * 25));
      });
    }
    add(`notehead_${name}`, `notehead_tests.js ${name === "various" ? "Various Heads" : "Drum Chord Heads"}`, ops, { width: notes.length * 25 + 100, height: 240 });
  }

  // ------------------------------------------------------------------ dot_tests.js
  {
    const ops = [["call", "ctx", "setFillStyle", "#221"], ["call", "ctx", "setStrokeStyle", "#221"], ["new", "stave", "Stave", 10, 10, 975], ...drawStave("stave")];
    const notes = [
      [["c/4", "e/4", "a/4", "b/4"], "w", undefined, 1], [["a/4", "b/4", "c/5"], "4", 1, 1], [["g/4", "a/4", "b/4"], "4", -1, 1],
      [["e/4", "f/4", "b/4", "c/5"], "4", undefined, 1], [["g/4", "a/4", "d/5", "e/5", "g/5"], "4", -1, 1],
      [["g/4", "b/4", "d/5", "e/5"], "4", -1, 1], [["e/4", "g/4", "b/4", "c/5"], "4", 1, 1],
      [["d/4", "e/4", "f/4", "a/4", "c/5", "e/5", "g/5"], "2", undefined, 2],
      [["f/4", "g/4", "a/4", "b/4", "c/5", "e/5", "g/5"], "16", -1, 3], [["f/4", "g/4", "a/4", "b/4", "c/5", "e/5", "g/5"], "16", 1, 3],
      [["e/4", "g/4", "a/4", "b/4", "c/5", "e/5", "f/5"], "16", 1, 1], [["e/4", "g/4", "a/4", "b/4", "c/5"], "16", 1, 1],
      [["e/4", "a/4", "b/4", "c/5"], "16", 1, 1],
    ];
    notes.forEach(([keys, duration, dir, dots], i) => {
      const s = { keys, duration };
      if (dir !== undefined) s.stem_direction = dir;
      ops.push(["new", `n${i}`, "StaveNote", s]);
      for (let d = 0; d < dots; d++) ops.push(["call", `n${i}`, "addDotToAll"]);
    });
    notes.forEach((_, i) => {
      const n = `n${i}`;
      const tc = `tc${i}`;
      ops.push(["call", n, "setStave", R("stave")], ["new", `mc${i}`, "ModifierContext"], ["call", n, "addToModifierContext", R(`mc${i}`)]);
      ops.push(["new", tc, "TickContext"], ["call", tc, "addTickable", R(n)], ["call", tc, "preFormat"], ["call", tc, "setX", 30 + i * 65]);
      ops.push(["call", n, "setContext", ctx], ["call", n, "draw"]);
      ops.push(["call", "VF.Note", "plotMetrics", ctx, R(n), 140]);
      ops.push(["probe", `${n}.mcState`, `mc${i}`, "getState"]);
    });
    add("dot_basic", "dot_tests.js Basic (no beam)", ops, { width: 1000, height: 240 });
  }
  {
    const ops = [["call", "ctx", "setFillStyle", "#221"], ["call", "ctx", "setStrokeStyle", "#221"], ["new", "stave", "Stave", 30, 40, 700], ...drawStave("stave")];
    const pairs = [
      [[["c/4", "e/4", "a/4"], "2", -1, ["all", "all"]], [["d/5", "a/5", "b/5"], "2", 1, ["all"]], 60],
      [[["c/4", "e/4", "c/5"], "2", -1, [0, 0, 1, 1, 2, 2, 2]], [["d/5", "a/5", "b/5"], "4", 1, ["all", "all"]], 150],
      [[["d/4", "c/5", "d/5"], "2", -1, ["all", "all", 0]], [["d/5", "a/5", "b/5"], "4", 1, ["all"]], 250],
      [[["d/4", "c/5", "d/5"], "8", -1, ["all", "all", 0]], [["d/5", "g/5", "a/5", "b/5"], "8", 1, ["all"]], 350],
      [[["d/4", "c/5", "d/5"], "8", -1, ["all", "all", 0]], [["d/5", "a/5", "b/5"], "8", 1, ["all"]], 450],
    ];
    pairs.forEach(([a, b, x], p) => {
      const mk = (n, [keys, duration, dir, dots]) => {
        ops.push(["new", n, "StaveNote", { keys, duration, stem_direction: dir }]);
        for (const d of dots) ops.push(d === "all" ? ["call", n, "addDotToAll"] : ["call", n, "addDot", d]);
      };
      const n1 = `a${p}`;
      const n2 = `b${p}`;
      mk(n1, a);
      mk(n2, b);
      const mc = `mc${p}`;
      const tc = `tc${p}`;
      ops.push(["new", mc, "ModifierContext"]);
      ops.push(["call", n1, "setStave", R("stave")], ["call", n1, "addToModifierContext", R(mc)]);
      ops.push(["call", n2, "setStave", R("stave")], ["call", n2, "addToModifierContext", R(mc)]);
      ops.push(["new", tc, "TickContext"], ["call", tc, "addTickable", R(n1)], ["call", tc, "addTickable", R(n2)]);
      ops.push(["call", tc, "setX", x], ["call", tc, "preFormat"]);
      ops.push(["call", n1, "setContext", ctx], ["call", n1, "draw"], ["call", n2, "setContext", ctx], ["call", n2, "draw"]);
      ops.push(["call", "VF.Note", "plotMetrics", ctx, R(n1), 180], ["call", "VF.Note", "plotMetrics", ctx, R(n2), 20]);
      ops.push(["probe", `${mc}.state`, mc, "getState"], ["probe", `${n1}.xshift`, n1, "getXShift"], ["probe", `${n2}.xshift`, n2, "getXShift"]);
    });
    add("dot_multivoice", "dot_tests.js Multi Voice", ops, { width: 750, height: 300 });
  }

  // ------------------------------------------------------------------ accidental_tests.js
  const accNote = (n, keys, duration, accs, extra = {}) => {
    const ops = [["new", n, "StaveNote", { keys, duration, ...extra }], ["call", n, "setStave", R("stave")]];
    accs.forEach(([i, t, caut]) => {
      const a = fresh("acc");
      ops.push(["new", a, "Accidental", t]);
      if (caut) ops.push(["call", a, "setAsCautionary"]);
      ops.push(["call", n, "addAccidental", i, R(a)]);
    });
    return ops;
  };
  const simpleFormatCase = (name, source, staveArgs, notes, x, padding, size) => {
    const ops = [["new", "stave", "Stave", ...staveArgs]];
    notes.forEach(([keys, d, accs, extra], i) => ops.push(...accNote(`n${i}`, keys, d, accs, extra)));
    const refs = notes.map((_, i) => R(`n${i}`));
    ops.push(["call", "VF.Formatter", "SimpleFormat", refs, x, { paddingBetween: padding }]);
    notes.forEach((_, i) => {
      ops.push(["call", "VF.Note", "plotMetrics", ctx, R(`n${i}`), 140]);
      ops.push(["let", `accs${i}`, `n${i}`, "getAccidentals"]);
      ops.push(["probe", `n${i}.accs`, `n${i}`, "getAccidentals"]);
      ops.push(["probe", `n${i}.metrics`, `n${i}`, "getMetrics"]);
    });
    ops.push(...drawStave("stave"));
    notes.forEach((_, i) => ops.push(["call", `n${i}`, "setContext", ctx], ["call", `n${i}`, "draw"]));
    add(name, source, ops, size);
  };
  const L = (...a) => a.map((t, i) => [i, t]);
  simpleFormatCase("accidental_basic", "accidental_tests.js Basic", [10, 10, 550], [
    [["c/4", "e/4", "a/4"], "1", [[0, "b"], [1, "#"]]],
    [["d/4", "e/4", "f/4", "a/4", "c/5", "e/5", "g/5"], "2", L("##", "n", "bb", "b", "#", "n", "bb")],
    [["f/4", "g/4", "a/4", "b/4", "c/5", "e/5", "g/5"], "16", L("n", "#", "#", "b", "bb", "##", "#")],
    [["a/3", "c/4", "e/4", "b/4", "d/5", "g/5"], "1", [[0, "#"], [1, "##", true], [2, "#", true], [3, "b"], [4, "bb", true], [5, "b", true]]],
  ], 10, 45, { width: 700, height: 240 });
  simpleFormatCase("accidental_stem_down", "accidental_tests.js Stem Down", [10, 10, 550], [
    [["c/4", "e/4", "a/4"], "w", [[0, "b"], [1, "#"]], { stem_direction: -1 }],
    [["d/4", "e/4", "f/4", "a/4", "c/5", "e/5", "g/5"], "2", L("##", "n", "bb", "b", "#", "n", "bb"), { stem_direction: -1 }],
    [["f/4", "g/4", "a/4", "b/4", "c/5", "e/5", "g/5"], "16", L("n", "#", "#", "b", "bb", "##", "#"), { stem_direction: -1 }],
  ], 0, 30, { width: 700, height: 240 });
  simpleFormatCase("accidental_special_cases", "accidental_tests.js Accidental Arrangement Special Cases", [10, 10, 550], [
    [["f/4", "d/5"], "1", [[0, "#"], [1, "b"]]],
    [["c/4", "g/4"], "2", [[0, "##"], [1, "##"]]],
    [["b/3", "d/4", "f/4"], "16", [[0, "#"], [1, "#"], [2, "##"]]],
    [["g/4", "a/4", "c/5", "e/5"], "16", [[0, "b"], [1, "b"], [3, "n"]]],
    [["e/4", "g/4", "b/4", "c/5"], "4", [[0, "b", true], [1, "b", true], [2, "bb"], [3, "b"]]],
    [["b/3", "e/4", "a/4", "d/5", "g/5"], "8", [[0, "bb"], [1, "b", true], [2, "n", true], [3, "#"], [4, "n", true]]],
  ], 0, 20, { width: 700, height: 240 });
  simpleFormatCase("accidental_microtonal", "accidental_tests.js Microtonal", [10, 10, 650], [
    [["c/4", "e/4", "a/4"], "1", [[0, "db"], [1, "d"]]],
    [["d/4", "e/4", "f/4", "a/4", "c/5", "e/5", "g/5"], "2", L("bbs", "++", "+", "d", "db", "+", "##")],
    [["f/4", "g/4", "a/4", "b/4", "c/5", "e/5", "g/5"], "16", L("++", "bbs", "+", "b", "db", "##", "#")],
    [["a/3", "c/4", "e/4", "b/4", "d/5", "g/5"], "1", [[0, "#"], [1, "db", true], [2, "bbs", true], [3, "b"], [4, "++", true], [5, "d", true]]],
    [["f/4", "g/4", "a/4", "b/4", "c/5", "e/5", "g/5"], "16", L("++-", "+-", "bs", "bss", "afhf", "ashs", "#")],
  ], 10, 35, { width: 700, height: 240 });
  simpleFormatCase("accidental_microtonal_iranian", "accidental_tests.js Microtonal (Iranian)", [10, 10, 650], [
    [["a/4"], "1", [[0, "k"]]], [["a/4"], "1", [[0, "o"]]], [["a/4"], "1", [[0, "b"]]], [["a/4"], "1", [[0, "#"]]],
    [["a/4", "a/4", "a/4", "a/4"], "1", L("k", "o", "b", "#")],
  ], 10, 35, { width: 700, height: 240 });
  {
    // Multi voice: two notes in one ModifierContext.
    const ops = [["new", "stave", "Stave", 10, 45, 420], ...drawStave("stave")];
    const pairs = [
      [[["c/4", "e/4", "a/4"], "2", -1, L("b", "n", "#")], [["d/5", "a/5", "b/5"], "2", 1, L("b", "bb", "##")], 60],
      [[["c/4", "e/4", "c/5"], "2", -1, L("b", "n", "#")], [["d/5", "a/5", "b/5"], "4", 1, L("b")], 150],
      [[["d/4", "c/5", "d/5"], "2", -1, L("b", "n", "#")], [["d/5", "a/5", "b/5"], "4", 1, L("b")], 250],
    ];
    pairs.forEach(([a, b, x], p) => {
      ops.push(...accNote(`a${p}`, a[0], a[1], a[3], { stem_direction: a[2] }));
      ops.push(...accNote(`b${p}`, b[0], b[1], b[3], { stem_direction: b[2] }));
      ops.push(["new", `mc${p}`, "ModifierContext"], ["call", `a${p}`, "addToModifierContext", R(`mc${p}`)], ["call", `b${p}`, "addToModifierContext", R(`mc${p}`)]);
      ops.push(["new", `tc${p}`, "TickContext"], ["call", `tc${p}`, "addTickable", R(`a${p}`)], ["call", `tc${p}`, "addTickable", R(`b${p}`)]);
      ops.push(["call", `tc${p}`, "preFormat"], ["call", `tc${p}`, "setX", x]);
      ops.push(["call", `a${p}`, "setContext", ctx], ["call", `a${p}`, "draw"], ["call", `b${p}`, "setContext", ctx], ["call", `b${p}`, "draw"]);
      ops.push(["call", "VF.Note", "plotMetrics", ctx, R(`a${p}`), 180], ["call", "VF.Note", "plotMetrics", ctx, R(`b${p}`), 15]);
      ops.push(["probe", `mc${p}.state`, `mc${p}`, "getState"]);
    });
    add("accidental_multivoice", "accidental_tests.js Multi Voice", ops, { width: 460, height: 250 });
  }
  {
    // Cautionary: every accidental type, made cautionary, in one soft-mode-free strict voice.
    const types = ["#", "##", "b", "bb", "n", "db", "d", "bbs", "++", "+", "+-", "++-", "bs", "bss", "o", "k", "ashs", "afhf"];
    const ops = [["new", "stave", "Stave", 0, 10, 780]];
    types.forEach((t, i) => {
      ops.push(["new", `n${i}`, "StaveNote", { keys: ["a/4"], duration: "4", stem_direction: 1 }], ["call", `n${i}`, "setStave", R("stave")]);
      ops.push(["new", `acc${i}`, "Accidental", t], ["call", `n${i}`, "addAccidental", 0, R(`acc${i}`)], ["call", `acc${i}`, "setAsCautionary"]);
    });
    ops.push(["new", "voice", "Voice", `${types.length}/4`], ["call", "voice", "addTickables", types.map((_, i) => R(`n${i}`))]);
    ops.push(["new", "f", "Formatter"], ["call", "f", "joinVoices", [R("voice")]], ["call", "f", "formatToStave", [R("voice")], R("stave")]);
    ops.push(...drawStave("stave"), ["call", "voice", "draw", ctx]);
    types.forEach((_, i) => ops.push(["probe", `acc${i}.width`, `acc${i}`, "getWidth"]));
    add("accidental_cautionary", "accidental_tests.js Cautionary Accidental", ops, { width: 800, height: 240 });
  }
  // Automatic accidentals.
  const autoCase = (name, source, voicesSpec, key, size) => {
    const ops = [["new", "stave", "Stave", 10, 40, size.width - 20]];
    if (key) ops.push(["call", "stave", "addKeySignature", key]);
    const voices = [];
    voicesSpec.forEach(([notes, dir], v) => {
      const refs = [];
      notes.forEach(([keys, d], i) => {
        const n = `v${v}n${i}`;
        const s = { keys, duration: d };
        if (dir) s.stem_direction = dir;
        ops.push(["new", n, "StaveNote", s], ["call", n, "setStave", R("stave")]);
        refs.push(R(n));
      });
      ops.push(["new", `v${v}`, "Voice", K("TIME4_4")], ["call", `v${v}`, "setStrict", false], ["call", `v${v}`, "addTickables", refs]);
      voices.push(R(`v${v}`));
    });
    ops.push(["call", "VF.Accidental", "applyAccidentals", voices, key ?? U]);
    voicesSpec.forEach(([notes], v) => notes.forEach((_, i) => ops.push(["probe", `v${v}n${i}.mods`, `v${v}n${i}`, "getModifiers"])));
    ops.push(["new", "f", "Formatter"], ["call", "f", "joinVoices", voices], ["call", "f", "formatToStave", voices, R("stave")]);
    ops.push(...drawStave("stave"));
    voicesSpec.forEach((_, v) => ops.push(["call", `v${v}`, "draw", ctx, R("stave")]));
    add(name, source, ops, size);
  };
  autoCase("accidental_auto_0", "accidental_tests.js Automatic Accidentals", [[[
    [["c/4", "c/5"], "4"], [["c#/4", "c#/5"], "4"], [["c#/4", "c#/5"], "4"], [["c##/4", "c##/5"], "4"], [["c##/4", "c##/5"], "4"],
    [["c/4", "c/5"], "4"], [["cn/4", "cn/5"], "4"], [["cbb/4", "cbb/5"], "4"], [["cbb/4", "cbb/5"], "4"], [["cb/4", "cb/5"], "4"],
    [["cb/4", "cb/5"], "4"], [["c/4", "c/5"], "4"],
  ]]], undefined, { width: 700, height: 150 });
  autoCase("accidental_auto_1", "accidental_tests.js Automatic Accidentals - C major scale in Ab", [[[
    [["c/4"], "4"], [["d/4"], "4"], [["e/4"], "4"], [["f/4"], "4"], [["g/4"], "4"], [["a/4"], "4"], [["b/4"], "4"], [["c/5"], "4"],
  ]]], "Ab", { width: 700, height: 150 });
  autoCase("accidental_auto_2", "accidental_tests.js Automatic Accidentals - No Accidentals Necessary", [[[
    [["a/4"], "4"], [["b/4"], "4"], [["c#/5"], "4"], [["d/5"], "4"], [["e/5"], "4"], [["f#/5"], "4"], [["g#/5"], "4"], [["a/5"], "4"],
  ]]], "A", { width: 700, height: 150 });
  autoCase("accidental_auto_multivoice_inline", "accidental_tests.js Automatic Accidentals - Multi Voice Inline", [
    [[[["gb/4"], "4"], [["d/5"], "4"], [["e/5"], "4"], [["g/4"], "4"], [["db/5"], "4"], [["e/5"], "4"], [["g/4"], "4"], [["d/5"], "4"]], 1],
    [[[["a/4"], "4"], [["e/4"], "4"], [["e/4"], "4"], [["b/4"], "4"], [["e/4"], "4"], [["e/4"], "4"], [["b/4"], "4"], [["e/4"], "4"]], -1],
  ], "Ab", { width: 700, height: 150 });
  autoCase("accidental_auto_multivoice_offset", "accidental_tests.js Automatic Accidentals - Multi Voice Offset", [
    [[[["cb/4"], "4"], [["d/5"], "4"], [["e/5"], "4"], [["g/4"], "4"], [["db/5"], "4"], [["e/5"], "4"], [["g/4"], "4"], [["d/5"], "4"]], 1],
    [[[["c/4"], "8"], [["e/4"], "4"], [["e/4"], "4"], [["b/4"], "4"], [["e/4"], "4"], [["e/4"], "4"], [["b/4"], "4"], [["e/4"], "8"]], -1],
  ], "Cb", { width: 700, height: 150 });

  // ------------------------------------------------------------------ tickcontext / voice / formatter logic
  add("tickcontext_tracking", "tickcontext_tests.js Current Tick / Tracking (with real notes)", [
    ["new", "tc", "TickContext"],
    ["let", "ct", "tc", "getCurrentTick"],
    ["probe", "current tick", "ct", "value"],
    ["new", "a", "StaveNote", { keys: ["c/4"], duration: "4" }],
    ["new", "b", "StaveNote", { keys: ["c/4", "d/4"], duration: "8" }],
    ["new", "c", "StaveNote", { keys: ["c/4"], duration: "2", stem_direction: -1 }],
    ["new", "stave", "Stave", 10, 10, 300],
    ["call", "a", "setStave", R("stave")],
    ["call", "b", "setStave", R("stave")],
    ["call", "c", "setStave", R("stave")],
    ["call", "tc", "addTickable", R("a")],
    ["call", "tc", "addTickable", R("b")],
    ["call", "tc", "addTickable", R("c")],
    ["let", "max", "tc", "getMaxTicks"],
    ["probe", "max ticks", "max", "value"],
    ["let", "min", "tc", "getMinTicks"],
    ["probe", "min ticks", "min", "value"],
    ["call", "tc", "preFormat"],
    ["probe", "width", "tc", "getWidth"],
    ["probe", "metrics", "tc", "getMetrics"],
    ["probe", "extra", "tc", "getExtraPx"],
  ]);
  add("voice_logic", "voice_tests.js Strict Test (with real notes)", [
    ["new", "voice", "Voice", K("TIME4_4")],
    ["new", "a", "StaveNote", { keys: ["c/4"], duration: "4" }],
    ["new", "b", "StaveNote", { keys: ["c/4"], duration: "4" }],
    ["new", "c", "StaveNote", { keys: ["c/4"], duration: "4" }],
    ["call", "voice", "addTickables", [R("a"), R("b"), R("c")]],
    ["probe", "complete 3", "voice", "isComplete"],
    ["new", "d", "StaveNote", { keys: ["c/4"], duration: "4" }],
    ["call", "voice", "addTickable", R("d")],
    ["probe", "complete 4", "voice", "isComplete"],
    ["let", "tu", "voice", "getTicksUsed"],
    ["probe", "ticks used", "tu", "value"],
    ["let", "sm", "voice", "getSmallestTickCount"],
    ["probe", "smallest", "sm", "value"],
    ["new", "e", "StaveNote", { keys: ["c/4"], duration: "4" }],
    ["call", "voice", "addTickable", R("e")],
  ]);
  add("voice_full", "voice_tests.js Full Voice Mode Test", [
    ["new", "stave", "Stave", 10, 50, 500],
    ["call", "stave", "addClef", "treble"],
    ["call", "stave", "addTimeSignature", "4/4"],
    ["call", "stave", "setEndBarType", K("Barline.type.END")],
    ["new", "a", "StaveNote", { keys: ["c/4"], duration: "4" }],
    ["new", "b", "StaveNote", { keys: ["d/4"], duration: "4" }],
    ["new", "c", "StaveNote", { keys: ["r/4"], duration: "4r" }],
    ["call", "a", "setStave", R("stave")],
    ["call", "b", "setStave", R("stave")],
    ["call", "c", "setStave", R("stave")],
    ["new", "voice", "Voice", K("TIME4_4")],
    ["call", "voice", "setMode", K("Voice.Mode.FULL")],
    ["call", "voice", "addTickables", [R("a"), R("b"), R("c")]],
    ["new", "f", "Formatter"],
    ["call", "f", "joinVoices", [R("voice")]],
    ["call", "f", "formatToStave", [R("voice")], R("stave")],
    ...drawStave("stave"),
    ["call", "voice", "draw", ctx],
    ["let", "bb", "voice", "getBoundingBox"],
    ["call", "bb", "draw", ctx],
    ["probe", "bb.x", "bb", "getX"],
    ["probe", "bb.w", "bb", "getW"],
    ["new", "extra", "StaveNote", { keys: ["c/4"], duration: "2" }],
    ["call", "voice", "addTickable", R("extra")],
  ], { width: 550, height: 200 });
  {
    // formatter_tests.js TickContext Building, with StaveNotes instead of mock tickables.
    const ops = [];
    const mk = (v, ds) => ds.forEach((d, i) => ops.push(["new", `${v}n${i}`, "StaveNote", { keys: ["c/4"], duration: d }]));
    mk("a", ["4", "2", "4"]);
    mk("b", ["2", "4", "4"]);
    ops.push(...voiceOf("v1", ["an0", "an1", "an2"], K("TIME4_4")), ...voiceOf("v2", ["bn0", "bn1", "bn2"], K("TIME4_4")));
    ops.push(["new", "f", "Formatter"], ["call", "f", "createTickContexts", [R("v1"), R("v2")]]);
    ops.push(["probe", "list", "f", ".tickContexts.list"]);
    ops.push(["probe", "minTotalWidth", "f", "preCalculateMinTotalWidth", [R("v1"), R("v2")]]);
    ops.push(["probe", "getMinTotalWidth", "f", "getMinTotalWidth"]);
    ops.push(["call", "f", "preFormat"]);
    ops.push(["probe", "getMinTotalWidth after", "f", "getMinTotalWidth"]);
    for (const n of ["an0", "bn0", "an1", "bn1", "an2", "bn2"]) ops.push(["probe", `${n}.x`, n, "getX"]);
    add("formatter_tick_contexts", "formatter_tests.js TickContext Building (StaveNotes)", ops);
  }
  add("formatter_no_min_width", "formatter_tests.js getMinTotalWidth before preCalculateMinTotalWidth throws", [
    ["new", "f", "Formatter"],
    ["probe", "w", "f", "getMinTotalWidth"],
  ]);
  {
    // formatter_tests.js StaveNote Formatting (EasyScore notes, two voices on one stave).
    const ops = [["new", "stave", "Stave", 0, 40, 490]];
    ops.push(...esn("a0", ["cb4", "e#4", "a4"], "2", { stem: "down", stave: "stave" }), ...esn("a1", ["d4", "e4", "f4"], "4", { stem: "down", stave: "stave" }),
      ...esn("a2", ["cn4", "f#4", "a4"], "4", { stem: "down", stave: "stave" }));
    ops.push(...esn("b0", ["cb5", "e#5", "a5"], "2", { stem: "up", stave: "stave" }), ...esn("b1", ["d5", "e5", "f5"], "4", { stem: "up", stave: "stave" }),
      ...esn("b2", ["cn5", "f#5", "a5"], "4", { stem: "up", stave: "stave" }));
    ops.push(...voiceOf("v1", ["a0", "a1", "a2"]), ...voiceOf("v2", ["b0", "b1", "b2"]));
    ops.push(["new", "f", "Formatter"], ["call", "f", "joinVoices", [R("v1"), R("v2")]], ["call", "f", "format", [R("v1"), R("v2")]]);
    ops.push(...drawStave("stave"), ["call", "v1", "draw", ctx], ["call", "v2", "draw", ctx]);
    for (const n of ["a0", "a1", "a2"]) ops.push(["call", "VF.Note", "plotMetrics", ctx, R(n), 180]);
    for (const n of ["b0", "b1", "b2"]) ops.push(["call", "VF.Note", "plotMetrics", ctx, R(n), 15]);
    for (const n of ["a0", "b0", "a2", "b2"]) ops.push(...probeNote(n));
    add("formatter_stavenotes", "formatter_tests.js StaveNote Formatting", ops, { width: 500, height: 250 });
  }
  {
    const ops = [];
    let y = 30;
    for (const width of [0, 300, 400]) {
      const s = `stave${width}`;
      const p = `w${width}`;
      ops.push(["new", s, "Stave", 0, y, 410], ["call", s, "addTrebleGlyph"]);
      ops.push(...esn(`${p}a0`, ["cbb4", "en4", "a4"], "2", { stem: "down", stave: s }), ...esn(`${p}a1`, ["d4", "e4", "f4"], "8", { stem: "down", stave: s }),
        ...esn(`${p}a2`, ["d4", "f4", "a4"], "8", { stem: "down", stave: s }), ...esn(`${p}a3`, ["cn4", "f#4", "a4"], "4", { stem: "down", stave: s }));
      ops.push(...esn(`${p}b0`, ["bb4", "e#5", "a5"], "4", { stem: "up", stave: s }), ...esn(`${p}b1`, ["d5", "e5", "f5"], "2", { stem: "up", stave: s }),
        ...esn(`${p}b2`, ["c##5", "fb5", "a5"], "4", { stem: "up", stave: s }));
      ops.push(...voiceOf(`${p}v1`, [0, 1, 2, 3].map((i) => `${p}a${i}`)), ...voiceOf(`${p}v2`, [0, 1, 2].map((i) => `${p}b${i}`)));
      ops.push(["new", `${p}f`, "Formatter"], ["call", `${p}f`, "joinVoices", [R(`${p}v1`), R(`${p}v2`)]]);
      ops.push(["call", `${p}f`, "format", [R(`${p}v1`), R(`${p}v2`)], width]);
      for (let i = 0; i < 4; i++) ops.push(["call", "VF.Note", "plotMetrics", ctx, R(`${p}a${i}`), y + 140]);
      for (let i = 0; i < 3; i++) ops.push(["call", "VF.Note", "plotMetrics", ctx, R(`${p}b${i}`), y - 20]);
      ops.push(["probe", `${p} minTotalWidth`, `${p}f`, "getMinTotalWidth"], ["probe", `${p} cost`, `${p}f`, ".totalCost"]);
      ops.push(["probe", `${p} gaps`, `${p}f`, ".contextGaps.gaps"]);
      for (let i = 0; i < 4; i++) ops.push(["probe", `${p}a${i}.fm`, `${p}a${i}`, "getFormatterMetrics"]);
      y += 210;
    }
    for (const width of [0, 300, 400]) ops.push(...drawStave(`stave${width}`), ["call", `w${width}v1`, "draw", ctx], ["call", `w${width}v2`, "draw", ctx]);
    add("formatter_justify", "formatter_tests.js StaveNote Justification", ops, { width: 420, height: 580 });
  }
  for (const [name, justify, iterations] of [["no_justification", false, 0], ["justified", true, 0], ["justified_6_iterations", true, 6]]) {
    // formatter_tests.js Multiple Staves, without beams and the connector.
    const ops = [];
    const staves = [["s11", 20, (s) => [["call", s, "addTrebleGlyph"]]], ["s21", 130, (s) => [["call", s, "addTrebleGlyph"]]],
      ["s31", 250, (s) => [["call", s, "addClef", "bass"]]]];
    for (const [s, y, extra] of staves) ops.push(["new", s, "Stave", 0, y, 275], ...extra(s), ["call", s, "addTimeSignature", "6/8"]);
    const m1 = [["f4", "4"], ["d4", "8"], ["g4", "4"], ["eb4", "8"]];
    const m2 = [["d4", "8"], ["d4", "8"], ["d4", "8"], ["d4", "8"], ["eb4", "8"], ["eb4", "8"]];
    const m3 = [["a5", "8"], ["a5", "8"], ["a5", "8"], ["a5", "8"], ["a5", "8"], ["a5", "8"]];
    const mkVoice = (v, stave, notes, opts = {}) => {
      notes.forEach(([k, d], i) => ops.push(...esn(`${v}n${i}`, [k], d, { ...opts, stave })));
      ops.push(...voiceOf(v, notes.map((_, i) => `${v}n${i}`), "6/8"));
    };
    mkVoice("v11", "s11", m1);
    mkVoice("v21", "s21", m2);
    mkVoice("v31", "s31", m3, { stem: "down" });
    ops.push(["new", "f1", "Formatter"], ["call", "f1", "joinVoices", [R("v11")]], ["call", "f1", "joinVoices", [R("v21")]], ["call", "f1", "joinVoices", [R("v31")]]);
    if (justify) ops.push(["call", "f1", "formatToStave", [R("v11"), R("v21"), R("v31")], R("s11")]);
    else ops.push(["call", "f1", "format", [R("v11"), R("v21"), R("v31")], 0]);
    for (let i = 0; i < iterations; i++) ops.push(["call", "f1", "tune"]);
    ops.push(["probe", "f1 loss", "f1", ".lossHistory"]);
    for (const [s, y] of [["s12", 20], ["s22", 130], ["s32", 250]]) ops.push(["new", s, "Stave", 275, y, 275]);
    const m12 = [[["ab4"], "4"], [["bb4"], "8"], [["cb5", "eb5"], "4", "down"], [["d5"], "8", "down"]];
    m12.forEach(([k, d, st], i) => ops.push(...esn(`v12n${i}`, k, d, { stem: st, stave: "s12" })));
    ops.push(...voiceOf("v12", m12.map((_, i) => `v12n${i}`), "6/8"));
    ops.push(...esn("v22n0", ["eb4", "ab4"], "4", { stem: "up", dots: 1, stave: "s22" }), ...esn("v22n1", ["c4", "eb4", "ab4"], "4", { stem: "up", stave: "s22" }),
      ...esn("v22n2", ["db5"], "8", { stem: "up", stave: "s22" }));
    ops.push(...voiceOf("v22", ["v22n0", "v22n1", "v22n2"], "6/8"));
    mkVoice("v32", "s32", m3, { stem: "down" });
    ops.push(["new", "f2", "Formatter"], ["call", "f2", "joinVoices", [R("v12")]], ["call", "f2", "joinVoices", [R("v22")]], ["call", "f2", "joinVoices", [R("v32")]]);
    if (justify) ops.push(["call", "f2", "formatToStave", [R("v12"), R("v22"), R("v32")], R("s12")]);
    else ops.push(["call", "f2", "format", [R("v12"), R("v22"), R("v32")], 0]);
    for (let i = 0; i < iterations; i++) ops.push(["call", "f2", "tune"]);
    for (const s of ["s11", "s21", "s31", "s12", "s22", "s32"]) ops.push(...drawStave(s));
    for (const v of ["v11", "v21", "v31", "v12", "v22", "v32"]) ops.push(["call", v, "draw", ctx]);
    ops.push(["probe", "f2 loss", "f2", ".lossHistory"], ["probe", "f2 gaps", "f2", ".contextGaps.total"]);
    add(`formatter_multistaves_${name}`, `formatter_tests.js Multiple Staves - ${name} (no beams, no connector)`, ops, { width: 600, height: 400 });
  }
  {
    // FormatAndDraw and preCalculateMinTotalWidth.
    const ops = [["new", "stave", "Stave", 10, 10, 400], ["call", "stave", "addClef", "treble"], ...drawStave("stave")];
    const specs = [[["c/4", "e/4"], "8"], [["d/4"], "8"], [["b/4"], "qr"], [["c/5", "e/5", "g/5"], "h"], [["f#/4"], "4"]];
    specs.forEach(([keys, d], i) => ops.push(["new", `n${i}`, "StaveNote", { keys, duration: d }]));
    ops.push(["call", "n4", "addAccidental", 0, NEW("Accidental", "#")]);
    ops.push(["let", "bb", "VF.Formatter", "FormatAndDraw", ctx, R("stave"), specs.map((_, i) => R(`n${i}`)), { align_rests: true }]);
    ops.push(["probe", "bb.x", "bb", "getX"], ["probe", "bb.y", "bb", "getY"], ["probe", "bb.w", "bb", "getW"], ["probe", "bb.h", "bb", "getH"]);
    specs.forEach((_, i) => ops.push(["probe", `n${i}.keyProps`, `n${i}`, "getKeyProps"], ["probe", `n${i}.absX`, `n${i}`, "getAbsoluteX"]));
    add("formatter_format_and_draw", "Formatter.FormatAndDraw with align_rests", ops, { width: 450, height: 150 });
  }

  // ------------------------------------------------------------------ ghostnote_tests.js
  {
    const ops = [["new", "stave", "Stave", 10, 10, 540]];
    const v1 = [["f#5", "4"], ["f5", "4"], ["db5", "4"], ["c5", "4"], ["c5", "8"], ["d5", "8"], ["fn5", "8"], ["e5", "8"], ["d5", "8"], ["c5", "8"]];
    v1.forEach(([k, d], i) => ops.push(...esn(`a${i}`, [k], d, { stem: "up", stave: "stave" })));
    ops.push(...voiceOf("v1", v1.map((_, i) => `a${i}`), "7/4"));
    ops.push(["new", "g0", "GhostNote", { duration: "2" }], ["call", "g0", "setStave", R("stave")]);
    ops.push(["new", "b0", "StaveNote", { keys: ["f/4"], stem_direction: -1, duration: "4" }], ["call", "b0", "setStave", R("stave")]);
    ops.push(["new", "g1", "GhostNote", { duration: "4" }], ["call", "g1", "setStave", R("stave")]);
    ops.push(["new", "b1", "StaveNote", { keys: ["e/4"], stem_direction: -1, duration: "4" }], ["call", "b1", "setStave", R("stave")]);
    ops.push(["new", "g2", "GhostNote", { duration: "8" }], ["call", "g2", "setStave", R("stave")]);
    ops.push(["new", "b2", "StaveNote", { keys: ["d/4"], stem_direction: -1, duration: "8" }], ["call", "b2", "setStave", R("stave")]);
    ops.push(["call", "b2", "addAccidental", 0, NEW("Accidental", "##")]);
    ops.push(["new", "b3", "StaveNote", { keys: ["c/4"], stem_direction: -1, duration: "8" }], ["call", "b3", "setStave", R("stave")]);
    ops.push(["new", "b4", "StaveNote", { keys: ["c/4"], stem_direction: -1, duration: "8" }], ["call", "b4", "setStave", R("stave")]);
    ops.push(...voiceOf("v2", ["g0", "b0", "g1", "b1", "g2", "b2", "b3", "b4"], "7/4"));
    ops.push(["new", "f", "Formatter"], ["call", "f", "joinVoices", [R("v1"), R("v2")]], ["call", "f", "formatToStave", [R("v1"), R("v2")], R("stave")]);
    ops.push(...drawStave("stave"), ["call", "v1", "draw", ctx], ["call", "v2", "draw", ctx]);
    ops.push(["probe", "g1.x", "g1", "getX"], ["probe", "g1.metrics", "g1", "getMetrics"], ["probe", "g1.bb", "g1", "getBoundingBox"]);
    add("ghostnote_basic", "ghostnote_tests.js GhostNote Basic (no beams)", ops, { width: 550, height: 200 });
  }
  {
    const ops = [["new", "stave", "Stave", 10, 10, 540]];
    const g = (n, d) => [["new", n, "GhostNote", { duration: d }], ["call", n, "setStave", R("stave")]];
    const s = (n, d, k, dir, acc) => [["new", n, "StaveNote", { duration: d, keys: [k], stem_direction: dir }], ["call", n, "setStave", R("stave")],
      ...(acc ? [["call", n, "addAccidental", 0, NEW("Accidental", acc)]] : [])];
    ops.push(...g("a0", "4d"), ...s("a1", "8", "f/5", 1, "bb"), ...s("a2", "4", "d/5", 1), ...s("a3", "8", "c/5", 1), ...s("a4", "16", "c/5", 1, "#"),
      ...s("a5", "16", "d/5", 1), ...g("a6", "2dd"), ...s("a7", "8", "f/5", 1, "n"));
    ops.push(...s("b0", "4", "f/4", -1, "#"), ...s("b1", "8", "e/4", -1), ...s("b2", "8", "d/4", -1), ...g("b3", "4dd"), ...s("b4", "16", "c/4", -1, "b"),
      ...s("b5", "2", "c/4", -1, "#"), ...s("b6", "4", "d/4", -1), ...s("b7", "8", "f/4", -1, "n"), ...s("b8", "8", "e/4", -1));
    ops.push(...voiceOf("v1", [0, 1, 2, 3, 4, 5, 6, 7].map((i) => `a${i}`), "8/4"), ...voiceOf("v2", [0, 1, 2, 3, 4, 5, 6, 7, 8].map((i) => `b${i}`), "8/4"));
    ops.push(["new", "f", "Formatter"], ["call", "f", "joinVoices", [R("v1"), R("v2")]], ["call", "f", "formatToStave", [R("v1"), R("v2")], R("stave")]);
    ops.push(...drawStave("stave"), ["call", "v1", "draw", ctx], ["call", "v2", "draw", ctx]);
    add("ghostnote_dotted", "ghostnote_tests.js GhostNote Dotted (no beams)", ops, { width: 550, height: 200 });
  }

  // ------------------------------------------------------------------ gracenote: the note alone
  add("gracenote_alone", "gracenote.js: grace notes positioned and drawn like stave notes (no GraceNoteGroup)", [
    ["new", "stave", "Stave", 10, 10, 300],
    ...drawStave("stave"),
    ...["8", "16", "4"].flatMap((d, i) => [
      ...showNoteGrace(`g${i}`, { keys: ["e/5"], duration: d, slash: i === 0, stem_direction: i === 2 ? -1 : 1 }, "stave", 40 + i * 50),
      ["probe", `g${i}.stemExt`, `g${i}`, "getStemExtension"],
      ["probe", `g${i}.cat`, `g${i}`, "getCategory"],
      ["probe", `g${i}.width`, `g${i}`, "getWidth"],
    ]),
  ], { width: 350, height: 150 });
  function showNoteGrace(n, struct, stave, x) {
    const tc = fresh("tc");
    return [
      ["new", n, "GraceNote", struct],
      ["call", n, "setStave", R(stave)],
      ["call", n, "addDotToAll"],
      ["new", `${n}mc`, "ModifierContext"],
      ["call", n, "addToModifierContext", R(`${n}mc`)],
      ["new", tc, "TickContext"],
      ["call", tc, "addTickable", R(n)],
      ["call", tc, "preFormat"],
      ["call", tc, "setX", x],
      ["call", n, "setContext", ctx],
      ["call", n, "draw"],
    ];
  }

  // ------------------------------------------------------------------ rests_tests.js (no beams/tuplets)
  {
    const ops = [["new", "stave", "Stave", 10, 30, 650], ["call", "stave", "addClef", "treble"], ["call", "stave", "addTimeSignature", "4/4"], ...drawStave("stave")];
    const specs = [
      [["b/4"], "1r"], [["b/4"], "2r"], [["b/4"], "4r"], [["b/4"], "8r"], [["b/4"], "16r"], [["b/4"], "32r"], [["b/4"], "64r"], [["b/4"], "128r"],
      [["r/4"], "1r"], [["r/4"], "2r"], [["e/6"], "2r"], [["c/3"], "1r"], [["b/4"], "4dr"], [["b/4"], "8ddr"],
    ];
    specs.forEach(([keys, d], i) => {
      ops.push(["new", `n${i}`, "StaveNote", { keys, duration: d }]);
      if (d.includes("d")) ops.push(["call", `n${i}`, "addDotToAll"]);
    });
    ops.push(["new", "voice", "Voice", K("TIME4_4")], ["call", "voice", "setStrict", false], ["call", "voice", "addTickables", specs.map((_, i) => R(`n${i}`))]);
    ops.push(["new", "f", "Formatter"], ["call", "f", "joinVoices", [R("voice")]], ["call", "f", "formatToStave", [R("voice")], R("stave"), { align_rests: true, stave: R("stave") }]);
    ops.push(["call", "voice", "draw", ctx, R("stave")]);
    specs.forEach((_, i) => ops.push(["probe", `n${i}.bb`, `n${i}`, "getKeyProps"], ["let", `bb${i}`, `n${i}`, "getBoundingBox"], ["probe", `n${i}.bby`, `bb${i}`, "getY"], ["probe", `n${i}.bbh`, `bb${i}`, "getH"]));
    add("rests_basic", "rests_tests.js rests of every duration, ledger-lined rests, dotted rests", ops, { width: 700, height: 160 });
  }
  {
    // rests_tests.js Rests - Align with notes: rests among chords, AlignRestsToNotes with alignAllNotes.
    const ops = [["new", "stave", "Stave", 10, 30, 650], ["call", "stave", "addClef", "treble"], ...drawStave("stave")];
    const specs = [[["f/4", "a/4"], "8"], [["b/4"], "8r"], [["e/5", "g/5"], "8"], [["b/4"], "8r"], [["b/4"], "8r"], [["c/4", "e/4"], "8"],
      [["b/4"], "qr"], [["g/5"], "8"]];
    specs.forEach(([keys, d], i) => ops.push(["new", `n${i}`, "StaveNote", { keys, duration: d }]));
    ops.push(["call", "VF.Formatter", "AlignRestsToNotes", specs.map((_, i) => R(`n${i}`)), true]);
    specs.forEach((_, i) => ops.push(["probe", `n${i}.line`, `n${i}`, "getKeyLine", 0]));
    ops.push(["call", "VF.Formatter", "FormatAndDraw", ctx, R("stave"), specs.map((_, i) => R(`n${i}`))]);
    add("rests_align_all", "rests_tests.js / formatter.js AlignRestsToNotes with alignAllNotes", ops, { width: 700, height: 160 });
  }

  {
    // Two-voice collisions in StaveNote.format: ledger-lined rests ('rhl'/'rwl' glyphs), rests
    // shifted against notes, flags dropped and stems flipped between voices, staggered heads.
    const ops = [];
    const cfgs = [
      [[["e/6", "hr", 1], ["c/5", "h", 1]], [["c/3", "wr", -1]]],
      [[["b/4", "qr", 1], ["d/5", "q", 1], ["b/4", "hr", 1]], [["b/4", "q", -1], ["b/4", "qr", -1], ["f/4", "h", -1]]],
      [[["g/4", "8", 1], ["a/4", "8", 1], ["c/5", "4", 1], ["g/4", "h", 1]], [["g/4", "8", 1], ["f/4", "8", 1], ["c/5", "4", -1], ["g/4", "h", -1]]],
      [[["e/5", "h", 1], ["f/5", "2", 1]], [["e/5", "w", -1]]],
    ];
    cfgs.forEach(([va, vb], c) => {
      const st = `st${c}`;
      ops.push(["new", st, "Stave", 10, 10 + c * 110, 300], ["call", st, "addClef", "treble"]);
      const mk = (v, notes) => {
        notes.forEach(([k, d, dir], i) => ops.push(["new", `${v}${i}`, "StaveNote", { keys: [k], duration: d, stem_direction: dir }],
          ["set", `${v}${i}`, "stagger_same_whole_notes", c === 3], ["call", `${v}${i}`, "setStave", R(st)]));
        ops.push(["new", v, "Voice", K("TIME4_4")], ["call", v, "setMode", K("Voice.Mode.SOFT")],
          ["call", v, "addTickables", notes.map((_, i) => R(`${v}${i}`))]);
      };
      mk(`a${c}_`, va);
      mk(`b${c}_`, vb);
      ops.push(["new", `f${c}`, "Formatter"], ["call", `f${c}`, "joinVoices", [R(`a${c}_`), R(`b${c}_`)]],
        ["call", `f${c}`, "formatToStave", [R(`a${c}_`), R(`b${c}_`)], R(st)]);
      ops.push(...drawStave(st), ["call", `a${c}_`, "draw", ctx, R(st)], ["call", `b${c}_`, "draw", ctx, R(st)]);
      for (const v of [`a${c}_`, `b${c}_`]) {
        (v.startsWith("a") ? va : vb).forEach((_, i) => ops.push(["probe", `${v}${i}.line`, `${v}${i}`, "getKeyLine", 0],
          ["probe", `${v}${i}.xs`, `${v}${i}`, "getXShift"], ["probe", `${v}${i}.flag`, `${v}${i}`, ".renderFlag"], ["probe", `${v}${i}.dir`, `${v}${i}`, "getStemDirection"]));
      }
    });
    add("stavenote_two_voice_collisions", "stavenote.js format: two-voice rests, ledger rests, flags, stems, stagger", ops, { width: 350, height: 460 });
  }

  // ------------------------------------------------------------------ threevoice / percussion (no beams)
  {
    // threevoice_tests.js: three voices on one stave, rests and stems.
    for (const [name, v1, v2, v3] of [
      ["notes", [["e/5", "4"], ["e/5", "4"], ["e/5", "2"]], [["c/5", "4"], ["c/5", "4"], ["c/5", "2"]], [["a/4", "4"], ["a/4", "4"], ["a/4", "2"]]],
      ["rests", [["b/4", "4r"], ["e/5", "4"], ["b/4", "2r"]], [["b/4", "4r"], ["b/4", "4r"], ["c/5", "2"]], [["b/4", "4r"], ["a/4", "4"], ["b/4", "2r"]]],
      ["mixed", [["d/5", "4"], ["b/4", "4r"], ["f/5", "2"]], [["b/4", "4r"], ["g/4", "4"], ["b/4", "2r"]], [["c/4", "4"], ["b/4", "4r"], ["e/4", "2"]]],
    ]) {
      const ops = [["new", "stave", "Stave", 10, 20, 500], ["call", "stave", "addClef", "treble"], ["call", "stave", "addTimeSignature", "4/4"]];
      [[v1, 1], [v2, 1], [v3, -1]].forEach(([notes, dir], v) => {
        notes.forEach(([k, d], i) => ops.push(["new", `v${v}n${i}`, "StaveNote", { keys: [k], duration: d, stem_direction: dir }], ["call", `v${v}n${i}`, "setStave", R("stave")]));
        ops.push(...voiceOf(`v${v}`, notes.map((_, i) => `v${v}n${i}`), K("TIME4_4")));
      });
      ops.push(["call", "v0n0", "addAccidental", 0, NEW("Accidental", "#")]);
      ops.push(["new", "f", "Formatter"], ["call", "f", "joinVoices", [R("v0"), R("v1"), R("v2")]], ["call", "f", "formatToStave", [R("v0"), R("v1"), R("v2")], R("stave")]);
      ops.push(...drawStave("stave"));
      for (let v = 0; v < 3; v++) ops.push(["call", `v${v}`, "draw", ctx]);
      for (let v = 0; v < 3; v++) for (let i = 0; i < 3; i++) ops.push(["probe", `v${v}n${i}.xs`, `v${v}n${i}`, "getXShift"], ["probe", `v${v}n${i}.line`, `v${v}n${i}`, "getKeyLine", 0]);
      add(`threevoice_${name}`, `threevoice_tests.js three voices (${name}, no beams)`, ops, { width: 600, height: 200 });
    }
  }
  {
    // percussion_tests.js: percussion clef, x noteheads, two voices.
    const ops = [["new", "stave", "Stave", 10, 10, 420], ["call", "stave", "addClef", "percussion"]];
    const up = [["g/5/x2", "8"], ["g/5/x2", "8"], ["g/5/x2", "8"], ["g/5/x2", "8"], ["g/5/x2", "8"], ["a/5/x3", "8"], ["g/5/x2", "4"]];
    const down = [["f/4", "4"], ["d/4/x2", "8"], ["c/5", "8"], ["f/4", "4"], ["c/5", "4"]];
    up.forEach(([k, d], i) => ops.push(["new", `u${i}`, "StaveNote", { keys: [k], duration: d, stem_direction: 1 }], ["call", `u${i}`, "setStave", R("stave")]));
    down.forEach(([k, d], i) => ops.push(["new", `d${i}`, "StaveNote", { keys: [k], duration: d, stem_direction: -1 }], ["call", `d${i}`, "setStave", R("stave")]));
    ops.push(...voiceOf("vu", up.map((_, i) => `u${i}`), K("TIME4_4")), ...voiceOf("vd", down.map((_, i) => `d${i}`), K("TIME4_4")));
    ops.push(["new", "f", "Formatter"], ["call", "f", "joinVoices", [R("vu"), R("vd")]], ["call", "f", "formatToStave", [R("vu"), R("vd")], R("stave")]);
    ops.push(...drawStave("stave"), ["call", "vu", "draw", ctx], ["call", "vd", "draw", ctx]);
    ops.push(["probe", "d1.keyProps", "d1", "getKeyProps"], ["probe", "u5.headBounds", "u5", "getNoteHeadBounds"]);
    add("percussion_basic", "percussion_tests.js Percussion Basic (no beams)", ops, { width: 500, height: 120 });
  }

  // ------------------------------------------------------------------ stave / clef / barline tests that draw notes
  {
    // stave_tests.js Multiple Stave Barline Test: notes on a stave with a mid-measure barline style.
    const ops = [["new", "s1", "Stave", 10, 50, 200], ["call", "s1", "setBegBarType", K("Barline.type.REPEAT_BEGIN")],
      ["call", "s1", "setEndBarType", K("Barline.type.SINGLE")], ["call", "s1", "addClef", "treble"], ["call", "s1", "addKeySignature", "A"],
      ["call", "s1", "addTimeSignature", "4/4"],
      ["new", "s2", "Stave", 210, 50, 200], ["call", "s2", "setEndBarType", K("Barline.type.REPEAT_END")], ...drawStave("s1"), ...drawStave("s2")];
    const n1 = [["c/4", "q"], ["d/4", "q"], ["b/4", "qr"], ["c/4", "q"]];
    const n2 = [["c/5", "q"], ["d/5", "q"], ["b/4", "qr"], ["c/5", "q"]];
    n1.forEach(([k, d], i) => ops.push(["new", `a${i}`, "StaveNote", { keys: [k], duration: d }]));
    n2.forEach(([k, d], i) => ops.push(["new", `b${i}`, "StaveNote", { keys: [k], duration: d }]));
    ops.push(["call", "VF.Formatter", "FormatAndDraw", ctx, R("s1"), n1.map((_, i) => R(`a${i}`))]);
    ops.push(["call", "VF.Formatter", "FormatAndDraw", ctx, R("s2"), n2.map((_, i) => R(`b${i}`))]);
    add("stave_barlines_with_notes", "stave_tests.js Multiple Stave Barline Test (notes part)", ops, { width: 550, height: 200 });
  }
  {
    // clef_tests.js Clef Test with notes: a note after each clef via FormatAndDraw.
    const ops = [["new", "stave", "Stave", 10, 10, 750], ["call", "stave", "addClef", "treble"], ...drawStave("stave")];
    const clefs = ["treble", "bass", "alto", "tenor", "percussion", "soprano", "mezzo-soprano", "baritone-c", "baritone-f", "subbass", "french"];
    clefs.forEach((c, i) => ops.push(["new", `n${i}`, "StaveNote", { keys: ["c/4", "e/4", "g/4"], duration: "q", clef: c, auto_stem: true }]));
    ops.push(["call", "VF.Formatter", "FormatAndDraw", ctx, R("stave"), clefs.map((_, i) => R(`n${i}`))]);
    clefs.forEach((c, i) => ops.push(["probe", `${c} lines`, `n${i}`, "getKeyProps"], ["probe", `${c} stem`, `n${i}`, "getStemDirection"]));
    add("clef_notes", "clef_tests.js notes in every clef (auto stem)", ops, { width: 800, height: 120 });
  }

  // ------------------------------------------------------------------ OSMD-shaped cases
  {
    // VexFlowConverter.StaveNote + VexFlowMeasure: two staves (treble + bass), soft voices,
    // auto_stem notes with clef, octave-shifted clef, stagger_same_whole_notes, styles; one
    // Formatter per vertical measure: joinVoices per staff, preCalculateMinTotalWidth,
    // formatToStave(allVoices, stave), then each stave draws its voices.
    const ops = [];
    for (const [s, y, clef] of [["sT", 20, "treble"], ["sB", 120, "bass"]]) {
      ops.push(["new", s, "Stave", 10, y, 400], ["call", s, "addClef", clef], ["call", s, "addKeySignature", "D"], ["call", s, "addTimeSignature", "3/4"]);
    }
    ops.push(["call", "sT", "formatBegModifiers", [R("sT"), R("sB")]]);
    const t = (n, struct) => [["new", n, "StaveNote", { auto_stem: true, ...struct }], ["set", n, "stagger_same_whole_notes", false]];
    ops.push(...t("t0", { clef: "treble", keys: ["f#/5", "a/5"], duration: "q" }), ["call", "t0", "addAccidental", 0, NEW("Accidental", "#")]);
    ops.push(...t("t1", { clef: "treble", keys: ["g/4"], duration: "8" }), ["call", "t1", "addDotToAll"]);
    ops.push(...t("t2", { clef: "treble", keys: ["a/4"], duration: "16" }), ["call", "t2", "addAccidental", 0, NEW("Accidental", "n")]);
    ops.push(...t("t3", { clef: "treble", keys: ["b/4"], duration: "qr" }));
    ops.push(["set", "t0", "paddingRight", 12]);
    ops.push(["call", "t0", "setStemStyle", { fillStyle: "#00f", strokeStyle: "#00f" }]);
    ops.push(["call", "t1", "setFlagStyle", { fillStyle: "#00f", strokeStyle: "#00f" }]);
    ops.push(["call", "t0", "setLedgerLineStyle", { fillStyle: "#000000", strokeStyle: "#000000", lineWidth: 1 }]);
    ops.push(["call", "t0", "setKeyStyle", 1, { fillStyle: "#f00", strokeStyle: "#f00" }]);
    // second treble voice
    ops.push(...t("u0", { clef: "treble", keys: ["d/4"], duration: "h" }), ...t("u1", { clef: "treble", keys: ["e/4"], duration: "q" }));
    ops.push(["call", "u0", "setStemDirection", -1], ["call", "u1", "setStemDirection", -1]);
    // bass: octave-shifted (clef bass, octave_shift) and a whole-measure rest centered
    ops.push(...t("b0", { clef: "bass", keys: ["d/4", "a/4"], duration: "h", octave_shift: 1 }), ...t("b1", { clef: "bass", keys: ["f#/2"], duration: "q" }));
    ops.push(["call", "b1", "addAccidental", 0, NEW("Accidental", "#")]);
    ops.push(...t("c0", { clef: "bass", keys: ["d/3"], duration: "hdr", align_center: true }));
    ops.push(["call", "c0", "addDotToAll"]);
    const voice = (v, notes) => [["new", v, "Voice", { num_beats: 3, beat_value: 4, resolution: K("RESOLUTION") }], ["call", v, "setMode", K("Voice.Mode.SOFT")],
      ["call", v, "addTickables", notes.map(R)]];
    ops.push(...voice("vT1", ["t0", "t1", "t2", "t3"]), ...voice("vT2", ["u0", "u1"]), ...voice("vB1", ["b0", "b1"]), ...voice("vB2", ["c0"]));
    ops.push(["new", "f", "Formatter"], ["call", "f", "joinVoices", [R("vT1"), R("vT2")]], ["call", "f", "joinVoices", [R("vB1"), R("vB2")]]);
    ops.push(["probe", "minTotalWidth", "f", "preCalculateMinTotalWidth", [R("vT1"), R("vT2"), R("vB1"), R("vB2")]]);
    ops.push(["call", "f", "formatToStave", [R("vT1"), R("vT2"), R("vB1"), R("vB2")], R("sT"), { align_rests: true, context: U }]);
    ops.push(...drawStave("sT"), ["call", "vT1", "draw", ctx, R("sT")], ["call", "vT2", "draw", ctx, R("sT")]);
    ops.push(...drawStave("sB"), ["call", "vB1", "draw", ctx, R("sB")], ["call", "vB2", "draw", ctx, R("sB")]);
    for (const n of ["t0", "t1", "t2", "t3", "u0", "u1", "b0", "b1", "c0"]) {
      ops.push(["probe", `${n}.absX`, n, "getAbsoluteX"], ["probe", `${n}.ys`, n, "getYs"]);
      ops.push(["let", `${n}bb`, n, "getBoundingBox"], ["probe", `${n}.bbx`, `${n}bb`, "getX"], ["probe", `${n}.bby`, `${n}bb`, "getY"],
        ["probe", `${n}.bbw`, `${n}bb`, "getW"], ["probe", `${n}.bbh`, `${n}bb`, "getH"]);
      ops.push(["probe", `${n}.tcx`, n, "getX"]);
    }
    for (const n of ["t0", "u0", "b0", "b1"]) ops.push(["probe", `${n}.heads`, n, "getNoteHeadBounds"], ["probe", `${n}.stem`, n, "getStemExtents"]);
    add("osmd_measure", "OSMD-shaped: VexFlowConverter notes, soft voices, shared Formatter across two staves", ops, { width: 450, height: 230 });
  }
  {
    // OSMD: slash noteheads (note_heads[n].note_type = "s"), ledger lines, ghost notes, glyph_code.
    const ops = [["new", "stave", "Stave", 10, 20, 350], ["call", "stave", "addClef", "treble"]];
    ops.push(["new", "a", "StaveNote", { auto_stem: true, clef: "treble", keys: ["c/4", "e/4"], duration: "q" }]);
    ops.push(["set", "a", "note_heads.1.note_type", "s"]);
    ops.push(["call", "a", "setStemDirection", 1]);
    ops.push(["new", "b", "StaveNote", { auto_stem: true, clef: "treble", keys: ["a/5", "c/6"], duration: "8" }]);
    ops.push(["set", "b", "x_shift", 3]);
    ops.push(["new", "g", "GhostNote", { duration: "4" }]);
    ops.push(["new", "c", "StaveNote", { auto_stem: true, clef: "treble", keys: ["g/3"], duration: "8" }]);
    ops.push(["call", "c", "setLedgerLineStyle", { fillStyle: "#999", strokeStyle: "#999", lineWidth: 2 }]);
    ops.push(["new", "voice", "Voice", { num_beats: 3, beat_value: 4, resolution: K("RESOLUTION") }], ["call", "voice", "setMode", K("Voice.Mode.SOFT")]);
    ops.push(["call", "voice", "addTickables", [R("a"), R("b"), R("g"), R("c")]]);
    ops.push(["new", "f", "Formatter"], ["call", "f", "joinVoices", [R("voice")]], ["call", "f", "formatToStave", [R("voice")], R("stave")]);
    ops.push(...drawStave("stave"), ["call", "voice", "draw", ctx, R("stave")]);
    for (const n of ["a", "b", "c"]) ops.push(["probe", `${n}.heads`, n, "getNoteHeadBounds"], ["probe", `${n}.stemX`, n, "getStemX"], ["probe", `${n}.tieR`, n, "getTieRightX"], ["probe", `${n}.tieL`, n, "getTieLeftX"]);
    ops.push(["probe", "g.absX", "g", "getAbsoluteX"]);
    add("osmd_noteheads", "OSMD-shaped: slash note_type, x_shift, ghost note, ledger line style", ops, { width: 400, height: 150 });
  }
}
