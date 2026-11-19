// Golden dumps from the original OSMD 1.9.7, rendered by headless Chrome (the engine
// piano-practice's Electron uses), for comparing the Rust port against.
//
//   node tools/golden/dump.mjs [--width 1200] [--out tests/golden] score.musicxml...
//   node tools/golden/dump.mjs --walk-only --out tests/golden/samples score.(xml|musicxml|mxl)...
//
// --walk-only writes only the cursor walk, to <out>/<file name>.json (extension kept), and
// loads .mxl files as binary.
//
// Writes <out>/<score>.json with the cursor walk and the graphical bounding boxes, both in
// OSMD units (1 unit = 10 px at zoom 1). Needs google-chrome-stable and OSMD's bundle
// (default: piano-practice's node_modules; override with OSMD_BUNDLE).

import { spawnSync } from "node:child_process";
import { mkdtempSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir, homedir } from "node:os";
import { basename, join, resolve } from "node:path";

const args = process.argv.slice(2);
let width = 1200;
let outDir = "tests/golden";
let walkOnly = false;
const scores = [];
for (let i = 0; i < args.length; i++) {
  if (args[i] === "--width") width = Number(args[++i]);
  else if (args[i] === "--out") outDir = args[++i];
  else if (args[i] === "--walk-only") walkOnly = true;
  else scores.push(args[i]);
}
if (scores.length === 0) {
  console.error("usage: dump.mjs [--width px] [--out dir] [--walk-only] score.musicxml...");
  process.exit(2);
}

const bundle = resolve(process.env.OSMD_BUNDLE ?? join(homedir(),
  "repos/Typescript/Desktop/piano-practice/node_modules/opensheetmusicdisplay/build/opensheetmusicdisplay.min.js"));

// Runs inside the page. Kept free of closures over this file so it can be stringified.
async function pageMain(xml, width, walkOnly, mxlBase64) {
  const r4 = (v) => Math.round(v * 1e4) / 1e4;
  const frac = (f) => (f ? { s: f.toString(), real: r4(f.RealValue) } : null);
  const box = (o) => {
    const ps = o.PositionAndShape;
    return {
      x: r4(ps.AbsolutePosition.x), y: r4(ps.AbsolutePosition.y),
      l: r4(ps.BorderLeft), r: r4(ps.BorderRight), t: r4(ps.BorderTop), b: r4(ps.BorderBottom),
    };
  };
  const tieRole = (n) => (!n.NoteTie ? null : n.NoteTie.StartNote === n ? "start" : "continue");

  const div = document.getElementById("score");
  div.style.width = width + "px";
  const osmd = new opensheetmusicdisplay.OpenSheetMusicDisplay(div, {
    autoResize: false, backend: "svg", drawTitle: true, drawComposer: true,
    preferredSkyBottomLineBatchCalculatorBackend: 0, // Plain; the port has no WebGL path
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

  const cursor = osmd.cursor;
  cursor.reset();
  const walk = [];
  for (let step = 0; !cursor.Iterator.EndReached; step++) {
    const it = cursor.Iterator;
    walk.push({
      step,
      measure: it.CurrentMeasureIndex,
      enrolled: frac(it.CurrentEnrolledTimestamp),
      source: frac(it.CurrentSourceTimestamp),
      notes: cursor.NotesUnderCursor().map((n) => {
        const ve = n.ParentVoiceEntry;
        const oc = ve?.OrnamentContainer;
        return {
          halfTone: n.halfTone,
          pitch: n.isRest() ? null : n.Pitch.ToStringShort(0),
          rest: n.isRest(),
          length: frac(n.Length),
          tie: tieRole(n),
          slurs: (n.NoteSlurs ?? []).map((s) => (s.StartNote === n ? "start" : s.EndNote === n ? "end" : "mid")),
          grace: !!(ve?.IsGrace || n.IsGraceNote),
          ornament: oc ? oc.GetOrnament : null,
          staff: n.ParentStaffEntry?.ParentStaff?.idInMusicSheet ?? null,
          voice: ve?.ParentVoice?.VoiceId ?? null,
          timestamp: frac(ve?.Timestamp),
        };
      }),
    });
    cursor.next();
  }

  if (walkOnly) return { osmdVersion: osmd.Version, walk };

  const pages = osmd.GraphicSheet.MusicPages.map((page) => ({
    box: box(page),
    systems: page.MusicSystems.map((system) => ({
      box: box(system),
      staffLines: system.StaffLines.map((line) => ({
        box: box(line),
        measures: line.Measures.map((m) => ({
          number: m.MeasureNumber,
          box: box(m),
          staffEntries: m.staffEntries.map((se) => ({
            timestamp: frac(se.relInMeasureTimestamp),
            box: box(se),
            notes: se.graphicalVoiceEntries.flatMap((gve) => gve.notes.map((gn) => ({
              halfTone: gn.sourceNote.halfTone,
              rest: gn.sourceNote.isRest(),
              box: box(gn),
            }))),
          })),
        })),
      })),
    })),
  }));

  return { osmdVersion: osmd.Version, width, walk, pages };
}

function dumpOne(scorePath) {
  const isMxl = walkOnly && scorePath.endsWith(".mxl");
  const xml = isMxl ? "" : readFileSync(scorePath, "utf8");
  const mxlBase64 = isMxl ? readFileSync(scorePath).toString("base64") : "";
  const dir = mkdtempSync(join(tmpdir(), "pauta-golden-"));
  try {
    const lit = (v) => JSON.stringify(v).replaceAll("</", "<\\/");
    const html = `<!DOCTYPE html><html><head><meta charset="utf-8">
<style>body { margin: 0 }</style>
<script src="file://${bundle}"></script></head>
<body><div id="score"></div><pre id="golden"></pre><pre id="error"></pre>
<script>
${pageMain.toString()}
pageMain(${lit(xml)}, ${width}, ${walkOnly}, ${lit(mxlBase64)})
  .then((r) => {
    const bytes = new TextEncoder().encode(JSON.stringify(r));
    let bin = ""; for (const b of bytes) bin += String.fromCharCode(b);
    document.getElementById("golden").textContent = btoa(bin);
  })
  .catch((e) => { document.getElementById("error").textContent = btoa(String(e && e.stack || e)); });
</script></body></html>`;
    const page = join(dir, "page.html");
    writeFileSync(page, html);
    const chrome = spawnSync("google-chrome-stable", [
      "--headless=new", "--disable-gpu", "--no-first-run", "--disable-extensions",
      `--user-data-dir=${join(dir, "profile")}`, "--allow-file-access-from-files",
      `--window-size=${width},2000`, "--virtual-time-budget=60000", "--dump-dom", `file://${page}`,
    ], { encoding: "utf8", maxBuffer: 1 << 30, timeout: 120000 });
    if (chrome.status !== 0) throw new Error(`chrome exited ${chrome.status}: ${chrome.stderr}`);
    const grab = (id) => chrome.stdout.match(new RegExp(`<pre id="${id}">([A-Za-z0-9+/=]*)</pre>`))?.[1];
    const err = grab("error");
    if (err) throw new Error("page error: " + Buffer.from(err, "base64").toString("utf8"));
    const golden = grab("golden");
    if (!golden) throw new Error("no output; chrome stderr:\n" + chrome.stderr);
    const result = JSON.parse(Buffer.from(golden, "base64").toString("utf8"));
    result.score = basename(scorePath);
    return result;
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

mkdirSync(outDir, { recursive: true });
let failed = 0;
for (const score of scores) {
  try {
    const result = dumpOne(score);
    const out = walkOnly
      ? join(outDir, basename(score) + ".json")
      : join(outDir, basename(score).replace(/\.(musicxml|xml)$/, "") + ".json");
    writeFileSync(out, JSON.stringify(result, null, 1) + "\n");
    const notes = result.walk.reduce((n, s) => n + s.notes.length, 0);
    const pages = walkOnly ? "" : `, ${result.pages.length} page(s)`;
    console.log(`${out}: ${result.walk.length} cursor steps, ${notes} notes${pages}`);
  } catch (e) {
    failed++;
    console.error(`${score}: ${e.message}`);
  }
}
process.exit(failed ? 1 : 0);
