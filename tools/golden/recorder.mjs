// The call recorder shared by the golden harnesses (vexflow.mjs for pauta-engrave, dump.mjs
// --calls for pauta). Both functions run inside the page: they are injected with
// `recorderSource()` and must not close over anything in this module.
//
// recorder(ctx, calls, measures) returns a Proxy of a VexFlow SVGContext that appends every
// method call as [name, ...args] and every property assignment as ["=name", value] to
// `calls`; measureText calls are logged as [name, text] and their results, with the font
// they were measured in, appended to `measures`. Methods returning the context return the
// proxy. plain(v) makes an argument JSON-safe (objects of other classes become "<Class>").

export function plain(v) {
  if (v === undefined) return null;
  if (typeof v === "number" || typeof v === "string" || typeof v === "boolean" || v === null) return v;
  if (Array.isArray(v)) return v.map(plain);
  if (typeof v === "object") {
    // esbuild renames some classes to `_Name`.
    if (v.constructor !== Object) return `<${v.constructor.name.replace(/^_+/, "")}>`;
    const o = {};
    for (const k of Object.keys(v)) o[k] = plain(v[k]);
    return o;
  }
  return String(v);
}

export function recorder(target, calls, measures) {
  const proxy = new Proxy(target, {
    get(t, prop) {
      const v = t[prop];
      if (typeof v !== "function") return v;
      return (...a) => {
        const r = v.apply(t, a);
        if (prop === "measureText") {
          calls.push([prop, plain(a[0])]);
          measures.push({ text: a[0], font: [t.attributes["font-family"], t.attributes["font-size"],
            t.attributes["font-weight"], t.attributes["font-style"]], width: r.width, height: r.height });
        } else {
          calls.push([prop, ...a.map(plain)]);
        }
        return r === t ? proxy : r;
      };
    },
    set(t, prop, value) {
      calls.push(["=" + String(prop), plain(value)]);
      t[prop] = value;
      return true;
    },
  });
  return proxy;
}

/// The page-side source of both functions, to put in a <script>.
export function recorderSource() {
  return `${plain.toString()}\n${recorder.toString()}\n`;
}
