// Golden cases for grace note groups that need Beam and StaveTie/TabTie (beamed grace notes,
// slurs), adapted from VexFlow's gracenote_tests.js and OSMD's VexFlowMeasure. Kept apart from
// gracetab.mjs because beams and ties are ported in another work stream: generate these goldens
// once both are merged (`node tools/golden/vexflow.mjs gracebeam_ graceslur_`).

export function addCases(add, { R, K, NEW, U, ctx }) {
  const drawStave = (s) => [["call", s, "setContext", ctx], ["call", s, "draw"]];
  const factoryStave = (s, x, y, w) => ["new", s, "Stave", x, y, w, { spacing_between_lines_px: 10 }];
  const sn = (n, struct, stave) => [["new", n, "StaveNote", struct], ["call", n, "setStave", R(stave)]];
  const gn = (n, struct, stave) => [["new", n, "GraceNote", struct], ["call", n, "setStave", R(stave)]];
  // `vf.Beam(...)` beams are drawn by vf.draw() after the voices.
  const drawBeams = (beams) => beams.flatMap((b) => [["call", b, "setContext", ctx], ["call", b, "draw"]]);

  // ------------------------------------------------------------------ basic, basicSlurred
  for (const slur of [false, true]) {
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
    const k4 = slur ? "a/4" : "g/4";
    const g4 = graces("ge", [{ keys: [k4], duration: "8" }, { keys: [k4], duration: "16" }, { keys: [k4], duration: "16" }]);
    if (slur) {
      ops.push(["call", g0[1], "addAccidental", 0, NEW("Accidental", "#")]);
      ops.push(["call", g3[3], "addAccidental", 0, NEW("Accidental", "b")]);
      ops.push(["call", g3[2], "addAccidental", 0, NEW("Accidental", "n")]);
    } else {
      ops.push(["call", g0[1], "addAccidental", 0, NEW("Accidental", "##")]);
      ops.push(["call", g3[3], "addAccidental", 0, NEW("Accidental", "bb")]);
    }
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
      ops.push(["new", `grp${i}`, "GraceNoteGroup", g.map(R), slur], ["call", `grp${i}`, "beamNotes"]);
      ops.push(["call", `n${i}`, "addModifier", 0, R(`grp${i}`)]);
    });
    const names = mains.map((_, i) => `n${i}`);
    if (slur) {
      ops.push(...sn("n5", { keys: ["a/4"], duration: "4", auto_stem: true }, "stave"));
      names.push("n5");
    }
    ops.push(["new", "voice", "Voice", "4/4"], ["call", "voice", "setStrict", false], ["call", "voice", "addTickables", names.map(R)]);
    ops.push(["new", "f", "Formatter"], ["call", "f", "joinVoices", [R("voice")]], ["call", "f", "formatToStave", [R("voice")], R("stave")]);
    ops.push(...drawStave("stave"), ["call", "voice", "draw", ctx]);
    add(slur ? "graceslur_basic" : "gracebeam_basic", `gracenote_tests.js ${slur ? "basicSlurred" : "basic"}`, ops, { width: 700, height: 130 });
  }

  // ------------------------------------------------------------------ stemWithBeamed
  {
    const ops = [factoryStave("stave", 10, 10, 650)];
    const durations = ["8", "16", "32", "64", "128"];
    const beams = [];
    let k = 0;
    const block = (keys, stem_direction) => {
      const notes = [];
      for (const d of durations) {
        const a = `n${k++}`;
        const b = `n${k++}`;
        ops.push(...sn(a, { duration: d, stem_direction, keys }, "stave"), ...sn(b, { duration: d, stem_direction, keys }, "stave"));
        notes.push(a, b);
        const beam = `beam${k++}`;
        ops.push(["new", beam, "Beam", [R(a), R(b)]]);
        beams.push(beam);
      }
      const graces = [];
      const pairs = [];
      for (const d of durations) {
        const a = `g${k++}`;
        const b = `g${k++}`;
        ops.push(...gn(a, { duration: d, stem_direction, keys }, "stave"), ...gn(b, { duration: d, stem_direction, keys }, "stave"));
        graces.push(a, b);
        pairs.push([a, b]);
      }
      const grp = `grp${k++}`;
      ops.push(["new", grp, "GraceNoteGroup", graces.map(R)]);
      for (const p of pairs) ops.push(["call", grp, "beamNotes", p.map(R)]);
      ops.push(["call", notes[0], "addModifier", 0, R(grp)]);
      return notes;
    };
    const a = block(["g/4"], 1);
    const b = block(["d/5"], -1);
    ops.push(["new", "voice", "Voice", "4/4"], ["call", "voice", "setStrict", false]);
    ops.push(["call", "voice", "addTickables", a.map(R)], ["call", "voice", "addTickables", b.map(R)]);
    ops.push(["new", "f", "Formatter"], ["call", "f", "joinVoices", [R("voice")]], ["call", "f", "formatToStave", [R("voice")], R("stave")]);
    ops.push(...drawStave("stave"), ["call", "voice", "draw", ctx], ...drawBeams(beams));
    add("gracebeam_stem_with_beams", "gracenote_tests.js stemWithBeamed", ops, { width: 700, height: 130 });
  }

  // ------------------------------------------------------------------ slash, slashWithBeams
  for (const withBeams of [false, true]) {
    const ops = [factoryStave("stave", 10, 10, withBeams ? 750 : 650)];
    let k = 0;
    const block = (keys, stem_direction) => {
      const main = `n${k++}`;
      ops.push(...sn(main, { keys: ["f/4"], stem_direction, duration: "16" }, "stave"));
      const graces = [];
      const toBeam = [];
      const g = (struct) => {
        const n = `g${k++}`;
        ops.push(...gn(n, struct, "stave"));
        graces.push(n);
        return n;
      };
      if (withBeams) {
        for (const duration of ["8", "16", "32", "64"]) {
          const gs = [
            g({ keys: ["d/4", "a/4"], stem_direction, duration, slash: true }),
            g({ keys: ["d/4", "a/4"], stem_direction, duration, slash: false }),
            g({ keys: ["e/4", "a/4"], stem_direction, duration, slash: true }),
            g({ keys: ["b/4", "f/5"], stem_direction, duration, slash: false }),
            g({ keys: ["b/4", "f/5"], stem_direction, duration, slash: true }),
            g({ keys: ["e/4", "a/4"], stem_direction, duration, slash: false }),
          ];
          toBeam.push([gs[0], gs[1]], [gs[2], gs[3]], [gs[4], gs[5]]);
        }
      } else {
        for (const d of ["8", "16", "32", "64", "128"]) g({ duration: d, stem_direction, slash: true, keys });
        const duration = "8";
        const gs = [["d/4", "a/4"], ["d/4", "a/4"], ["d/4", "a/4"], ["e/4", "a/4"], ["e/4", "a/4"], ["b/4", "f/5"], ["b/4", "f/5"], ["b/4", "f/5"],
          ["e/4", "a/4"]].map((kk) => g({ keys: kk, stem_direction, duration, slash: true }));
        toBeam.push(gs.slice(0, 3), gs.slice(3, 6), gs.slice(6, 9));
      }
      const grp = `grp${k++}`;
      ops.push(["new", grp, "GraceNoteGroup", graces.map(R)]);
      for (const t of toBeam) ops.push(["call", grp, "beamNotes", t.map(R)]);
      ops.push(["call", main, "addModifier", 0, R(grp)]);
      return main;
    };
    const a = block(["d/4", "a/4"], 1);
    const b = block(["d/4", "a/4"], -1);
    ops.push(["new", "voice", "Voice", "4/4"], ["call", "voice", "setStrict", false]);
    ops.push(["call", "voice", "addTickables", [R(a)]], ["call", "voice", "addTickables", [R(b)]]);
    ops.push(["new", "f", "Formatter"], ["call", "f", "joinVoices", [R("voice")]], ["call", "f", "formatToStave", [R("voice")], R("stave")]);
    ops.push(...drawStave("stave"), ["call", "voice", "draw", ctx]);
    add(withBeams ? "gracebeam_slash_with_beams" : "gracebeam_slash", `gracenote_tests.js ${withBeams ? "slashWithBeams" : "slash"}`, ops,
      { width: withBeams ? 800 : 700, height: 130 });
  }

  // ------------------------------------------------------------------ multipleVoices (+ draws)
  for (const draws of [1, 2]) {
    const ops = [factoryStave("stave", 10, 10, 450)];
    const up = ["f/5", "f/5", "d/5", "c/5", "c/5", "d/5", "f/5", "e/5"];
    const down = ["f/4", "e/4", "d/4", "c/4", "c/4", "d/4", "f/4", "e/4"];
    up.forEach((kk, i) => ops.push(...sn(`a${i}`, { keys: [kk], stem_direction: 1, duration: "16" }, "stave")));
    down.forEach((kk, i) => ops.push(...sn(`b${i}`, { keys: [kk], stem_direction: -1, duration: "16" }, "stave")));
    ops.push(...gn("g1", { keys: ["b/4"], stem_direction: 1, duration: "8", slash: true }, "stave"));
    ops.push(...gn("g2", { keys: ["f/4"], stem_direction: -1, duration: "8", slash: true }, "stave"));
    ops.push(...gn("g30", { keys: ["f/4"], duration: "32", stem_direction: -1 }, "stave"));
    ops.push(...gn("g31", { keys: ["e/4"], duration: "32", stem_direction: -1 }, "stave"));
    ops.push(...gn("g40", { keys: ["f/5"], duration: "32", stem_direction: 1 }, "stave"));
    ops.push(...gn("g41", { keys: ["e/5"], duration: "32", stem_direction: 1 }, "stave"));
    ops.push(...gn("g42", { keys: ["e/5"], duration: "8", stem_direction: 1 }, "stave"));
    ops.push(["call", "g2", "setStemDirection", -1], ["call", "g2", "addAccidental", 0, NEW("Accidental", "#")]);
    ops.push(["new", "grp4", "GraceNoteGroup", [R("g40"), R("g41"), R("g42")]], ["call", "grp4", "beamNotes"], ["call", "a1", "addModifier", 0, R("grp4")]);
    ops.push(["call", "a3", "addModifier", 0, NEW("GraceNoteGroup", [R("g1")])]);
    ops.push(["new", "grp2", "GraceNoteGroup", [R("g2")]], ["call", "grp2", "beamNotes"], ["call", "b1", "addModifier", 0, R("grp2")]);
    ops.push(["new", "grp3", "GraceNoteGroup", [R("g30"), R("g31")]], ["call", "grp3", "beamNotes"], ["call", "b5", "addModifier", 0, R("grp3")]);
    ops.push(["new", "v1", "Voice", "4/4"], ["call", "v1", "setStrict", false], ["call", "v1", "addTickables", up.map((_, i) => R(`a${i}`))]);
    ops.push(["new", "v2", "Voice", "4/4"], ["call", "v2", "setStrict", false], ["call", "v2", "addTickables", down.map((_, i) => R(`b${i}`))]);
    const beams = [];
    for (const [p, from, to] of [["a", 0, 4], ["a", 4, 8], ["b", 0, 4], ["b", 4, 8]]) {
      const beam = `beam${beams.length}`;
      const notes = [];
      for (let i = from; i < to; i++) notes.push(R(`${p}${i}`));
      ops.push(["new", beam, "Beam", notes]);
      beams.push(beam);
    }
    ops.push(["new", "f", "Formatter"], ["call", "f", "joinVoices", [R("v1"), R("v2")]], ["call", "f", "formatToStave", [R("v1"), R("v2")], R("stave")]);
    for (let d = 0; d < draws; d++) ops.push(...drawStave("stave"), ["call", "v1", "draw", ctx], ["call", "v2", "draw", ctx], ...drawBeams(beams));
    add(draws === 1 ? "gracebeam_multiple_voices" : "gracebeam_multiple_voices_multiple_draws",
      `gracenote_tests.js multipleVoices${draws === 1 ? "" : "MultipleDraws"}`, ops, { width: 450, height: 140 });
  }

  // ------------------------------------------------------------------ OSMD
  {
    // VexFlowMeasure: grace notes with a slur (graceSlur) and a GraceNoteGroup on a note; the
    // grace notes are beamed by finalizeBeams with a Beam whose render_options OSMD makes
    // thinner (beam_width 3, partial_beam_length 4), not by beamNotes().
    const ops = [];
    ops.push(["new", "stave", "Stave", 10, 20, 400], ["call", "stave", "addClef", "treble"]);
    const grace = (n, keys, d, slash) => [["new", n, "GraceNote", { keys, duration: d, slash, auto_stem: true, clef: "treble" }]];
    ops.push(...grace("ga0", ["d/5"], "8", true));
    ops.push(["new", "n0", "StaveNote", { keys: ["c/5"], duration: "q", auto_stem: true, clef: "treble" }]);
    ops.push(["new", "grp0", "GraceNoteGroup", [R("ga0")], true], ["set", "grp0", "spacing", 0], ["call", "n0", "addModifier", 0, R("grp0")]);
    ops.push(...grace("gb0", ["e/4"], "16", true), ...grace("gb1", ["f/4"], "16", false));
    ops.push(["new", "n1", "StaveNote", { keys: ["g/4"], duration: "q", auto_stem: true, clef: "treble" }]);
    ops.push(["new", "grp1", "GraceNoteGroup", [R("gb0"), R("gb1")], true], ["set", "grp1", "spacing", 0],
      ["call", "n1", "addModifier", 0, R("grp1")]);
    ops.push(["new", "n2", "StaveNote", { keys: ["a/4"], duration: "h", auto_stem: true, clef: "treble" }]);
    ops.push(["new", "v", "Voice", { num_beats: 4, beat_value: 4, resolution: K("RESOLUTION") }], ["call", "v", "setMode", K("Voice.Mode.SOFT")],
      ["call", "v", "addTickables", [R("n0"), R("n1"), R("n2")]]);
    ops.push(["new", "gbeam", "Beam", [R("gb0"), R("gb1")], true], ["set", "gbeam", "render_options.beam_width", 3],
      ["set", "gbeam", "render_options.partial_beam_length", 4]);
    ops.push(["new", "f", "Formatter"], ["call", "f", "joinVoices", [R("v")]], ["call", "f", "formatToStave", [R("v")], R("stave"), { align_rests: true }]);
    ops.push(...drawStave("stave"), ["call", "v", "draw", ctx, R("stave")], ...drawBeams(["gbeam"]));
    add("graceslur_osmd", "VexFlowMeasure: slurred grace notes, grace beam from finalizeBeams", ops, { width: 450, height: 150 });
  }

  {
    // A GraceNoteGroup on a TabNote with a slur: the slur is a TabTie.
    const ops = [["new", "t", "TabStave", 10, 10, 400], ["call", "t", "addTabGlyph"], ...drawStave("t")];
    ops.push(["new", "g0", "GraceNote", { keys: ["e/4"], duration: "8", slash: true }]);
    ops.push(["new", "n0", "TabNote", { positions: [{ str: 3, fret: 5 }], duration: "q" }]);
    ops.push(["new", "grp", "GraceNoteGroup", [R("g0")], true], ["call", "n0", "addModifier", R("grp"), 0]);
    ops.push(["new", "n1", "TabNote", { positions: [{ str: 2, fret: 7 }], duration: "h" }]);
    ops.push(["call", "VF.Formatter", "FormatAndDraw", ctx, R("t"), [R("n0"), R("n1")]]);
    add("graceslur_tab", "gracenotegroup.js: slur to a TabNote is a TabTie", ops, { width: 450, height: 150 });
  }
}
