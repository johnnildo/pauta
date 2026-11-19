// Golden cases for the stave-level classes: staverepetition, stavesection, stavetempo,
// stavetext, stavevolta, staveconnector, multimeasurerest, tabstave. Adapted from VexFlow's
// stave_tests.js, staveconnector_tests.js, multimeasurerest_tests.js and tabstave_tests.js, plus
// the call patterns of OSMD's VexFlowMeasure, VexFlowMultiRestMeasure, VexFlowTabMeasure,
// VexFlowInstrumentBrace/Bracket, VexFlowMusicSystem and VexFlowMusicSheetCalculator. Op format:
// see the top of ../vexflow-cases.mjs.

export function addCases(add, { R, K, NEW, U, ctx }) {
  const BAR = (t) => K(`Barline.type.${t}`);
  const POS = (p) => K(`StaveModifier.Position.${p}`);
  const REP = (t) => K(`Repetition.type.${t}`);
  const VOLTA = (t) => K(`Volta.type.${t}`);
  const CONN = (t) => K(`StaveConnector.type.${t}`);
  const draw = (s) => [["call", s, "setContext", ctx], ["call", s, "draw"]];
  // VexFlowMeasure.resetLayout (see vexflow-cases.mjs).
  const osmdStave = (s, { clef = "treble", fill = "#000000" } = {}) => [
    ["new", s, "Stave", 0, 0, 0, { fill_style: fill, space_above_staff_ln: 0, space_below_staff_ln: 0 }],
    ["set", s, "clef", clef],
    ["call", s, "setBegBarType", BAR("NONE")],
  ];
  const place = (s, x, y, w) => [["call", s, "setWidth", w], ["call", s, "setX", x], ["call", s, "setY", y]];

  // -------------------------------------------------------------------------- repetitions
  {
    const ops = [];
    const types = ["NONE", "CODA_LEFT", "CODA_RIGHT", "SEGNO_LEFT", "SEGNO_RIGHT", "DC", "DC_AL_CODA", "DC_AL_FINE",
      "DS", "DS_AL_CODA", "DS_AL_FINE", "FINE", "TO_CODA"];
    types.forEach((t, i) => {
      const s = `r${i}`;
      const x = 10 + (i % 4) * 170;
      const y = 40 + Math.floor(i / 4) * 110;
      ops.push(["new", s, "Stave", x, y, 170]);
      if (i % 4 === 0) ops.push(["call", s, "addClef", "treble"]);
      const left = t.endsWith("_LEFT");
      ops.push(["call", s, left ? "setRepetitionTypeLeft" : "setRepetitionTypeRight", REP(t), i % 3 === 0 ? 0 : 10]);
      ops.push(...draw(s));
    });
    // drawSymbolText keeps the x_shift it computed: drawing again moves the text.
    ops.push(...draw("r5"));
    add("stave_repetitions_all", "staverepetition.js: every Repetition.type (incl. VexFlowPatch TO_CODA), DC drawn twice",
      ops, { width: 700, height: 420 });
  }

  // OSMD VexFlowMeasure.addWordRepetition: new Repetition(type, beginInstructionsWidth,
  // -RepetitionSymbolsYOffset), xShiftAsPercentOfStaveWidth = 0.4, addModifier at END (LEFT for
  // segno and coda); repeat barlines as addMeasureLine sets them.
  {
    const ops = [];
    const words = [
      ["SEGNO_LEFT", "LEFT"], ["CODA_LEFT", "LEFT"], ["DC", "END"], ["DS", "END"], ["FINE", "END"], ["TO_CODA", "END"],
      ["DC_AL_FINE", "END"], ["DC_AL_CODA", "END"], ["DS_AL_FINE", "END"], ["DS_AL_CODA", "END"],
    ];
    words.forEach(([t, pos], i) => {
      const s = `m${i}`;
      const first = i % 3 === 0;
      ops.push(...osmdStave(s));
      if (first) {
        ops.push(["call", s, "addClef", "treble", "default", U, POS("BEGIN")]);
        ops.push(["call", s, "setKeySignature", "D", U, U]);
      }
      if (i === 1) ops.push(["call", s, "setBegBarType", BAR("REPEAT_BEGIN")]);
      if (i === 4) ops.push(["call", s, "setEndBarType", BAR("REPEAT_END")]);
      if (i === 7) ops.push(["call", s, "setEndBarType", BAR("END")]);
      ops.push(["new", `w${i}`, "Repetition", REP(t), first ? 3.8 : 0, 0]);
      ops.push(["set", `w${i}`, "xShiftAsPercentOfStaveWidth", 0.4]);
      ops.push(["call", s, "addModifier", R(`w${i}`), POS(pos)]);
      ops.push(...place(s, 20 + (i % 3) * 220, 40 + Math.floor(i / 3) * 90, 220));
      ops.push(["probe", `${s}.xShift`, s, "getModifierXShift"]);
      ops.push(...draw(s));
      ops.push(["probe", `${s}.w.x`, `w${i}`, ".x"]);
      ops.push(["probe", `${s}.w.x_shift`, `w${i}`, ".x_shift"]);
    });
    add("osmd_word_repetitions", "VexFlowMeasure.addWordRepetition: every word repetition with OSMD's x shift",
      ops, { width: 720, height: 420 });
  }

  // OSMD VexFlowMeasure.addVolta: setVoltaType(type, endingIndices[0] (a number),
  // VoltaOffset * 10), then a later, higher volta moves the earlier one up through y_shift.
  {
    const ops = [];
    const voltas = [["BEGIN", 1], ["MID", 1], ["END", 1], ["BEGIN_END", 2], ["BEGIN", 3], ["END", 3]];
    voltas.forEach(([t, n], i) => {
      const s = `v${i}`;
      ops.push(...osmdStave(s));
      if (i === 0) ops.push(["call", s, "addClef", "treble", "default", U, POS("BEGIN")]);
      if (i === 2) ops.push(["call", s, "setEndBarType", BAR("REPEAT_END")]);
      if (i === 3) ops.push(["call", s, "setBegBarType", BAR("REPEAT_BEGIN")]);
      ops.push(["call", s, "setVoltaType", VOLTA(t), n, i < 4 ? 25 : 38]);
      ops.push(...place(s, 10 + i * 115, 50, 115));
    });
    ops.push(["let", "mods3", "v3", "getModifiers"]);
    ops.push(["let", "volta3", "mods3", ".2"]);
    ops.push(["set", "volta3", "y_shift", 38]);
    for (let i = 0; i < voltas.length; i++) ops.push(...draw(`v${i}`));
    add("osmd_voltas", "VexFlowMeasure.addVolta: numeric ending numbers, y_shift poked afterwards",
      ops, { width: 720, height: 150 });
  }

  // -------------------------------------------------------------------------- tempo
  {
    const ops = [];
    const tempos = [
      [{ name: "Allegro", duration: "q", dots: 1, bpm: 120 }, 0],
      [{ name: "Adagio", duration: "16", bpm: 60 }, 0],
      [{ name: "Grave", duration: "w", bpm: 40 }, -10],
      [{ duration: "32", dots: 1, bpm: 72 }, 0],
      [{ duration: "64", bpm: 50 }, 0],
      [{ duration: "h", dots: 2, bpm: 66.5 }, 0],
      [{ name: "Presto", bpm: 180 }, 0],
      [{ name: "", duration: "q", bpm: 0 }, 0],
    ];
    tempos.forEach(([tempo, y], i) => {
      const s = `t${i}`;
      ops.push(["new", s, "Stave", 10 + (i % 4) * 175, 60 + Math.floor(i / 4) * 120, 175]);
      ops.push(["call", s, "setTempo", tempo, y]);
      if (i === 3) {
        ops.push(["let", "mods3", s, "getModifiers"]);
        ops.push(["let", "tempo3", "mods3", ".2"]);
        ops.push(["set", "tempo3", "render_options.glyph_font_scale", 38]);
        ops.push(["set", "tempo3", "font.size", 12]);
      }
      ops.push(...draw(s));
    });
    add("stave_tempo_variants", "stavetempo.js: names with notes, beams, dots, glyph scale, no duration, bpm 0",
      ops, { width: 720, height: 300 });
  }

  // VexFlowMusicSheetCalculator.calculateSingleMetronomeMark: setTempo({ bpm, dots (boolean),
  // duration }, MetronomeMarkYShift * 10), then setShiftX on the last modifier.
  {
    const ops = [];
    const marks = [[{ bpm: 120, dots: false, duration: "q" }, -60], [{ bpm: 96, dots: true, duration: "q" }, 0],
      [{ bpm: 60, dots: false, duration: "h" }, 0], [{ bpm: 132, dots: true, duration: "8" }, 0]];
    marks.forEach(([tempo, shiftX], i) => {
      const s = `m${i}`;
      ops.push(...osmdStave(s));
      if (i === 0) {
        ops.push(["call", s, "addClef", "treble", "default", U, POS("BEGIN")]);
        ops.push(["call", s, "addModifier", NEW("TimeSignature", "4/4"), POS("BEGIN")]);
      }
      ops.push(["call", s, "setTempo", tempo, i === 3 ? -24 : -10]);
      ops.push(["let", `mods${i}`, s, "getModifiers"]);
      ops.push(["let", `last${i}`, `mods${i}`, i === 0 ? ".4" : ".2"]);
      ops.push(["call", `last${i}`, "setShiftX", shiftX]);
      ops.push(...place(s, 30 + i * 160, 60, 160));
      ops.push(...draw(s));
    });
    add("osmd_metronome_marks", "VexFlowMusicSheetCalculator: metronome marks with boolean dots and setShiftX",
      ops, { width: 720, height: 140 });
  }

  // -------------------------------------------------------------------------- sections, text
  // VexFlowMusicSheetCalculator.calculateRehearsalMark: setSection(label, 15 (-12 more over a
  // multi-rest), 10 (-20 at a system start), RehearsalMarkFontSize 10).
  {
    const ops = [];
    const marks = [["A", 15, -10, 10], ["B", 15, 10, 10], ["Intro", 3, 10, 10], ["12", 15, 10, U], ["", 15, 10, 10],
      ["Coda", 15, U, U]];
    marks.forEach(([label, y, x, size], i) => {
      const s = `m${i}`;
      ops.push(...osmdStave(s));
      if (i === 0) ops.push(["call", s, "addClef", "treble", "default", U, POS("BEGIN")]);
      ops.push(...place(s, 20 + i * 115, 50, 115));
      ops.push(["call", s, "setSection", label, y, x, size]);
      ops.push(...draw(s));
    });
    add("osmd_rehearsal_marks", "VexFlowMusicSheetCalculator.calculateRehearsalMark: setSection with offsets, font size, empty label",
      ops, { width: 720, height: 130 });
  }

  add("stave_text_osmd_measure_number", "VexFlowMeasure.addMeasureNumber: setText with LEFT justification; setFont", [
    ...osmdStave("m"),
    ["call", "m", "addClef", "treble", "default", U, POS("BEGIN")],
    ...place("m", 40, 50, 250),
    ["call", "m", "setText", 12, POS("ABOVE"), { justification: 1, shift_x: 0, shift_y: 0 }],
    ["call", "m", "setText", "fine", POS("BELOW"), { justification: K("TextNote.Justification.RIGHT"), shift_x: -5 }],
    ["let", "mods", "m", "getModifiers"],
    ["let", "below", "mods", ".4"],
    ["call", "below", "setFont", { family: "Arial", weight: "italic" }],
    ["call", "below", "setShiftX", 30],
    ["call", "m", "setText", "Vln.", POS("LEFT"), { shift_x: 4 }],
    ...draw("m"),
  ], { width: 400, height: 140 });

  add("stave_text_invalid_position", "stavetext.js draw throws InvalidPosition for BEGIN", [
    ["new", "s", "Stave", 10, 10, 300],
    ["call", "s", "setText", "Begin?", POS("BEGIN")],
    ...draw("s"),
  ]);

  // -------------------------------------------------------------------------- connectors
  const twoStaves = (x = 25, w = 300, y1 = 10, y2 = 120) => [["new", "s1", "Stave", x, y1, w], ["new", "s2", "Stave", x, y2, w]];
  const conn = (name, top, bottom, type) => [["new", name, "StaveConnector", R(top), R(bottom)], ["call", name, "setType", type]];
  const src = (t) => `staveconnector_tests.js ${t}`;

  add("staveconnector_single", src("drawSingle"), [
    ...twoStaves(), ...conn("c", "s1", "s2", CONN("SINGLE")), ...draw("s1"), ...draw("s2"), ...draw("c"),
  ], { width: 400, height: 300 });

  add("staveconnector_single_thickness1", src("drawSingle1pxBarlines (connector thickness only)"), [
    ...twoStaves(), ...conn("c", "s1", "s2", CONN("SINGLE")), ["set", "c", "thickness", 1],
    ...draw("s1"), ...draw("s2"), ...draw("c"),
  ], { width: 400, height: 300 });

  add("staveconnector_single_both", src("drawSingleBoth"), [
    ...twoStaves(), ...conn("c", "s1", "s2", CONN("SINGLE_LEFT")), ...conn("c2", "s1", "s2", CONN("SINGLE_RIGHT")),
    ...draw("s1"), ...draw("s2"), ...draw("c"), ...draw("c2"),
  ], { width: 400, height: 300 });

  add("staveconnector_double", src("drawDouble"), [
    ...twoStaves(), ...conn("c", "s1", "s2", CONN("DOUBLE")), ...conn("line", "s1", "s2", CONN("SINGLE")),
    ...draw("s1"), ...draw("s2"), ...draw("c"), ...draw("line"),
  ], { width: 400, height: 300 });

  add("staveconnector_brace", src("drawBrace"), [
    ...twoStaves(100), ...conn("c", "s1", "s2", CONN("BRACE")), ["call", "c", "setText", "Piano"],
    ...conn("line", "s1", "s2", CONN("SINGLE")),
    ...draw("s1"), ...draw("s2"), ...draw("c"), ...draw("line"),
  ], { width: 450, height: 300 });

  add("staveconnector_brace_wide", src("drawBraceWide"), [
    ...twoStaves(25, 300, -20, 200), ...conn("c", "s1", "s2", CONN("BRACE")), ...conn("line", "s1", "s2", CONN("SINGLE")),
    ...draw("s1"), ...draw("s2"), ...draw("c"), ...draw("line"),
  ], { width: 400, height: 300 });

  add("staveconnector_bracket", src("drawBracket"), [
    ...twoStaves(), ...conn("c", "s1", "s2", CONN("BRACKET")), ...conn("line", "s1", "s2", CONN("SINGLE")),
    ...draw("s1"), ...draw("s2"), ...draw("c"), ...draw("line"),
  ], { width: 400, height: 300 });

  add("staveconnector_bold_double_left", src("drawRepeatBegin"), [
    ...twoStaves(),
    ["call", "s1", "setBegBarType", BAR("REPEAT_BEGIN")], ["call", "s2", "setBegBarType", BAR("REPEAT_BEGIN")],
    ...conn("line", "s1", "s2", CONN("BOLD_DOUBLE_LEFT")),
    ...draw("s1"), ...draw("s2"), ...draw("line"),
  ], { width: 400, height: 300 });

  add("staveconnector_bold_double_right", src("drawRepeatEnd"), [
    ...twoStaves(),
    ["call", "s1", "setEndBarType", BAR("REPEAT_END")], ["call", "s2", "setEndBarType", BAR("REPEAT_END")],
    ...conn("line", "s1", "s2", CONN("BOLD_DOUBLE_RIGHT")),
    ...draw("s1"), ...draw("s2"), ...draw("line"),
  ], { width: 400, height: 300 });

  add("staveconnector_thin_double", src("drawThinDouble"), [
    ...twoStaves(),
    ["call", "s1", "setEndBarType", BAR("DOUBLE")], ["call", "s2", "setEndBarType", BAR("DOUBLE")],
    ...conn("line", "s1", "s2", CONN("THIN_DOUBLE")),
    ...draw("s1"), ...draw("s2"), ...draw("line"),
  ], { width: 400, height: 300 });

  const fourStaves = (x2) => [
    ["new", "s1", "Stave", 25, 10, 150], ["new", "s2", "Stave", 25, 120, 150],
    ["new", "s3", "Stave", x2, 10, 150], ["new", "s4", "Stave", x2, 120, 150],
  ];
  const repeatBars = [
    ["call", "s1", "setEndBarType", BAR("REPEAT_END")], ["call", "s2", "setEndBarType", BAR("REPEAT_END")],
    ["call", "s3", "setEndBarType", BAR("END")], ["call", "s4", "setEndBarType", BAR("END")],
    ["call", "s1", "setBegBarType", BAR("REPEAT_BEGIN")], ["call", "s2", "setBegBarType", BAR("REPEAT_BEGIN")],
    ["call", "s3", "setBegBarType", BAR("REPEAT_BEGIN")], ["call", "s4", "setBegBarType", BAR("REPEAT_BEGIN")],
  ];
  const drawFour = [...draw("s1"), ...draw("s2"), ...draw("s3"), ...draw("s4")];

  add("staveconnector_repeat_adjacent", src("drawRepeatAdjacent"), [
    ...fourStaves(175), ...repeatBars,
    ["new", "c1", "StaveConnector", R("s1"), R("s2")], ["new", "c2", "StaveConnector", R("s1"), R("s2")],
    ["new", "c3", "StaveConnector", R("s3"), R("s4")], ["new", "c4", "StaveConnector", R("s3"), R("s4")],
    ["call", "c1", "setType", CONN("BOLD_DOUBLE_LEFT")], ["call", "c2", "setType", CONN("BOLD_DOUBLE_RIGHT")],
    ["call", "c3", "setType", CONN("BOLD_DOUBLE_LEFT")], ["call", "c4", "setType", CONN("BOLD_DOUBLE_RIGHT")],
    ...drawFour, ...draw("c1"), ...draw("c2"), ...draw("c3"), ...draw("c4"),
  ], { width: 400, height: 300 });

  const offsetCase = (name, source, x2, setup) => add(name, src(source), [
    ...fourStaves(x2), ...setup, ...repeatBars,
    ["new", "c1", "StaveConnector", R("s1"), R("s2")], ["new", "c2", "StaveConnector", R("s1"), R("s2")],
    ["new", "c3", "StaveConnector", R("s3"), R("s4")], ["new", "c4", "StaveConnector", R("s3"), R("s4")],
    ["new", "c5", "StaveConnector", R("s3"), R("s4")],
    ["call", "c1", "setType", CONN("BOLD_DOUBLE_LEFT")], ["call", "c2", "setType", CONN("BOLD_DOUBLE_RIGHT")],
    ["call", "c3", "setType", CONN("BOLD_DOUBLE_LEFT")], ["call", "c4", "setType", CONN("BOLD_DOUBLE_RIGHT")],
    ["call", "c5", "setType", CONN("SINGLE_LEFT")],
    ["let", "xs1", "s1", "getModifierXShift"], ["call", "c1", "setXShift", R("xs1")],
    ["let", "xs3", "s3", "getModifierXShift"], ["call", "c3", "setXShift", R("xs3")],
    ["probe", "c1.x_shift", "c1", ".x_shift"], ["probe", "c3.x_shift", "c3", ".x_shift"],
    ...drawFour, ...draw("c1"), ...draw("c2"), ...draw("c3"), ...draw("c4"), ...draw("c5"),
  ], { width: 400, height: 300 });

  offsetCase("staveconnector_repeat_offset", "drawRepeatOffset", 185, [
    ["call", "s1", "addClef", "bass"], ["call", "s2", "addClef", "alto"],
    ["call", "s3", "addClef", "treble"], ["call", "s4", "addClef", "tenor"],
    ["call", "s3", "addKeySignature", "Ab"], ["call", "s4", "addKeySignature", "Ab"],
    ["call", "s1", "addTimeSignature", "4/4"], ["call", "s2", "addTimeSignature", "4/4"],
    ["call", "s3", "addTimeSignature", "6/8"], ["call", "s4", "addTimeSignature", "6/8"],
  ]);
  offsetCase("staveconnector_repeat_offset2", "drawRepeatOffset2", 175, [
    ["call", "s1", "addClef", "treble"], ["call", "s2", "addClef", "bass"],
    ["call", "s3", "addClef", "alto"], ["call", "s4", "addClef", "treble"],
    ["call", "s1", "addTimeSignature", "4/4"], ["call", "s2", "addTimeSignature", "4/4"],
    ["call", "s3", "addTimeSignature", "6/8"], ["call", "s4", "addTimeSignature", "6/8"],
  ]);

  {
    const ops = [];
    [10, 100, 190, 280, 370, 460, 560].forEach((y, i) => ops.push(["new", `s${i + 1}`, "Stave", 150, y, 300]));
    ops.push(["call", "s1", "setText", "Violin", K("Modifier.Position.LEFT")]);
    ops.push(...conn("single", "s1", "s7", CONN("SINGLE")));
    ops.push(["new", "double", "StaveConnector", R("s2"), R("s3")], ["new", "bracket", "StaveConnector", R("s4"), R("s7")],
      ["new", "none", "StaveConnector", R("s4"), R("s5")], ["new", "brace", "StaveConnector", R("s6"), R("s7")]);
    ops.push(["call", "double", "setType", CONN("DOUBLE")], ["call", "bracket", "setType", CONN("BRACKET")],
      ["call", "brace", "setType", CONN("BRACE")], ["call", "brace", "setXShift", -5]);
    ops.push(["call", "double", "setText", "Piano"], ["call", "none", "setText", "Multiple", { shift_y: -15 }],
      ["call", "none", "setText", "Line Text", { shift_y: 15 }], ["call", "brace", "setText", "Harpsichord"]);
    for (let i = 1; i <= 7; i++) ops.push(...draw(`s${i}`));
    for (const c of ["single", "double", "bracket", "none", "brace"]) ops.push(...draw(c));
    add("staveconnector_combined", src("drawCombined"), ops, { width: 550, height: 700 });
  }

  add("staveconnector_api", "staveconnector.js setType by name and out of range, setFont, NONE", [
    ...twoStaves(80),
    ["new", "c", "StaveConnector", R("s1"), R("s2")],
    ["probe", "default type", "c", ".type"],
    ["call", "c", "setType", "bracket"],
    ["probe", "by name", "c", ".type"],
    ["call", "c", "setType", 42],
    ["call", "c", "setType", -1],
    ["probe", "out of range kept", "c", ".type"],
    ["call", "c", "setType", "singleRight"],
    ["call", "c", "setFont", { family: "Arial", size: 10 }],
    ["call", "c", "setText", "Right?", { shift_x: 10 }],
    ...draw("s1"), ...draw("s2"), ...draw("c"),
    ["new", "n", "StaveConnector", R("s1"), R("s2")],
    ["call", "n", "setType", "none"],
    ["call", "n", "setText", "Grp."],
    ...draw("n"),
    ["new", "b", "StaveConnector", R("s1"), R("s1")],
    ["call", "b", "setType", "brace"],
    ...draw("b"),
  ], { width: 420, height: 300 });

  // VexFlowInstrumentBracket / VexFlowInstrumentBrace: new StaveConnector(first, last)
  // .setType(BRACKET).setXShift(depth * -5), a brace then switching the type to BRACE; drawn
  // after the measures. VexFlowMusicSystem.createSystemLine: lineTo connectors (SINGLE at the
  // system start, BOLD_DOUBLE_LEFT shifted by getModifierXShift(0) past the begin
  // instructions, BOLD_DOUBLE_RIGHT, THIN_DOUBLE, SINGLE_RIGHT).
  {
    const ops = [];
    const rows = [["a", 20, "treble"], ["b", 110, "bass"], ["c", 200, "treble"]];
    for (const [n, y, clef] of rows) {
      ops.push(...osmdStave(`${n}1`, { clef }));
      ops.push(["call", `${n}1`, "addClef", clef, "default", U, POS("BEGIN")]);
      ops.push(["call", `${n}1`, "setKeySignature", "Eb", U, U]);
      ops.push(["call", `${n}1`, "addModifier", NEW("TimeSignature", "3/4"), POS("BEGIN")]);
      ops.push(["call", `${n}1`, "setBegBarType", BAR("REPEAT_BEGIN")]);
      ops.push(["call", `${n}1`, "setEndBarType", BAR("REPEAT_END")]);
      ops.push(...place(`${n}1`, 70, y, 260));
      ops.push(...osmdStave(`${n}2`, { clef }));
      ops.push(["call", `${n}2`, "setEndBarType", n === "c" ? BAR("END") : BAR("DOUBLE")]);
      ops.push(...place(`${n}2`, 330, y, 220));
    }
    ops.push(["new", "first", "StaveConnector", R("a1"), R("c1")], ["call", "first", "setType", CONN("SINGLE")]);
    ops.push(["let", "xs", "a1", "getModifierXShift", 0]);
    ops.push(["new", "rep", "StaveConnector", R("a1"), R("c1")], ["call", "rep", "setType", CONN("BOLD_DOUBLE_LEFT")],
      ["call", "rep", "setXShift", R("xs")]);
    ops.push(["new", "repEnd", "StaveConnector", R("a1"), R("c1")],
      ["call", "repEnd", "setType", CONN("BOLD_DOUBLE_RIGHT")]);
    ops.push(["new", "thin", "StaveConnector", R("a2"), R("b2")], ["call", "thin", "setType", CONN("THIN_DOUBLE")]);
    ops.push(["new", "fin", "StaveConnector", R("c2"), R("c2")], ["call", "fin", "setType", CONN("BOLD_DOUBLE_RIGHT")]);
    ops.push(["new", "right", "StaveConnector", R("a2"), R("c2")], ["call", "right", "setType", CONN("SINGLE_RIGHT")]);
    ops.push(["new", "bracket", "StaveConnector", R("a1"), R("c1")], ["call", "bracket", "setType", CONN("BRACKET")],
      ["call", "bracket", "setXShift", 0]);
    ops.push(["new", "brace", "StaveConnector", R("b1"), R("c1")], ["call", "brace", "setType", CONN("BRACKET")],
      ["call", "brace", "setXShift", -5], ["call", "brace", "setType", CONN("BRACE")]);
    for (const [n] of rows) ops.push(...draw(`${n}1`), ...draw(`${n}2`));
    for (const c of ["first", "rep", "repEnd", "thin", "fin", "right", "bracket", "brace"]) ops.push(...draw(c));
    for (const c of ["bracket", "brace"]) {
      ops.push(["probe", `${c}.x_shift`, c, ".x_shift"], ["probe", `${c}.thickness`, c, ".thickness"]);
    }
    add("osmd_system_connectors", "VexFlowInstrumentBrace/Bracket and VexFlowMusicSystem system lines over 3 staves",
      ops, { width: 600, height: 300 });
  }

  // -------------------------------------------------------------------------- multi-measure rests
  // vf.Stave(params) is new Stave(x, y, width, { spacing_between_lines_px: 10 } or params.options);
  // vf.MultiMeasureRest(params) is new MultiMeasureRest(params.number_of_measures, params);
  // vf.draw() draws every stave, then every rest.
  {
    const params = [
      { number_of_measures: 2, show_number: false },
      { number_of_measures: 2 },
      { number_of_measures: 2, line_thickness: 8, serif_thickness: 3 },
      { number_of_measures: 1, use_symbols: true },
      { number_of_measures: 2, use_symbols: true },
      { number_of_measures: 3, use_symbols: true },
      { number_of_measures: 4, use_symbols: true },
      { number_of_measures: 5, use_symbols: true },
      { number_of_measures: 6, use_symbols: true },
      { number_of_measures: 7, use_symbols: true },
      { number_of_measures: 8, use_symbols: true },
      { number_of_measures: 9, use_symbols: true },
      { number_of_measures: 10, use_symbols: true },
      { number_of_measures: 11, use_symbols: true },
      { number_of_measures: 11, use_symbols: false, padding_left: 20, padding_right: 20 },
      { number_of_measures: 11, use_symbols: true, symbol_spacing: 5 },
      { number_of_measures: 11, use_symbols: false, line: 3, number_line: 2 },
      { number_of_measures: 11, use_symbols: true, line: 3, number_line: 2 },
      [{ options: { spacing_between_lines_px: 15 } }, { number_of_measures: 12 }],
      [{ options: { spacing_between_lines_px: 15 } }, { number_of_measures: 9, use_symbols: true }],
      [{ options: { spacing_between_lines_px: 15 } },
        { number_of_measures: 12, spacing_between_lines_px: 15, number_glyph_point: 40 * 1.5 }],
      [{ options: { spacing_between_lines_px: 15 } },
        { number_of_measures: 9, spacing_between_lines_px: 15, use_symbols: true, number_glyph_point: 40 * 1.5 }],
      [{ options: { spacing_between_lines_px: 15 } },
        { number_of_measures: 9, spacing_between_lines_px: 15, use_symbols: true, number_glyph_point: 40 * 1.5,
          semibrave_rest_glyph_scale: 39 * 1.5 }],
    ];
    const ops = [];
    const width = 910;
    const staveWidth = 100;
    let x = 0;
    let y = 0;
    params.forEach((param, i) => {
      if (x + staveWidth * 2 > width) {
        x = 0;
        y += 80;
      }
      const [staveParams, restParams] = param.length ? param : [{}, param];
      ops.push(["new", `s${i}`, "Stave", x, y, staveWidth, staveParams.options ?? { spacing_between_lines_px: 10 }]);
      x += staveWidth;
      const { number_of_measures: n, ...options } = restParams;
      ops.push(["new", `r${i}`, "MultiMeasureRest", n, options]);
      ops.push(["call", `r${i}`, "setStave", R(`s${i}`)]);
    });
    params.forEach((_, i) => ops.push(...draw(`s${i}`)));
    params.forEach((_, i) => ops.push(...draw(`r${i}`)));
    ops.push(["probe", "r0.xs", "r0", "getXs"]);
    ops.push(["probe", "r14.xs", "r14", "getXs"]);
    ops.push(["call", "ctx", "save"]);
    ops.push(["call", "ctx", "setFont", "Times", 16, "bold"]);
    ops.push(["call", "ctx", "measureText", "TACET"]);
    ops.push(["call", "ctx", "restore"]);
    add("multimeasurerest_simple", "multimeasurerest_tests.js simple0 (TACET text placed by hand)", ops,
      { width: 910, height: 300 });
  }

  {
    const params = [
      [{ clef: "treble" }, {}],
      [{ clef: "treble", keySig: "G" }, {}],
      [{ clef: "treble", timeSig: "4/4", keySig: "G" }, {}],
      [{ clef: "treble", endClef: "bass" }, {}],
      [{ clef: "treble", endKeySig: "F" }, {}],
      [{ clef: "treble", endTimeSig: "2/4" }, {}],
      [{ clef: "treble", endClef: "bass", endTimeSig: "2/4" }, {}],
      [{ clef: "treble", endClef: "bass", endTimeSig: "2/4" }, { use_symbols: true }],
    ];
    const ops = [];
    let x = 0;
    let y = 0;
    params.forEach(([o, restOptions], i) => {
      if (x + 150 > 910) {
        x = 0;
        y += 80;
      }
      const s = `s${i}`;
      ops.push(["new", s, "Stave", x, y, 150, { spacing_between_lines_px: 10 }]);
      x += 150;
      if (o.clef) ops.push(["call", s, "addClef", o.clef]);
      if (o.timeSig) ops.push(["call", s, "addTimeSignature", o.timeSig]);
      if (o.keySig) ops.push(["call", s, "addKeySignature", o.keySig]);
      if (o.endClef) ops.push(["call", s, "addEndClef", o.endClef]);
      if (o.endKeySig) ops.push(["call", s, "setEndKeySignature", o.endKeySig]);
      if (o.endTimeSig) ops.push(["call", s, "setEndTimeSignature", o.endTimeSig]);
      ops.push(["new", `r${i}`, "MultiMeasureRest", 5, restOptions]);
      ops.push(["call", `r${i}`, "setStave", R(s)]);
    });
    params.forEach((_, i) => ops.push(...draw(`s${i}`)));
    params.forEach((_, i) => ops.push(...draw(`r${i}`), ["probe", `r${i}.xs`, `r${i}`, "getXs"]));
    add("multimeasurerest_stave_modifiers", "multimeasurerest_tests.js staveWithModifiers", ops,
      { width: 910, height: 200 });
  }

  // VexFlowMultiRestMeasure.draw: openGroup() for the measure, stave.draw(), openGroup("multirest"),
  // rest.setStave(stave).draw(), closeGroup() twice. The rest is new MultiMeasureRest(n, {}).
  add("osmd_multirest_measure", "VexFlowMultiRestMeasure: a multi-measure rest after a clef and before a repeat end", [
    ...osmdStave("m"),
    ["call", "m", "addClef", "treble", "default", U, POS("BEGIN")],
    ["call", "m", "setKeySignature", "Bb", U, U],
    ["call", "m", "addModifier", NEW("TimeSignature", "4/4"), POS("BEGIN")],
    ["call", "m", "setEndBarType", BAR("REPEAT_END")],
    ...place("m", 30, 40, 300),
    ["new", "rest", "MultiMeasureRest", 14, {}],
    ...osmdStave("m2"),
    ["call", "m2", "setEndBarType", BAR("END")],
    ["call", "m2", "addEndClef", "bass", "small"],
    ...place("m2", 330, 40, 200),
    ["new", "rest2", "MultiMeasureRest", 3, {}],
    ["call", "ctx", "openGroup"],
    ...draw("m"),
    ["call", "ctx", "openGroup", "multirest"],
    ["call", "rest", "setStave", R("m")],
    ...draw("rest"),
    ["call", "ctx", "closeGroup"],
    ["call", "ctx", "closeGroup"],
    ["call", "ctx", "openGroup"],
    ...draw("m2"),
    ["call", "ctx", "openGroup", "multirest"],
    ["call", "rest2", "setStave", R("m2")],
    ...draw("rest2"),
    ["call", "ctx", "closeGroup"],
    ["call", "ctx", "closeGroup"],
    ["probe", "rest.xs", "rest", "getXs"],
    ["probe", "rest2.xs", "rest2", "getXs"],
  ], { width: 560, height: 130 });

  // -------------------------------------------------------------------------- tab staves
  add("tabstave_draw", "tabstave_tests.js draw", [
    ["new", "s", "TabStave", 10, 10, 300],
    ["call", "s", "setNumLines", 6],
    ...draw("s"),
    ["probe", "yForNote0", "s", "getYForNote", 0],
    ["probe", "yForLine5", "s", "getYForLine", 5],
    ["probe", "yForLine0", "s", "getYForLine", 0],
    ["probe", "yForLine4", "s", "getYForLine", 4],
    ["probe", "yForGlyphs", "s", "getYForGlyphs"],
  ], { width: 400, height: 160 });

  add("tabstave_vertical_bar", "tabstave_tests.js drawVerticalBar", [
    ["new", "s", "TabStave", 10, 10, 300],
    ["call", "s", "setNumLines", 6],
    ["call", "s", "setContext", ctx],
    ["call", "s", "drawVerticalBar", 50, true],
    ["call", "s", "drawVerticalBar", 100, true],
    ["call", "s", "drawVerticalBar", 150, false],
    ["call", "s", "setEndBarType", BAR("END")],
    ["call", "s", "draw"],
  ], { width: 400, height: 160 });

  // VexFlowTabMeasure.resetLayout: new TabStave(0, 0, 0, { space_above_staff_ln: 0,
  // space_below_staff_ln: 0, num_lines }), the tab clef, a time signature; draw() also draws a
  // multi-measure rest on it.
  add("osmd_tab_measure", "VexFlowTabMeasure: tab staves with 6 and 4 lines, tab clef, time signature, multi-rest", [
    ["new", "t", "TabStave", 0, 0, 0, { space_above_staff_ln: 0, space_below_staff_ln: 0, num_lines: 6 }],
    ["call", "t", "addClef", "tab", U, U, POS("BEGIN")],
    ["call", "t", "addModifier", NEW("TimeSignature", "4/4"), POS("BEGIN")],
    ...place("t", 20, 20, 260),
    ["call", "t", "setEndBarType", BAR("DOUBLE")],
    ...draw("t"),
    ["new", "rest", "MultiMeasureRest", 4, {}],
    ["call", "rest", "setStave", R("t")],
    ...draw("rest"),
    ["probe", "t.yForGlyphs", "t", "getYForGlyphs"],
    ["probe", "t.noteStartX", "t", "getNoteStartX"],
    ["new", "b", "TabStave", 0, 0, 0, { space_above_staff_ln: 0, space_below_staff_ln: 0, num_lines: 4 }],
    ["call", "b", "addTabGlyph"],
    ...place("b", 20, 120, 260),
    ...draw("b"),
    ["probe", "b.yForGlyphs", "b", "getYForGlyphs"],
    ["probe", "b.bottomY", "b", "getBottomY"],
  ], { width: 300, height: 220 });
}
