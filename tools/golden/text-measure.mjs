// Calibration goldens for pauta-engrave's TextMeasurer: what headless Chrome's SVG
// `<text>.getBBox()` returns, which is what VexFlow's `SVGContext.measureText` measures.
//
//   node tools/golden/text-measure.mjs [--out tests/golden/text/measure.json]
//
// Each measure is [text, family, size, weight, style, x, y, width, height], with the four font
// values set as the `<text>` attributes exactly as SVGContext sets them.

import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const args = process.argv.slice(2);
let out = "tests/golden/text/measure.json";
for (let i = 0; i < args.length; i++) if (args[i] === "--out") out = args[++i];

const STYLES = [["normal", "normal"], ["bold", "normal"], ["normal", "italic"], ["bold", "italic"]];
const CORE = ["Arial", "Times New Roman"];
const SIZES = ["6pt", "7pt", "7.142857142857143pt", "8pt", "9pt", "10pt", "11pt", "12pt", "16pt",
  "9.25px", "13.333333333333334px"];
const WORDS = ["M", "m", "1", "12", "3/4", "Hello World", "AVATAR Tr.", "rit.", "accel.", "8va",
  "Ped.", "q = 120", "D.S. al Coda", "ff", "fi", "(", "[1.]", "Allegro con brio", "Cmaj7", "F#m7b5",
  "Bb", "sfz", "cresc.", "Ä", "yjgpq", "Andante (q = 72)"];
const ASCII = Array.from({ length: 95 }, (_, i) => String.fromCharCode(32 + i)).filter((c) => c !== " ");
const UNICODE = ["♯", "♭", "♮", "△", "○", "ø", "°", "C♯", "B♭7",
  "C△7", "Cø7", "C°7", "é", "–", "—", "…", "×", "½", "ƀ",
  "♩", "F♯m"];
const FAMILIES = ["Arial", "arial", "sans-serif", "times", "Times", "TIMES", "Times New Roman",
  "times new roman", "serif", "Serif", "\"Times New Roman\"", "'Arial'", "Helvetica",
  "xyzzy, Arial", "times, Arial", "Arial, serif", "\"Times New Roman\", serif", "xyzzy"];
const WHITE = [" ", "   ", "\t", "a b", "a  b", " a", "a ", "  a  b  ", "a\tb", "a\nb", " ", "a b"];

function corpus() {
  const cases = [];
  const add = (text, family, size, weight, style) => cases.push([text, family, size, weight, style]);
  for (const f of CORE) for (const [w, s] of STYLES) for (const size of SIZES) for (const t of WORDS) add(t, f, size, w, s);
  for (const f of CORE) for (const [w, s] of STYLES) {
    ASCII.forEach((c, i) => add(c, f, ["10pt", "7.142857142857143pt", "16px"][i % 3], w, s));
  }
  for (const f of CORE) for (const [w, s] of STYLES) UNICODE.forEach((t, i) => add(t, f, ["10pt", "13px"][i % 2], w, s));
  for (const f of FAMILIES) for (const [w, s] of STYLES) for (const t of ["M", "12", "Hello World", "rit.", "(1)"]) add(t, f, "10pt", w, s);
  for (const f of CORE) for (const w of ["100", "300", "400", "500", "600", "700", "800", "900", "bolder", "lighter"]) for (const t of ["Hello World", "12"]) add(t, f, "11pt", w, "normal");
  for (const f of CORE) for (const t of WHITE) add(t, f, "10pt", "normal", "normal");
  const vf = JSON.parse(readFileSync(resolve(here, "../../tests/golden/vexflow/text_measure.json"), "utf8"));
  for (const m of vf.measures) add(m.text, ...m.font);
  const seen = new Set();
  return cases.filter((c) => { const k = JSON.stringify(c); return !seen.has(k) && seen.add(k); });
}

// Runs inside the page.
function pageMain(cases) {
  const NS = "http://www.w3.org/2000/svg";
  const svg = document.createElementNS(NS, "svg");
  svg.setAttribute("width", "800");
  svg.setAttribute("height", "200");
  document.body.appendChild(svg);
  const measures = [];
  for (const [text, family, size, weight, style] of cases) {
    const t = document.createElementNS(NS, "text");
    t.textContent = text;
    t.setAttribute("font-family", family);
    t.setAttribute("font-size", size);
    t.setAttribute("font-weight", weight);
    t.setAttribute("font-style", style);
    svg.appendChild(t);
    const b = t.getBBox();
    measures.push([text, family, size, weight, style, b.x, b.y, b.width, b.height]);
    svg.removeChild(t);
  }
  return { chrome: navigator.userAgent.match(/Chrome\/[\d.]+/)?.[0] ?? null, measures };
}

function run(cases) {
  const dir = mkdtempSync(join(tmpdir(), "pauta-textgolden-"));
  try {
    const lit = (v) => JSON.stringify(v).replaceAll("</", "<\\/");
    const html = `<!DOCTYPE html><html><head><meta charset="utf-8"><style>body { margin: 0 }</style></head>
<body><pre id="golden"></pre><pre id="error"></pre>
<script>
${pageMain.toString()}
try {
  const r = pageMain(${lit(cases)});
  const bytes = new TextEncoder().encode(JSON.stringify(r));
  let bin = ""; for (const b of bytes) bin += String.fromCharCode(b);
  document.getElementById("golden").textContent = btoa(bin);
} catch (e) { document.getElementById("error").textContent = btoa(String(e && e.stack || e)); }
</script></body></html>`;
    const page = join(dir, "page.html");
    writeFileSync(page, html);
    const chrome = spawnSync("google-chrome-stable", [
      "--headless=new", "--disable-gpu", "--no-first-run", "--disable-extensions",
      `--user-data-dir=${join(dir, "profile")}`, "--window-size=1200,2000",
      "--virtual-time-budget=60000", "--dump-dom", `file://${page}`,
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

const result = run(corpus());
mkdirSync(dirname(out), { recursive: true });
const lines = result.measures.map((m) => JSON.stringify(m));
writeFileSync(out, `{"chrome":${JSON.stringify(result.chrome)},"measures":[\n${lines.join(",\n")}\n]}\n`);
console.log(`${result.measures.length} measures written to ${out}`);
