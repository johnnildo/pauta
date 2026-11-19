// Golden cases for grace note groups, note sub-groups, clef notes, tab notes, bends and
// vibratos (gracenotegroup, notesubgroup, clefnote, tabnote, bend, vibrato), adapted from
// VexFlow's gracenote_tests.js, notesubgroup_tests.js, clef_tests.js, tabnote_tests.js,
// bend_tests.js, vibrato_tests.js, style_tests.js, accidental_tests.js, formatter_tests.js and
// OSMD's call patterns. Factory tests are rewritten with plain constructors; what needs beams
// or ties (beamed grace notes, slurs) is in gracetab_pending.mjs; BarNote and TimeSigNote (not
// ported) are left out of the sub-groups.

export function addCases(add, { R, K, NEW, U, ctx }) {
  const drawStave = (s) => [["call", s, "setContext", ctx], ["call", s, "draw"]];
  // `vf.Stave(...)`: spacing_between_lines_px 10, drawn by vf.draw() before the voices.
  const factoryStave = (s, x, y, w) => ["new", s, "Stave", x, y, w, { spacing_between_lines_px: 10 }];
  // `vf.StaveNote(struct)` / `vf.GraceNote(struct)`: on the factory's stave.
  const sn = (n, struct, stave) => [["new", n, "StaveNote", struct], ["call", n, "setStave", R(stave)]];
  const gn = (n, struct, stave) => [["new", n, "GraceNote", struct], ["call", n, "setStave", R(stave)]];
  const cn = (n, type, size, annotation, stave) => [
    ["new", n, "ClefNote", type, size ?? "default", annotation ?? U],
    ["call", n, "setStave", R(stave)],
  ];
  const voice = (v, notes, time = "4/4", strict = true) => [
    ["new", v, "Voice", time],
    ...(strict ? [] : [["call", v, "setStrict", false]]),
    ["call", v, "addTickables", notes.map(R)],
  ];
  const probeNote = (n) => [
    ["probe", `${n}.absX`, n, "getAbsoluteX"],
    ["probe", `${n}.metrics`, n, "getMetrics"],
  ];

  // ------------------------------------------------------------------ gracenote_tests.js
  {
    // "Grace Note Stem" (unbeamed).
    const ops = [factoryStave("stave", 10, 10, 650)];
    const durations = ["8", "16", "32", "64", "128"];
    let k = 0;
    const block = (keys, stem_direction) => {
      const notes = durations.map((d) => {
        const n = `n${k++}`;
        ops.push(...sn(n, { duration: d, stem_direction, keys }, "stave"));
        return n;
      });
      const graces = durations.map((d) => {
        const g = `g${k++}`;
        ops.push(...gn(g, { duration: d, stem_direction, keys }, "stave"));
        return g;
      });
      const grp = `grp${k++}`;
      ops.push(["new", grp, "GraceNoteGroup", graces.map(R)]);
      ops.push(["call", notes[0], "addModifier", 0, R(grp)]);
      return { notes, grp };
    };
    const a = block(["g/4"], 1);
    const b = block(["d/5"], -1);
    ops.push(["new", "voice", "Voice", "4/4"], ["call", "voice", "setStrict", false]);
    ops.push(["call", "voice", "addTickables", a.notes.map(R)], ["call", "voice", "addTickables", b.notes.map(R)]);
    ops.push(["new", "f", "Formatter"], ["call", "f", "joinVoices", [R("voice")]], ["call", "f", "formatToStave", [R("voice")], R("stave")]);
    ops.push(...drawStave("stave"), ["call", "voice", "draw", ctx]);
    for (const g of [a.grp, b.grp]) {
      ops.push(["probe", `${g}.width`, g, "getWidth"], ["probe", `${g}.spacing`, g, "getSpacingFromNextModifier"]);
    }
    ops.push(...probeNote(a.notes[0]), ...probeNote(b.notes[0]));
    add("gracenotegroup_stem", "gracenote_tests.js stem", ops, { width: 700, height: 130 });
  }

  {
    // "Grace Note Basic" without beamNotes(): groups of unbeamed grace notes with accidentals,
    // dots and slashes.
    const ops = [factoryStave("stave", 10, 10, 650)];
    const graces = (p, structs) =>
      structs.map((s, i) => {
        ops.push(...gn(`${p}${i}`, s, "stave"));
        return `${p}${i}`;
      });
    const g0 = graces("ga", [{ keys: ["e/4"], duration: "32" }, { keys: ["f/4"], duration: "32" }, { keys: ["g/4"], duration: "32" },
      { keys: ["a/4"], duration: "32" }]);
    const g1 = graces("gb", [{ keys: ["b/4"], duration: "8", slash: false }]);
    const g2 = graces("gc", [{ keys: ["b/4"], duration: "8", slash: true }]);
    const g3 = graces("gd", [{ keys: ["e/4"], duration: "8" }, { keys: ["f/4"], duration: "16" }, { keys: ["e/4", "g/4"], duration: "8" },
      { keys: ["a/4"], duration: "32" }, { keys: ["b/4"], duration: "32" }]);
    const g4 = graces("ge", [{ keys: ["g/4"], duration: "8" }, { keys: ["g/4"], duration: "16" }, { keys: ["g/4"], duration: "16" }]);
    ops.push(["call", g0[1], "addAccidental", 0, NEW("Accidental", "##")]);
    ops.push(["call", g3[3], "addAccidental", 0, NEW("Accidental", "bb")]);
    ops.push(["call", g4[0], "addDotToAll"]);
    const mains = [
      [{ keys: ["b/4"], duration: "4", auto_stem: true }, g0, null],
      [{ keys: ["c/5"], duration: "4", auto_stem: true }, g1, "#"],
      [{ keys: ["c/5", "d/5"], duration: "4", auto_stem: true }, g2, null],
      [{ keys: ["a/4"], duration: "4", auto_stem: true }, g3, null],
      [{ keys: ["a/4"], duration: "4", auto_stem: true }, g4, null],
    ];
    mains.forEach(([s, g, acc], i) => {
      ops.push(...sn(`n${i}`, s, "stave"));
      if (acc) ops.push(["call", `n${i}`, "addAccidental", 0, NEW("Accidental", acc)]);
      ops.push(["new", `grp${i}`, "GraceNoteGroup", g.map(R)]);
      if (g.length === 1) ops.push(["call", `grp${i}`, "beamNotes"]);
      ops.push(["call", `n${i}`, "addModifier", 0, R(`grp${i}`)]);
    });
    ops.push(...voice("voice", mains.map((_, i) => `n${i}`), "4/4", false));
    ops.push(["new", "f", "Formatter"], ["call", "f", "joinVoices", [R("voice")]], ["call", "f", "formatToStave", [R("voice")], R("stave")]);
    ops.push(...drawStave("stave"), ["call", "voice", "draw", ctx]);
    mains.forEach((_, i) => ops.push(["probe", `grp${i}.width`, `grp${i}`, "getWidth"], ["probe", `grp${i}.spacing`, `grp${i}`, "getSpacingFromNextModifier"]));
    // a group with one grace note gets no beam from beamNotes()
    ops.push(["probe", "gb0.stemExt", "gb0", "getStemExtension"]);
    add("gracenotegroup_basic_unbeamed", "gracenote_tests.js basic, with only single-note beamNotes()", ops, { width: 700, height: 130 });
  }

  {
    // "Grace Notes Multiple Voices" (+ "Multiple Draws") without the beams.
    for (const draws of [1, 2]) {
      const ops = [factoryStave("stave", 10, 10, 450)];
      const up = ["f/5", "f/5", "d/5", "c/5", "c/5", "d/5", "f/5", "e/5"];
      const down = ["f/4", "e/4", "d/4", "c/4", "c/4", "d/4", "f/4", "e/4"];
      up.forEach((k, i) => ops.push(...sn(`a${i}`, { keys: [k], stem_direction: 1, duration: "16" }, "stave")));
      down.forEach((k, i) => ops.push(...sn(`b${i}`, { keys: [k], stem_direction: -1, duration: "16" }, "stave")));
      ops.push(...gn("g1", { keys: ["b/4"], stem_direction: 1, duration: "8", slash: true }, "stave"));
      ops.push(...gn("g2", { keys: ["f/4"], stem_direction: -1, duration: "8", slash: true }, "stave"));
      ops.push(...gn("g30", { keys: ["f/4"], duration: "32", stem_direction: -1 }, "stave"));
      ops.push(...gn("g31", { keys: ["e/4"], duration: "32", stem_direction: -1 }, "stave"));
      ops.push(...gn("g40", { keys: ["f/5"], duration: "32", stem_direction: 1 }, "stave"));
      ops.push(...gn("g41", { keys: ["e/5"], duration: "32", stem_direction: 1 }, "stave"));
      ops.push(...gn("g42", { keys: ["e/5"], duration: "8", stem_direction: 1 }, "stave"));
      ops.push(["call", "g2", "setStemDirection", -1], ["call", "g2", "addAccidental", 0, NEW("Accidental", "#")]);
      ops.push(["call", "a1", "addModifier", 0, NEW("GraceNoteGroup", [R("g40"), R("g41"), R("g42")])]);
      ops.push(["call", "a3", "addModifier", 0, NEW("GraceNoteGroup", [R("g1")])]);
      ops.push(["call", "b1", "addModifier", 0, NEW("GraceNoteGroup", [R("g2")])]);
      ops.push(["call", "b5", "addModifier", 0, NEW("GraceNoteGroup", [R("g30"), R("g31")])]);
      ops.push(...voice("v1", up.map((_, i) => `a${i}`), "4/4", false), ...voice("v2", down.map((_, i) => `b${i}`), "4/4", false));
      ops.push(["new", "f", "Formatter"], ["call", "f", "joinVoices", [R("v1"), R("v2")]],
        ["call", "f", "formatToStave", [R("v1"), R("v2")], R("stave")]);
      for (let d = 0; d < draws; d++) ops.push(...drawStave("stave"), ["call", "v1", "draw", ctx], ["call", "v2", "draw", ctx]);
      ops.push(...probeNote("a1"), ...probeNote("b5"), ["probe", "g40.absX", "g40", "getAbsoluteX"], ["probe", "g31.absX", "g31", "getAbsoluteX"]);
      add(draws === 1 ? "gracenotegroup_multiple_voices" : "gracenotegroup_multiple_draws",
        `gracenote_tests.js multipleVoices${draws === 1 ? "" : "MultipleDraws"} (no beams)`, ops, { width: 450, height: 140 });
    }
  }

  {
    // accidental_tests.js automaticAccidentals0 (without the TimeSigNote): applyAccidentals
    // reaches the grace notes of a group.
    const ops = [factoryStave("stave", 0, 0, 690)];
    const keys = [["c/4", "c/5"], ["c#/4", "c#/5"], ["c#/4", "c#/5"], ["c##/4", "c##/5"], ["c##/4", "c##/5"], ["c/4", "c/5"],
      ["cn/4", "cn/5"], ["cbb/4", "cbb/5"], ["cbb/4", "cbb/5"], ["cb/4", "cb/5"], ["cb/4", "cb/5"], ["c/4", "c/5"]];
    keys.forEach((k, i) => ops.push(...sn(`n${i}`, { keys: k, duration: "4" }, "stave")));
    ops.push(...gn("g0", { keys: ["d#/4"], duration: "16", slash: true }, "stave"));
    ops.push(["new", "grp", "GraceNoteGroup", [R("g0")]], ["call", "grp", "beamNotes"], ["call", "n0", "addModifier", 0, R("grp")]);
    ops.push(["new", "voice", "Voice", "4/4"], ["call", "voice", "setMode", K("Voice.Mode.SOFT")],
      ["call", "voice", "addTickables", keys.map((_, i) => R(`n${i}`))]);
    ops.push(["call", "VF.Accidental", "applyAccidentals", [R("voice")], "C"]);
    ops.push(["new", "f", "Formatter"], ["call", "f", "joinVoices", [R("voice")]], ["call", "f", "formatToStave", [R("voice")], R("stave")]);
    ops.push(...drawStave("stave"), ["call", "voice", "draw", ctx]);
    ops.push(["probe", "g0.mods", "g0", "getModifiers"]);
    add("gracenotegroup_auto_accidentals", "accidental_tests.js automaticAccidentals0 (no TimeSigNote)", ops, { width: 700, height: 200 });
  }

  {
    // VexFlowMeasure: grace notes before a main note in a GraceNoteGroup with `spacing` =
    // GraceNoteGroupXMargin * 10 (divided by 3 for several grace notes), no slur; slash only on
    // the first grace note; auto-stemmed notes on a treble stave; OSMD's format calls.
    const ops = [];
    ops.push(["new", "stave", "Stave", 10, 20, 400], ["call", "stave", "addClef", "treble"], ["call", "stave", "addTimeSignature", "4/4"]);
    const main = (n, keys, d) => [["new", n, "StaveNote", { keys, duration: d, auto_stem: true, clef: "treble" }],
      ["set", n, "stagger_same_whole_notes", false]];
    const grace = (n, keys, d, slash) => [["new", n, "GraceNote", { keys, duration: d, slash, auto_stem: true, clef: "treble" }]];
    ops.push(...grace("ga0", ["d/5"], "8", true));
    ops.push(...main("n0", ["c/5"], "q"));
    ops.push(["new", "grp0", "GraceNoteGroup", [R("ga0")], false], ["set", "grp0", "spacing", 0.0 * 10], ["call", "n0", "addModifier", 0, R("grp0")]);
    ops.push(...grace("gb0", ["e/4"], "16", true), ...grace("gb1", ["f#/4"], "16", false), ...grace("gb2", ["g/4"], "16", false));
    ops.push(["call", "gb1", "addAccidental", 0, NEW("Accidental", "#")]);
    ops.push(...main("n1", ["a/4"], "q"), ["call", "n1", "addAccidental", 0, NEW("Accidental", "b")]);
    ops.push(["new", "grp1", "GraceNoteGroup", [R("gb0"), R("gb1"), R("gb2")], false], ["set", "grp1", "spacing", (2.0 / 3) * 10],
      ["call", "n1", "addModifier", 0, R("grp1")]);
    ops.push(...grace("gc0", ["b/5"], "8", false));
    ops.push(...main("n2", ["g/5"], "h"));
    ops.push(["new", "grp2", "GraceNoteGroup", [R("gc0")], false], ["set", "grp2", "spacing", 1.5 * 10], ["call", "n2", "addModifier", 0, R("grp2")]);
    ops.push(["new", "v", "Voice", { num_beats: 4, beat_value: 4, resolution: K("RESOLUTION") }], ["call", "v", "setMode", K("Voice.Mode.SOFT")],
      ["call", "v", "addTickables", [R("n0"), R("n1"), R("n2")]]);
    ops.push(["new", "f", "Formatter"], ["call", "f", "joinVoices", [R("v")]],
      ["probe", "minWidth", "f", "preCalculateMinTotalWidth", [R("v")]],
      ["call", "f", "formatToStave", [R("v")], R("stave"), { align_rests: true }]);
    ops.push(...drawStave("stave"), ["call", "v", "draw", ctx, R("stave")]);
    for (const g of ["grp0", "grp1", "grp2"]) ops.push(["probe", `${g}.width`, g, "getWidth"], ["probe", `${g}.next`, g, "getSpacingFromNextModifier"]);
    for (const n of ["n0", "n1", "n2", "ga0", "gb2", "gc0"]) ops.push(["probe", `${n}.absX`, n, "getAbsoluteX"]);
    ops.push(["probe", "n1.metrics", "n1", "getMetrics"]);
    add("osmd_grace_spacing", "VexFlowMeasure: GraceNoteGroup with spacing (GraceNoteGroupXMargin), no slur", ops, { width: 450, height: 150 });
  }

  // ------------------------------------------------------------------ notesubgroup_tests.js
  {
    // "Basic" with ClefNotes only (BarNote and TimeSigNote are not ported).
    const ops = [factoryStave("stave", 0, 0, 600), ["call", "stave", "addClef", "treble"]];
    const specs = [
      { keys: ["f/5"], stem_direction: -1, duration: "4" },
      { keys: ["d/4"], stem_direction: -1, duration: "4", clef: "bass" },
      { keys: ["g/4"], stem_direction: -1, duration: "4", clef: "alto" },
      { keys: ["a/4"], stem_direction: -1, duration: "4", clef: "alto" },
      { keys: ["c/4"], stem_direction: -1, duration: "4", clef: "tenor" },
      { keys: ["c/3"], stem_direction: +1, duration: "4", clef: "tenor" },
      { keys: ["d/4"], stem_direction: -1, duration: "4", clef: "tenor" },
      { keys: ["f/4"], stem_direction: -1, duration: "4", clef: "tenor" },
    ];
    specs.forEach((s, i) => ops.push(...sn(`n${i}`, s, "stave")));
    ops.push(["call", "n1", "addModifier", 0, NEW("Accidental", "#")], ["call", "n2", "addModifier", 0, NEW("Accidental", "n")]);
    ops.push(...cn("c1", "bass", "small", null, "stave"), ["call", "n1", "addModifier", 0, NEW("NoteSubGroup", [R("c1")])]);
    ops.push(...cn("c2", "alto", "small", null, "stave"), ["call", "n2", "addModifier", 0, NEW("NoteSubGroup", [R("c2")])]);
    ops.push(...cn("c4", "tenor", "small", null, "stave"), ...cn("c4b", "treble", "small", "8va", "stave"),
      ["call", "n4", "addModifier", 0, NEW("NoteSubGroup", [R("c4"), R("c4b")])]);
    ops.push(["call", "n4", "addModifier", 0, NEW("Accidental", "b")], ["call", "n6", "addModifier", 0, NEW("Accidental", "bb")]);
    ops.push(...voice("voice", specs.map((_, i) => `n${i}`), "4/4", false));
    ops.push(["new", "f", "Formatter"], ["call", "f", "joinVoices", [R("voice")]], ["call", "f", "formatToStave", [R("voice")], R("stave")]);
    ops.push(...drawStave("stave"), ["call", "voice", "draw", ctx]);
    specs.forEach((_, i) => ops.push(["call", "VF.Note", "plotMetrics", ctx, R(`n${i}`), 150]));
    ops.push(...probeNote("n4"), ["probe", "c4.absX", "c4", "getAbsoluteX"], ["probe", "c4b.absX", "c4b", "getAbsoluteX"]);
    add("notesubgroup_clefnotes", "notesubgroup_tests.js draw (ClefNotes only)", ops, { width: 750, height: 200 });
  }

  for (const draws of [1, 2]) {
    // "Multi Voice" (+ "Multiple Draws"), ClefNotes only.
    const ops = [factoryStave("stave", 0, 0, 540), ["call", "stave", "addClef", "treble"]];
    const n1 = [
      { keys: ["f/5"], stem_direction: 1, duration: "4" },
      { keys: ["d/4"], stem_direction: 1, duration: "4", clef: "bass" },
      { keys: ["c/5"], stem_direction: 1, duration: "4", clef: "alto" },
      { keys: ["c/5"], stem_direction: 1, duration: "4", clef: "soprano" },
    ];
    const n2 = [
      { keys: ["c/4"], stem_direction: -1, duration: "4" },
      { keys: ["c/3"], stem_direction: -1, duration: "4", clef: "bass" },
      { keys: ["d/4"], stem_direction: -1, duration: "4", clef: "alto" },
      { keys: ["f/4"], stem_direction: -1, duration: "4", clef: "soprano" },
    ];
    n1.forEach((s, i) => ops.push(...sn(`a${i}`, s, "stave")));
    n2.forEach((s, i) => ops.push(...sn(`b${i}`, s, "stave")));
    ops.push(["call", "a1", "addModifier", 0, NEW("Accidental", "#")]);
    ops.push(...cn("c1", "bass", "small", null, "stave"), ["call", "a1", "addModifier", 0, NEW("NoteSubGroup", [R("c1")])]);
    ops.push(...cn("c2", "alto", "small", null, "stave"), ["call", "b2", "addModifier", 0, NEW("NoteSubGroup", [R("c2")])]);
    ops.push(...cn("c3", "soprano", "small", null, "stave"), ["call", "a3", "addModifier", 0, NEW("NoteSubGroup", [R("c3")])]);
    ops.push(["call", "a2", "addModifier", 0, NEW("Accidental", "b")], ["call", "b3", "addModifier", 0, NEW("Accidental", "#")]);
    ops.push(...voice("v1", n1.map((_, i) => `a${i}`)), ...voice("v2", n2.map((_, i) => `b${i}`)));
    ops.push(["new", "f", "Formatter"], ["call", "f", "joinVoices", [R("v1"), R("v2")]], ["call", "f", "formatToStave", [R("v1"), R("v2")], R("stave")]);
    for (let d = 0; d < draws; d++) ops.push(...drawStave("stave"), ["call", "v1", "draw", ctx], ["call", "v2", "draw", ctx]);
    n1.forEach((_, i) => ops.push(["call", "VF.Note", "plotMetrics", ctx, R(`a${i}`), 150]));
    add(draws === 1 ? "notesubgroup_multivoice" : "notesubgroup_multivoice_multiple_draws",
      `notesubgroup_tests.js drawMultiVoice${draws === 1 ? "" : "MultipleDraw"} (ClefNotes only)`, ops, { width: 550, height: 200 });
  }

  {
    // "Multi Staff" without beams and TimeSigNotes.
    const ops = [factoryStave("s1", 15, 30, 500), ["call", "s1", "setClef", "treble"]];
    const n1 = [
      { keys: ["f/5"], stem_direction: 1, duration: "4" },
      { keys: ["d/4"], stem_direction: 1, duration: "4", clef: "bass" },
      { keys: ["c/5"], stem_direction: 1, duration: "4", clef: "alto" },
      { keys: ["c/5"], stem_direction: 1, duration: "4", clef: "soprano" },
    ];
    const n2 = [
      { keys: ["c/4"], stem_direction: -1, duration: "4" },
      { keys: ["c/3"], stem_direction: -1, duration: "4", clef: "bass" },
      { keys: ["d/4"], stem_direction: -1, duration: "4", clef: "alto" },
      { keys: ["f/4"], stem_direction: -1, duration: "4", clef: "soprano" },
    ];
    n1.forEach((s, i) => ops.push(...sn(`a${i}`, s, "s1")));
    n2.forEach((s, i) => ops.push(...sn(`b${i}`, s, "s1")));
    ops.push(factoryStave("s2", 15, 150, 500), ["call", "s2", "setClef", "bass"]);
    const n3 = [["e/3", -1, "bass"], ["g/4", 1, "treble"], ["d/4", 1, "treble"], ["f/4", 1, "treble"], ["c/4", 1, "treble"],
      ["g/3", -1, "bass"], ["d/3", -1, "bass"], ["f/3", -1, "bass"]];
    n3.forEach(([k, sd, clef], i) => ops.push(...sn(`c${i}`, { keys: [k], duration: "8", stem_direction: sd, clef }, "s2")));
    ops.push(["call", "a1", "addModifier", 0, NEW("Accidental", "#")]);
    ops.push(...cn("k1", "bass", "small", null, "s1"), ["call", "a1", "addModifier", 0, NEW("NoteSubGroup", [R("k1")])]);
    ops.push(...cn("k2", "alto", "small", null, "s1"), ["call", "b2", "addModifier", 0, NEW("NoteSubGroup", [R("k2")])]);
    ops.push(...cn("k3", "soprano", "small", null, "s1"), ["call", "a3", "addModifier", 0, NEW("NoteSubGroup", [R("k3")])]);
    ops.push(...cn("k4", "treble", "small", null, "s2"), ["call", "c1", "addModifier", 0, NEW("NoteSubGroup", [R("k4")])]);
    ops.push(...cn("k5", "bass", "small", null, "s2"), ["call", "c5", "addModifier", 0, NEW("NoteSubGroup", [R("k5")])]);
    for (const [n, acc] of [["c0", "#"], ["c3", "b"], ["c5", "#"], ["a2", "b"], ["b3", "#"]]) {
      ops.push(["call", n, "addModifier", 0, NEW("Accidental", acc)]);
    }
    ops.push(...voice("v1", n1.map((_, i) => `a${i}`)), ...voice("v2", n2.map((_, i) => `b${i}`)), ...voice("v3", n3.map((_, i) => `c${i}`)));
    ops.push(["new", "f", "Formatter"], ["call", "f", "joinVoices", [R("v1"), R("v2")]], ["call", "f", "joinVoices", [R("v3")]],
      ["call", "f", "formatToStave", [R("v1"), R("v2"), R("v3")], R("s1")]);
    ops.push(...drawStave("s1"), ...drawStave("s2"), ["call", "v1", "draw", ctx], ["call", "v2", "draw", ctx], ["call", "v3", "draw", ctx]);
    for (const t of ["brace", "singleLeft", "singleRight"]) {
      ops.push(["new", `con${t}`, "StaveConnector", R("s1"), R("s2")], ["call", `con${t}`, "setType", t], ["call", `con${t}`, "setContext", ctx],
        ["call", `con${t}`, "draw"]);
    }
    add("notesubgroup_multistaff", "notesubgroup_tests.js drawMultiStaff (no beams, no TimeSigNotes)", ops, { width: 550, height: 400 });
  }

  {
    // style_tests.js: a styled ClefNote in a NoteSubGroup.
    const ops = [factoryStave("stave", 0, 0, 490), ["call", "stave", "addClef", "treble"]];
    ops.push(...sn("n0", { keys: ["c/4", "e/4", "a/4"], stem_direction: 1, duration: "4" }, "stave"));
    ops.push(...sn("n1", { keys: ["e/4"], stem_direction: 1, duration: "4" }, "stave"));
    ops.push(...sn("n2", { keys: ["f/4"], stem_direction: 1, duration: "8" }, "stave"));
    ops.push(...cn("c1", "treble", "small", null, "stave"), ["call", "c1", "setStyle", { fillStyle: "blue", strokeStyle: "blue" }]);
    ops.push(["call", "n1", "addModifier", 0, NEW("NoteSubGroup", [R("c1")])]);
    ops.push(...voice("voice", ["n0", "n1", "n2"], "4/4", false));
    ops.push(["new", "f", "Formatter"], ["call", "f", "joinVoices", [R("voice")]], ["call", "f", "formatToStave", [R("voice")], R("stave")]);
    ops.push(...drawStave("stave"), ["call", "voice", "draw", ctx]);
    add("notesubgroup_style", "style_tests.js basic (the styled ClefNote)", ops, { width: 500, height: 150 });
  }

  // ------------------------------------------------------------------ clef_tests.js
  {
    const ops = [factoryStave("stave", 0, 0, 790), ["call", "stave", "addClef", "treble"]];
    const seq = [["treble"], ["alto"], ["tenor"], ["soprano"], ["bass"], ["mezzo-soprano"], ["baritone-c"], ["baritone-f"], ["subbass"],
      ["french"], ["treble", "8vb", -1], ["treble", "8va", 1]];
    const notes = [];
    seq.forEach(([clef, annotation, octave_shift], i) => {
      if (i > 0) {
        ops.push(...cn(`c${i}`, clef, "small", annotation, "stave"));
        notes.push(`c${i}`);
      }
      const s = { keys: ["c/4"], duration: "4", clef };
      if (octave_shift) s.octave_shift = octave_shift;
      ops.push(...sn(`n${i}`, s, "stave"));
      notes.push(`n${i}`);
    });
    ops.push(...voice("voice", notes, "12/4"));
    ops.push(["new", "f", "Formatter"], ["call", "f", "joinVoices", [R("voice")]], ["call", "f", "formatToStave", [R("voice")], R("stave")]);
    ops.push(...drawStave("stave"), ["call", "voice", "draw", ctx]);
    ops.push(["probe", "c1.width", "c1", "getWidth"], ["probe", "c1.clef", "c1", "getClef"], ["probe", "c1.cat", "c1", "getCategory"],
      ["probe", "c11.absX", "c11", "getAbsoluteX"], ["probe", "c1.ignore", "c1", "shouldIgnoreTicks"]);
    add("clefnote_change", "clef_tests.js drawClefChange", ops, { width: 800, height: 180 });
  }

  {
    // ClefNote.setType, and the unattached-sub-group errors.
    const ops = [["new", "stave", "Stave", 10, 10, 300], ...drawStave("stave")];
    ops.push(...cn("c", "treble", undefined, undefined, "stave"), ["call", "c", "setType", "bass", "small", "8vb"]);
    ops.push(["new", "tc", "TickContext"], ["call", "tc", "addTickable", R("c")], ["call", "tc", "preFormat"], ["call", "tc", "setX", 50]);
    ops.push(["call", "c", "setContext", ctx], ["call", "c", "draw"], ["probe", "c.width", "c", "getWidth"], ["probe", "c.clef", "c", "getClef"]);
    ops.push(["new", "grp", "NoteSubGroup", [R("c")]], ["call", "grp", "setContext", ctx], ["call", "grp", "draw"]);
    add("clefnote_set_type", "clefnote.js setType; NoteSubGroup.draw without a note throws", ops, { width: 350, height: 150 });
  }

  {
    // VexFlowMeasure: a mid-measure clef change as a small ClefNote in a NoteSubGroup on the
    // next note (and on a GhostNote, where OSMD also adds it), styled when the note is hidden.
    const ops = [];
    ops.push(["new", "stave", "Stave", 10, 20, 420], ["call", "stave", "addClef", "treble"], ["call", "stave", "addTimeSignature", "3/4"]);
    ops.push(["new", "n0", "StaveNote", { keys: ["e/5"], duration: "q", auto_stem: true, clef: "treble" }]);
    ops.push(["new", "k1", "ClefNote", "bass", "small", U]);
    ops.push(["new", "n1", "StaveNote", { keys: ["c/3"], duration: "q", auto_stem: true, clef: "bass" }]);
    ops.push(["call", "n1", "addModifier", 0, NEW("NoteSubGroup", [R("k1")])]);
    // A hidden note (PrintObject false: transparent) still gets its clef, in the default color.
    ops.push(["new", "k2", "ClefNote", "treble", "small", U], ["call", "k2", "setStyle", { fillStyle: "#000000", strokeStyle: "#000000" }]);
    ops.push(["new", "n2", "StaveNote", { keys: ["g/4"], duration: "q", auto_stem: true, clef: "treble" }],
      ["call", "n2", "setStyle", { fillStyle: "#00000000", strokeStyle: "#00000000" }]);
    ops.push(["call", "n2", "addModifier", 0, NEW("NoteSubGroup", [R("k2")])]);
    ops.push(["new", "v", "Voice", { num_beats: 3, beat_value: 4, resolution: K("RESOLUTION") }], ["call", "v", "setMode", K("Voice.Mode.SOFT")],
      ["call", "v", "addTickables", [R("n0"), R("n1"), R("n2")]]);
    ops.push(["new", "f", "Formatter"], ["call", "f", "joinVoices", [R("v")]],
      ["probe", "minWidth", "f", "preCalculateMinTotalWidth", [R("v")]],
      ["call", "f", "formatToStave", [R("v")], R("stave"), { align_rests: true }]);
    ops.push(...drawStave("stave"), ["call", "v", "draw", ctx, R("stave")]);
    ops.push(["probe", "k1.absX", "k1", "getAbsoluteX"], ["probe", "k2.absX", "k2", "getAbsoluteX"], ["probe", "n1.metrics", "n1", "getMetrics"]);
    add("osmd_clef_change", "VexFlowMeasure: in-measure clef as ClefNote in a NoteSubGroup (styled on a hidden note)", ops,
      { width: 450, height: 150 });
  }

  // ------------------------------------------------------------------ tabnote_tests.js
  const tabSpecs = [
    { positions: [{ str: 3, fret: 6 }, { str: 4, fret: 25 }], duration: "4" },
    { positions: [{ str: 2, fret: 10 }, { str: 5, fret: 12 }], duration: "8" },
    { positions: [{ str: 1, fret: 6 }, { str: 4, fret: 5 }], duration: "8" },
    { positions: [{ str: 1, fret: 6 }, { str: 4, fret: 5 }], duration: "16" },
    { positions: [{ str: 1, fret: 6 }, { str: 4, fret: 5 }], duration: "32" },
    { positions: [{ str: 1, fret: 6 }, { str: 4, fret: 5 }], duration: "64" },
    { positions: [{ str: 1, fret: 6 }, { str: 4, fret: 5 }], duration: "128" },
  ];

  add("tabnote_logic", "tabnote_tests.js ticks, tabStaveLine, tickContext", [
    ["new", "a", "TabNote", { positions: [{ str: 6, fret: 6 }], duration: "1" }],
    ["let", "at", "a", "getTicks"], ["probe", "whole", "at", "value"],
    ["new", "b", "TabNote", { positions: [{ str: 3, fret: 4 }], duration: "4" }],
    ["let", "bt", "b", "getTicks"], ["probe", "quarter", "bt", "value"],
    ["new", "c", "TabNote", { positions: [{ str: 6, fret: 6 }, { str: 4, fret: 5 }], duration: "1" }],
    ["probe", "positions", "c", "getPositions"],
    ["new", "stave", "Stave", 10, 10, 300],
    ["call", "c", "setStave", R("stave")],
    ["probe", "ys", "c", "getYs"],
    ["new", "tc", "TickContext"], ["call", "tc", "addTickable", R("c")], ["call", "tc", "preFormat"], ["call", "tc", "setX", 10],
    ["call", "tc", "setPadding", 0],
    ["probe", "tcWidth", "tc", "getWidth"],
    ["probe", "cat", "c", "getCategory"],
    ["probe", "stemExt", "c", "getStemExtension"],
    ["probe", "lineForRest", "c", "getLineForRest"],
    ["probe", "stemY", "c", "getStemY"],
    ["probe", "stemX", "c", "getStemX"],
    ["probe", "glyphWidth", "c", "getGlyphWidth"],
    ["probe", "modLeft", "c", "getModifierStartXY", 1, 0],
    ["probe", "modRight", "c", "getModifierStartXY", 2, 1],
    ["probe", "modAbove", "c", "getModifierStartXY", 3, 0],
    ["probe", "tieRight", "c", "getTieRightX"],
    ["probe", "tieLeft", "c", "getTieLeftX"],
    ["new", "d", "TabNote", { positions: [{ str: 2, fret: "x" }, { str: 3, fret: 12 }], duration: "8", stem_direction: -1 }, true],
    ["probe", "d.width", "d", ".width"],
    ["call", "d", "setGhost", true],
    ["probe", "d.ghostWidth", "d", ".width"],
    ["probe", "d.stemDir", "d", "getStemDirection"],
    ["probe", "d.stemExt", "d", "getStemExtension"],
  ]);
  add("tabnote_unformatted_width", "tabnote_tests.js width: getWidth throws before formatting", [
    ["new", "n", "TabNote", { positions: [{ str: 6, fret: 6 }, { str: 4, fret: 5 }], duration: "1" }],
    ["probe", "width", "n", "getWidth"],
  ]);

  {
    // "TabNote Draw": showNote per note.
    const ops = [["new", "stave", "TabStave", 10, 10, 550], ...drawStave("stave")];
    const notes = [
      { positions: [{ str: 6, fret: 6 }], duration: "4" },
      { positions: [{ str: 3, fret: 6 }, { str: 4, fret: 25 }], duration: "4" },
      { positions: [{ str: 2, fret: "x" }, { str: 5, fret: 15 }], duration: "4" },
      { positions: [{ str: 2, fret: "x" }, { str: 5, fret: 5 }], duration: "4" },
      { positions: [{ str: 2, fret: 10 }, { str: 5, fret: 12 }], duration: "4" },
      { positions: [{ str: 6, fret: 0 }, { str: 5, fret: 5 }, { str: 4, fret: 5 }, { str: 3, fret: 4 }, { str: 2, fret: 3 }, { str: 1, fret: 0 }],
        duration: "4" },
      { positions: [{ str: 1, fret: 6 }, { str: 4, fret: 5 }], duration: "4" },
    ];
    notes.forEach((s, i) => {
      const n = `n${i}`;
      ops.push(["new", n, "TabNote", s], ["new", `tc${i}`, "TickContext"], ["call", `tc${i}`, "addTickable", R(n)], ["call", `tc${i}`, "preFormat"],
        ["call", `tc${i}`, "setX", (i + 1) * 25], ["call", n, "setContext", ctx], ["call", n, "setStave", R("stave")], ["call", n, "draw"],
        ["probe", `${n}.x`, n, "getX"], ["probe", `${n}.ys`, n, "getYs"], ["probe", `${n}.width`, n, ".width"]);
    });
    add("tabnote_draw", "tabnote_tests.js draw", ops, { width: 600, height: 140 });
  }

  for (const [name, y, numLines, through, down, font] of [
    ["tabnote_stems_up", 30, 6, false, false, null],
    ["tabnote_stems_down", 10, 6, false, true, null],
    ["tabnote_stems_up_through", 30, 6, true, false, ["sans-serif", 10, "bold"]],
    ["tabnote_stems_down_through", 10, 8, true, true, ["Arial", 10, "bold"]],
  ]) {
    const ops = [["new", "stave", "TabStave", 10, y, 550, ...(numLines === 8 ? [{ num_lines: 8 }] : [])], ...drawStave("stave")];
    const specs = numLines === 8
      ? tabSpecs.map((s, i) => (i === 4 ? { ...s, positions: [...s.positions, { str: 6, fret: 10 }] }
        : i === 6 ? { ...s, positions: [{ str: 1, fret: 6 }, { str: 3, fret: 5 }, { str: 5, fret: 5 }, { str: 7, fret: 5 }] } : s))
      : tabSpecs;
    specs.forEach((s, i) => {
      ops.push(["new", `n${i}`, "TabNote", s], ["set", `n${i}`, "render_options.draw_stem", true]);
      if (through) ops.push(["set", `n${i}`, "render_options.draw_stem_through_stave", true]);
      if (down) ops.push(["call", `n${i}`, "setStemDirection", -1]);
    });
    if (font) ops.push(["call", "ctx", "setFont", ...font]);
    ops.push(["new", "voice", "Voice", K("TIME4_4")], ["call", "voice", "setMode", K("Voice.Mode.SOFT")],
      ["call", "voice", "addTickables", specs.map((_, i) => R(`n${i}`))]);
    ops.push(["new", "f", "Formatter"], ["call", "f", "joinVoices", [R("voice")]], ["call", "f", "formatToStave", [R("voice")], R("stave")]);
    ops.push(["call", "voice", "draw", ctx, R("stave")]);
    ops.push(["probe", "n0.stemExtents", "n0", "getStemExtents"], ["probe", "n6.absX", "n6", "getAbsoluteX"]);
    add(name, `tabnote_tests.js ${name.replace("tabnote_", "")}`, ops, { width: 600, height: numLines === 8 ? 250 : 200 });
  }

  {
    // "TabNote Stems with Dots".
    const ops = [["new", "stave", "TabStave", 10, 10, 550], ...drawStave("stave")];
    const specs = [
      { positions: [{ str: 3, fret: 6 }, { str: 4, fret: 25 }], duration: "4d" },
      { positions: [{ str: 2, fret: 10 }, { str: 5, fret: 12 }], duration: "8" },
      { positions: [{ str: 1, fret: 6 }, { str: 4, fret: 5 }], duration: "4dd", stem_direction: -1 },
      { positions: [{ str: 1, fret: 6 }, { str: 4, fret: 5 }], duration: "16", stem_direction: -1 },
    ];
    specs.forEach((s, i) => ops.push(["new", `n${i}`, "TabNote", s, true]));
    ops.push(["call", "n0", "addDot"], ["call", "n2", "addDot"], ["call", "n2", "addDot"]);
    ops.push(["new", "voice", "Voice", K("TIME4_4")], ["call", "voice", "setMode", K("Voice.Mode.SOFT")],
      ["call", "voice", "addTickables", specs.map((_, i) => R(`n${i}`))]);
    ops.push(["new", "f", "Formatter"], ["call", "f", "joinVoices", [R("voice")]], ["call", "f", "formatToStave", [R("voice")], R("stave")]);
    ops.push(["call", "voice", "draw", ctx, R("stave")]);
    ops.push(["probe", "n2.dots", "n2", ".dots"], ["probe", "n2.metrics", "n2", "getMetrics"]);
    add("tabnote_stems_dotted", "tabnote_tests.js drawStemsDotted", ops, { width: 600, height: 200 });
  }

  {
    // Ghost frets (parentheses), fretScale, a background color, and a GraceNoteGroup on a
    // TabNote (the tab spacing path of GraceNoteGroup.format), with stems and flags.
    const ops = [["new", "stave", "TabStave", 10, 20, 450], ["call", "stave", "addTabGlyph"], ...drawStave("stave")];
    ops.push(["new", "n0", "TabNote", { positions: [{ str: 2, fret: 5 }, { str: 3, fret: "x" }], duration: "8" }, true], ["call", "n0", "setGhost", true]);
    ops.push(["new", "n1", "TabNote", { positions: [{ str: 4, fret: 12 }, { str: 6, fret: "x" }], duration: "8", stem_direction: -1 }, true]);
    ops.push(["set", "n1", "render_options.fretScale", 1.2], ["set", "n1", "BackgroundColor", "#eeeeee"], ["call", "n1", "updateWidth"]);
    ops.push(["new", "g0", "GraceNote", { keys: ["e/4"], duration: "8", slash: true }], ["new", "g1", "GraceNote", { keys: ["f/4"], duration: "16" }]);
    ops.push(["new", "grp", "GraceNoteGroup", [R("g0"), R("g1")], false]);
    ops.push(["new", "n2", "TabNote", { positions: [{ str: 3, fret: 7 }], duration: "4" }, true], ["call", "n2", "addModifier", R("grp"), 0]);
    ops.push(["new", "n3", "TabNote", { positions: [{ str: 1, fret: 0 }], duration: "h" }, true]);
    ops.push(["call", "VF.Formatter", "FormatAndDraw", ctx, R("stave"), [R("n0"), R("n1"), R("n2"), R("n3")]]);
    ops.push(["probe", "grp.width", "grp", "getWidth"], ["probe", "grp.next", "grp", "getSpacingFromNextModifier"],
      ["probe", "g0.absX", "g0", "getAbsoluteX"], ["probe", "n0.width", "n0", ".width"], ["probe", "n1.width", "n1", ".width"]);
    add("tabnote_ghost_grace", "tabnote.js setGhost, fretScale, BackgroundColor; GraceNoteGroup on a TabNote", ops, { width: 500, height: 160 });
  }

  // ------------------------------------------------------------------ bend_tests.js
  const tabStaveWithGlyph = (y = 10, w = 450) => [["new", "stave", "TabStave", 10, y, w], ["call", "stave", "addTabGlyph"], ...drawStave("stave")];
  {
    const ops = [["call", "ctx", "setRawFont", " 10pt Arial"], ...tabStaveWithGlyph()];
    ops.push(["new", "n0", "TabNote", { positions: [{ str: 2, fret: 10 }, { str: 4, fret: 9 }], duration: "q" }],
      ["call", "n0", "addModifier", NEW("Bend", "Full"), 0], ["call", "n0", "addModifier", NEW("Bend", "1/2"), 1]);
    ops.push(["new", "n1", "TabNote", { positions: [{ str: 2, fret: 5 }, { str: 3, fret: 5 }], duration: "q" }],
      ["call", "n1", "addModifier", NEW("Bend", "1/4"), 0], ["call", "n1", "addModifier", NEW("Bend", "1/4"), 1]);
    ops.push(["new", "n2", "TabNote", { positions: [{ str: 4, fret: 7 }], duration: "h" }]);
    ops.push(["call", "VF.Formatter", "FormatAndDraw", ctx, R("stave"), [R("n0"), R("n1"), R("n2")]]);
    for (const n of ["n0", "n1", "n2"]) ops.push(["call", "VF.Note", "plotMetrics", ctx, R(n), 140]);
    add("bend_double", "bend_tests.js doubleBends", ops, { width: 500, height: 240 });
  }
  {
    const ops = [["call", "ctx", "setFont", "Arial", 10], ...tabStaveWithGlyph(10, 550)];
    ops.push(["new", "n0", "TabNote", { positions: [{ str: 1, fret: 10 }, { str: 4, fret: 9 }], duration: "q" }],
      ["call", "n0", "addModifier", NEW("Bend", "1/2", true), 0], ["call", "n0", "addModifier", NEW("Bend", "Full", true), 1]);
    ops.push(["new", "n1", "TabNote", { positions: [{ str: 2, fret: 5 }, { str: 3, fret: 5 }, { str: 4, fret: 5 }], duration: "q" }],
      ["call", "n1", "addModifier", NEW("Bend", "1/4", true), 0], ["call", "n1", "addModifier", NEW("Bend", "Monstrous", true), 1],
      ["call", "n1", "addModifier", NEW("Bend", "1/4", true), 2]);
    ops.push(["new", "n2", "TabNote", { positions: [{ str: 4, fret: 7 }], duration: "q" }]);
    ops.push(["new", "n3", "TabNote", { positions: [{ str: 4, fret: 7 }], duration: "q" }]);
    ops.push(["call", "VF.Formatter", "FormatAndDraw", ctx, R("stave"), [R("n0"), R("n1"), R("n2"), R("n3")]]);
    for (const n of ["n0", "n1", "n2", "n3"]) ops.push(["call", "VF.Note", "plotMetrics", ctx, R(n), 140]);
    add("bend_double_release", "bend_tests.js doubleBendsWithRelease", ops, { width: 550, height: 240 });
  }
  {
    const ops = [["call", "ctx", "setRawFont", "10pt Arial"], ...tabStaveWithGlyph()];
    const specs = [
      [[{ str: 2, fret: 10 }, { str: 4, fret: 9 }], [["Full", 1], ["1/2", 0]]],
      [[{ str: 2, fret: 5 }, { str: 3, fret: 5 }], [["1/4", 1], ["1/4", 0]]],
      [[{ str: 4, fret: 7 }], []],
    ];
    specs.forEach(([positions, bends], i) => {
      const n = `n${i}`;
      ops.push(["new", n, "TabNote", { positions, duration: "w" }]);
      for (const [t, idx] of bends) ops.push(["call", n, "addModifier", NEW("Bend", t), idx]);
      ops.push(["new", `mc${i}`, "ModifierContext"], ["call", n, "addToModifierContext", R(`mc${i}`)]);
      ops.push(["new", `tc${i}`, "TickContext"], ["call", `tc${i}`, "addTickable", R(n)], ["call", `tc${i}`, "preFormat"],
        ["call", `tc${i}`, "setX", 75 * i]);
      ops.push(["call", n, "setStave", R("stave")], ["call", n, "setContext", ctx], ["call", n, "draw"]);
      ops.push(["call", "VF.Note", "plotMetrics", ctx, R(n), 140]);
    });
    add("bend_reverse", "bend_tests.js reverseBends", ops, { width: 500, height: 240 });
  }
  {
    const ops = [["call", "ctx", "setRawFont", " 10pt Arial"], ...tabStaveWithGlyph()];
    const phrase = [
      { type: K("Bend.UP"), text: "Full" },
      { type: K("Bend.DOWN"), text: "Monstrous" },
      { type: K("Bend.UP"), text: "1/2" },
      { type: K("Bend.DOWN"), text: "" },
    ];
    ops.push(["new", "b", "Bend", null, null, phrase], ["call", "b", "setContext", ctx]);
    ops.push(["new", "n0", "TabNote", { positions: [{ str: 2, fret: 10 }], duration: "w" }], ["call", "n0", "addModifier", R("b"), 0]);
    ops.push(["new", "mc", "ModifierContext"], ["call", "n0", "addToModifierContext", R("mc")]);
    ops.push(["new", "tc", "TickContext"], ["call", "tc", "addTickable", R("n0")], ["call", "tc", "preFormat"], ["call", "tc", "setX", 0]);
    ops.push(["call", "n0", "setStave", R("stave")], ["call", "n0", "setContext", ctx], ["call", "n0", "draw"]);
    ops.push(["call", "VF.Note", "plotMetrics", ctx, R("n0"), 140]);
    // drawing again keeps the bend the same length (VexflowPatch)
    ops.push(["call", "n0", "draw"], ["probe", "b.width", "b", "getWidth"]);
    add("bend_phrase", "bend_tests.js bendPhrase (drawn twice)", ops, { width: 500, height: 240 });
  }
  {
    const ops = [["call", "ctx", "setFont", "Arial", 10], ...tabStaveWithGlyph(10, 350)];
    const p = (t, text) => ({ type: K(`Bend.${t}`), text });
    const phrase1 = [p("UP", "Full"), p("DOWN", ""), p("UP", "1/2"), p("DOWN", "")];
    const phrase2 = [p("UP", "Full"), p("UP", "Full"), p("UP", "1/2"), p("DOWN", ""), p("DOWN", "Full"), p("DOWN", "Full"), p("UP", "1/2"),
      p("DOWN", "")];
    ops.push(["new", "n0", "TabNote", { positions: [{ str: 2, fret: 10 }, { str: 3, fret: 9 }], duration: "q" }],
      ["call", "n0", "addModifier", NEW("Bend", null, null, phrase1), 0], ["call", "n0", "addModifier", NEW("Bend", null, null, phrase2), 1]);
    ops.push(["call", "VF.Formatter", "FormatAndDraw", ctx, R("stave"), [R("n0")]]);
    ops.push(["call", "VF.Note", "plotMetrics", ctx, R("n0"), 140]);
    add("bend_whacko", "bend_tests.js whackoBends", ops, { width: 400, height: 240 });
  }

  // ------------------------------------------------------------------ vibrato_tests.js
  for (const harsh of [false, true]) {
    const ops = [...tabStaveWithGlyph()];
    const vib = harsh ? (n, i) => [["new", `v${n}`, "Vibrato"], ["call", `v${n}`, "setHarsh", true], ["call", n, "addModifier", R(`v${n}`), i]]
      : (n, i) => [["call", n, "addModifier", NEW("Vibrato"), i]];
    ops.push(["new", "n0", "TabNote", { positions: [{ str: 2, fret: 10 }, { str: 4, fret: 9 }], duration: "h" }], ...vib("n0", 0));
    ops.push(["new", "n1", "TabNote", { positions: [{ str: 2, fret: 10 }], duration: "h" }], ...vib("n1", 0));
    ops.push(["call", "VF.Formatter", "FormatAndDraw", ctx, R("stave"), [R("n0"), R("n1")]]);
    add(harsh ? "vibrato_harsh" : "vibrato_simple", `vibrato_tests.js ${harsh ? "harsh" : "simple"}`, ops, { width: 500, height: 140 });
  }
  {
    const ops = [["call", "ctx", "setFont", "Arial", 10, ""], ...tabStaveWithGlyph()];
    ops.push(["new", "n0", "TabNote", { positions: [{ str: 2, fret: 9 }, { str: 3, fret: 9 }], duration: "q" }],
      ["call", "n0", "addModifier", NEW("Bend", "1/2", true), 0], ["call", "n0", "addModifier", NEW("Bend", "1/2", true), 1],
      ["call", "n0", "addModifier", NEW("Vibrato"), 0]);
    ops.push(["new", "v1", "Vibrato"], ["call", "v1", "setVibratoWidth", 60]);
    ops.push(["new", "n1", "TabNote", { positions: [{ str: 2, fret: 10 }], duration: "q" }],
      ["call", "n1", "addModifier", NEW("Bend", "Full", false), 0], ["call", "n1", "addModifier", R("v1"), 0]);
    ops.push(["new", "v2", "Vibrato"], ["call", "v2", "setVibratoWidth", 120], ["call", "v2", "setHarsh", true]);
    ops.push(["new", "n2", "TabNote", { positions: [{ str: 2, fret: 10 }], duration: "h" }], ["call", "n2", "addModifier", R("v2"), 0]);
    ops.push(["call", "VF.Formatter", "FormatAndDraw", ctx, R("stave"), [R("n0"), R("n1"), R("n2")]]);
    ops.push(["probe", "v1.width", "v1", "getWidth"], ["probe", "v1.xShift", "v1", "getXShift"], ["probe", "v2.xShift", "v2", "getXShift"]);
    add("vibrato_with_bend", "vibrato_tests.js withBend", ops, { width: 500, height: 240 });
  }

  {
    // style_tests.js tab: a styled Bend (the Annotation and Stroke are other modules).
    const ops = [["new", "stave", "TabStave", 10, 10, 450], ["call", "stave", "addTabGlyph"], ...drawStave("stave")];
    ops.push(["new", "n0", "TabNote", { positions: [{ str: 2, fret: 10 }, { str: 4, fret: 9 }], duration: "h" }]);
    ops.push(["new", "b", "Bend", "Full"], ["call", "b", "setStyle", { fillStyle: "brown", strokeStyle: "brown" }]);
    ops.push(["new", "n1", "TabNote", { positions: [{ str: 2, fret: 10 }, { str: 4, fret: 9 }], duration: "h" }],
      ["call", "n1", "addModifier", R("b"), 0]);
    ops.push(["call", "VF.Formatter", "FormatAndDraw", ctx, R("stave"), [R("n0"), R("n1")], 200]);
    add("bend_style", "style_tests.js tab (the styled Bend)", ops, { width: 500, height: 140 });
  }

  // ------------------------------------------------------------------ formatter_tests.js
  for (const width of [0, 300]) {
    // notesWithTab: stave and tab stave voices joined separately, formatted together; the tab
    // stave's note start follows the stave's.
    const ops = [factoryStave("stave", 0, 10, 410), ["call", "stave", "addTrebleGlyph"]];
    const notes = [[["d#/4"], "2"], [["c/4", "d/4"], "8"], [["d/4"], "8"], [["c#/4", "e/4", "a/4"], "4"]];
    notes.forEach(([keys, d], i) => {
      ops.push(...sn(`n${i}`, { keys, duration: d, stem_direction: 1 }, "stave"));
      keys.forEach((k, j) => {
        const m = /^[a-g](#|b)/.exec(k);
        if (m) ops.push(["call", `n${i}`, "addAccidental", j, NEW("Accidental", m[1])]);
      });
    });
    ops.push(["new", "tstave", "TabStave", 0, 110, 410, { spacing_between_lines_px: 10 }], ["call", "tstave", "addTabGlyph"]);
    ops.push(["let", "nsx", "stave", "getNoteStartX"], ["call", "tstave", "setNoteStartX", R("nsx")]);
    const t = (n, positions, d) => [["new", n, "TabNote", { positions, duration: d }], ["call", n, "setStave", R("tstave")]];
    ops.push(...t("t0", [{ str: 3, fret: 6 }], "2"), ["call", "t0", "addModifier", NEW("Bend", "Full"), 0]);
    ops.push(...t("t1", [{ str: 2, fret: 3 }, { str: 3, fret: 5 }], "8"), ["call", "t1", "addModifier", NEW("Bend", "Unison"), 1]);
    ops.push(...t("t2", [{ str: 3, fret: 7 }], "8"));
    ops.push(...t("t3", [{ str: 3, fret: 6 }, { str: 4, fret: 7 }, { str: 2, fret: 5 }], "4"));
    ops.push(...voice("voice", notes.map((_, i) => `n${i}`)), ...voice("tvoice", ["t0", "t1", "t2", "t3"]));
    ops.push(["new", "f", "Formatter"], ["call", "f", "joinVoices", [R("voice")]], ["call", "f", "joinVoices", [R("tvoice")]],
      ["call", "f", "format", [R("voice"), R("tvoice")], width]);
    ops.push(...drawStave("stave"), ...drawStave("tstave"), ["call", "voice", "draw", ctx], ["call", "tvoice", "draw", ctx]);
    ops.push(["probe", "t1.absX", "t1", "getAbsoluteX"], ["probe", "n1.absX", "n1", "getAbsoluteX"], ["probe", "t1.metrics", "t1", "getMetrics"]);
    add(`formatter_notes_with_tab_${width}`, `formatter_tests.js notesWithTab (justify ${width})`, ops, { width: 420, height: 300 });
  }

  {
    // Formatter.FormatAndDrawTab: a stave and a tab stave aligned, with a connector.
    const ops = [["new", "stave", "Stave", 10, 10, 400], ["call", "stave", "addClef", "treble"], ...drawStave("stave")];
    ops.push(["new", "tstave", "TabStave", 10, 110, 400], ["call", "tstave", "addTabGlyph"], ...drawStave("tstave"));
    const specs = [[["e/4", "b/4"], "4", [[6, 0], [4, 2]]], [["g/4"], "8", [[4, 5]]], [["a/4"], "8", [[3, 2]]], [["c/5", "e/5"], "2", [[2, 1], [1, "x"]]]];
    specs.forEach(([keys, d, ps], i) => {
      ops.push(["new", `n${i}`, "StaveNote", { keys, duration: d, auto_stem: true }]);
      ops.push(["new", `t${i}`, "TabNote", { positions: ps.map(([s, f]) => ({ str: s, fret: f })), duration: d }]);
    });
    ops.push(["call", "VF.Formatter", "FormatAndDrawTab", ctx, R("tstave"), R("stave"), specs.map((_, i) => R(`t${i}`)),
      specs.map((_, i) => R(`n${i}`)), false]);
    ops.push(["probe", "t3.absX", "t3", "getAbsoluteX"], ["probe", "n3.absX", "n3", "getAbsoluteX"]);
    add("formatter_format_and_draw_tab", "formatter.js FormatAndDrawTab", ops, { width: 450, height: 250 });
  }

  // ------------------------------------------------------------------ OSMD tab measure
  {
    // VexFlowTabMeasure + VexFlowConverter.CreateTabNote: a 6-line TabStave without space above
    // and below, tab clef and time signature; TabNotes without stems (draw_stem undefined, so
    // no stem-through either); an "x" fret with TabXNoteheadScale (0.9) and the alternative x
    // glyph (updateWidth); BackgroundColor from UsePageBackgroundColorForTabNotes; bends
    // (`new Bend(text, release)`) and a vibrato; a rest as GhostNote; OSMD's format calls,
    // then stave.setContext(ctx).draw() and voice.draw(ctx, stave).
    const ops = [];
    ops.push(["new", "t", "TabStave", 0, 0, 0, { space_above_staff_ln: 0, space_below_staff_ln: 0, num_lines: 6 }],
      ["call", "t", "addClef", "tab"], ["call", "t", "addTimeSignature", "4/4"], ["call", "t", "setWidth", 380], ["call", "t", "setX", 10],
      ["call", "t", "setY", 20]);
    ops.push(["new", "n0", "TabNote", { duration: "q", positions: [{ str: 1, fret: 3 }, { str: 3, fret: 0 }] }]);
    ops.push(["set", "n0", "BackgroundColor", "#FFFFFF"]);
    ops.push(["call", "n0", "addModifier", NEW("Bend", "Full", false), 0]);
    ops.push(["new", "n1", "TabNote", { duration: "8d", positions: [{ str: 2, fret: "x" }, { str: 4, fret: "x" }] }]);
    ops.push(["set", "n1", "render_options.scale", 0.9], ["set", "n1", "render_options.TabUseXNoteheadAlternativeGlyph", true], ["call", "n1", "updateWidth"]);
    ops.push(["new", "n2", "TabNote", { duration: "16", positions: [{ str: 5, fret: 12 }] }]);
    ops.push(["call", "n2", "addModifier", NEW("Bend", "1/2", true), 0], ["call", "n2", "addModifier", NEW("Vibrato"), 0]);
    ops.push(["new", "r3", "GhostNote", { duration: "q" }]);
    ops.push(["new", "n4", "TabNote", { duration: "q", positions: [{ str: 6, fret: 10 }] }], ["call", "n4", "addModifier", NEW("Vibrato"), 0]);
    ops.push(["new", "v", "Voice", { beat_value: 4, num_beats: 4, resolution: K("RESOLUTION") }], ["call", "v", "setMode", K("Voice.Mode.SOFT")],
      ["call", "v", "addTickables", [R("n0"), R("n1"), R("n2"), R("r3"), R("n4")]]);
    ops.push(["new", "f", "Formatter"], ["call", "f", "joinVoices", [R("v")]],
      ["probe", "minWidth", "f", "preCalculateMinTotalWidth", [R("v")]],
      ["call", "f", "formatToStave", [R("v")], R("t"), { align_rests: true }]);
    ops.push(...drawStave("t"), ["call", "v", "draw", ctx, R("t")]);
    for (const n of ["n0", "n1", "n2", "n4"]) ops.push(["probe", `${n}.absX`, n, "getAbsoluteX"], ["probe", `${n}.width`, n, ".width"]);
    add("osmd_tabnotes", "VexFlowTabMeasure/CreateTabNote: TabNotes with x frets, bends, vibrato, background color", ops,
      { width: 400, height: 150 });
  }
}
