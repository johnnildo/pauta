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

  // ==================================================================== note tests with their beams
  // The note-core cases of notes.mjs left the beams (and tuplets) out; these are the full tests.
  const FS = (c) => ({ fillStyle: c, strokeStyle: c });
  const staveNotes = (ops, prefix, structs) => structs.map((s, i) => {
    ops.push(["new", `${prefix}${i}`, "StaveNote", s]);
    return `${prefix}${i}`;
  });
  const beamOps = (ops, name, notes) => ops.push(["new", name, "Beam", notes.map(R)]);

  // ------------------------------------------------------------------ ghostnote_tests.js
  {
    const f = factory(550, 200);
    const stave = f.Stave();
    const a = f.notes("f#5/4, f5, db5, c5, c5/8, d5, fn5, e5, d5, c5", { stem: "up" });
    f.voice(a, "7/4");
    const b = [
      f.GhostNote({ duration: "2" }), f.StaveNote({ keys: ["f/4"], stem_direction: -1, duration: "4" }), f.GhostNote({ duration: "4" }),
      f.StaveNote({ keys: ["e/4"], stem_direction: -1, duration: "4" }), f.GhostNote({ duration: "8" }),
    ];
    const d = f.StaveNote({ keys: ["d/4"], stem_direction: -1, duration: "8" });
    f.call(d, "addAccidental", 0, R(f.Accidental({ type: "##" })));
    b.push(d, f.StaveNote({ keys: ["c/4"], stem_direction: -1, duration: "8" }), f.StaveNote({ keys: ["c/4"], stem_direction: -1, duration: "8" }));
    f.voice(b, "7/4");
    f.Beam(a.slice(4, 8));
    f.Beam(a.slice(8, 10));
    f.format(f.voices.slice(), stave);
    f.draw();
    f.add("ghostnote_basic_beamed", "ghostnote_tests.js GhostNote Basic");
  }
  {
    const f = factory(550, 200);
    const stave = f.Stave();
    const sn = (duration, key, stem_direction) => f.StaveNote({ duration, keys: [key], stem_direction });
    const a = [f.GhostNote({ duration: "4d" }), sn("8", "f/5", 1), sn("4", "d/5", 1), sn("8", "c/5", 1), sn("16", "c/5", 1), sn("16", "d/5", 1),
      f.GhostNote({ duration: "2dd" }), sn("8", "f/5", 1)];
    f.voice(a, "8/4");
    const b = [sn("4", "f/4", -1), sn("8", "e/4", -1), sn("8", "d/4", -1), f.GhostNote({ duration: "4dd" }), sn("16", "c/4", -1), sn("2", "c/4", -1),
      sn("4", "d/4", -1), sn("8", "f/4", -1), sn("8", "e/4", -1)];
    f.voice(b, "8/4");
    const acc = (n, type) => f.call(n, "addAccidental", 0, R(f.Accidental({ type })));
    acc(a[1], "bb"); acc(a[4], "#"); acc(a[7], "n");
    acc(b[0], "#"); acc(b[4], "b"); acc(b[5], "#"); acc(b[7], "n");
    f.Beam(a.slice(3, 6));
    f.Beam(b.slice(1, 3));
    f.Beam(b.slice(7, 9));
    f.format(f.voices.slice(), stave);
    f.draw();
    f.add("ghostnote_dotted_beamed", "ghostnote_tests.js GhostNote Dotted");
  }

  // ------------------------------------------------------------------ stavenote_tests.js
  {
    const ops = [["new", "stave", "Stave", 10, 10, 650], ...drawStave("stave")];
    const ds = ["1/2s", "ws", "hs", "qs", "8s", "16s", "32s", "64s", "128s"];
    const n = staveNotes(ops, "n", [...ds.map((d) => ({ keys: ["b/4"], duration: d, stem_direction: -1 })),
      ...ds.map((d) => ({ keys: ["b/4"], duration: d, stem_direction: 1 })),
      ...[-1, -1, 1, 1].map((s) => ({ keys: ["b/4"], duration: "8s", stem_direction: s }))]);
    beamOps(ops, "beam1", [n[16], n[17]]);
    beamOps(ops, "beam2", [n[18], n[19]]);
    ops.push(fad("stave", n, false), ...drawStave("beam1"), ...drawStave("beam2"));
    add("stavenote_slash_beamed", "stavenote_tests.js StaveNote Draw - Slash", ops, { width: 700, height: 180 });
  }
  {
    const ops = [["new", "stave", "Stave", 10, 10, 380], ["call", "stave", "setStyle", { strokeStyle: "#EEAAEE", lineWidth: 3 }], ...drawStave("stave")];
    const n = staveNotes(ops, "n", [[["b/4"], -1], [["b/4"], -1], [["b/4"], -1], [["b/4"], -1], [["b/4"], -1], [["b/4"], 1], [["b/4"], 1],
      [["d/6"], -1], [["c/6", "d/6"], -1], [["d/6", "e/6"], -1], [["e/6", "f/6"], -1]].map(([keys, s]) => ({ keys, duration: "8", stem_direction: s })));
    [[0, 2], [3, 5], [5, 7], [7, 9]].forEach(([a, b], i) => beamOps(ops, `beam${i + 1}`, n.slice(a, b)));
    ops.push(["call", "beam1", "setStyle", { fillStyle: "blue", strokeStyle: "blue" }]);
    ops.push(["call", "n0", "setKeyStyle", 0, { fillStyle: "purple" }], ["call", "n0", "setStemStyle", { strokeStyle: "green" }]);
    ops.push(["call", "n1", "setStemStyle", { strokeStyle: "orange" }], ["call", "n1", "setKeyStyle", 0, { fillStyle: "darkturquoise" }]);
    ops.push(["call", "n5", "setStyle", { fillStyle: "tomato", strokeStyle: "tomato" }]);
    ops.push(["call", "beam3", "setStyle", { shadowBlur: 20, shadowColor: "blue" }]);
    ops.push(["call", "n9", "setLedgerLineStyle", { fillStyle: "lawngreen", strokeStyle: "lawngreen", lineWidth: 1 }]);
    ops.push(["call", "n9", "setFlagStyle", { fillStyle: "orange", strokeStyle: "orange" }]);
    ops.push(fad("stave", n, false));
    for (let i = 1; i <= 4; i++) ops.push(...drawStave(`beam${i}`));
    add("stavenote_beam_styles", "stavenote_tests.js Stave, Ledger Line, Beam, Stem and Flag Styles (lineWidth 3, not \"3\")", ops, { width: 400, height: 160 });
  }
  for (const [name, specs] of [
    ["up", [["f/4", "8", 1, 1], ["f/4", "16", 1, 1], ["f/4", "32", 1, 1], ["f/4", "64", 1, 1], ["f/4", "128", 1, 2],
      ["g/4", "8", 1, 1], ["g/4", "16", 1, 1], ["g/4", "32", undefined, 1], ["g/4", "64", 1, 1], ["g/4", "128", 1, 2]]],
    ["down", [["e/5", "8", -1, 1], ["e/5", "16", -1, 1], ["e/5", "32", -1, 1], ["e/5", "64", -1, 1], ["e/5", "128", -1, 1],
      ["d/5", "8", -1, 1], ["d/5", "16", -1, 1], ["d/5", "32", -1, 1], ["d/5", "64", -1, 1], ["d/5", "128", -1, 1]]],
  ]) {
    const ops = [["call", "ctx", "setFillStyle", "#221"], ["call", "ctx", "setStrokeStyle", "#221"], ["new", "stave", "Stave", 10, 10, 975]];
    const n = specs.map(([key, duration, dir, dots], i) => {
      const s = { keys: [key], duration };
      if (dir !== undefined) s.stem_direction = dir;
      ops.push(["new", `n${i}`, "StaveNote", s]);
      for (let d = 0; d < dots; d++) ops.push(["call", `n${i}`, "addDotToAll"]);
      return `n${i}`;
    });
    beamOps(ops, "beam", n);
    ops.push(...drawStave("stave"));
    n.forEach((x, i) => ops.push(["call", x, "setStave", R("stave")], ["new", `mc${i}`, "ModifierContext"], ["call", x, "addToModifierContext", R(`mc${i}`)],
      ["new", `tc${i}`, "TickContext"], ["call", `tc${i}`, "addTickable", R(x)], ["call", `tc${i}`, "preFormat"], ["call", `tc${i}`, "setX", i * 65],
      ["call", x, "setContext", ctx], ["call", x, "draw"], ["call", "ctx", "save"]));
    ops.push(...drawStave("beam"));
    ops.push(["probe", "n0.dotXY", "n0", "getModifierStartXY", 2, 0, { forceFlagRight: true }]);
    add(`stavenote_dots_beams_${name}`, `stavenote_tests.js Beam and Dot Placement - Stem ${name === "up" ? "Up" : "Down"}`, ops,
      { width: 800, height: 160 });
  }
  {
    const f = factory(400, 160);
    const stave = f.Stave({ x: 10, y: 10, width: 350 });
    f.ops.push(["call", stave, "addClef", "treble"], ["call", stave, "addTimeSignature", "3/8"], ["new", "dur", "Fraction", 3, 8]);
    const n0 = [f.StaveNote({ keys: ["c/4"], duration: "1r", align_center: true, duration_override: R("dur") })];
    const n1 = [0, 1, 2].map(() => f.StaveNote({ keys: ["b/4"], duration: "8" }));
    f.call(n1[1], "addAccidental", 0, R(f.Accidental({ type: "#" })));
    f.Beam(n1);
    const voices = [n0, n1].map((notes) => {
      const v = f.Voice("3/8");
      f.ops.push(["call", v, "setStrict", false], ["call", v, "addTickables", notes.map(R)]);
      return v;
    });
    f.format(voices, stave);
    f.draw();
    f.add("stavenote_center_aligned_multivoice_beamed", "stavenote_tests.js Center Aligned Note - Multi Voice");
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
    beamOps(ops, "beam", [`n${notes.length - 2}`, `n${notes.length - 1}`]);
    notes.forEach((_, i) => {
      const n = `n${i}`;
      const tc = `tc${i}`;
      ops.push(["call", n, "setStave", R("stave")], ["new", `mc${i}`, "ModifierContext"], ["call", n, "addToModifierContext", R(`mc${i}`)]);
      ops.push(["new", tc, "TickContext"], ["call", tc, "addTickable", R(n)], ["call", tc, "preFormat"], ["call", tc, "setX", 30 + i * 65]);
      ops.push(["call", n, "setContext", ctx], ["call", n, "draw"]);
      ops.push(["call", "VF.Note", "plotMetrics", ctx, R(n), 140]);
    });
    ops.push(...drawStave("beam"));
    add("dot_basic_beamed", "dot_tests.js Basic (without the legend)", ops, { width: 1000, height: 240 });
  }

  // ------------------------------------------------------------------ formatter_tests.js
  for (const [name, justify, iterations] of [["no_justification", false, 0], ["justified", true, 0], ["justified_6_iterations", true, 6]]) {
    const f = factory(600, 400);
    const fmt = (voices, stave) => {
      const fm = f.fresh("fmt");
      f.ops.push(["new", fm, "Formatter"]);
      for (const v of voices) f.ops.push(["call", fm, "joinVoices", [R(v)]]);
      if (justify) f.ops.push(["call", fm, "formatToStave", voices.map(R), R(stave)]);
      else f.ops.push(["call", fm, "format", voices.map(R), 0]);
      for (let i = 0; i < iterations; i++) f.ops.push(["call", fm, "tune"]);
      return fm;
    };
    const s11 = f.Stave({ y: 20, width: 275 });
    f.ops.push(["call", s11, "addTrebleGlyph"], ["call", s11, "addTimeSignature", "6/8"]);
    const v11 = f.voice(f.notes("f4/4, d4/8, g4/4, eb4/8"), "6/8");
    const s21 = f.Stave({ y: 130, width: 275 });
    f.ops.push(["call", s21, "addTrebleGlyph"], ["call", s21, "addTimeSignature", "6/8"]);
    const n21 = f.notes("d4/8, d4, d4, d4, eb4, eb4");
    const v21 = f.voice(n21, "6/8");
    const s31 = f.Stave({ y: 250, width: 275 });
    f.ops.push(["call", s31, "addClef", "bass"], ["call", s31, "addTimeSignature", "6/8"]);
    const n31 = f.notes("a5/8, a5, a5, a5, a5, a5", { stem: "down" });
    const v31 = f.voice(n31, "6/8");
    f.StaveConnector(s21, s31, "brace");
    f.Beam(n21.slice(0, 3));
    f.Beam(n21.slice(3, 6));
    f.Beam(n31.slice(0, 3));
    f.Beam(n31.slice(3, 6));
    const f1 = fmt([v11, v21, v31], s11);
    const s12 = f.Stave({ x: 275, y: 20, width: 275 });
    const v12 = f.voice(f.notes('ab4/4, bb4/8, (cb5 eb5)/4[stem="down"], d5/8[stem="down"]'), "6/8");
    f.Stave({ x: 275, y: 130, width: 275 });
    const v22 = f.voice(f.notes("(eb4 ab4)/4., (c4 eb4 ab4)/4, db5/8", { stem: "up" }), "6/8");
    f.Stave({ x: 275, y: 250, width: 275 });
    const n32 = f.notes("a5/8, a5, a5, a5, a5, a5", { stem: "down" });
    const v32 = f.voice(n32, "6/8");
    const f2 = fmt([v12, v22, v32], s12);
    f.Beam(n32.slice(0, 3));
    f.Beam(n32.slice(3, 6));
    f.draw();
    f.ops.push(["probe", "f1 loss", f1, ".lossHistory"], ["probe", "f2 loss", f2, ".lossHistory"]);
    f.add(`formatter_multistaves_${name}_beamed`, `formatter_tests.js Multiple Staves - ${name}`);
  }

  // ------------------------------------------------------------------ rests_tests.js
  // setupContext: a treble stave in 4/4 at (10, 30), drawn.
  const restStave = (ops, width) =>
    ops.push(["new", "stave", "Stave", 10, 30, width], ["call", "stave", "addTrebleGlyph"], ["call", "stave", "addTimeSignature", "4/4"], ...drawStave("stave"));
  {
    const ops = [];
    restStave(ops, 700);
    const n = staveNotes(ops, "n", ["wr", "hr", "4r", "8r", "16r", "32r", "64r"].map((d) => ({ keys: ["b/4"], stem_direction: 1, duration: d })));
    n.forEach((x) => ops.push(["call", x, "addDotToAll"]));
    ops.push(fad("stave", n));
    add("rests_dotted", "rests_tests.js Rests - Dotted", ops, { width: 700, height: 150 });
  }
  const restCase = (name, source, structs, { beams = [], tuplets = [], tupletLocation, fadParams, tupletsFirst = true }) => {
    const ops = [];
    restStave(ops, 600);
    const n = staveNotes(ops, "n", structs.map(([keys, dir, duration]) => ({ keys, stem_direction: dir, duration })));
    beams.forEach(([a, b], i) => beamOps(ops, `beam${i}`, n.slice(a, b)));
    tuplets.forEach(([a, b], i) => ops.push(["new", `tuplet${i}`, "Tuplet", n.slice(a, b).map(R)],
      ["call", `tuplet${i}`, "setTupletLocation", K(`Tuplet.LOCATION_${tupletLocation}`)]));
    ops.push(fad("stave", n, ...(fadParams ? [fadParams] : [])));
    const drawBeams = () => beams.forEach((_, i) => ops.push(...drawStave(`beam${i}`)));
    const drawTuplets = () => tuplets.forEach((_, i) => ops.push(...drawStave(`tuplet${i}`)));
    if (tupletsFirst) { drawTuplets(); drawBeams(); } else { drawBeams(); drawTuplets(); }
    ops.push(["probe", "n1.line", "n1", "getKeyLine", 0]);
    add(name, source, ops, { width: 600, height: 160 });
  };
  const q = (k, dir, d) => [[k], dir, d];
  restCase("rests_beams_up", "rests_tests.js Auto Align Rests - Beamed Notes Stems Up", [
    q("e/5", 1, "8"), q("b/4", 1, "8r"), q("b/5", 1, "8"), q("c/5", 1, "8"), [["b/4", "d/5", "a/5"], 1, "8"], q("b/4", 1, "8r"), q("b/4", 1, "8r"),
    q("c/4", 1, "8"), [["b/4", "d/5", "a/5"], 1, "8"], q("b/4", 1, "8"), q("b/4", 1, "8r"), q("c/4", 1, "8"),
  ], { beams: [[0, 4], [4, 8], [8, 12]] });
  restCase("rests_beams_down", "rests_tests.js Auto Align Rests - Beamed Notes Stems Down", [
    q("a/5", -1, "8"), q("b/4", -1, "8r"), q("b/5", -1, "8"), q("c/5", -1, "8"), [["b/4", "d/5", "a/5"], -1, "8"], q("b/4", -1, "8r"),
    q("b/4", -1, "8r"), q("e/4", -1, "8"), [["b/4", "d/5", "a/5"], -1, "8"], q("b/4", -1, "8"), q("b/4", -1, "8r"), q("e/4", -1, "8"),
  ], { beams: [[0, 4], [4, 8], [8, 12]] });
  restCase("rests_tuplets_up", "rests_tests.js Auto Align Rests - Tuplets Stems Up", [
    q("b/4", 1, "4"), q("b/4", 1, "4"), q("a/5", 1, "4r"), q("a/5", 1, "4r"), q("g/5", 1, "4r"), q("b/5", 1, "4"), q("a/5", 1, "4"),
    q("g/5", 1, "4r"), q("b/4", 1, "4"), q("a/5", 1, "4"), q("b/4", 1, "4r"), q("b/4", 1, "4r"),
  ], { tuplets: [[0, 3], [3, 6], [6, 9], [9, 12]], tupletLocation: "TOP" });
  restCase("rests_tuplets_down", "rests_tests.js Auto Align Rests - Tuplets Stems Down", [
    q("a/5", -1, "8r"), q("g/5", -1, "8r"), q("b/4", -1, "8"), q("a/5", -1, "8r"), q("g/5", -1, "8"), q("b/5", -1, "8"), q("a/5", -1, "8"),
    q("g/5", -1, "8r"), q("b/4", -1, "8"), q("a/5", -1, "8"), q("g/5", -1, "8r"), q("b/4", -1, "8r"),
  ], { beams: [[0, 3], [3, 6], [6, 9], [9, 12]], tuplets: [[0, 3], [3, 6], [6, 9], [9, 12]], tupletLocation: "BOTTOM" });
  const staveRests = [
    q("b/4", -1, "4r"), q("b/4", -1, "4r"), q("f/4", -1, "4"), q("e/5", -1, "8"), q("b/4", -1, "8r"), q("a/5", -1, "8"), q("b/4", -1, "8r"),
    q("b/4", -1, "8"), q("e/5", -1, "8"), q("a/5", 1, "4"), q("b/4", 1, "4r"), q("b/5", 1, "4"), q("d/5", -1, "4"), q("g/5", -1, "4"),
    q("b/4", -1, "4r"), q("b/4", -1, "4r"),
  ];
  // The beam is created before the tuplet here.
  restCase("rests_stave_default", "rests_tests.js Auto Align Rests - Single Voice (Default)", staveRests,
    { beams: [[5, 9]], tuplets: [[9, 12]], tupletLocation: "TOP" });
  restCase("rests_stave_align_all", "rests_tests.js Auto Align Rests - Single Voice (Align All)", staveRests,
    { beams: [[5, 9]], tuplets: [[9, 12]], tupletLocation: "TOP", fadParams: { align_rests: true } });
  {
    const ops = [["new", "stave", "Stave", 50, 10, 500], ["call", "stave", "addClef", "treble"], ["call", "stave", "setContext", ctx],
      ["call", "stave", "addTimeSignature", "4/4"], ["call", "stave", "draw"]];
    const mk = (prefix, structs) => staveNotes(ops, prefix, structs).map((n) => {
      ops.push(["call", n, "setStave", R("stave")]);
      return n;
    });
    // newNote(...).setStave(stave) for each note in turn.
    const a = [];
    [{ keys: ["c/4", "e/4", "g/4"], duration: "4" }, { keys: ["b/4"], duration: "4r" }, { keys: ["c/4", "d/4", "a/4"], duration: "4" },
      { keys: ["b/4"], duration: "4r" }].forEach((s, i) => a.push(...mk(`a${i}_`, [s])));
    const b = [];
    ["8", "8r", "8r", "8", "8", "8r", "8", "8"].forEach((d, i) =>
      b.push(...mk(`b${i}_`, [{ keys: [d.endsWith("r") ? "b/4" : "e/3"], stem_direction: -1, duration: d }])));
    ops.push(["new", "v1", "Voice", K("TIME4_4")], ["call", "v1", "addTickables", a.map(R)]);
    ops.push(["new", "v2", "Voice", K("TIME4_4")], ["call", "v2", "addTickables", b.map(R)]);
    ops.push(["new", "fmt", "Formatter"], ["call", "fmt", "joinVoices", [R("v1"), R("v2")]],
      ["call", "fmt", "formatToStave", [R("v1"), R("v2")], R("stave"), { align_rests: true }]);
    beamOps(ops, "beam1", b.slice(0, 4));
    beamOps(ops, "beam2", b.slice(4, 8));
    ops.push(["call", "v2", "draw", ctx], ["call", "v1", "draw", ctx], ...drawStave("beam1"), ...drawStave("beam2"));
    ops.push(["probe", "a1.line", a[1], "getKeyLine", 0], ["probe", "b1.line", b[1], "getKeyLine", 0]);
    add("rests_multi_voice", "rests_tests.js Auto Align Rests - Multi Voice", ops, { width: 600, height: 200 });
  }

  // ------------------------------------------------------------------ threevoice_tests.js
  for (const [name, label, g1, g2, g3, fingerings] of [
    ["1", "#1", ["e5/2, e5", "up"], ["(d4 a4 d#5)/8, b4, (d4 a4 c5), b4, (d4 a4 c5), b4, (d4 a4 c5), b4", "down"], ["b3/4, e3, f3, a3", "down"],
      [[0, 0, "0", "left"], [1, 0, "0", "left"], [1, 1, "4", "left"]]],
    ["2", "#2 Complex", ["(a4 e5)/16, e5, e5, e5, e5/8, e5, e5/2", "up"],
      ["(d4 d#5)/16, (b4 c5), d5, e5, (d4 a4 c5)/8, b4, (d4 a4 c5), b4, (d4 a4 c5), b4", "down"], ["b3/8, b3, e3/4, f3, a3", "down"],
      [[0, 0, "2", "left"], [0, 1, "0", "above"], [1, 0, "0", "left"], [1, 1, "4", "left"]]],
    ["3", "#3", ["(g4 e5)/4, e5, (g4 e5)/2", "up"], ["c#5/4, b4/8, b4/8/r, a4/4., g4/8", "down"], ["c4/4, b3, a3, g3", "down"],
      [[0, 0, "0", "left"], [0, 1, "0", "left"], [1, 0, "1", "left"], [2, 0, "3", "left"]]],
  ]) {
    const f = factory(600, 200);
    const stave = f.Stave();
    f.ops.push(["call", stave, "addTrebleGlyph"], ["call", stave, "addTimeSignature", "4/4"]);
    const groups = [g1, g2, g3].map(([line, stem]) => f.notes(line, { stem }));
    const voices = groups.map((g) => f.voice(g));
    for (const [v, index, number, position] of fingerings) f.call(groups[v][0], "addModifier", index, R(f.Fingering({ number, position })));
    [1, -1, -1].forEach((dir, i) => f.ops.push(["let", `beams${i}`, "VF.Beam", "applyAndGetBeams", R(voices[i]), dir]));
    f.format(voices, stave);
    f.draw();
    for (let i = 0; i < 3; i++) f.drawBeams(`beams${i}`);
    f.add(`threevoice_${name}`, `threevoice_tests.js Three Voices - ${label}`);
  }
  {
    // Two voices, without the TextNote voice of the title.
    const f = factory(900, 200);
    let x = 10;
    let k = 0;
    for (const alignRests of [false, true]) {
      const stave = f.Stave({ x, y: 50, width: 400 });
      f.ops.push(["call", stave, "setBegBarType", 1]);
      x += 400;
      const voices = [
        f.notes("b4/8/r, e5/16, b4/r, b4/8/r, e5/16, b4/r, b4/8/r, d5/16, b4/r, e5/4", { stem: "up" }),
        f.notes('c5/16, c4, b4/r, d4, e4, f4, b4/r, g4, g4[stem="up"], a4[stem="up"], b4/r, b4[stem="up"], e4/4', { stem: "down" }),
      ].map((n) => f.voice(n));
      f.ops.push(["let", `beams${k++}`, "VF.Beam", "applyAndGetBeams", R(voices[0]), 1]);
      f.ops.push(["let", `beams${k++}`, "VF.Beam", "applyAndGetBeams", R(voices[1]), -1]);
      f.format(voices, stave, { align_rests: alignRests });
    }
    f.draw();
    for (let i = 0; i < k; i++) f.drawBeams(`beams${i}`);
    f.add("threevoice_auto_rest_two_voices", "threevoice_tests.js Auto Adjust Rest Positions - Two Voices (no TextNote voice)");
  }
  for (const [name, label, time, lines] of [
    ["1", "#1", "8/4", [["b4/4/r, e5, e5/r, e5/r, e5, e5, e5, e5/r", "up"], ["b4/4/r, b4/r, b4/r, b4, b4/r, b4/r, b4, b4", "down"],
      ["e4/4/r, e4/r, f4, b4/r, g4, c4, e4/r, c4", "down"]]],
    ["2", "#2", "2/4", [["b4/16/r, e5, e5/r, e5/r, e5, e5, e5, e5/r"], ["b4/16/r, b4/r, b4/r, b4, b4/r, b4/r, b4, b4"],
      ["e4/16/r, e4/r, f4, b4/r, g4, c4, e4/r, c4"]]],
  ]) {
    const f = factory(850, 200);
    let x = 10;
    for (const alignRests of [false, true]) {
      const stave = f.Stave({ x, y: 50, width: 400 });
      f.ops.push(["call", stave, "setBegBarType", 1]);
      const voices = lines.map(([line, stem]) => f.voice(f.notes(line, stem ? { stem } : {}), time));
      f.format(voices, stave, { align_rests: alignRests });
      x += 400;
    }
    f.draw();
    f.add(`threevoice_auto_rest_three_voices_${name}`, `threevoice_tests.js Auto Adjust Rest Positions - Three Voices ${label} (no TextNote voice)`);
  }

  // ------------------------------------------------------------------ percussion_tests.js
  const percussion = (name, label, setup) => {
    const f = factory(500, 200);
    const stave = f.Stave();
    f.ops.push(["call", stave, "addClef", "percussion"]);
    setup(f);
    f.format(f.voices.slice(), stave);
    f.draw();
    f.add(`percussion_${name}`, `percussion_tests.js Percussion ${label}`);
  };
  // `vf.Voice().addTickables([...])`: the voice is created before its notes.
  const voiceFirst = (f, make) => {
    const v = f.Voice();
    const notes = make();
    f.ops.push(["call", v, "addTickables", notes.map(R)]);
    return notes;
  };
  const sn = (f, keys, duration, stem_direction) =>
    f.StaveNote(stem_direction === undefined ? { keys, duration } : { keys, duration, stem_direction });
  percussion("basic0", "Basic0", (f) => {
    const a = voiceFirst(f, () => [...Array(8)].map(() => sn(f, ["g/5/x2"], "8")));
    const b = voiceFirst(f, () => [sn(f, ["f/4"], "8", -1), sn(f, ["f/4"], "8", -1), sn(f, ["d/4/x2", "c/5"], "4", -1), sn(f, ["f/4"], "8", -1),
      sn(f, ["f/4"], "8", -1), sn(f, ["d/4/x2", "c/5"], "4", -1)]);
    f.Beam(a);
    f.Beam(b.slice(0, 2));
    f.Beam(b.slice(3, 6));
  });
  percussion("basic1", "Basic1", (f) => {
    voiceFirst(f, () => [...Array(4)].map(() => sn(f, ["f/5/x2"], "4")));
    voiceFirst(f, () => [sn(f, ["f/4"], "4", -1), sn(f, ["d/4/x2", "c/5"], "4", -1), sn(f, ["f/4"], "4", -1), sn(f, ["d/4/x2", "c/5"], "4", -1)]);
  });
  percussion("basic2", "Basic2", (f) => {
    const a = voiceFirst(f, () => [sn(f, ["a/5/x3"], "8"), ...[...Array(7)].map(() => sn(f, ["g/5/x2"], "8"))]);
    f.Beam(a.slice(1, 8));
    const b = voiceFirst(f, () => {
      const notes = [sn(f, ["f/4"], "8", -1), sn(f, ["f/4"], "8", -1), sn(f, ["d/4/x2", "c/5"], "4", -1), sn(f, ["f/4"], "4", -1)];
      const dotted = sn(f, ["d/4/x2", "c/5"], "8d", -1);
      f.ops.push(["call", dotted, "addDotToAll"]);
      return [...notes, dotted, sn(f, ["c/5"], "16", -1)];
    });
    f.Beam(b.slice(0, 2));
    f.Beam(b.slice(4, 6));
  });
  percussion("snare0", "Snare0", (f) => {
    voiceFirst(f, () => ["L", "R", "L", "L"].map((text, i) => {
      const n = sn(f, ["c/5"], "4", -1);
      if (i === 0) f.call(n, "addArticulation", 0, R(f.Articulation({ type: "a>" })));
      return f.call(n, "addModifier", 0, R(f.Annotation({ text })));
    }));
  });
  percussion("snare1", "Snare1", (f) => {
    voiceFirst(f, () => [["g/5/x2", "ah"], ["g/5/x2", null], ["g/5/x2", "ah"], ["a/5/x3", "a,"]].map(([key, type]) => {
      const n = sn(f, [key], "4", -1);
      if (type) f.call(n, "addArticulation", 0, R(f.Articulation({ type })));
      return n;
    }));
  });

  // ------------------------------------------------------------------ notesubgroup_tests.js
  {
    // Multi Staff with the beams, without the TimeSigNotes. Factory ClefNotes go on the last stave.
    const f = factory(550, 400);
    const s1 = f.Stave({ x: 15, y: 30, width: 500 });
    f.ops.push(["call", s1, "setClef", "treble"]);
    const n1 = [{ keys: ["f/5"], stem_direction: 1, duration: "4" }, { keys: ["d/4"], stem_direction: 1, duration: "4", clef: "bass" },
      { keys: ["c/5"], stem_direction: 1, duration: "4", clef: "alto" }, { keys: ["c/5"], stem_direction: 1, duration: "4", clef: "soprano" }]
      .map((s) => f.StaveNote(s));
    const n2 = [{ keys: ["c/4"], stem_direction: -1, duration: "4" }, { keys: ["c/3"], stem_direction: -1, duration: "4", clef: "bass" },
      { keys: ["d/4"], stem_direction: -1, duration: "4", clef: "alto" }, { keys: ["f/4"], stem_direction: -1, duration: "4", clef: "soprano" }]
      .map((s) => f.StaveNote(s));
    const s2 = f.Stave({ x: 15, y: 150, width: 500 });
    f.ops.push(["call", s2, "setClef", "bass"]);
    const n3 = [["e/3", -1, "bass"], ["g/4", 1, "treble"], ["d/4", 1, "treble"], ["f/4", 1, "treble"], ["c/4", 1, "treble"], ["g/3", -1, "bass"],
      ["d/3", -1, "bass"], ["f/3", -1, "bass"]].map(([k, stem_direction, clef]) => f.StaveNote({ keys: [k], duration: "8", stem_direction, clef }));
    for (const t of ["brace", "singleLeft", "singleRight"]) f.StaveConnector(s1, s2, t);
    const acc = (n, type) => f.call(n, "addModifier", 0, R(f.Accidental({ type })));
    const sub = (n, type) => {
      const c = f.fresh("clef");
      f.ops.push(["new", c, "ClefNote", type, "small", helpers.U], ["call", c, "setStave", R(s2)]);
      const g = f.fresh("sub");
      f.ops.push(["new", g, "NoteSubGroup", [R(c)]]);
      f.call(n, "addModifier", 0, R(g));
    };
    f.Beam(n3.slice(1, 4));
    f.Beam(n3.slice(5));
    acc(n1[1], "#");
    sub(n1[1], "bass");
    sub(n2[2], "alto");
    sub(n1[3], "soprano");
    sub(n3[1], "treble");
    sub(n3[5], "bass");
    acc(n3[0], "#"); acc(n3[3], "b"); acc(n3[5], "#"); acc(n1[2], "b"); acc(n2[3], "#");
    const voices = [n1, n2, n3].map((n) => f.voice(n));
    f.format(voices, s1, undefined, [[voices[0], voices[1]], [voices[2]]]);
    f.draw();
    f.add("notesubgroup_multistaff_beamed", "notesubgroup_tests.js drawMultiStaff (no TimeSigNotes)");
  }

  // ------------------------------------------------------------------ style_tests.js
  {
    // Basic Style, with a GhostNote in place of the TextDynamics (not ported).
    const f = factory(600, 150);
    const stave = f.Stave({ x: 25, y: 20, width: 500 });
    f.ops.push(["new", "keySig", "KeySignature", "D"], ["call", "keySig", "addToStave", R(stave)], ["call", "keySig", "setStyle", FS("blue")]);
    f.ops.push(["call", stave, "addTimeSignature", "4/4"]);
    f.ops.push(["let", "timeSigs", stave, "getModifiers", K("StaveModifier.Position.BEGIN"), K("TimeSignature.CATEGORY")]);
    f.ops.push(["each", "timeSigs", "setStyle", FS("brown")]);
    const chord = () => {
      const n = f.StaveNote({ keys: ["c/4", "e/4", "a/4"], stem_direction: 1, duration: "4" });
      f.call(n, "addAccidental", 0, R(f.Accidental({ type: "b" })));
      return f.call(n, "addAccidental", 1, R(f.Accidental({ type: "#" })));
    };
    const notes = [chord(), chord(), f.StaveNote({ keys: ["e/4"], stem_direction: 1, duration: "4" }),
      f.StaveNote({ keys: ["f/4"], stem_direction: 1, duration: "8" }), f.GhostNote({ duration: "16" })];
    const ghost = f.GhostNote({ duration: "16" });
    f.ops.push(["new", "ga", "Annotation", "GhostNote green text"], ["call", "ga", "setStyle", FS("green")], ["call", ghost, "addModifier", R("ga")]);
    notes.push(ghost);
    f.ops.push(["call", notes[0], "setKeyStyle", 0, FS("red")], ["call", notes[1], "setKeyStyle", 0, FS("red")]);
    f.ops.push(["let", "mods1", notes[1], "getModifiers"], ["let", "mod10", "mods1", ".0"], ["call", "mod10", "setStyle", FS("green")]);
    f.ops.push(["new", "art", "Articulation", "a."], ["call", "art", "setPosition", 4], ["call", "art", "setStyle", FS("green")],
      ["call", notes[0], "addArticulation", 0, R("art")]);
    f.ops.push(["new", "orn", "Ornament", "mordent"], ["call", "orn", "setStyle", FS("lightgreen")], ["call", notes[0], "addModifier", 0, R("orn")]);
    f.ops.push(["new", "ann", "Annotation", "blue"], ["call", "ann", "setStyle", FS("blue")], ["call", notes[1], "addModifier", 0, R("ann")]);
    f.ops.push(["new", "clef", "ClefNote", "treble", "small", helpers.U], ["call", "clef", "setStave", R(stave)], ["call", "clef", "setStyle", FS("blue")],
      ["new", "sub", "NoteSubGroup", [R("clef")]], ["call", notes[1], "addModifier", 0, R("sub")]);
    const v = f.Voice();
    f.ops.push(["call", v, "addTickables", notes.map(R)]);
    f.format([v], stave);
    f.draw();
    f.add("style_basic", "style_tests.js Basic Style (a GhostNote for the TextDynamics)");
  }

  // ------------------------------------------------------------------ Factory API tests
  {
    const f = factory(700, 240);
    f.Stave({ x: 10, y: 10, width: 550 });
    const note = (keys, duration, accs) => {
      const n = f.StaveNote({ keys, duration });
      accs.forEach((a, i) => {
        const [type, cautionary] = Array.isArray(a) ? a : [a, false];
        const m = f.Accidental({ type });
        if (cautionary) f.ops.push(["call", m, "setAsCautionary"]);
        f.call(n, "addAccidental", i, R(m));
      });
      return n;
    };
    const notes = [
      note(["c/4", "e/4", "a/4"], "w", ["b", "#"]),
      note(["d/4", "e/4", "f/4", "a/4", "c/5", "e/5", "g/5"], "h", ["##", "n", "bb", "b", "#", "n", "bb"]),
      note(["f/4", "g/4", "a/4", "b/4", "c/5", "e/5", "g/5"], "16", ["n", "#", "#", "b", "bb", "##", "#"]),
      note(["a/3", "c/4", "e/4", "b/4", "d/5", "g/5"], "w", ["#", ["##", true], ["#", true], "b", ["bb", true], ["b", true]]),
    ];
    f.ops.push(["call", "VF.Formatter", "SimpleFormat", notes.map(R)]);
    f.draw();
    // Factory.draw renders the queued notes no voice drew.
    for (const n of notes) f.ops.push(["call", n, "setContext", ctx], ["call", n, "draw"]);
    f.add("accidental_factory_api", "accidental_tests.js Factory API");
  }
  {
    const f = factory(900, 200);
    const stave = f.Stave({ x: 300, y: 40, width: 300 });
    f.ops.push(["call", stave, "setText", "Violin", K("Modifier.Position.LEFT"), { shift_y: -10 }]);
    f.ops.push(["call", stave, "setText", "2nd line", K("Modifier.Position.LEFT"), { shift_y: 10 }]);
    f.draw();
    f.add("stave_factory_api", "stave_tests.js Factory API");
  }

  // ------------------------------------------------------------------ stave_tests.js with the notes
  // (vexflow-cases.mjs has these tests' staves alone.)
  let bar = 0;
  // A stave with `calls`, drawn, then FormatAndDraw of `structs` (beamed in `beams` ranges).
  const barWithNotes = (ops, staveArgs, calls, structs, { beams = [], accidentals = [] } = {}) => {
    const s = `bar${bar++}`;
    ops.push(["new", s, "Stave", ...staveArgs], ...calls.map(([m, ...a]) => ["call", s, m, ...a]), ...drawStave(s));
    const n = staveNotes(ops, `${s}n`, structs);
    for (const [i, type] of accidentals) ops.push(["call", n[i], "addAccidental", 0, NEW("Accidental", type)]);
    beams.forEach(([a, b], i) => beamOps(ops, `${s}b${i}`, n.slice(a, b)));
    ops.push(fad(s, n));
    beams.forEach((_, i) => ops.push(...drawStave(`${s}b${i}`)));
    return s;
  };
  const BAR = (t) => K(`Barline.type.${t}`);
  const fourQ = () => [{ keys: ["c/4"], duration: "q" }, { keys: ["d/4"], duration: "q" }, { keys: ["b/4"], duration: "qr" },
    { keys: ["c/4", "e/4", "g/4"], duration: "q" }];
  const eights = (keys) => keys.map((k) => ({ keys: [k], duration: "8" }));
  {
    const ops = [];
    barWithNotes(ops, [10, 50, 200], [["setBegBarType", BAR("REPEAT_BEGIN")], ["setEndBarType", BAR("DOUBLE")], ["setSection", "A", 0],
      ["addClef", "treble"]], fourQ());
    barWithNotes(ops, [210, 50, 300], [["setSection", "B", 0], ["setEndBarType", BAR("END")]],
      eights(["c/4", "d/4", "g/4", "e/4", "c/4", "d/4", "g/4", "e/4"]), { beams: [[0, 4], [4, 8]] });
    add("stave_multiple_measures_notes", "stave_tests.js Multiple Stave Barline Test", ops, { width: 550, height: 200 });
  }
  {
    const ops = [];
    const b1 = barWithNotes(ops, [10, 0, 250], [["setBegBarType", BAR("REPEAT_BEGIN")], ["setEndBarType", BAR("REPEAT_END")],
      ["addClef", "treble"], ["addKeySignature", "A"]], fourQ());
    barWithNotes(ops, [260, 0, 250], [["setBegBarType", BAR("REPEAT_BEGIN")], ["setEndBarType", BAR("REPEAT_END")]],
      eights(["c/4", "d/4", "g/4", "e/4", "c/4", "d/4", "g/4", "e/4"]), { beams: [[0, 4], [4, 8]], accidentals: [[4, "#"], [5, "#"], [7, "b"]] });
    barWithNotes(ops, [510, 0, 50], [], [{ keys: ["d/5"], duration: "wr" }]);
    // 250 - staveBar1.getModifierXShift() (80.51184, probed).
    ops.push(["probe", "bar1.xShift", b1, "getModifierXShift"]);
    barWithNotes(ops, [560, 0, 250 - 80.51184], [["setBegBarType", BAR("REPEAT_BEGIN")], ["setEndBarType", BAR("REPEAT_END")]], fourQ());
    add("stave_repeats_notes", "stave_tests.js Multiple Stave Repeats Test", ops, { width: 750, height: 120 });
  }
  {
    const ops = [];
    const staveWidth = 230;
    let x = 10;
    let y = 0;
    const drawAStave = (width, beg, end) => {
      const calls = [];
      if (beg.barLine) calls.push(["setBegBarType", BAR(beg.barLine)]);
      if (beg.clef) calls.push(["addClef", beg.clef]);
      if (beg.keySig) calls.push(["addKeySignature", beg.keySig]);
      if (end.barLine) calls.push(["setEndBarType", BAR(end.barLine)]);
      if (end.clef) calls.push(["addEndClef", end.clef]);
      if (end.keySig) calls.push(["setEndKeySignature", end.keySig]);
      if (end.timeSig) calls.push(["setEndTimeSignature", end.timeSig]);
      barWithNotes(ops, [x, y, width - 10], calls, fourQ());
    };
    for (const endBar of ["SINGLE", "DOUBLE", "REPEAT_END", "REPEAT_BOTH"]) {
      x = 10;
      drawAStave(staveWidth + 50, { barLine: "REPEAT_BEGIN", clef: "treble", keySig: "A" }, { barLine: endBar, clef: "bass" });
      x += staveWidth + 50;
      for (const end of [{ keySig: "E" }, { timeSig: "2/4" }]) {
        drawAStave(staveWidth, { barLine: "REPEAT_BEGIN" }, { barLine: endBar, ...end });
        x += staveWidth;
      }
      x = 10;
      y += 80;
      for (const end of [{ clef: "bass", timeSig: "2/4" }, { clef: "treble", keySig: "Ab" }, { clef: "bass", keySig: "Ab", timeSig: "2/4" }]) {
        drawAStave(staveWidth, { barLine: "REPEAT_BEGIN" }, { barLine: endBar, ...end });
        x += staveWidth;
      }
      y += 90;
    }
    add("stave_end_modifiers_notes", "stave_tests.js Stave End Modifiers Test", ops, { width: 800, height: 700 });
  }
  {
    const ops = [];
    const REP = (t) => K(`Repetition.type.${t}`);
    const VOLTA = (t) => K(`Volta.type.${t}`);
    const measures = [
      [[10, 50, 125], [["setBegBarType", BAR("REPEAT_BEGIN")], ["setRepetitionTypeLeft", REP("SEGNO_LEFT"), -18], ["addClef", "treble"],
        ["addKeySignature", "A"], ["setMeasure", 1], ["setSection", "A", 0]], "c/4"],
      [[135, 50, 60], [["setRepetitionTypeRight", REP("CODA_RIGHT"), 0], ["setMeasure", 2]], "d/4"],
      [[195, 50, 60], [["setVoltaType", VOLTA("BEGIN"), "1.", -5], ["setMeasure", 3]], "e/4"],
      [[255, 50, 60], [["setVoltaType", VOLTA("MID"), "", -5], ["setMeasure", 4]], "f/4"],
      [[315, 50, 60], [["setEndBarType", BAR("REPEAT_END")], ["setVoltaType", VOLTA("END"), "", -5], ["setMeasure", 5]], "g/4"],
      [[375, 50, 60], [["setVoltaType", VOLTA("BEGIN_END"), "2.", -5], ["setEndBarType", BAR("DOUBLE")], ["setMeasure", 6]], "a/4"],
      [[435, 50, 60], [["setMeasure", 7], ["setSection", "B", 0]], "b/4"],
      [[495, 50, 60], [["setEndBarType", BAR("DOUBLE")], ["setRepetitionTypeRight", REP("DS_AL_CODA"), 25], ["setMeasure", 8]], "c/5"],
      [[575, 50, 125], [["setEndBarType", BAR("END")], ["setRepetitionTypeLeft", REP("CODA_LEFT"), 25], ["addClef", "treble"],
        ["addKeySignature", "A"], ["setMeasure", 9]], "d/5"],
    ];
    for (const [args, calls, key] of measures) barWithNotes(ops, args, calls, [{ keys: [key], duration: "w" }]);
    add("stave_volta_notes", "stave_tests.js Multiple Staves Volta Test", ops, { width: 725, height: 200 });
  }
  {
    const ops = [];
    let x = 0;
    let y = 50;
    const tempoBar = (width, tempo, tempoY, structs) => {
      barWithNotes(ops, [10 + x, y, width], [...(x === 0 ? [["addClef", "treble"]] : []), ["setTempo", tempo, tempoY]],
        structs ?? ["c/4", "d/4", "b/4", "c/4"].map((k) => ({ keys: [k], duration: "q" })));
      x += width;
    };
    tempoBar(120, { duration: "q", dots: 1, bpm: 80 }, 0);
    tempoBar(100, { duration: "8", dots: 2, bpm: 90 }, 0);
    tempoBar(100, { duration: "16", dots: 1, bpm: 96 }, 0);
    tempoBar(100, { duration: "32", bpm: 70 }, 0);
    tempoBar(250, { name: "Andante", note: "8", bpm: 120 }, -20, eights(["c/4", "d/4", "g/4", "e/5", "c/4", "d/4", "g/4", "e/4"]));
    x = 0;
    y += 150;
    tempoBar(120, { duration: "w", bpm: 80 }, 0);
    tempoBar(100, { duration: "h", bpm: 90 }, 0);
    tempoBar(100, { duration: "q", bpm: 96 }, 0);
    tempoBar(100, { duration: "8", bpm: 70 }, 0);
    tempoBar(250, { name: "Andante grazioso" }, 0, eights(["c/4", "d/4", "g/4", "e/4", "c/4", "d/4", "g/4", "e/4"]));
    add("stave_tempo_notes", "stave_tests.js Tempo Test", ops, { width: 725, height: 350 });
  }

  // ------------------------------------------------------------------ rhythm_tests.js
  {
    const ops = [];
    const slash = (d, n) => [...Array(n)].map(() => ({ keys: ["b/4"], duration: d, stem_direction: -1 }));
    barWithNotes(ops, [10, 30, 150], [["setBegBarType", BAR("DOUBLE")], ["setEndBarType", BAR("SINGLE")], ["addClef", "treble"],
      ["addTimeSignature", "4/4"], ["addKeySignature", "C"]], slash("1s", 1));
    barWithNotes(ops, [160, 30, 120], [["setBegBarType", BAR("SINGLE")], ["setEndBarType", BAR("SINGLE")]], slash("2s", 2));
    barWithNotes(ops, [280, 30, 170], [], slash("4s", 4));
    barWithNotes(ops, [450, 30, 200], [], slash("8s", 8));
    add("rhythm_slash_notes", "rhythm_tests.js Rhythm Draw - slash notes", ops, { width: 800, height: 150 });
  }
  const rhythmStave = (key) => [["setBegBarType", BAR("DOUBLE")], ["setEndBarType", BAR("SINGLE")], ["addClef", "treble"],
    ["addTimeSignature", "4/4"], ["addKeySignature", key]];
  {
    const ops = [];
    barWithNotes(ops, [10, 30, 300], rhythmStave("C"), [...Array(8)].map(() => ({ keys: ["b/4"], duration: "8s", stem_direction: -1 })),
      { beams: [[0, 4], [4, 8]] });
    add("rhythm_beamed_slash_notes", "rhythm_tests.js Rhythm Draw - beamed slash notes", ops, { width: 800, height: 150 });
  }
  // `notes[0].addModifier(0, new Annotation(text).setFont('Times', size))`.
  const chordName = (ops, note, text, size) =>
    ops.push(["new", `${note}a`, "Annotation", text], ["call", `${note}a`, "setFont", "Times", size], ["call", note, "addModifier", 0, R(`${note}a`)]);
  const slashes = (ops, prefix, durations, stem) =>
    staveNotes(ops, prefix, durations.map((d) => ({ keys: ["b/4"], duration: d, stem_direction: stem })));
  {
    const ops = [["new", "s1", "Stave", 10, 30, 300], ...rhythmStave("F").map(([m, ...a]) => ["call", "s1", m, ...a]), ...drawStave("s1")];
    const p1 = slashes(ops, "a", ["8s", "8s"], -1);
    chordName(ops, p1[0], "C7", 12);
    const p2 = slashes(ops, "b", ["8r", "8s", "8r", "8s", "8r", "8s"], -1);
    beamOps(ops, "beam1", p1);
    ops.push(fad("s1", [...p1, ...p2]), ...drawStave("beam1"));
    ops.push(["new", "s2", "Stave", 310, 30, 220], ...drawStave("s2"));
    const n2 = slashes(ops, "c", ["1s"], -1);
    chordName(ops, n2[0], "F", 12);
    ops.push(fad("s2", n2));
    add("rhythm_slash_beam_rests", "rhythm_tests.js Rhythm Draw - beamed slash notes, some rests", ops, { width: 800, height: 150 });
  }
  for (const [name, label, durations, stem, beams] of [
    ["16th_scratches", "16th note rhythm with scratches", ["16s", "16s", "16m", "16s", "16m", "16s", "16r", "16s"], -1, [[0, 4], [4, 8]]],
    ["32nd_scratches", "32nd note rhythm with scratches", ["32s", "32s", "32m", "32s", "32m", "32s", "32r", "32s"], 1, [[0, 8]]],
  ]) {
    const ops = [["new", "s1", "Stave", 10, 30, 300], ...rhythmStave("F").map(([m, ...a]) => ["call", "s1", m, ...a]), ...drawStave("s1")];
    const n = slashes(ops, "n", durations, stem);
    chordName(ops, n[0], "C7", 13);
    beams.forEach(([a, b], i) => beamOps(ops, `beam${i}`, n.slice(a, b)));
    ops.push(fad("s1", n));
    beams.forEach((_, i) => ops.push(...drawStave(`beam${i}`)));
    add(`rhythm_${name}`, `rhythm_tests.js Rhythm Draw - ${label}`, ops, { width: 800, height: 150 });
  }
}
