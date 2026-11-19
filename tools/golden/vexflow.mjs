// Golden render-context call streams from the original VexFlow 1.2.93 with OSMD's
// VexFlowPatch, run in headless Chrome, for comparing pauta-engrave against.
//
//   node tools/golden/vexflow.mjs [--out tests/golden/vexflow] [--svg dir] [name-filter...]
//
// The VexFlow build is `src/index.js` of the patched tree bundled by esbuild (no
// transpilation, as OSMD's webpack build also takes the ES sources as they are). Each case
// in vexflow-cases.mjs is a list of ops (see there) that this page interprets against
// `Vex.Flow`; the Rust test interprets the same ops against the port. The context is a real
// SVGContext (so measureText is Chrome's SVG text layout) behind a Proxy that logs every
// method call and property assignment.

import { spawnSync } from "node:child_process";
import { existsSync, mkdtempSync, mkdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir, homedir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { cases } from "./vexflow-cases.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const vexSrc = resolve(process.env.VEXFLOW_SRC ?? join(homedir(), "repos/reference/vexflow-1.2.93-osmd/src"));
const bundle = join(here, "build/vexflow-osmd.js");

const args = process.argv.slice(2);
let outDir = "tests/golden/vexflow";
let svgDir = null;
const filters = [];
for (let i = 0; i < args.length; i++) {
  if (args[i] === "--out") outDir = args[++i];
  else if (args[i] === "--svg") svgDir = args[++i];
  else filters.push(args[i]);
}

function build() {
  const esbuild = join(here, "node_modules/.bin/esbuild");
  if (!existsSync(esbuild)) throw new Error("run `npm install` in tools/golden first");
  const r = spawnSync(esbuild, [join(vexSrc, "index.js"), "--bundle", "--format=iife",
    "--global-name=VexModule", `--outfile=${bundle}`], { encoding: "utf8" });
  if (r.status !== 0) throw new Error("esbuild failed: " + r.stderr);
}

// Runs inside the page. Kept free of closures over this file so it can be stringified.
function pageMain(cases, wantSvg) {
  const Vex = VexModule.default;
  const VF = Vex.Flow;
  const path = (p) => p.split(".").reduce((o, k) => o[k], VF);
  const plain = (v) => {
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
  };

  function recorder(target, calls, measures) {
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

  const results = [];
  for (const c of cases) {
    VF.Element.ID = 1000;
    const div = document.createElement("div");
    document.body.appendChild(div);
    const renderer = new VF.Renderer(div, VF.Renderer.Backends.SVG);
    renderer.resize(c.width ?? 500, c.height ?? 200);
    const svgCtx = renderer.getContext();
    const calls = [];
    const measures = [];
    const probes = [];
    const env = { ctx: recorder(svgCtx, calls, measures) };
    const val = (a) => {
      if (Array.isArray(a)) return a.map(val);
      if (a && typeof a === "object") {
        if ("$" in a) {
          if (!(a.$ in env)) throw new Error("unbound " + a.$);
          return env[a.$];
        }
        if ("$u" in a) return undefined;
        if ("$c" in a) return path(a.$c);
        if ("$new" in a) {
          const [cls, ...rest] = a.$new;
          return new (path(cls))(...rest.map(val));
        }
        const o = {};
        for (const k of Object.keys(a)) o[k] = val(a[k]);
        return o;
      }
      return a;
    };
    const target = (t) => (t === "VF" ? VF : t.startsWith("VF.") ? path(t.slice(3)) : env[t]);
    const call = (t, m, rest) => {
      const obj = target(t);
      if (!obj) throw new Error("no target " + t);
      if (typeof obj[m] !== "function") throw new Error(`${t}.${m} is not a function`);
      return obj[m](...rest.map(val));
    };
    let error = null;
    try {
      for (const op of c.ops) {
        const [kind, ...r] = op;
        if (kind === "new") {
          const [name, cls, ...rest] = r;
          env[name] = new (path(cls))(...rest.map(val));
        } else if (kind === "call") {
          call(r[0], r[1], r.slice(2));
        } else if (kind === "let") {
          env[r[0]] = r[2].startsWith(".")
            ? r[2].slice(1).split(".").reduce((o, k) => o[k], target(r[1]))
            : call(r[1], r[2], r.slice(3));
        } else if (kind === "set") {
          const [t, prop, v] = r;
          const keys = prop.split(".");
          const last = keys.pop();
          const obj = keys.reduce((o, k) => o[k], target(t));
          obj[last] = val(v);
        } else if (kind === "each") {
          const [t, m, ...rest] = r;
          for (const obj of target(t)) {
            if (m.startsWith(".")) {
              const keys = m.slice(1).split(".");
              const last = keys.pop();
              keys.reduce((o, k) => o[k], obj)[last] = val(rest[0]);
            } else {
              obj[m](...rest.map(val));
            }
          }
        } else if (kind === "probe") {
          const [label, t, m, ...rest] = r;
          probes.push([label, plain(m.startsWith(".")
            ? m.slice(1).split(".").reduce((o, k) => o[k], target(t))
            : call(t, m, rest))]);
        } else {
          throw new Error("unknown op " + kind);
        }
      }
    } catch (e) {
      error = String(e && e.message || e);
    }
    const res = { name: c.name, source: c.source ?? null, ops: c.ops, calls, measures, probes, error };
    if (wantSvg) res.svg = svgCtx.svg.outerHTML;
    results.push(res);
    div.remove();
  }
  return results;
}

function runAll(selected) {
  const dir = mkdtempSync(join(tmpdir(), "pauta-vfgolden-"));
  try {
    const lit = (v) => JSON.stringify(v).replaceAll("</", "<\\/");
    const html = `<!DOCTYPE html><html><head><meta charset="utf-8">
<style>body { margin: 0 }</style>
<script src="file://${bundle}"></script></head>
<body><pre id="golden"></pre><pre id="error"></pre>
<script>
${pageMain.toString()}
try {
  const r = pageMain(${lit(selected)}, ${svgDir !== null});
  const bytes = new TextEncoder().encode(JSON.stringify(r));
  let bin = ""; for (const b of bytes) bin += String.fromCharCode(b);
  document.getElementById("golden").textContent = btoa(bin);
} catch (e) { document.getElementById("error").textContent = btoa(String(e && e.stack || e)); }
</script></body></html>`;
    const page = join(dir, "page.html");
    writeFileSync(page, html);
    const chrome = spawnSync("google-chrome-stable", [
      "--headless=new", "--disable-gpu", "--no-first-run", "--disable-extensions",
      `--user-data-dir=${join(dir, "profile")}`, "--allow-file-access-from-files",
      "--window-size=1200,2000", "--virtual-time-budget=60000", "--dump-dom", `file://${page}`,
    ], { encoding: "utf8", maxBuffer: 1 << 30, timeout: 300000 });
    if (chrome.status !== 0) throw new Error(`chrome exited ${chrome.status}: ${chrome.stderr}`);
    const grab = (id) => chrome.stdout.match(new RegExp(`<pre id="${id}">([A-Za-z0-9+/=]*)</pre>`))?.[1];
    const err = grab("error");
    if (err) throw new Error("page error: " + Buffer.from(err, "base64").toString("utf8"));
    const golden = grab("golden");
    if (!golden) throw new Error("no output; chrome stderr:\n" + chrome.stderr);
    return JSON.parse(Buffer.from(golden, "base64").toString("utf8"));
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

build();
const selected = cases.filter((c) => filters.length === 0 || filters.some((f) => c.name.includes(f)));
const names = new Set();
for (const c of selected) {
  if (names.has(c.name)) throw new Error("duplicate case " + c.name);
  names.add(c.name);
}
const results = runAll(selected);
mkdirSync(outDir, { recursive: true });
if (svgDir) mkdirSync(svgDir, { recursive: true });
let errors = 0;
for (const r of results) {
  if (svgDir) {
    writeFileSync(join(svgDir, r.name + ".svg"), r.svg);
    delete r.svg;
  }
  writeFileSync(join(outDir, r.name + ".json"), JSON.stringify(r) + "\n");
  if (r.error) {
    errors++;
    console.error(`${r.name}: ERROR ${r.error}`);
  }
}
console.log(`${results.length} case(s) written to ${outDir}, ${errors} with errors`);
