// Golden cases that cross the work areas of the other case files: tab notes with ties, slides
// and beams; note modifiers on beamed notes and on tab notes. Adapted from VexFlow's
// tabtie_tests.js, tabslide_tests.js, beam_tests.js, articulation_tests.js,
// annotation_tests.js, stringnumber_tests.js, strokes_tests.js and ornament/tremolo usage.
// Factory/EasyScore tests go through lib/factory.mjs. Context property writes and
// `ctx.scale` (no effect on the drawing calls) are left out.

import { makeFactory } from "./lib/factory.mjs";

export function addCases(add, helpers) {
  const { R, K, NEW, ctx } = helpers;
  const factory = (width, height) => makeFactory(add, helpers, width, height);
  const drawStave = (s) => [["call", s, "setContext", ctx], ["call", s, "draw"]];
  const tab = (positions, duration, extra = {}) => ({ positions: positions.map(([str, fret]) => ({ str, fret })), duration, ...extra });
  const fad = (stave, notes, ...params) => ["call", "VF.Formatter", "FormatAndDraw", ctx, R(stave), notes.map(R), ...params];
  const ties = (first, last, first_indices, last_indices = first_indices) =>
    ({ first_note: R(first), last_note: R(last), first_indices, last_indices });

  // ------------------------------------------------------------------ tabtie_tests.js
  // setupContext: a TabStave with the tab glyph, drawn; tieNotes / multiTest: one 4/4 voice
  // formatted to a width (no stave), drawn on the stave.
  const tabSetup = (ops, width) => {
    ops.push(["call", "ctx", "setFont", "Arial", 10, ""]);
    ops.push(["new", "stave", "TabStave", 10, 10, width], ["call", "stave", "addTabGlyph"], ...drawStave("stave"));
  };
  const tabVoice = (ops, specs, width) => {
    const notes = specs.map((s, i) => {
      ops.push(["new", `t${i}`, "TabNote", s]);
      return `t${i}`;
    });
    ops.push(["new", "voice", "Voice", K("TIME4_4")], ["call", "voice", "addTickables", notes.map(R)]);
    ops.push(["new", "fmt", "Formatter"], ["call", "fmt", "joinVoices", [R("voice")]], ["call", "fmt", "format", [R("voice")], width]);
    ops.push(["call", "voice", "draw", ctx, R("stave")]);
    return notes;
  };
  const multiSpecs = [
    tab([[4, 4]], "8"), tab([[4, 4]], "8"), tab([[4, 4], [5, 4]], "8"), tab([[4, 6], [5, 6]], "8"),
    tab([[2, 14]], "8"), tab([[2, 16]], "8"), tab([[2, 14], [3, 14]], "8"), tab([[2, 16], [3, 16]], "8"),
  ];
  const multiPairs = [[0, 1, [0]], [2, 3, [0, 1]], [4, 5, [0]], [6, 7, [0, 1]]];
  {
    const ops = [];
    tabSetup(ops, 350);
    const n = tabVoice(ops, [tab([[4, 4]], "h"), tab([[4, 6]], "h")], 100);
    ops.push(["new", "tie", "TabTie", ties(n[0], n[1], [0]), "Annotation"], ...drawStave("tie"));
    ops.push(["probe", "t0.tieRightX", "t0", "getTieRightX"], ["probe", "t1.tieLeftX", "t1", "getTieLeftX"]);
    add("tabtie_simple", "tabtie_tests.js Simple TabTie", ops, { width: 350, height: 160 });
  }
  {
    const ops = [];
    tabSetup(ops, 350);
    const specs = [tab([[4, 12]], "h"), tab([[4, 10]], "h")];
    ops.push(["new", "t0", "TabNote", specs[0]], ["call", "t0", "addModifier", NEW("Annotation", "T"), 0]);
    ops.push(["new", "t1", "TabNote", specs[1]]);
    ops.push(["new", "voice", "Voice", K("TIME4_4")], ["call", "voice", "addTickables", [R("t0"), R("t1")]]);
    ops.push(["new", "fmt", "Formatter"], ["call", "fmt", "joinVoices", [R("voice")]], ["call", "fmt", "format", [R("voice")], 100]);
    ops.push(["call", "voice", "draw", ctx, R("stave")]);
    ops.push(["new", "tie", "TabTie", ties("t0", "t1", [0]), "P"], ...drawStave("tie"));
    add("tabtie_tapping", "tabtie_tests.js Tapping", ops, { width: 350, height: 160 });
  }
  for (const [name, create, label] of [["hammerons", "createHammeron", "Hammerons"], ["pulloffs", "createPulloff", "Pulloffs"]]) {
    const ops = [];
    tabSetup(ops, 440);
    const n = tabVoice(ops, multiSpecs, 300);
    multiPairs.forEach(([a, b, idx], i) => ops.push(["let", `tie${i}`, "VF.TabTie", create, ties(n[a], n[b], idx)], ...drawStave(`tie${i}`)));
    add(`tabtie_${name}`, `tabtie_tests.js ${label}`, ops, { width: 440, height: 140 });
  }
  {
    const ops = [];
    tabSetup(ops, 440);
    const n = tabVoice(ops, [tab([[4, 4]], "q"), tab([[4, 5]], "q"), tab([[4, 6]], "h")], 300);
    ops.push(["let", "h", "VF.TabTie", "createHammeron", ties(n[0], n[1], [0])], ...drawStave("h"));
    ops.push(["let", "p", "VF.TabTie", "createPulloff", ties(n[1], n[2], [0])], ...drawStave("p"));
    add("tabtie_continuous", "tabtie_tests.js Continuous", ops, { width: 440, height: 140 });
  }

  // ------------------------------------------------------------------ tabslide_tests.js
  {
    const ops = [];
    ops.push(["new", "stave", "TabStave", 10, 10, 350], ["call", "stave", "addTabGlyph"], ...drawStave("stave"));
    const n = tabVoice(ops, [tab([[4, 4]], "h"), tab([[4, 6]], "h")], 100);
    ops.push(["new", "tie", "TabSlide", ties(n[0], n[1], [0]), K("TabSlide.SLIDE_UP")], ...drawStave("tie"));
    add("tabslide_simple", "tabslide_tests.js Simple TabSlide (no ctx.scale)", ops, { width: 350, height: 140 });
  }
  for (const [name, create, label] of [["up", "createSlideUp", "Slide Up"], ["down", "createSlideDown", "Slide Down"]]) {
    const ops = [];
    ops.push(["new", "stave", "TabStave", 10, 10, 440], ["call", "stave", "addTabGlyph"], ...drawStave("stave"));
    const n = tabVoice(ops, multiSpecs, 300);
    multiPairs.forEach(([a, b, idx], i) => ops.push(["let", `tie${i}`, "VF.TabSlide", create, ties(n[a], n[b], idx)], ...drawStave(`tie${i}`)));
    add(`tabslide_${name}`, `tabslide_tests.js ${label} (no ctx.scale)`, ops, { width: 350, height: 140 });
  }
  {
    // No direction: tabslide.js takes it from the first frets (parseInt; "x" is NaN, so up).
    const ops = [];
    ops.push(["new", "stave", "TabStave", 10, 10, 440], ["call", "stave", "addTabGlyph"], ...drawStave("stave"));
    const n = tabVoice(ops, [
      tab([[4, 4]], "8"), tab([[4, 6]], "8"), tab([[3, 9], [4, 9]], "8"), tab([[3, 7], [4, 7]], "8"),
      tab([[2, "x"]], "8"), tab([[2, 5]], "8"), tab([[2, 12], [3, 12]], "8"), tab([[2, "12"], [3, 12]], "8"),
    ], 300);
    multiPairs.forEach(([a, b, idx], i) => {
      ops.push(["new", `s${i}`, "TabSlide", ties(n[a], n[b], idx)], ...drawStave(`s${i}`));
      ops.push(["probe", `s${i}.direction`, `s${i}`, ".slide_direction"]);
    });
    add("tabslide_fret_direction", "tabslide.js: direction from the frets when none is given", ops, { width: 450, height: 140 });
  }

  // ------------------------------------------------------------------ beam_tests.js (TabNotes)
  const tabNotes = (f, specs, poke) => specs.map((s) => {
    const t = f.TabNote(s);
    for (const [k, v] of poke) f.ops.push(["set", t, `render_options.${k}`, v]);
    return t;
  });
  {
    const f = factory(600, 200);
    const stave = f.TabStave({ y: 20 });
    const p = (n) => [[1, 6], [4, 5]];
    const notes = tabNotes(f, [
      tab([[3, 6], [4, 25]], "4"), tab([[2, 10], [5, 12]], "8"), tab(p(), "8"), tab(p(), "16"), tab(p(), "32"), tab(p(), "64"),
      tab(p(), "128"), tab([[3, 6]], "8"), tab([[3, 6]], "8"), tab([[3, 6]], "8"), tab([[3, 6]], "8"),
    ], [["draw_stem", true]]);
    f.Beam(notes.slice(1, 7));
    f.Beam(notes.slice(8, 11));
    f.Tuplet(notes.slice(8, 11), { ratioed: true });
    const v = f.Voice();
    f.ops.push(["call", v, "setMode", K("Voice.Mode.SOFT")], ["call", v, "addTickables", notes.map(R)]);
    f.format([v], stave);
    f.draw();
    f.ops.push(["probe", "t1.stemExtents", notes[1], "getStemExtents"], ["probe", "t8.absX", notes[8], "getAbsoluteX"]);
    f.add("beam_tab_up", "beam_tests.js TabNote Beams Up");
  }
  {
    const f = factory(600, 250);
    const stave = f.TabStave({ options: { num_lines: 10 } });
    const d = (positions, duration) => tab(positions, duration, { stem_direction: -1 });
    const p = [[1, 6], [4, 5]];
    const notes = tabNotes(f, [
      d([[3, 6], [4, 25]], "4"), d([[2, 10], [5, 12]], "8dd"), d(p, "8"), d(p, "16"), d(p, "32"), d(p, "64"), d(p, "128"),
      d([[1, 6]], "8"), d([[1, 6]], "8"), d([[1, 6]], "8"), d([[7, 6]], "8"), d([[7, 6]], "8"), d([[10, 6]], "8"), d([[10, 6]], "8"),
    ], [["draw_stem", true], ["draw_dots", true]]);
    f.ops.push(["call", notes[1], "addDot"], ["call", notes[1], "addDot"]);
    f.Beam(notes.slice(1, 7));
    f.Beam(notes.slice(8, 11));
    f.Tuplet(notes.slice(8, 11), { location: -1 });
    f.Tuplet(notes.slice(11, 14), { location: -1 });
    const v = f.Voice();
    f.ops.push(["call", v, "setMode", K("Voice.Mode.SOFT")], ["call", v, "addTickables", notes.map(R)]);
    f.format([v], stave);
    f.draw();
    f.ops.push(["probe", "t1.stemExtents", notes[1], "getStemExtents"], ["probe", "t12.absX", notes[12], "getAbsoluteX"]);
    f.add("beam_tab_down", "beam_tests.js TabNote Beams Down");
  }
  {
    const f = factory(600, 200);
    const stave = f.TabStave();
    const p = [[1, 6], [4, 5]];
    const notes = tabNotes(f, [
      tab(p, "8"), tab(p, "8"), tab(p, "16"), tab(p, "16"), tab([[1, 6]], "32"), tab([[1, 6]], "32"), tab([[1, 6]], "32"),
      tab([[6, 6]], "32"), tab([[6, 6]], "16"), tab([[6, 6]], "16"), tab([[6, 6]], "16"), tab([[6, 6]], "16"),
    ], [["draw_stem", true], ["draw_dots", true]]);
    const v = f.Voice();
    f.ops.push(["call", v, "setMode", K("Voice.Mode.SOFT")], ["call", v, "addTickables", notes.map(R)]);
    f.ops.push(["let", "beams", "VF.Beam", "applyAndGetBeams", R(v), -1]);
    f.format([v], stave);
    f.draw();
    f.drawBeams("beams");
    f.add("beam_tab_auto", "beam_tests.js TabNote Auto Create Beams");
  }
  {
    const f = factory(600, 300);
    const stave = f.TabStave();
    const p = [[1, 6], [4, 5]];
    const s = (positions, duration, stem_direction) => tab(positions, duration, { stem_direction });
    const notes = tabNotes(f, [
      s(p, "8", -1), s(p, "8", 1), s(p, "16", -1), s(p, "16", 1), s([[1, 6]], "32", 1), s([[1, 6]], "32", -1), s([[1, 6]], "32", -1),
      s([[6, 6]], "32", -1), s([[6, 6]], "16", 1), s([[6, 6]], "16", 1), s([[6, 6]], "16", 1), s([[6, 6]], "16", -1),
    ], [["draw_stem", true], ["draw_dots", true]]);
    f.Beam(notes.slice(0, 8), { autoStem: true });
    f.Beam(notes.slice(8, 12), { autoStem: true });
    const v = f.Voice();
    f.ops.push(["call", v, "setMode", K("Voice.Mode.SOFT")], ["call", v, "addTickables", notes.map(R)]);
    f.format([v], stave);
    f.draw();
    f.ops.push(["probe", "t0.stemDirection", notes[0], "getStemDirection"], ["probe", "t8.stemDirection", notes[8], "getStemDirection"]);
    f.add("beam_tab_auto_stem", "beam_tests.js TabNote Beams Auto Stem");
  }

  // ------------------------------------------------------------------ beam_tests.js (modifiers)
  for (const [name, label, up, down] of [
    ["annotations", "Annotations", (f) => f.Annotation({ text: "1", vJustify: "above" }), (f) => f.Annotation({ text: "3", vJustify: "below" })],
    ["articulations", "Articulations", (f) => f.Articulation({ type: "am", position: "above" }), (f) => f.Articulation({ type: "a>", position: "below" })],
  ]) {
    const f = factory(500, 200);
    const stave = f.Stave({ y: 40 });
    const structs = (o, stem) => [["e", "128"], ["d", "16"], ["e", "8"], [["c", "g"], "32"], ["c", "32"], ["c", "32"], ["c", "32"]]
      .map(([k, duration]) => ({ keys: (Array.isArray(k) ? k : [k]).map((x) => `${x}/${o}`), duration, stem_direction: stem }));
    const build = (o, stem, m) => structs(o, stem).map((s) => {
      const n = f.StaveNote(s);
      return f.call(n, "addModifier", 0, R(m(f)));
    });
    const notes = build(4, 1, up);
    const notes2 = build(5, -1, down);
    f.Beam(notes);
    f.Beam(notes2);
    const v = f.Voice();
    f.ops.push(["call", v, "setMode", K("Voice.Mode.SOFT")], ["call", v, "addTickables", notes.map(R)], ["call", v, "addTickables", notes2.map(R)]);
    f.format([v], stave, { stave: R(stave) });
    f.draw();
    f.add(`beam_complex_${name}`, `beam_tests.js Complex Beams with ${label}`);
  }

  // ------------------------------------------------------------------ articulation_tests.js
  {
    // Inline/Multiple with its beams.
    const ops = [];
    const bar = (s, staveArgs, end, notes, beams) => {
      ops.push(["new", s, "Stave", ...staveArgs]);
      if (end) ops.push(["call", s, "setEndBarType", K(`Barline.type.${end}`)]);
      ops.push(...drawStave(s));
      const names = notes.map(([key, duration, stem, arts], i) => {
        const n = `${s}n${i}`;
        ops.push(["new", n, "StaveNote", { keys: [key], duration, stem_direction: stem }]);
        for (const [type, pos] of arts) {
          ops.push(["new", `${n}a`, "Articulation", type], ["call", `${n}a`, "setPosition", pos], ["call", n, "addArticulation", 0, R(`${n}a`)]);
        }
        return n;
      });
      const bs = beams.map(([a, b], i) => {
        ops.push(["new", `${s}b${i}`, "Beam", names.slice(a, b).map(R)]);
        return `${s}b${i}`;
      });
      ops.push(fad(s, names));
      for (const b of bs) ops.push(...drawStave(b));
      return names;
    };
    const sixteenths = (up, down, arts) => [...up.map((k) => [k, "16", 1]), ...down.map((k) => [k, "16", -1])]
      .map(([k, d, st], i) => [k, d, st, [...arts, ...(i === 15 ? [["a@u", 4]] : [])]]);
    bar("s1", [10, 30, 250], null, sixteenths(["c/4", "d/4", "e/4", "f/4", "g/4", "a/4", "b/4", "c/5"],
      ["d/5", "e/5", "f/5", "g/5", "a/5", "b/5", "c/6", "d/6"], [["a.", 4], ["a>", 4]]), [[0, 8], [8, 16]]);
    bar("s2", [260, 30, 250], null, sixteenths(["f/3", "g/3", "a/3", "b/3", "c/4", "d/4", "e/4", "f/4"],
      ["g/4", "a/4", "b/4", "c/5", "d/5", "e/5", "f/5", "g/5"], [["a-", 3], ["a^", 3]]), [[0, 8], [8, 16]]);
    bar("s3", [510, 30, 75], null, [["c/4", "w", 1, [["a-", 3], ["a>", 3], ["a@a", 3]]]], []);
    bar("s4", [585, 30, 125], "END", ["c/5", "a/5", "c/5", "a/5"].map((k, i) => [k, "q", -1, [["a-", i > 1 ? 4 : 3]]]), []);
    ops.push(["probe", "s1n0.absX", "s1n0", "getAbsoluteX"], ["probe", "s2n15.stemExtents", "s2n15", "getStemExtents"]);
    add("articulation_inline_multiple_beamed", "articulation_tests.js Articulation - Inline/Multiple", ops, { width: 725, height: 200 });
  }
  const tabRows = [
    tab([[3, 6], [4, 25]], "8"), tab([[2, 10], [5, 12]], "8"), tab([[1, 6], [3, 5]], "8"), tab([[1, 6], [3, 5]], "8"),
  ];
  // articulation_tests.js / annotation_tests.js tabNotes: three rows of the same four TabNotes
  // (stems up, stems down, no stems) with a modifier each, one soft voice.
  const tabModifierRows = (name, source, modify) => {
    const ops = [["new", "stave", "TabStave", 10, 10, 550], ...drawStave("stave")];
    const rows = [0, 1, 2].map((r) => tabRows.map((s, i) => {
      const n = `r${r}n${i}`;
      ops.push(["new", n, "TabNote", s]);
      if (r < 2) ops.push(["set", n, "render_options.draw_stem", true]);
      if (r === 1) ops.push(["call", n, "setStemDirection", -1]);
      return n;
    }));
    rows.forEach((row, r) => row.forEach((n, i) => {
      const [cls, args, calls] = modify(r, i);
      ops.push(["new", `${n}m`, cls, ...args], ...calls.map((c) => ["call", `${n}m`, ...c]), ["call", n, "addModifier", R(`${n}m`), 0]);
    }));
    ops.push(["new", "voice", "Voice", K("TIME4_4")], ["call", "voice", "setMode", K("Voice.Mode.SOFT")]);
    for (const row of rows) ops.push(["call", "voice", "addTickables", row.map(R)]);
    ops.push(["new", "fmt", "Formatter"], ["call", "fmt", "joinVoices", [R("voice")]], ["call", "fmt", "formatToStave", [R("voice")], R("stave")]);
    ops.push(["call", "voice", "draw", ctx, R("stave")]);
    ops.push(["probe", "r0n0.absX", "r0n0", "getAbsoluteX"], ["probe", "r1n3.absX", "r1n3", "getAbsoluteX"]);
    add(name, source, ops, { width: 600, height: 200 });
  };
  tabModifierRows("articulation_tabnotes", "articulation_tests.js TabNote Articulation",
    (r, i) => ["Articulation", [i < 2 ? "a>" : "a."], [["setPosition", i % 2 ? 4 : 3]]]);

  // ------------------------------------------------------------------ annotation_tests.js
  tabModifierRows("annotation_tabnotes", "annotation_tests.js TabNote Annotations", (r, i) => ["Annotation", ["Text"],
    r === 0 ? [["setJustification", i + 1], ["setVerticalJustification", i + 1]]
      : r === 1 ? [["setJustification", 3], ["setVerticalJustification", i + 1]] : [["setVerticalJustification", i + 1]]]);
  const tabAnnotationCase = (name, source, font, notes) => {
    const ops = [];
    if (font) ops.push(["call", "ctx", "setFont", "Arial", 10, ""]);
    ops.push(["new", "stave", "TabStave", 10, 10, 450], ["call", "stave", "addTabGlyph"], ...drawStave("stave"));
    const names = notes.map(([struct, mods], i) => {
      ops.push(["new", `t${i}`, "TabNote", struct]);
      mods.forEach(([cls, args, calls, index], k) => {
        const m = `t${i}m${k}`;
        ops.push(["new", m, cls, ...args], ...calls.map((c) => ["call", m, ...c]), ["call", `t${i}`, "addModifier", R(m), ...index]);
      });
      return `t${i}`;
    });
    ops.push(fad("stave", names, 200));
    ops.push(["probe", "t0.absX", "t0", "getAbsoluteX"], ["probe", "t1.metrics", "t1", "getMetrics"]);
    add(name, source, ops, { width: 500, height: 240 });
  };
  const ann = (text, calls = []) => ["Annotation", [text], calls, [0]];
  const times = ["setFont", "Times", 10, "italic"];
  tabAnnotationCase("annotation_simple", "annotation_tests.js Simple Annotation (no ctx.scale)", false, [
    [tab([[2, 10], [4, 9]], "h"), [ann("T")]],
    [tab([[2, 10]], "h"), [ann("T"), ["Bend", ["Full"], [], [0]]]],
  ]);
  tabAnnotationCase("annotation_harmonics", "annotation_tests.js Harmonics (no ctx.scale)", false, [
    [tab([[2, 12], [3, 12]], "h"), [ann("Harm.")]],
    [tab([[2, 9]], "h"), [ann("(8va)", [times]), ann("A.H.")]],
  ]);
  tabAnnotationCase("annotation_fingerpicking", "annotation_tests.js Fingerpicking (no ctx.scale)", true, [
    [tab([[1, 0], [2, 1], [3, 2], [4, 2], [5, 0]], "h"), [["Vibrato", [], [["setVibratoWidth", 40]], []]]],
    [tab([[6, 9]], "8"), [ann("p", [times])]],
    [tab([[3, 9]], "8"), [ann("i", [times])]],
    [tab([[2, 9]], "8"), [ann("m", [times])]],
    [tab([[1, 9]], "8"), [ann("a", [times])]],
  ]);
  {
    const ops = [["new", "s", "Stave", 10, 10, 300], ["call", "s", "addClef", "treble"], ...drawStave("s")];
    const names = [["a/3", "good"], ["g/3", "even"], ["c/4", "under"], ["d/4", "beam"]].map(([k, t], i) => {
      ops.push(["new", `n${i}`, "StaveNote", { keys: [k], duration: "8" }]);
      ops.push(["new", `a${i}`, "Annotation", t], ["call", `a${i}`, "setVerticalJustification", K("Annotation.VerticalJustify.BOTTOM")]);
      ops.push(["call", `n${i}`, "addModifier", 0, R(`a${i}`)]);
      return `n${i}`;
    });
    ops.push(["new", "beam", "Beam", names.slice(1).map(R)]);
    ops.push(fad("s", names), ...drawStave("beam"));
    ops.push(["probe", "n3.stemExtents", "n3", "getStemExtents"]);
    add("annotation_bottom_beamed", "annotation_tests.js Bottom Annotations with Beams (no ctx.scale)", ops, { width: 500, height: 240 });
  }

  // ------------------------------------------------------------------ stringnumber_tests.js
  {
    const f = factory(700, 200);
    const stave = f.Stave();
    const fg = (n, i, number, position) => f.call(n, "addModifier", i, R(f.Fingering({ number, position })));
    const sn = (n, i, number, position, calls = []) => {
      const m = f.StringNumber({ number, position });
      for (const c of calls) f.ops.push(["call", m, ...c]);
      return f.call(n, "addModifier", i, R(m));
    };
    const acc = (n, i, type) => f.call(n, "addAccidental", i, R(f.Accidental({ type })));
    const stroke = (n, type) => f.call(n, "addStroke", 0, NEW("Stroke", type));
    const a = f.notes("(c4 e4 g4)/4, (a3 e4 g4), (c4 d4 a4), (c4 d4 a4)", { stem: "up" });
    stroke(a[0], 5); fg(a[0], 0, "3", "left"); fg(a[0], 1, "2", "left"); fg(a[0], 2, "0", "left"); sn(a[0], 1, "4", "left");
    sn(a[0], 2, "3", "above");
    stroke(a[1], 6); sn(a[1], 1, "4", "right"); sn(a[1], 2, "3", "above"); acc(a[1], 0, "#"); acc(a[1], 1, "#"); acc(a[1], 2, "#");
    stroke(a[2], 2); fg(a[2], 0, "3", "left"); fg(a[2], 1, "0", "right"); sn(a[2], 1, "4", "right"); fg(a[2], 2, "1", "left");
    sn(a[2], 2, "3", "right");
    stroke(a[3], 1); sn(a[3], 2, "3", "left"); sn(a[3], 1, "4", "right");
    const b = f.notes("e3/8, e3, e3, e3, e3, e3, e3, e3", { stem: "down" });
    fg(b[0], 0, "0", "left"); sn(b[0], 0, "6", "below");
    acc(b[2], 0, "#");
    fg(b[4], 0, "0", "left");
    sn(b[4], 0, "6", "left", [["setOffsetX", 15], ["setOffsetY", 18]]);
    const voices = [f.voice(a), f.voice(b)];
    f.format(voices, stave);
    f.Beam(b.slice(0, 4));
    f.Beam(b.slice(4, 8));
    f.draw();
    f.ops.push(["probe", "b4.absX", b[4], "getAbsoluteX"]);
    f.add("stringnumber_multi_voice_beamed", "stringnumber_tests.js Multi Voice With Strokes, String & Finger Numbers");
  }

  // ------------------------------------------------------------------ strokes_tests.js
  const strokeOn = (f, n, type, opts) => f.call(n, "addStroke", 0, NEW("Stroke", type, ...(opts ? [opts] : [])));
  {
    const f = factory(500, 200);
    const stave = f.Stave();
    const a = f.notes("(c4 e4 g4)/4, (c4 e4 g4), (c4 d4 a4), (c4 d4 a4)", { stem: "up" });
    strokeOn(f, a[0], 5);
    strokeOn(f, a[1], 6);
    f.call(a[1], "addAccidental", 0, R(f.Accidental({ type: "#" })));
    f.call(a[1], "addAccidental", 2, R(f.Accidental({ type: "#" })));
    strokeOn(f, a[2], 2);
    strokeOn(f, a[3], 1);
    const b = f.notes("e3/8, e3, e3, e3, e3, e3, e3, e3", { stem: "down" });
    f.Beam(b.slice(0, 4));
    f.Beam(b.slice(4, 8));
    const voices = [f.voice(a), f.voice(b)];
    f.format(voices, stave);
    f.draw();
    f.add("strokes_multi_voice_beamed", "strokes_tests.js Strokes - Multi Voice");
  }
  {
    const f = factory(400, 275);
    const stave = f.Stave();
    f.ops.push(["call", stave, "addClef", "treble"]);
    const a = f.notes("(g4 b4 e5)/4, (g4 b4 e5), (g4 b4 e5), (g4 b4 e5)", { stem: "up" });
    const strokes = (notes) => {
      strokeOn(f, notes[0], 3, { all_voices: false });
      strokeOn(f, notes[1], 6);
      strokeOn(f, notes[2], 2, { all_voices: false });
      strokeOn(f, notes[3], 1);
    };
    strokes(a);
    const b = f.notes("g3/4, g3, g3, g3", { stem: "down" });
    const tabStave = f.TabStave({ y: 100 });
    f.ops.push(["call", tabStave, "addClef", "tab"], ["let", "startX", stave, "getNoteStartX"], ["call", tabStave, "setNoteStartX", R("startX")]);
    const t1 = [0, 1, 2, 3].map(() => f.TabNote(tab([[3, 0], [2, 0], [1, 1]], "4")));
    strokes(t1);
    const t2 = [0, 1, 2, 3].map(() => f.TabNote(tab([[6, 3]], "4")));
    const voices = [a, b, t1, t2].map((n) => f.voice(n));
    f.format(voices, stave);
    f.draw();
    f.ops.push(["probe", "t1.absX", t1[1], "getAbsoluteX"]);
    f.add("strokes_multi_notation_and_tab", "strokes_tests.js Strokes - Multi-Voice Notation and Tab");
  }
  {
    const f = factory(600, 200);
    const s1 = f.TabStave({ width: 250 });
    f.ops.push(["call", s1, "setEndBarType", K("Barline.type.DOUBLE")]);
    const t1 = [
      tab([[2, 8], [3, 9], [4, 10]], "4"), tab([[3, 7], [4, 8], [5, 9]], "4"),
      tab([[1, 5], [2, 6], [3, 7], [4, 7], [5, 5], [6, 5]], "4"), tab([[4, 3], [5, 4], [6, 5]], "4"),
    ].map((s) => f.TabNote(s));
    t1.forEach((t, i) => strokeOn(f, t, i + 1));
    const v1 = f.voice(t1);
    f.format([v1], s1);
    const s2 = f.TabStave({ x: 250, width: 300 });
    f.ops.push(["call", s2, "setEndBarType", K("Barline.type.DOUBLE")]);
    const t2 = [tab([[2, 7], [3, 8], [4, 9]], "2"), tab([[1, 5], [2, 6], [3, 7], [4, 7], [5, 5], [6, 5]], "2")].map((s) => f.TabNote(s));
    strokeOn(f, t2[0], 6);
    strokeOn(f, t2[1], 5);
    const v2 = f.voice(t2);
    f.format([v2], s2);
    f.draw();
    f.add("strokes_tab", "strokes_tests.js drawTabStrokes");
  }
  {
    const f = factory(500, 300);
    const stave = f.Stave({ x: 15, y: 40, width: 450 });
    f.ops.push(["call", stave, "addClef", "treble"]);
    const acc = (n, i, type) => f.call(n, "addAccidental", i, R(f.Accidental({ type })));
    const notes = [
      [["b/4", "d/5", "g/5"], -1, "4"], [["c/5", "d/5"], -1, "4"], [["b/3", "e/4", "a/4", "d/5"], 1, "8"],
      [["a/3", "e/4", "a/4", "c/5", "e/5", "a/5"], 1, "8"], [["b/3", "e/4", "a/4", "d/5"], 1, "8"],
      [["a/3", "e/4", "a/4", "c/5", "f/5", "a/5"], 1, "8"],
    ].map(([keys, stem_direction, duration], i) => {
      const n = f.StaveNote({ keys, stem_direction, duration });
      if (i === 0) { acc(n, 1, "b"); acc(n, 0, "b"); }
      if (i === 3) acc(n, 3, "#");
      if (i === 5) { acc(n, 3, "#"); acc(n, 4, "#"); }
      return n;
    });
    const tabStave = f.TabStave({ x: 15, y: 140, width: 450 });
    f.ops.push(["call", tabStave, "addClef", "tab"], ["let", "startX", stave, "getNoteStartX"], ["call", tabStave, "setNoteStartX", R("startX")]);
    const chord6 = [[1, 5], [2, 5], [3, 6], [4, 7], [5, 7], [6, 5]];
    const chord4 = [[3, 7], [4, 7], [5, 7], [6, 7]];
    const tabs = [
      tab([[1, 3], [2, 2], [3, 3]], "4"), tab([[2, 3], [3, 5]], "4"), tab(chord4, "8"), tab(chord6, "8"), tab(chord4, "8"), tab(chord6, "8"),
    ].map((s, i) => {
      const t = f.TabNote(s);
      if (i === 0) f.call(t, "addModifier", NEW("Bend", "Full"), 0);
      if (i === 1) f.call(t, "addModifier", NEW("Bend", "Unison"), 1);
      return t;
    });
    notes.forEach((n, i) => strokeOn(f, n, i + 1));
    tabs.forEach((t, i) => strokeOn(f, t, i + 1));
    f.StaveConnector(stave, tabStave, "bracket");
    f.StaveConnector(stave, tabStave, "single");
    const v = f.voice(notes);
    const tv = f.voice(tabs);
    f.ops.push(["let", "beams", "VF.Beam", "applyAndGetBeams", R(v)]);
    f.format([v, tv], stave, undefined, [[v], [tv]]);
    f.draw();
    f.drawBeams("beams");
    f.add("strokes_notation_and_tab", "strokes_tests.js Strokes - Notation and Tab");
  }

  // ------------------------------------------------------------------ ornament / tremolo on beams
  {
    // ornament.js draw: a beamed stem on the far side of the ornament adds half a line.
    const ops = [["new", "s", "Stave", 10, 30, 450], ...drawStave("s")];
    const names = [];
    const types = ["mordent", "turn", "tr", "prallprall", "mordent", "turn", "tr", "prallprall"];
    types.forEach((type, i) => {
      const n = `n${i}`;
      ops.push(["new", n, "StaveNote", { keys: [i < 4 ? "a/4" : "c/5"], duration: "8", stem_direction: i < 4 ? 1 : -1 }]);
      ops.push(["new", `o${i}`, "Ornament", type], ["call", n, "addModifier", 0, R(`o${i}`)]);
      names.push(n);
    });
    ops.push(["new", "b0", "Beam", names.slice(0, 4).map(R)], ["new", "b1", "Beam", names.slice(4, 8).map(R)]);
    ops.push(fad("s", names), ...drawStave("b0"), ...drawStave("b1"));
    ops.push(["probe", "n0.stemExtents", "n0", "getStemExtents"]);
    add("ornament_beamed", "ornament.js: ornaments on beamed notes, stems up and down", ops, { width: 500, height: 195 });
  }
  {
    // tremolo.js draw: y_offset_for_beam on beamed notes (up and down, poked on one).
    const ops = [["new", "s", "Stave", 10, 30, 450], ...drawStave("s")];
    const names = [];
    [1, 2, 3, 2, 1, 2, 3, 2].forEach((num, i) => {
      const n = `n${i}`;
      ops.push(["new", n, "StaveNote", { keys: [i < 4 ? "g/4" : "d/5"], duration: "8", stem_direction: i < 4 ? 1 : -1 }]);
      ops.push(["new", `t${i}`, "Tremolo", num]);
      if (i === 3 || i === 7) ops.push(["set", `t${i}`, "y_offset_for_beam", 9]);
      ops.push(["call", n, "addArticulation", 0, R(`t${i}`)]);
      names.push(n);
    });
    ops.push(["new", "b0", "Beam", names.slice(0, 4).map(R)], ["new", "b1", "Beam", names.slice(4, 8).map(R)]);
    ops.push(fad("s", names), ...drawStave("b0"), ...drawStave("b1"));
    add("tremolo_beamed", "tremolo.js: strokes on beamed notes (y_offset_for_beam), stems up and down", ops, { width: 500, height: 195 });
  }
}
