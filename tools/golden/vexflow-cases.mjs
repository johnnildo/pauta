// Golden cases for pauta-engrave, adapted from VexFlow 1.2.93's tests/ (and OSMD's usage).
//
// A case is a list of ops, interpreted by tools/golden/vexflow.mjs against Vex.Flow and by
// crates/pauta-engrave/tests/golden.rs against the port:
//   ["new", name, "Class", ...args]          env[name] = new VF.Class(...args)
//   ["call", target, "method", ...args]      target.method(...args)
//   ["let", name, target, "method", ...args] env[name] = target.method(...args); ".a.b" reads
//   ["set", target, "a.b", value]            target.a.b = value
//   ["each", target, "method", ...args]      el.method(...args) for each el of the array target;
//                                            a method ".a.b" sets el.a.b = args[0] instead
//   ["probe", label, target, "method", ...]  records the result; ".a.b" reads a property
// target: an env name, "VF.Class" (static) or "VF" (the Vex.Flow namespace, for tables.js
// functions). Args: JSON values, {$: name} (env ref), {$c: "Class.CONST.PATH"} (VF constant),
// {$new: ["Class", ...args]}, {$u: 1} (undefined). `ctx` is the context.
//
// VexFlow tests built with Factory/EasyScore are rewritten with plain constructors
// (`vf.Stave()` is `new Stave(0, 0, rendererWidth - 10, { spacing_between_lines_px: 10 })`).
// Cases that also draw notes are split: the stave-only part here, the rest added by whoever
// ports the note classes.

import { readFileSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";

const R = (name) => ({ $: name });
const K = (p) => ({ $c: p });
const NEW = (cls, ...args) => ({ $new: [cls, ...args] });
const U = { $u: 1 };
const ctx = R("ctx");

export const cases = [];
const add = (name, source, ops, size = {}) => cases.push({ name, source, ...size, ops });

const BAR = (t) => K(`Barline.type.${t}`);
const POS = (p) => K(`StaveModifier.Position.${p}`);
const draw = (s) => [["call", s, "setContext", ctx], ["call", s, "draw"]];
const factoryStave = (name, rendererWidth) =>
  ["new", name, "Stave", 0, 0, rendererWidth - 10, { spacing_between_lines_px: 10 }];
const probeGeometry = (s) => [
  ["probe", `${s}.noteStartX`, s, "getNoteStartX"],
  ["probe", `${s}.noteEndX`, s, "getNoteEndX"],
  ["probe", `${s}.xShift`, s, "getModifierXShift"],
];

// ---------------------------------------------------------------------------- glyphs, tables
{
  const font = readFileSync(join(process.env.VEXFLOW_SRC ?? join(homedir(), "repos/reference/vexflow-1.2.93-osmd/src"),
    "fonts/vexflow_font.js"), "utf8");
  const codes = [...font.matchAll(/^"([^"]+)":\{[^\n]*"o":"/gm)].map((m) => m[1]);
  const ops = [];
  for (const code of codes) {
    ops.push(["new", "g", "Glyph", code, 40]);
    ops.push(["probe", code, "g", "getMetrics"]);
  }
  for (const [code, point] of [["v83", 32], ["vb", 39], ["v18", 38], ["v4e", 38], ["v1", 40], ["v8", 18]]) {
    ops.push(["new", "g", "Glyph", code, point]);
    ops.push(["probe", `${code}@${point}`, "g", "getMetrics"]);
  }
  add("glyph_metrics", "every glyph's getMetrics (the bbox quirk of glyph.js)", ops);
}

add("glyph_render", "Glyph.renderGlyph and render", [
  ["call", "VF.Glyph", "renderGlyph", ctx, 10, 50, 40, "v83"],
  ["call", "VF.Glyph", "renderGlyph", ctx, 60, 50, 38, "v44"],
  ["new", "g", "Glyph", "v1d", 39],
  ["call", "g", "render", ctx, 100, 60],
]);

{
  const ops = [];
  const keys = ["c/4", "C/5", "f#/3", "bb/4", "e##/6", "dbb/2", "b/4", "r/4", "x/3", "g/4/x2", "a/4/d0", "c/4/t1", "e/5/TI",
    "c/1", "a/7", "cn/4"];
  for (const k of keys) ops.push(["probe", `kp ${k}`, "VF", "keyProperties", k]);
  for (const clef of ["bass", "alto", "tenor", "soprano", "percussion", "mezzo-soprano", "baritone-c", "baritone-f",
    "subbass", "french"]) {
    ops.push(["probe", `kp c/4 ${clef}`, "VF", "keyProperties", "c/4", clef]);
  }
  ops.push(["probe", "kp 8va", "VF", "keyProperties", "c/5", "treble", { octave_shift: 1 }]);
  ops.push(["probe", "kp 8vb", "VF", "keyProperties", "c/3", "bass", { octave_shift: -1 }]);
  for (const k of ["C", "Am", "F", "Bb", "Eb", "Ab", "Db", "Gb", "Cb", "G", "D", "A", "E", "B", "F#", "C#", "G#m", "Ebm"]) {
    ops.push(["probe", `ks ${k}`, "VF", "keySignature", k]);
  }
  for (const d of ["1/2", "1", "2", "4", "8", "16", "32", "64", "128", "256", "w", "h", "q", "b"]) {
    ops.push(["probe", `ticks ${d}`, "VF", "durationToTicks", d]);
    ops.push(["probe", `number ${d}`, "VF", "durationToNumber", d]);
  }
  for (const s of ["q", "8dr", "4dd", "1/2", "16s", "4/x", "12/", "qd", "32m", "hh", "8n", "2dr"]) {
    ops.push(["probe", `dur ${s}`, "VF", "parseNoteDurationString", s]);
  }
  for (const c of ["treble", "bass", "french"]) ops.push(["probe", `clef ${c}`, "VF", "clefProperties", c]);
  ops.push(["probe", "textWidth", "VF", "textWidth", "12"]);
  add("tables_lookups", "tables.js keyProperties, keySignature, durations", ops);
}
add("tables_bad_key", "tables.js keyProperties throws", [["probe", "bad", "VF", "keyProperties", "h/4"]]);
add("tables_bad_duration", "tables.js durationToTicks throws", [["probe", "bad", "VF", "durationToTicks", "3"]]);

// ---------------------------------------------------------------------------- stave_tests.js
add("stave_plain", "stave_tests.js draw", [
  ["new", "stave", "Stave", 10, 10, 300],
  ["call", "stave", "setContext", ctx],
  ["call", "stave", "draw"],
  ["probe", "yForNote", "stave", "getYForNote", 0],
  ["probe", "yForLine", "stave", "getYForLine", 5],
  ["probe", "noteStartX", "stave", "getNoteStartX"],
]);

add("stave_draw", "stave_tests.js draw / stavemodifier_tests.js draw", [
  ["new", "stave", "Stave", 10, 10, 300],
  ...draw("stave"),
  ["probe", "yForNote(0)", "stave", "getYForNote", 0],
  ["probe", "yForLine(5)", "stave", "getYForLine", 5],
  ["probe", "yForLine(0)", "stave", "getYForLine", 0],
  ["probe", "yForLine(4)", "stave", "getYForLine", 4],
  ["probe", "bottomY", "stave", "getBottomY"],
  ["probe", "bottomLineY", "stave", "getBottomLineY"],
  ["probe", "topText", "stave", "getYForTopText", 1],
  ["probe", "bottomText", "stave", "getYForBottomText", 2],
  ["probe", "lineForY", "stave", "getLineForY", 75],
  ["probe", "height", "stave", "getHeight"],
  ["probe", "endX", "stave", "getNoteEndX"],
  ["probe", "tieEndX", "stave", "getTieEndX"],
]);

add("stave_open", "stave_tests.js drawOpenStave", [
  ["new", "s1", "Stave", 10, 10, 300, { left_bar: false }],
  ...draw("s1"),
  ["new", "s2", "Stave", 10, 150, 300, { right_bar: false }],
  ...draw("s2"),
  ...probeGeometry("s1"),
  ...probeGeometry("s2"),
]);

add("stave_vertical_bar", "stave_tests.js drawVerticalBar", [
  ["new", "stave", "Stave", 10, 10, 300],
  ...draw("stave"),
  ["call", "stave", "drawVerticalBar", 50, true],
  ["call", "stave", "drawVerticalBar", 150, false],
  ["call", "stave", "drawVertical", 250, true],
  ["call", "stave", "drawVertical", 300],
]);

add("stavemodifier_vertical_bar", "stavemodifier_tests.js drawVerticalBar", [
  ["new", "stave", "Stave", 10, 10, 300],
  ...draw("stave"),
  ["call", "stave", "drawVerticalBar", 100],
  ["call", "stave", "drawVerticalBar", 150],
  ["call", "stave", "drawVerticalBar", 300],
]);

add("stave_multiple_measures", "stave_tests.js drawMultipleMeasures (staves only, no setSection)", [
  ["new", "bar1", "Stave", 10, 50, 200],
  ["call", "bar1", "setBegBarType", BAR("REPEAT_BEGIN")],
  ["call", "bar1", "setEndBarType", BAR("DOUBLE")],
  ["call", "bar1", "addClef", "treble"],
  ...draw("bar1"),
  ["new", "bar2", "Stave", 210, 50, 300],
  ["call", "bar2", "setEndBarType", BAR("END")],
  ...draw("bar2"),
  ...probeGeometry("bar1"),
  ...probeGeometry("bar2"),
]);

add("stave_repeats", "stave_tests.js drawRepeats (staves only)", [
  ["new", "bar1", "Stave", 10, 0, 250],
  ["call", "bar1", "setBegBarType", BAR("REPEAT_BEGIN")],
  ["call", "bar1", "setEndBarType", BAR("REPEAT_END")],
  ["call", "bar1", "addClef", "treble"],
  ["call", "bar1", "addKeySignature", "A"],
  ...draw("bar1"),
  ["new", "bar2", "Stave", 260, 0, 250],
  ["call", "bar2", "setBegBarType", BAR("REPEAT_BEGIN")],
  ["call", "bar2", "setEndBarType", BAR("REPEAT_END")],
  ...draw("bar2"),
  ["new", "bar3", "Stave", 510, 0, 50],
  ...draw("bar3"),
  ["probe", "bar1.xShift", "bar1", "getModifierXShift"],
  ["new", "bar4", "Stave", 560, 0, 250],
  ["call", "bar4", "setBegBarType", BAR("REPEAT_BEGIN")],
  ["call", "bar4", "setEndBarType", BAR("REPEAT_END")],
  ...draw("bar4"),
  ...probeGeometry("bar1"),
  ...probeGeometry("bar2"),
  ...probeGeometry("bar3"),
  ...probeGeometry("bar4"),
]);

{
  // stave_tests.js drawEndModifiersTest, without the notes.
  const ops = [];
  let n = 0;
  const staveWidth = 230;
  const blockHeight = 80;
  let x = 10;
  let y = 0;
  const drawAStave = (x, y, width, begMods, endMods) => {
    const s = `s${n++}`;
    ops.push(["new", s, "Stave", x, y, width - 10]);
    if (begMods.barLine !== undefined) ops.push(["call", s, "setBegBarType", BAR(begMods.barLine)]);
    if (begMods.clef !== undefined) ops.push(["call", s, "addClef", begMods.clef]);
    if (begMods.keySig !== undefined) ops.push(["call", s, "addKeySignature", begMods.keySig]);
    if (begMods.timeSig !== undefined) ops.push(["call", s, "setTimeSignature", begMods.timeSig]);
    if (endMods.barLine !== undefined) ops.push(["call", s, "setEndBarType", BAR(endMods.barLine)]);
    if (endMods.clef !== undefined) ops.push(["call", s, "addEndClef", endMods.clef]);
    if (endMods.keySig !== undefined) ops.push(["call", s, "setEndKeySignature", endMods.keySig]);
    if (endMods.timeSig !== undefined) ops.push(["call", s, "setEndTimeSignature", endMods.timeSig]);
    ops.push(...draw(s), ...probeGeometry(s));
  };
  const drawAStaves = (endBarLine) => {
    drawAStave(x, y, staveWidth + 50, { barLine: "REPEAT_BEGIN", clef: "treble", keySig: "A" },
      { barLine: endBarLine, clef: "bass" });
    x += staveWidth + 50;
    drawAStave(x, y, staveWidth, { barLine: "REPEAT_BEGIN" }, { barLine: endBarLine, keySig: "E" });
    x += staveWidth;
    drawAStave(x, y, staveWidth, { barLine: "REPEAT_BEGIN" }, { barLine: endBarLine, timeSig: "2/4" });
    x += staveWidth;
    x = 10;
    y += blockHeight;
    drawAStave(x, y, staveWidth, { barLine: "REPEAT_BEGIN" }, { barLine: endBarLine, clef: "bass", timeSig: "2/4" });
    x += staveWidth;
    drawAStave(x, y, staveWidth, { barLine: "REPEAT_BEGIN" }, { barLine: endBarLine, clef: "treble", keySig: "Ab" });
    x += staveWidth;
    drawAStave(x, y, staveWidth, { barLine: "REPEAT_BEGIN" },
      { barLine: endBarLine, clef: "bass", keySig: "Ab", timeSig: "2/4" });
    x += staveWidth;
  };
  for (const bar of ["SINGLE", "DOUBLE", "REPEAT_END", "REPEAT_BOTH"]) {
    if (bar !== "SINGLE") y += blockHeight + 10;
    x = 10;
    drawAStaves(bar);
  }
  add("stave_end_modifiers", "stave_tests.js drawEndModifiersTest (staves only)", ops, { width: 800, height: 700 });
}

add("stave_line_config_single", "stave_tests.js configureSingleLine", [
  ["new", "stave", "Stave", 10, 10, 300],
  ["call", "stave", "setConfigForLine", 0, { visible: true }],
  ["call", "stave", "setConfigForLine", 1, { visible: false }],
  ["call", "stave", "setConfigForLine", 2, { visible: true }],
  ["call", "stave", "setConfigForLine", 3, { visible: false }],
  ["call", "stave", "setConfigForLine", 4, { visible: true }],
  ...draw("stave"),
  ["probe", "config", "stave", "getConfigForLines"],
]);

add("stave_line_config_all", "stave_tests.js configureAllLines", [
  ["new", "stave", "Stave", 10, 10, 300],
  ["call", "stave", "setConfigForLines", [{ visible: false }, null, { visible: false }, { visible: true }, { visible: false }]],
  ...draw("stave"),
  ["probe", "config", "stave", "getConfigForLines"],
]);

add("stave_line_config_error", "stave.js setConfigForLine range check", [
  ["new", "stave", "Stave", 10, 10, 300],
  ["call", "stave", "setConfigForLine", 5, { visible: true }],
]);

add("stave_measure_number", "stave.js draw with setMeasure (measure number text)", [
  ["new", "s1", "Stave", 30, 10, 200],
  ["call", "s1", "setMeasure", 1],
  ...draw("s1"),
  ["new", "s2", "Stave", 230, 10, 200],
  ["call", "s2", "setMeasure", 17],
  ...draw("s2"),
  ["new", "s3", "Stave", 430, 10, 60, { spacing_between_lines_px: 8, num_lines: 4 }],
  ["call", "s3", "setMeasure", 123],
  ...draw("s3"),
]);

add("stave_set_x_width", "stave.js setX/setWidth/setNumLines after formatting", [
  ["new", "s", "Stave", 10, 10, 300],
  ["call", "s", "addClef", "bass"],
  ["call", "s", "addKeySignature", "Eb"],
  ["call", "s", "addTimeSignature", "3/4"],
  ...probeGeometry("s"),
  ["call", "s", "setX", 40],
  ["call", "s", "setWidth", 250],
  ["call", "s", "setY", 30],
  ...probeGeometry("s"),
  ...draw("s"),
  ["call", "s", "setNumLines", 3],
  ...draw("s"),
  ["probe", "bottomLineBottomY", "s", "getBottomLineBottomY"],
]);

// ---------------------------------------------------------------------------- stavemodifier_tests.js
add("stavemodifier_begin_end", "stavemodifier_tests.js drawBeginAndEnd", [
  ["new", "stave", "Stave", 10, 10, 400],
  ["call", "stave", "setContext", ctx],
  ["call", "stave", "setTimeSignature", "C|"],
  ["call", "stave", "setKeySignature", "Db"],
  ["call", "stave", "setClef", "treble"],
  ["call", "stave", "setBegBarType", BAR("REPEAT_BEGIN")],
  ["call", "stave", "setEndClef", "alto"],
  ["call", "stave", "setEndTimeSignature", "9/8"],
  ["call", "stave", "setEndKeySignature", "G", "C#"],
  ["call", "stave", "setEndBarType", BAR("DOUBLE")],
  ["call", "stave", "draw"],
  ...probeGeometry("stave"),
  ["call", "stave", "setY", 100],
  ["call", "stave", "setTimeSignature", "3/4"],
  ["call", "stave", "setKeySignature", "G", "C#"],
  ["call", "stave", "setClef", "bass"],
  ["call", "stave", "setBegBarType", BAR("SINGLE")],
  ["call", "stave", "setClef", "treble", U, U, POS("END")],
  ["call", "stave", "setTimeSignature", "C", U, POS("END")],
  ["call", "stave", "setKeySignature", "F", U, POS("END")],
  ["call", "stave", "setEndBarType", BAR("SINGLE")],
  ["call", "stave", "draw"],
  ...probeGeometry("stave"),
], { width: 500, height: 240 });

// ---------------------------------------------------------------------------- clef_tests.js
{
  const clefs = [
    ["treble"], ["treble", "8va"], ["treble", "8vb"], ["alto"], ["tenor"], ["soprano"], ["bass"], ["bass", "8vb"],
    ["mezzo-soprano"], ["baritone-c"], ["baritone-f"], ["subbass"], ["percussion"], ["french"],
  ];
  for (const [name, size, end] of [
    ["clef_draw", "default", false], ["clef_end", "default", true],
    ["clef_small", "small", false], ["clef_small_end", "small", true],
  ]) {
    const ops = [factoryStave("stave", 800)];
    if (end) ops.push(["call", "stave", "addClef", "bass", size === "default" ? U : size]);
    for (const [type, annotation] of clefs) {
      const args = [type, size === "default" && !annotation ? U : size];
      if (annotation) args.push(annotation);
      ops.push(["call", "stave", end ? "addEndClef" : "addClef", ...args]);
    }
    if (!end) ops.push(["call", "stave", "addEndClef", "treble", size === "default" ? U : size]);
    ops.push(...draw("stave"), ...probeGeometry("stave"));
    add(name, `clef_tests.js ${name.replace("clef_", "")}`, ops, { width: 800, height: 120 });
  }
}

add("clef_set_type", "stave.js setClef on an existing clef (width stays), clef.js 8vb", [
  ["new", "s", "Stave", 10, 10, 300],
  ["call", "s", "setClef", "treble"],
  ["call", "s", "setKeySignature", "D"],
  ...draw("s"),
  ["call", "s", "setClef", "bass", "small", "8vb"],
  ["call", "s", "setBegBarType", BAR("SINGLE")],
  ...draw("s"),
  ...probeGeometry("s"),
]);

// ---------------------------------------------------------------------------- keysignature_tests.js
const MAJOR_KEYS = ["C", "F", "Bb", "Eb", "Ab", "Db", "Gb", "Cb", "G", "D", "A", "E", "B", "F#", "C#"];
const MINOR_KEYS = ["Am", "Dm", "Gm", "Cm", "Fm", "Bbm", "Ebm", "Abm", "Em", "Bm", "F#m", "C#m", "G#m", "D#m", "A#m"];

for (const [name, keys] of [["keysig_major", MAJOR_KEYS], ["keysig_minor", MINOR_KEYS]]) {
  const ops = [["new", "s1", "Stave", 10, 10, 350], ["new", "s2", "Stave", 10, 90, 350]];
  keys.forEach((k, i) => {
    ops.push(["new", `k${i}`, "KeySignature", k]);
    ops.push(["call", `k${i}`, "addToStave", R(i < 8 ? "s1" : "s2")]);
  });
  ops.push(...draw("s1"), ...draw("s2"), ...probeGeometry("s1"), ...probeGeometry("s2"));
  add(name, `keysignature_tests.js ${name === "keysig_major" ? "majorKeys" : "minorKeys"}`, ops, { width: 400, height: 240 });
}

{
  const ops = [["new", "s1", "Stave", 10, 10, 350], ["new", "s2", "Stave", 10, 90, 350]];
  MAJOR_KEYS.forEach((k, i) => ops.push(["call", i < 8 ? "s1" : "s2", "addKeySignature", k]));
  ops.push(...draw("s1"), ...draw("s2"), ...probeGeometry("s1"), ...probeGeometry("s2"));
  add("keysig_stave_helper", "keysignature_tests.js staveHelper", ops, { width: 400, height: 240 });
}

for (const [name, action, specs] of [
  ["keysig_cancelled", "cancelKey", ["Cb", "C#", "E", "Ab"]],
  ["keysig_altered", "alterKey", [["bs", "bs"], ["+", "+", "+"], ["n", "bs", "bb"], ["++", "+", "n", "+"]]],
]) {
  // ctx.scale(0.9, 0.9) of the original is left out: it only scales the SVG.
  const ops = [];
  for (let s = 0; s < 4; s++) {
    ops.push(["new", `s${s}`, "Stave", 10, 10 + 80 * s, 750]);
    ops.push(["call", `s${s}`, "addTrebleGlyph"]);
  }
  let n = 0;
  for (let s = 0; s < 4; s++) {
    const keys = s % 2 === 0 ? MAJOR_KEYS.slice(0, 8) : MAJOR_KEYS.slice(8);
    for (const k of keys) {
      const v = `k${n++}`;
      ops.push(["new", v, "KeySignature", k]);
      ops.push(["call", v, action, specs[s]]);
      ops.push(["set", v, "padding", s % 2 === 0 ? 18 : 20]);
      ops.push(["call", v, "addToStave", R(`s${s}`)]);
    }
  }
  for (let s = 0; s < 4; s++) ops.push(...draw(`s${s}`), ...probeGeometry(`s${s}`));
  add(name, `keysignature_tests.js ${name === "keysig_cancelled" ? "majorKeysCanceled" : "majorKeysAltered"}`, ops,
    { width: 780, height: 500 });
}

{
  const ops = [];
  const keys = ["C#", "Cb"];
  let y = 20;
  let n = 0;
  for (const clef of ["bass", "tenor", "soprano", "mezzo-soprano", "baritone-f"]) {
    let tx = 20;
    for (const key of keys) {
      const cancelKey = key === keys[0] ? keys[1] : keys[0];
      const s = `s${n++}`;
      ops.push(["new", s, "Stave", tx, y, 350]);
      ops.push(["call", s, "setClef", clef]);
      ops.push(["call", s, "addKeySignature", cancelKey]);
      ops.push(["call", s, "addKeySignature", key, cancelKey]);
      ops.push(["call", s, "addKeySignature", key]);
      ops.push(...draw(s), ...probeGeometry(s));
      tx += 350;
    }
    y += 80;
  }
  add("keysig_cancelled_each_clef", "keysignature_tests.js keysCanceledForEachClef", ops, { width: 600, height: 380 });
}

add("keysig_end_with_clef", "keysignature_tests.js endKeyWithClef", [
  ["new", "s1", "Stave", 10, 10, 350],
  ["call", "s1", "setKeySignature", "G"],
  ["call", "s1", "setBegBarType", BAR("REPEAT_BEGIN")],
  ["call", "s1", "setEndBarType", BAR("REPEAT_END")],
  ["call", "s1", "setClef", "treble"],
  ["call", "s1", "addTimeSignature", "4/4"],
  ["call", "s1", "setEndClef", "bass"],
  ["call", "s1", "setEndKeySignature", "Cb"],
  ["new", "s2", "Stave", 10, 90, 350],
  ["call", "s2", "setKeySignature", "Cb"],
  ["call", "s2", "setClef", "bass"],
  ["call", "s2", "setEndClef", "treble"],
  ["call", "s2", "setEndKeySignature", "G"],
  ...draw("s1"),
  ...draw("s2"),
  ...probeGeometry("s1"),
  ...probeGeometry("s2"),
], { width: 400, height: 200 });

add("keysig_bad_spec", "keysignature.js format throws on a bad spec", [
  ["new", "s", "Stave", 10, 10, 300],
  ["call", "s", "addKeySignature", "H"],
  ...draw("s"),
]);

// ---------------------------------------------------------------------------- key_clef_tests.js
{
  const clefs = ["treble", "soprano", "mezzo-soprano", "alto", "tenor", "baritone-f", "baritone-c", "bass", "french",
    "subbass", "percussion"];
  for (const [name, keys] of [["key_clef_major", MAJOR_KEYS], ["key_clef_minor", MINOR_KEYS]]) {
    const ops = [];
    const yOffsetForFlatStaves = 10 + 80 * clefs.length;
    clefs.forEach((clef, i) => {
      const a = `a${i}`;
      const b = `b${i}`;
      ops.push(["new", a, "Stave", 10, 10 + 80 * i, 390], ["call", a, "addClef", clef]);
      ops.push(["new", b, "Stave", 10, yOffsetForFlatStaves + 10 + 80 * i, 390], ["call", b, "addClef", clef]);
      keys.forEach((k, j) => {
        ops.push(["new", "k", "KeySignature", k], ["call", "k", "addToStave", R(j < 8 ? a : b)]);
      });
      ops.push(...draw(a), ...draw(b));
    });
    add(name, `key_clef_tests.js keys (${name === "key_clef_major" ? "major" : "minor"})`, ops,
      { width: 400, height: 20 + 80 * 2 * clefs.length });
  }

  const ops = [];
  [["s1", 10, "treble"], ["s2", 90, "bass"], ["s3", 170, "alto"], ["s4", 260, "tenor"]].forEach(([s, y, clef]) => {
    ops.push(["new", s, "Stave", 10, y, 370], ["call", s, "addClef", clef]);
  });
  for (let n = 0; n < 8; ++n) ops.push(["call", "s1", "addKeySignature", MAJOR_KEYS[n]], ["call", "s2", "addKeySignature", MAJOR_KEYS[n]]);
  for (let i = 8; i < MAJOR_KEYS.length; ++i) {
    ops.push(["call", "s3", "addKeySignature", MAJOR_KEYS[i]], ["call", "s4", "addKeySignature", MAJOR_KEYS[i]]);
  }
  for (const s of ["s1", "s2", "s3", "s4"]) ops.push(...draw(s));
  add("key_clef_stave_helper", "key_clef_tests.js staveHelper", ops, { width: 400, height: 400 });
}

// ---------------------------------------------------------------------------- timesignature_tests.js
add("timesig_basic", "timesignature_tests.js Basic Time Signatures", [
  ["new", "s", "Stave", 10, 10, 500],
  ["call", "s", "addTimeSignature", "2/2"],
  ["call", "s", "addTimeSignature", "3/4"],
  ["call", "s", "addTimeSignature", "4/4"],
  ["call", "s", "addTimeSignature", "6/8"],
  ["call", "s", "addTimeSignature", "C"],
  ["call", "s", "addTimeSignature", "C|"],
  ["call", "s", "addEndTimeSignature", "2/2"],
  ["call", "s", "addEndTimeSignature", "3/4"],
  ["call", "s", "addEndTimeSignature", "4/4"],
  ["call", "s", "addEndClef", "treble"],
  ["call", "s", "addEndTimeSignature", "6/8"],
  ["call", "s", "addEndTimeSignature", "C"],
  ["call", "s", "addEndTimeSignature", "C|"],
  ...draw("s"),
  ...probeGeometry("s"),
], { width: 600, height: 120 });

add("timesig_big", "timesignature_tests.js Big Signature Test", [
  ["new", "s", "Stave", 10, 10, 300],
  ["call", "s", "addTimeSignature", "12/8"],
  ["call", "s", "addTimeSignature", "7/16"],
  ["call", "s", "addTimeSignature", "1234567/890"],
  ["call", "s", "addTimeSignature", "987/654321"],
  ...draw("s"),
  ...probeGeometry("s"),
]);

add("timesig_alignment", "timesignature_tests.js multiple staves alignment (no StaveConnector)", [
  ["new", "s1", "Stave", 15, 0, 300],
  ["call", "s1", "setConfigForLines", [false, false, true, false, false].map((visible) => ({ visible }))],
  ["call", "s1", "addClef", "percussion"],
  ["call", "s1", "addTimeSignature", "4/4", 25],
  ...draw("s1"),
  ["new", "s2", "Stave", 15, 110, 300],
  ["call", "s2", "addClef", "treble"],
  ["call", "s2", "addTimeSignature", "4/4"],
  ...draw("s2"),
  ["new", "s3", "Stave", 15, 220, 300],
  ["call", "s3", "addClef", "bass"],
  ["call", "s3", "addTimeSignature", "4/4"],
  ...draw("s3"),
  ...probeGeometry("s1"),
  ...probeGeometry("s2"),
  ...probeGeometry("s3"),
], { width: 400, height: 350 });

add("timesig_bad_spec", "timesignature.js parseTimeSpec throws BadTimeSignature", [
  ["new", "t", "TimeSignature", "4567"],
]);

add("timesig_modifier_api", "TimeSignature / Barline / Clef as stave modifiers", [
  ["new", "t", "TimeSignature", "6/8"],
  ["probe", "width", "t", "getWidth"],
  ["probe", "padding", "t", "getPadding", 2],
  ["probe", "category", "t", "getCategory"],
  ["new", "c", "TimeSignature", "C|", 20],
  ["probe", "cWidth", "c", "getWidth"],
  ["probe", "cPadding", "c", "getPadding", 3],
  ["new", "b", "Barline", "repeatBoth"],
  ["probe", "bType", "b", "getType"],
  ["probe", "bWidth", "b", "getWidth"],
  ["probe", "bPadding", "b", "getPadding", 5],
  ["new", "clef", "Clef", "alto", "small"],
  ["probe", "clefWidth", "clef", "getWidth"],
  ["new", "s", "Stave", 10, 10, 300],
  ["call", "s", "addModifier", R("t"), POS("BEGIN")],
  ["call", "s", "addModifier", R("clef"), POS("BEGIN")],
  ["call", "s", "addEndModifier", R("b")],
  ...draw("s"),
  ["probe", "tX", "t", "getX"],
  ["probe", "clefX", "clef", "getX"],
  ["probe", "bX", "b", "getX"],
  ["probe", "mods", "s", "getModifiers"],
  ["probe", "begMods", "s", "getModifiers", POS("BEGIN")],
  ["probe", "endBarlines", "s", "getModifiers", POS("END"), "barlines"],
  ...probeGeometry("s"),
]);

// ---------------------------------------------------------------------------- stave_tests.js, other modifiers
// Staves with repetitions, voltas, sections, tempos and texts (stave-only parts of the
// tests); they need staverepetition/stavevolta/stavesection/stavetempo/stavetext.
{
  const ops = [];
  const mm = (s, x, w, setup) => {
    ops.push(["new", s, "Stave", x, 50, w], ...setup, ...draw(s));
  };
  mm("mm1", 10, 125, [
    ["call", "mm1", "setBegBarType", BAR("REPEAT_BEGIN")],
    ["call", "mm1", "setRepetitionTypeLeft", K("Repetition.type.SEGNO_LEFT"), -18],
    ["call", "mm1", "addClef", "treble"],
    ["call", "mm1", "addKeySignature", "A"],
    ["call", "mm1", "setMeasure", 1],
    ["call", "mm1", "setSection", "A", 0],
  ]);
  mm("mm2", 135, 60, [
    ["call", "mm2", "setRepetitionTypeRight", K("Repetition.type.CODA_RIGHT"), 0],
    ["call", "mm2", "setMeasure", 2],
  ]);
  mm("mm3", 195, 60, [["call", "mm3", "setVoltaType", K("Volta.type.BEGIN"), "1.", -5], ["call", "mm3", "setMeasure", 3]]);
  mm("mm4", 255, 60, [["call", "mm4", "setVoltaType", K("Volta.type.MID"), "", -5], ["call", "mm4", "setMeasure", 4]]);
  mm("mm5", 315, 60, [
    ["call", "mm5", "setEndBarType", BAR("REPEAT_END")],
    ["call", "mm5", "setVoltaType", K("Volta.type.END"), "", -5],
    ["call", "mm5", "setMeasure", 5],
  ]);
  mm("mm6", 375, 60, [
    ["call", "mm6", "setVoltaType", K("Volta.type.BEGIN_END"), "2.", -5],
    ["call", "mm6", "setEndBarType", BAR("DOUBLE")],
    ["call", "mm6", "setMeasure", 6],
  ]);
  mm("mm7", 435, 60, [["call", "mm7", "setMeasure", 7], ["call", "mm7", "setSection", "B", 0]]);
  mm("mm8", 495, 60, [
    ["call", "mm8", "setEndBarType", BAR("DOUBLE")],
    ["call", "mm8", "setRepetitionTypeRight", K("Repetition.type.DS_AL_CODA"), 25],
    ["call", "mm8", "setMeasure", 8],
  ]);
  mm("mm9", 575, 125, [
    ["call", "mm9", "setEndBarType", BAR("END")],
    ["call", "mm9", "setRepetitionTypeLeft", K("Repetition.type.CODA_LEFT"), 25],
    ["call", "mm9", "addClef", "treble"],
    ["call", "mm9", "addKeySignature", "A"],
    ["call", "mm9", "setMeasure", 9],
  ]);
  add("stave_volta", "stave_tests.js drawVoltaTest (staves only)", ops, { width: 725, height: 200 });
}

{
  const ops = [];
  let x = 0;
  let y = 50;
  let n = 0;
  const bar = (width, tempo, tempoY) => {
    const s = `t${n++}`;
    ops.push(["new", s, "Stave", 10 + x, y, width]);
    if (x === 0) ops.push(["call", s, "addClef", "treble"]);
    ops.push(["call", s, "setTempo", tempo, tempoY], ...draw(s));
    x += width;
  };
  bar(120, { duration: "q", dots: 1, bpm: 80 }, 0);
  bar(100, { duration: "8", dots: 2, bpm: 90 }, 0);
  bar(100, { duration: "16", dots: 1, bpm: 96 }, 0);
  bar(100, { duration: "32", bpm: 70 }, 0);
  bar(250, { name: "Andante", note: "8", bpm: 120 }, -20);
  x = 0;
  y += 150;
  bar(120, { duration: "w", bpm: 80 }, 0);
  bar(100, { duration: "h", bpm: 90 }, 0);
  bar(100, { duration: "q", bpm: 96 }, 0);
  bar(100, { duration: "8", bpm: 70 }, 0);
  bar(250, { name: "Andante grazioso" }, 0);
  add("stave_tempo", "stave_tests.js drawTempo (staves only)", ops, { width: 725, height: 350 });
}

add("stave_text", "stave_tests.js drawStaveText", [
  ["new", "s", "Stave", 300, 10, 300],
  ["call", "s", "setText", "Violin", K("Modifier.Position.LEFT")],
  ["call", "s", "setText", "Right Text", K("Modifier.Position.RIGHT")],
  ["call", "s", "setText", "Above Text", K("Modifier.Position.ABOVE")],
  ["call", "s", "setText", "Below Text", K("Modifier.Position.BELOW")],
  ...draw("s"),
], { width: 900, height: 140 });

add("stave_text_multiline", "stave_tests.js drawStaveTextMultiLine", [
  ["new", "s", "Stave", 300, 40, 300],
  ["call", "s", "setText", "Violin", K("Modifier.Position.LEFT"), { shift_y: -10 }],
  ["call", "s", "setText", "2nd line", K("Modifier.Position.LEFT"), { shift_y: 10 }],
  ["call", "s", "setText", "Right Text", K("Modifier.Position.RIGHT"), { shift_y: -10 }],
  ["call", "s", "setText", "2nd line", K("Modifier.Position.RIGHT"), { shift_y: 10 }],
  ["call", "s", "setText", "Above Text", K("Modifier.Position.ABOVE"), { shift_y: -10 }],
  ["call", "s", "setText", "2nd line", K("Modifier.Position.ABOVE"), { shift_y: 10 }],
  ["call", "s", "setText", "Left Below Text", K("Modifier.Position.BELOW"),
    { shift_y: -10, justification: K("TextNote.Justification.LEFT") }],
  ["call", "s", "setText", "Right Below Text", K("Modifier.Position.BELOW"),
    { shift_y: 10, justification: K("TextNote.Justification.RIGHT") }],
  ...draw("s"),
], { width: 900, height: 200 });

add("stave_sections", "stave_tests.js drawMultipleMeasures (staves with setSection)", [
  ["new", "bar1", "Stave", 10, 50, 200],
  ["call", "bar1", "setBegBarType", BAR("REPEAT_BEGIN")],
  ["call", "bar1", "setEndBarType", BAR("DOUBLE")],
  ["call", "bar1", "setSection", "A", 0],
  ["call", "bar1", "addClef", "treble"],
  ...draw("bar1"),
  ["new", "bar2", "Stave", 210, 50, 300],
  ["call", "bar2", "setSection", "B", 0],
  ["call", "bar2", "setEndBarType", BAR("END")],
  ...draw("bar2"),
]);

// ---------------------------------------------------------------------------- OSMD's VexFlowMeasure
// VexFlowMeasure.resetLayout: new Stave(0, 0, 0, { fill_style, space_above_staff_ln: 0,
// space_below_staff_ln: 0 }), stave.clef = initial clef, setBegBarType(NONE); then
// addClefAtBegin / addKeyAtBegin (setKeySignature(key, previousKey, undefined)) /
// addRhythmAtBegin (addModifier(new TimeSignature(spec), BEGIN)), setWidth, setX/setY
// (setAbsoluteCoordinates), end bar type, draw.
const osmdStave = (s, { clef = "treble", fill = "#000000" } = {}) => [
  ["new", s, "Stave", 0, 0, 0, { fill_style: fill, space_above_staff_ln: 0, space_below_staff_ln: 0 }],
  ["set", s, "clef", clef],
  ["call", s, "setBegBarType", BAR("NONE")],
];

add("osmd_first_measure", "VexFlowMeasure: first measure of a system with clef, key and time", [
  ...osmdStave("m"),
  ["call", "m", "addClef", "treble", "default", U, POS("BEGIN")],
  ["call", "m", "setKeySignature", "D", U, U],
  ["call", "m", "addModifier", NEW("TimeSignature", "3/4"), POS("BEGIN")],
  ...probeGeometry("m"),
  ["call", "m", "setWidth", 220.5],
  ["call", "m", "setX", 60.25],
  ["call", "m", "setY", 40],
  ["call", "m", "setEndBarType", BAR("SINGLE")],
  ...probeGeometry("m"),
  ...draw("m"),
  ...probeGeometry("m"),
], { width: 400, height: 150 });

add("osmd_following_measures", "VexFlowMeasure: measures after the first (no clef), key change, end bars", [
  ...osmdStave("m1", { clef: "bass" }),
  ["call", "m1", "addClef", "bass", "default", U, POS("BEGIN")],
  ["call", "m1", "setKeySignature", "Bb", U, U],
  ["call", "m1", "addModifier", NEW("TimeSignature", "C"), POS("BEGIN")],
  ["call", "m1", "setWidth", 180],
  ["call", "m1", "setX", 10],
  ["call", "m1", "setY", 30],
  ...draw("m1"),
  ...osmdStave("m2", { clef: "bass" }),
  ["call", "m2", "setWidth", 150],
  ["call", "m2", "setX", 190],
  ["call", "m2", "setY", 30],
  ["call", "m2", "setEndBarType", BAR("DOUBLE")],
  ...draw("m2"),
  ...osmdStave("m3", { clef: "bass" }),
  ["call", "m3", "setKeySignature", "A", "Bb", U],
  ["call", "m3", "addModifier", NEW("TimeSignature", "6/8"), POS("BEGIN")],
  ["call", "m3", "setWidth", 200],
  ["call", "m3", "setX", 340],
  ["call", "m3", "setY", 30],
  ["call", "m3", "setEndBarType", BAR("END")],
  ...draw("m3"),
  ...osmdStave("m4", { clef: "bass" }),
  ["call", "m4", "setWidth", 120],
  ["call", "m4", "setX", 540],
  ["call", "m4", "setY", 30],
  ["call", "m4", "setEndBarType", 8],
  ...draw("m4"),
  ...probeGeometry("m1"),
  ...probeGeometry("m2"),
  ...probeGeometry("m3"),
  ...probeGeometry("m4"),
], { width: 700, height: 150 });

add("osmd_repeats", "VexFlowMeasure: repetition barlines with modifiers", [
  ...osmdStave("m1"),
  ["call", "m1", "addClef", "treble", "default", U, POS("BEGIN")],
  ["call", "m1", "setKeySignature", "E", U, U],
  ["call", "m1", "setBegBarType", BAR("REPEAT_BEGIN")],
  ["call", "m1", "setEndBarType", BAR("REPEAT_BOTH")],
  ["call", "m1", "setWidth", 260],
  ["call", "m1", "setX", 20],
  ["call", "m1", "setY", 20],
  ...draw("m1"),
  ...probeGeometry("m1"),
  ...osmdStave("m2"),
  ["call", "m2", "setBegBarType", BAR("REPEAT_BEGIN")],
  ["call", "m2", "setEndBarType", BAR("REPEAT_END")],
  ["call", "m2", "setWidth", 160],
  ["call", "m2", "setX", 280],
  ["call", "m2", "setY", 20],
  ...draw("m2"),
  ...probeGeometry("m2"),
], { width: 500, height: 120 });

add("osmd_hidden_modifiers", "VexFlowMeasure: hidden time and key signatures, invisible end clef", [
  ...osmdStave("m"),
  ["call", "m", "addClef", "treble", "default", U, POS("BEGIN")],
  ["call", "m", "setKeySignature", "G", U, U],
  ["new", "t", "TimeSignature", "2/4"],
  ["call", "m", "addModifier", R("t"), POS("BEGIN")],
  ["call", "t", "setStyle", { fillStyle: "#00000000" }],
  ["set", "t", "hidden", true],
  ["call", "m", "setEndClef", "bass", "small", U],
  ["let", "endClefs", "m", "getModifiers", POS("END"), "clefs"],
  ["let", "endClef", "endClefs", ".0"],
  ["call", "endClef", "setStyle", { strokeStyle: "#12345600", fillStyle: "#12345600" }],
  ["call", "m", "setWidth", 240],
  ["call", "m", "setX", 30],
  ["call", "m", "setY", 30],
  ...draw("m"),
  ...probeGeometry("m"),
], { width: 400, height: 120 });

add("osmd_line_numbers", "VexFlowMeasure.setLineNumber: 1, 2, 3, 4 and 0 staff lines", [
  ...osmdStave("l1"),
  ["set", "l1", "options.line_config", [false, false, true, false, false].map((visible) => ({ visible }))],
  ["call", "l1", "addClef", "percussion", "default", U, POS("BEGIN")],
  ["call", "l1", "setWidth", 150],
  ["call", "l1", "setY", 10],
  ...draw("l1"),
  ...osmdStave("l3"),
  ["set", "l3", "options.line_config", [false, true, true, true, false].map((visible) => ({ visible }))],
  ["call", "l3", "setWidth", 150],
  ["call", "l3", "setY", 60],
  ...draw("l3"),
  ...osmdStave("l4"),
  ["call", "l4", "setNumLines", 4],
  ["call", "l4", "addClef", "treble", "default", U, POS("BEGIN")],
  ["call", "l4", "setEndBarType", BAR("REPEAT_END")],
  ["call", "l4", "setWidth", 150],
  ["call", "l4", "setY", 110],
  ...draw("l4"),
  ...osmdStave("l0"),
  ["call", "l0", "setNumLines", 0],
  ["call", "l0", "setWidth", 150],
  ["call", "l0", "setY", 170],
  ...draw("l0"),
  ["probe", "l4.bottomLineBottomY", "l4", "getBottomLineBottomY"],
  ["probe", "l0.bottomY", "l0", "getBottomY"],
], { width: 300, height: 250 });

add("osmd_tab_clef", "VexFlowMeasure.addClefAtBegin with a tab clef on 6 lines", [
  ...osmdStave("m"),
  ["call", "m", "setNumLines", 6],
  ["call", "m", "addClef", "tab", U, U, U],
  ["call", "m", "setWidth", 200],
  ["call", "m", "setY", 10],
  ...draw("m"),
  ...probeGeometry("m"),
], { width: 300, height: 150 });

add("osmd_format_beg_modifiers", "Stave.formatBegModifiers on a grand staff with different keys", [
  ["new", "a", "Stave", 10, 10, 300],
  ["call", "a", "addClef", "treble"],
  ["call", "a", "addKeySignature", "E"],
  ["call", "a", "addTimeSignature", "4/4"],
  ["new", "b", "Stave", 10, 100, 300],
  ["call", "b", "setBegBarType", BAR("REPEAT_BEGIN")],
  ["call", "b", "addClef", "bass"],
  ["call", "b", "addTimeSignature", "4/4"],
  ["call", "a", "formatBegModifiers", [R("a"), R("b")]],
  ...probeGeometry("a"),
  ...probeGeometry("b"),
  ...draw("a"),
  ...draw("b"),
  ...probeGeometry("a"),
  ...probeGeometry("b"),
], { width: 400, height: 220 });

// ------------------------------------------------------------------- text measurement
{
  const ops = [];
  const fonts = [
    ["Arial", 10, ""], ["Arial", 12, "bold"], ["Arial", 9, "italic"], ["sans-serif", 8, ""],
    ["sans-serif", 10, "bold"], ["times", 12, "italic"], ["times", 14, "bold"], ["Times New Roman", 12, ""],
    ["serif", 10, ""], ["Serif", 15, "italic"], ["Times", 10, "bold italic"], ["Arial", 7.142857142857143, ""],
  ];
  const texts = ["M", "m", "1", "12", "Hello World", "AVATAR Tr.", "rit.", "8va", "Ped.", "q = 120", "D.S. al Coda", "ff", "(", " "];
  for (const [family, size, weight] of fonts) {
    ops.push(["call", "ctx", "setFont", family, size, weight]);
    for (const t of texts) ops.push(["call", "ctx", "measureText", t]);
  }
  ops.push(["call", "ctx", "setRawFont", "10pt Arial"]);
  for (const t of texts) ops.push(["call", "ctx", "measureText", t]);
  add("text_measure", "calibration for text_measurer.rs", ops);
}

// More cases live in tools/golden/cases/*.mjs, one file per work area, each exporting
// `addCases(add, helpers)`; they are appended in file-name order.
{
  const { readdirSync } = await import("node:fs");
  const { dirname } = await import("node:path");
  const { fileURLToPath, pathToFileURL } = await import("node:url");
  const dir = join(dirname(fileURLToPath(import.meta.url)), "cases");
  for (const f of readdirSync(dir).filter((f) => f.endsWith(".mjs")).sort()) {
    const mod = await import(pathToFileURL(join(dir, f)).href);
    mod.addCases(add, { R, K, NEW, U, ctx });
  }
}
