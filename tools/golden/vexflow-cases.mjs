// Golden cases for pauta-engrave, adapted from VexFlow 1.2.93's tests/ (and OSMD's usage).
//
// A case is a list of ops, interpreted by tools/golden/vexflow.mjs against Vex.Flow and by
// crates/pauta-engrave/tests/golden.rs against the port:
//   ["new", name, "Class", ...args]          env[name] = new VF.Class(...args)
//   ["call", target, "method", ...args]      target.method(...args)
//   ["let", name, target, "method", ...args] env[name] = target.method(...args)
//   ["set", target, "a.b", value]            target.a.b = value
//   ["probe", label, target, "method", ...]  records the result; ".a.b" reads a property
// target: an env name or "VF.Class" (static). Args: JSON values, {$: name} (env ref),
// {$c: "Class.CONST.PATH"} (VF constant), {$new: ["Class", ...args]}. `ctx` is the context.

const R = (name) => ({ $: name });
const K = (p) => ({ $c: p });
const NEW = (cls, ...args) => ({ $new: [cls, ...args] });
const ctx = R("ctx");

export const cases = [];
const add = (name, source, ops, size = {}) => cases.push({ name, source, ...size, ops });

// ---------------------------------------------------------------------------- stave
add("stave_plain", "stave_tests.js draw", [
  ["new", "stave", "Stave", 10, 10, 300],
  ["call", "stave", "setContext", ctx],
  ["call", "stave", "draw"],
  ["probe", "yForNote", "stave", "getYForNote", 0],
  ["probe", "yForLine", "stave", "getYForLine", 5],
  ["probe", "noteStartX", "stave", "getNoteStartX"],
]);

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
