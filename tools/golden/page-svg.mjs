// Writes the first page of a score as OSMD 1.9.7 renders it (the SVG backend's <svg>, same
// options as dump.mjs), for comparing by eye with the port's raster rendering
// (tools/golden/compare-pages.sh).
//
//   node tools/golden/page-svg.mjs [--width 1200] score.(xml|musicxml|mxl) out.svg

import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir, homedir } from "node:os";
import { join, resolve } from "node:path";

const args = process.argv.slice(2);
let width = 1200;
const pos = [];
for (let i = 0; i < args.length; i++) {
  if (args[i] === "--width") width = Number(args[++i]);
  else pos.push(args[i]);
}
if (pos.length !== 2) {
  console.error("usage: page-svg.mjs [--width px] score out.svg");
  process.exit(2);
}
const [scorePath, outPath] = pos;
const bundle = resolve(process.env.OSMD_BUNDLE ?? join(homedir(),
  "repos/Typescript/Desktop/piano-practice/node_modules/opensheetmusicdisplay/build/opensheetmusicdisplay.min.js"));

// Runs inside the page. Kept free of closures over this file so it can be stringified.
async function pageMain(xml, width, mxlBase64) {
  const div = document.getElementById("score");
  div.style.width = width + "px";
  const osmd = new opensheetmusicdisplay.OpenSheetMusicDisplay(div, {
    autoResize: false, backend: "svg", drawTitle: true, drawComposer: true,
    preferredSkyBottomLineBatchCalculatorBackend: 0,
  });
  if (mxlBase64) {
    const bin = atob(mxlBase64);
    const bytes = new Uint8Array(bin.length);
    for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
    await osmd.load(new Blob([bytes]));
  } else {
    await osmd.load(xml);
  }
  osmd.render();
  return div.querySelector("svg").outerHTML;
}

const isMxl = scorePath.endsWith(".mxl");
const xml = isMxl ? "" : readFileSync(scorePath, "utf8");
const mxlBase64 = isMxl ? readFileSync(scorePath).toString("base64") : "";
const dir = mkdtempSync(join(tmpdir(), "pauta-pagesvg-"));
try {
  const lit = (v) => JSON.stringify(v).replaceAll("</", "<\\/");
  writeFileSync(join(dir, "page.html"), `<!DOCTYPE html><html><head><meta charset="utf-8">
<script src="file://${bundle}"></script></head>
<body><div id="score"></div><pre id="out"></pre><pre id="error"></pre>
<script>
${pageMain.toString()}
pageMain(${lit(xml)}, ${width}, ${lit(mxlBase64)})
  .then((svg) => {
    const bytes = new TextEncoder().encode(svg);
    let bin = ""; for (const b of bytes) bin += String.fromCharCode(b);
    document.getElementById("out").textContent = btoa(bin);
  })
  .catch((e) => { document.getElementById("error").textContent = btoa(String(e && e.stack || e)); });
</script></body></html>`);
  const chrome = spawnSync("google-chrome-stable", [
    "--headless=new", "--disable-gpu", "--no-first-run", "--disable-extensions",
    `--user-data-dir=${join(dir, "profile")}`, "--allow-file-access-from-files",
    `--window-size=${width},2000`, "--virtual-time-budget=60000", "--dump-dom", `file://${join(dir, "page.html")}`,
  ], { encoding: "utf8", maxBuffer: 1 << 30, timeout: 120000 });
  if (chrome.status !== 0) throw new Error(`chrome exited ${chrome.status}: ${chrome.stderr}`);
  const grab = (id) => chrome.stdout.match(new RegExp(`<pre id="${id}">([A-Za-z0-9+/=]*)</pre>`))?.[1];
  const err = grab("error");
  if (err) throw new Error("page error: " + Buffer.from(err, "base64").toString("utf8"));
  const out = grab("out");
  if (!out) throw new Error("no output; chrome stderr:\n" + chrome.stderr);
  writeFileSync(outPath, Buffer.from(out, "base64").toString("utf8") + "\n");
} finally {
  rmSync(dir, { recursive: true, force: true });
}
