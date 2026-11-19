# pauta — port plan

Rust port of the score renderer behind piano-practice
(`~/repos/Typescript/Desktop/piano-practice`): OpenSheetMusicDisplay 1.9.7 and the
VexFlow 1.2.93 subset it draws with. Started 18-Nov-2026 as osmd-rs, renamed the same day:
*pauta* is Portuguese for the staff. Crates: `pauta` (the OSMD part: model, MusicXML reader,
layout, cursor; BSD-3-Clause) and `pauta-engrave` (the VexFlow part: formatting and drawing; MIT).

## Sources

| What | Where | Size |
|---|---|---|
| OSMD 1.9.7 (BSD-3-Clause), tag `1.9.7` | `~/repos/reference/osmd-1.9.7` | 43.5k lines TS in `src/` |
| VexFlow 1.2.93 (MIT) + OSMD's `src/VexFlowPatch` overlaid | `~/repos/reference/vexflow-1.2.93-osmd` | 19.5k lines JS in `src/` |
| OSMD sample scores | `~/repos/reference/osmd-1.9.7/test/data` | 262 files |
| piano-practice fixtures | `piano-practice/test/fixtures` | 4 scores |

## Scope

Port what piano-practice needs, demand-driven from its scores; expect that to grow to
most of OSMD. Out of scope: SVG/canvas backends, tab notation, AJAX/URL loading,
PDF/page export, OSMD's playback.

## Rules

The detailed translation rules are in PORTING-GUIDE.md.

- **One Rust module per OSMD file**, same folder layout (`MusicalScore/Graphical/X.ts` →
  `musical_score/graphical/x.rs`), header naming the source file. Keep OSMD's method
  names in snake_case so each function can be diffed against its original.
- **Same numbers as OSMD.** `f64` everywhere OSMD uses `number`; JS-specific rounding
  (`Math.round`) reproduced. Behaviour changes only as deliberate, commented fixes.
- **Cyclic object graph → arenas.** OSMD links everything both ways (note ↔ voice entry
  ↔ staff entry ↔ measure ↔ sheet). Store each kind in a `Vec` on the owning sheet and
  link with typed ids (`NoteId`, `VoiceEntryId`, …), not `Rc<RefCell>`.
- **No abstract/VexFlow split.** OSMD's abstract graphical classes have exactly one
  backend (VexFlow); port each pair as one concrete type.
- **No SVG.** VexFlow draws through a context (`moveTo`, `lineTo`, `bezierCurveTo`,
  `fill`, `fillText`, …). That becomes a `RenderContext` trait; the app implements it
  natively (Slint). Glyphs come from VexFlow's own outline table, so no font files.
- **Interaction is first-class.** Every graphical note keeps its id and bounding box,
  so the app colours a notehead by id and places wrong-note markers from staff
  geometry, instead of piano-practice's `getBBox()` y-matching and private-field reads.
- **Mutable `Fraction` aliasing.** OSMD sometimes mutates a `Fraction` other objects
  still hold. Rust `Fraction` is `Copy`; where a caller relied on the aliasing, port it
  explicitly and note it.

## Verification

Parity is checked against the original, not by eye:

1. **Golden dumps.** `tools/golden/dump.mjs` runs the original OSMD bundle in headless
   Chrome (the engine piano-practice's Electron uses; jsdom would measure text
   differently) and writes `tests/golden/<score>.json`: (a) the cursor walk, per step the
   notes with pitch, length, tie role, slur roles, grace flag, ornament, staff, voice;
   (b) bounding boxes of pages, systems, staff lines, measures, staff entries and notes,
   in OSMD units. Container width 1200 px, same draw options as piano-practice, skyline
   backend forced to Plain (the port has no WebGL path). Reruns are byte-identical.
   Regenerate: `node tools/golden/dump.mjs tests/fixtures/*.musicxml`.
2. **Rust dumps** in the same JSON shape, compared with a tolerance.
3. Corpus: the 4 piano-practice fixtures and generated sight-reading exercises first,
   then OSMD's `test/data`.
4. OSMD's own unit tests (`test/`) ported next to the code they cover.

## pauta-engrave scope

Derived from every `Vex.Flow.*` / `VF.*` use in OSMD 1.9.7 (`src/`, mostly
`MusicalScore/Graphical/VexFlow/`) plus the transitive imports inside VexFlow. Source: the
patched tree `~/repos/reference/vexflow-1.2.93-osmd/src` (OSMD's `VexFlowPatch` copied over
VexFlow 1.2.93, which is what OSMD's webpack build compiles). 58 files, 15.4k lines of JS.

- **Core:** `vex`, `tables` (`Flow.*`), `fraction`, `music`, `element`, `boundingbox`,
  `boundingboxcomputation`, `glyph`, `fonts/vexflow_font` (the only notation font in 1.2.93;
  generated table, `tools/gen_vexflow_font.mjs`).
- **Notes and formatting:** `tickable`, `note`, `stemmablenote`, `stavenote`, `notehead`,
  `stem`, `gracenote`, `ghostnote`, `clefnote`, `tickcontext`, `modifiercontext`, `voice`,
  `formatter`.
- **Note modifiers:** `modifier`, `accidental`, `dot`, `articulation`, `ornament`,
  `annotation`, `tremolo`, `stringnumber`, `frethandfinger`, `strokes`, `gracenotegroup`,
  `notesubgroup`, `bend`, `vibrato`.
- **Staves:** `stave`, `stavemodifier`, `clef`, `keysignature`, `timesignature`,
  `stavebarline`, `staverepetition`, `stavesection`, `stavetempo`, `stavetext`, `stavevolta`,
  `staveconnector`, `multimeasurerest`.
- **Spanners:** `beam`, `tuplet`, `stavetie`, `curve`, `textbracket`, `pedalmarking`.
- **Tab (OSMD's tab mode):** `tabstave`, `tabnote`, `tabtie`, `tabslide` (+ `bend`, `vibrato`).
- **Partial:** `renderer.js` (only `Renderer.drawDashedLine`), `textnote.js` (only
  `TextNote.Justification`, used by `stavetext`/`stringnumber`).
- **Replaced:** `svgcontext.js`, `canvascontext.js`, `raphaelcontext.js` by the
  `RenderContext` trait; the browser's text layout by `TextMeasurer` (Chrome-exact, see
  `text_measurer.rs`).
- **Left out:** `registry` (Factory only; never enabled by OSMD), `factory`, `easyscore`,
  `parser`, `system`, `keymanager`, `crescendo`, `stavehairpin`, `staveline`,
  `textdynamics`, `voicegroup`, `gracetabnote`, `tuning`, `barnote`, `keysignote`,
  `timesignote`, `vibratobracket`, the rest of `textnote`. None is reachable from OSMD's
  render path.

Goldens: `node tools/golden/vexflow.mjs` (after `npm install` in `tools/golden/`) bundles the
patched VexFlow with esbuild, runs the cases of `tools/golden/vexflow-cases.mjs` in headless
Chrome and writes `tests/golden/vexflow/<case>.json` (committed). Text calibration:
`node tools/golden/text-measure.mjs` → `tests/golden/text/measure.json`.

## Milestones

| # | Deliverable | Done when |
|---|---|---|
| M0 | Golden-dump harness (headless Chrome, original OSMD) | Dumps for the 4 fixtures checked in. **Done 18-Nov-2026** |
| M1 | Model + MusicXML reader + iterator: `Common/DataObjects`, `VoiceData`, `MusicSheet`, `ScoreIO`, `MusicParts` | Cursor-walk dump equals OSMD's on the fixtures. This alone feeds piano-practice's `getNotesAtCursor` |
| M2 | VexFlow core: render context, glyphs, stave, clef, key/time signature, stave note, accidental, formatter | Single-measure geometry matches. **Done 19-Nov-2026** (406 call-stream goldens) |
| M3 | OSMD layout: `EngravingRules`, `MusicSheetCalculator` (+VexFlow), `MusicSystemBuilder`, `SkyBottomLineCalculator`, `BoundingBox`, drawer | System breaks and notehead positions match on the fixtures |
| M4 | Breadth: beams, ties, slurs, tuplets, ornaments, grace notes, expressions | Matches across a growing slice of `test/data` |
| M5 | Cursor + interaction API (note ids, bounding boxes, colours) | piano-practice's `ScoreAdapter` can be implemented on it |
| M6 | Slint `RenderContext` + app shell | A fixture renders in a window |

## Progress

- 18-Nov-2026: workspace created; `Fraction` ported with OSMD's tests plus parity cases.
- 18-Nov-2026: renamed osmd-rs -> pauta (crates osmd -> pauta, vexflow -> pauta-engrave).
- 18-Nov-2026: `Pitch` ported (14 tests, 5 of them OSMD's). M0 done: golden dumps for the 4 fixtures.
- 18-Nov-2026: pauta-engrave foundation: tables, music, element, glyph, bounding boxes, the `Vf`
  arena with stubs for the whole scope, the stave side (stave, barline, clef, key and time
  signature), RecordingContext and the golden runner (48 cases, all matching).
- 18-Nov-2026: pauta-engrave stave level: repetitions, sections, tempos, texts, voltas, stave
  connectors, multi-measure rests, tab staves; debug raster backend (`raster` feature) and
  `tools/golden/compare-png.sh`. `multimeasurerest.rs` reads the whole-rest metrics from the
  tables until `notehead.rs` exists (`TODO(port)`).
- 18-Nov-2026: pauta-engrave notes and formatting: tickable, note, stemmablenote, stavenote,
  notehead, stem, modifier, modifiercontext, tickcontext, voice, formatter, dot, accidental,
  ghostnote, gracenote (the note). 64 golden cases (`tools/golden/cases/notes.mjs`), all matching.
- 18-Nov-2026: pauta-engrave note modifiers: articulation (with the patch's breath marks and
  x/y shift), ornament, annotation, tremolo, stringnumber, frethandfinger, strokes. 46 golden cases
  (`tools/golden/cases/modifiers.mjs`), 45 matching; `strokes_arpeggio_directionless_grace` waits
  for GraceNoteGroup. Beamed variants and the tab-note tests of these files are not cases yet.
- 18-Nov-2026: pauta-engrave spanners: beam (with the patch's flat beams, stem/beam groups and
  the re-render fix; `generateBeams`/`applyAndGetBeams`), tuplet, stavetie, tabtie, tabslide,
  curve, textbracket, pedalmarking. 94 golden cases (`tools/golden/cases/spanners.mjs`), all
  matching.
- 18-Nov-2026: pauta-engrave grace note groups, note sub-groups, clef notes, tab notes, bends,
  vibratos, `Formatter.FormatAndDrawTab`; `get_semibrave_rest` builds a real NoteHead. 36 golden
  cases (`tools/golden/cases/gracetab.mjs`), all matching; beamed and slurred grace notes (9 cases,
  `gracebeam.mjs`) followed once beams and ties were merged, all matching.
- 19-Nov-2026: pauta-engrave cross-area goldens (`tools/golden/cases/crossarea.mjs`, 73 cases): tab
  ties, slides and beams on TabNotes; modifiers on beamed and tab notes; the note, rest,
  percussion, three-voice, rhythm and stave tests with their beams, tuplets and notes. 406 golden
  cases, all matching. Fixed on the way: TabNote.reset re-measures its frets with the stave's
  context (`*_ctx` stem-direction and Beam fns), TabSlide's undefined font family
  (`RenderContext::set_font_opt`). Not ported, so not cases: Proportional Formatting (System),
  the TextNote/TimeSigNote/BarNote/KeySigNote parts, Bach (System).
- 19-Nov-2026: M2 done. pauta-engrave covers the whole scope (58 JS files, 15.4k lines → 66 Rust
  modules, 20k lines, plus 4.5k lines of golden interpreter and tools). 406 golden cases from
  Chrome's VexFlow match call for call (strings and call order exact, numbers within 1e-2).
  Goldens are committed (28 MB of JSON, 5 MB compressed). PNG pairs (Chrome vs the raster
  backend): `tools/golden/compare-png.sh <case>...` → `~/tmp/pauta-m2-compare/`.

## Known engrave mismatches

Cases or behaviours of pauta-engrave that do not match the original, with the cause. No golden
case mismatches. Divergences that no golden shows:

- Reading a note position through `&Vf` formats an unformatted stave on a copy (JS formats the
  stave itself on the first `getNoteStartX`). The mutating entry points that reach
  `getAbsoluteX` first in JS (`Note::draw`, `Voice::draw`, `Voice::get_bounding_box`) format the
  real stave beforehand, so ids match in every VexFlow/OSMD flow; only a caller that reads a
  position of a note on a never-formatted stave and then adds stave modifiers would differ.
- `Tremolo` ignores `setPosition`: its constructor sets `Modifier.Position.CENTER`, which is
  `undefined` in 1.2.93, so `getModifierStartXY` adds no x offset; the port computes that start
  point directly (`tremolo.rs`). Nothing calls `setPosition` on a Tremolo.
- TabNote measures its frets with the stave's context (`stave.context` in JS), which is not stored:
  `Note::set_stave_ctx`, `Voice::pre_format_ctx`, `Voice::get_bounding_box_ctx` and
  `Formatter::{pre_format,format,format_to_stave}_ctx` take it, as do `Note::set_stem_direction_ctx`
  and `Beam::{new,generate_beams,apply_and_get_beams}_ctx` (a TabNote's `reset` measures again).
  `Voice::draw` and `FormatAndDraw` pass the context they draw with (JS uses the stave's own, the
  same one in VexFlow's and OSMD's flows); the plain fns measure nothing.
- GraceNoteGroup does not keep the slur it draws (`this.slur`; nothing reads it).
