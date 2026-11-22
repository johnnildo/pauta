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

Cursor-walk parity over OSMD's sample scores (walk-only goldens, gitignored, ~5 min):

    node tools/golden/dump.mjs --walk-only --out tests/golden/samples       ~/repos/reference/osmd-1.9.7/test/data/*.{xml,musicxml,mxl}

`cargo test -p pauta --test cursor_walk` then compares the fixtures and every sample present
(scores from `$OSMD_TEST_DATA`, default `~/repos/reference/osmd-1.9.7/test/data`). A sample
that differs fails the test unless its file name is listed (in backticks) under "Known walk
mismatches" below.

## Known walk mismatches

None: all 259 sample scores (212 .musicxml, 31 .xml, 16 .mxl) walk exactly like OSMD 1.9.7
(18-Nov-2026).

## Deferred to the layout stream (M1 notes)

All placed in M3 phase A (see "Graphical layer (M3)" below), except `Note.state`.

- `Cursor`: the cursor image (`show`/`hide` drawing, `update` positioning, page switching,
  `GNotesUnderCursor`). `update()` moves the iterator only while the cursor is shown, and only
  to work out a draw position; a hidden cursor (OSMD's default, and the golden dumps') never
  does, so `next`/`previous`/`NotesUnderCursor` here equal OSMD's.
- Model state the calculator writes during `render()`: `Note.halfTone` for transposed scores
  (`checkNoteForAccidental`), `TransposedPitch`, `Note.state`, `SourceMeasure.VerticalMeasureList`,
  `isReducedToMultiRest`/multi-rest numbering, `HasChordSymbols`, `RhythmPrinted`, the
  `MinMeasureToDrawIndex` adjustment for pickup measures in `render()`. None of these change
  the walk without transposition or a draw range.
- `EngravingRules.NoteToGraphicalNoteMap` holds graphical-note handles the layout stream defines.
- Not ported: `AJAX.ts`, `OSMDOptions` backend options, the graphical interfaces
  (`IGraphicalSymbolFactory`, `ITextMeasurer`, `IStafflineNoteCalculator`, `IQualityFeedbackTone`),
  `ITextTranslation` (OSMD returns the default text; the port uses it directly).

## Known render-flow failures

`tests/render_flow.rs` runs `load` + `render` (phase A: no VexFlow, stand-in widths and
skylines) on the fixtures and on every OSMD sample present; a sample that panics or errors
fails the test unless its file name is listed here in backticks.

None: all 259 samples run through (19-Nov-2026).

## Known layout mismatches

`tests/layout_parity.rs` compares the port's layout with OSMD's: boxes (pages, systems, staff
lines, measures, staff entries, notes; 1e-3 units) and per-page drawing-call streams (strings
and order exact, numbers within 1e-2 px). Fixtures: `tests/golden/<fixture>.json` and
`tests/golden/calls/<fixture>.musicxml.json`. Samples (gitignored, ~2 min each set with 8
parallel Chromes):

    ls ~/repos/reference/osmd-1.9.7/test/data/*.{xml,musicxml,mxl} | xargs -n 6 -P 8 \
      node tools/golden/dump.mjs --layout --out tests/golden/samples-full
    ls ~/repos/reference/osmd-1.9.7/test/data/*.{xml,musicxml,mxl} | xargs -n 6 -P 8 \
      node tools/golden/dump.mjs --calls --out tests/golden/samples-calls

`cargo test -p pauta --release --test layout_parity` runs them (the samples test is skipped
when the sample goldens are absent; about 70 s in a debug build) and prints per score the first
difference. A
sample that differs fails unless its file name is listed here in backticks, with the first
difference and its cause. Page pairs for the eye: `tools/golden/compare-pages.sh` (OSMD in
Chrome next to the raster backend, in `~/tmp/pauta-m3-compare/`).

None: all 259 samples match on boxes and on every page's call stream (21-Nov-2026).

## Graphical layer (M3)

Phase A (19-Nov-2026, branch `m3-layout`) ported `src/MusicalScore/Graphical/` without
`VexFlow/`, plus the graphical side of `OpenSheetMusicDisplay.ts` and `Cursor.ts`.

- `GraphicalMusicSheet` owns the `MusicSheet` (OSMD's `ParentMusicSheet`; rules are
  `g.sheet.rules`), a `BoundingBoxArena` and one arena per graphical kind (pages, systems,
  staff lines, measures, staff entries, voice entries, notes, labels, ties, slurs, glissandi,
  lyrics, expressions, octave shifts, pedals, chord symbols, system lines, brackets, ...),
  indexed by the typed ids in `musical_score/graphical/ix.rs`; `g[ix]` reads any of them.
  OSMD's ordered arrays (`MusicPages`, `MeasureList`, ...) are separate `Vec`s of ids.
- Every graphical object has `position_and_shape: BoundingBoxIx`; the box's `DataObject` is a
  `GraphicalObjectRef` enum. Tree methods of `BoundingBox` live on the arena; collision tests
  on the box, so detached boxes work too. `setAbsolutePositionFromParent` without a parent
  aliases the two points (ALIAS flag).
- Abstract + VexFlow class pairs are one type with a `vf: VexFlow…Part` field (empty
  placeholder now); subclasses are kinds (`MeasureKind`, `GraphicalExpressionKind`).
- Methods that follow links are associated fns `X::method(g, ix, ...)`; the calculator,
  system builder and drawer are structs whose methods take `&mut GraphicalMusicSheet`.
- The text measurer is the `ITextMeasurer` trait on `g.text_measurer` (OSMD's static
  `MusicSheetCalculator.TextMeasurer`); `OpenSheetMusicDisplay::new()` uses a placeholder that
  measures 0 until phase B.
- M1's deferrals are placed: transposed `halfTone`/`TransposedPitch`, `RhythmPrinted`,
  multi-rest flags, `HasChordSymbols` are written to the model where OSMD writes them;
  `VerticalMeasureList` is `g.vertical_measure_lists`; `NoteToGraphicalNoteMap` holds
  `GraphicalNoteIx` values; the cursor image, `GNotesUnderCursor` and the pickup-measure draw
  range are in `Cursor`/`OpenSheetMusicDisplay`. `Note.state`/`resetAllNoteStates` is not
  ported: OSMD never calls it and nothing reads it.

### Phase B to-do

Done 21-Nov-2026: no `PHASE B` marker is left. The list below is what phase B covered.

- **Wiring:** replace the placeholder `vf` parts with pauta-engrave types (stave, StaveNote,
  ghost notes, ClefNote, beams/tuplets per voice, StaveTie, Curve, TextBracket, PedalMarking,
  StaveConnector, MultiMeasureRest, StaveTempo); `PendingTextMeasurer` → pauta-engrave's
  `TextMeasurer` (VexFlowTextMeasurer); port `VexFlow/` (VexFlowConverter,
  VexFlowMusicSheetCalculator, VexFlowMeasure, VexFlowMusicSheetDrawer, AlignmentManager,
  VexflowStafflineNoteCalculator, the backends, instrument brackets) into
  `musical_score/graphical/vex_flow/`, filling the hooks below rather than wrapping the types.
- **GraphicalMeasure:** `resetLayout` (VF.Stave, begin/end instruction widths), `addClefAtBegin`,
  `addKeyAtBegin`, `addRhythmAtBegin`, `addClefAtEnd`, `setWidth`, `layoutSymbols`, the
  multi-rest element. **MusicSystemBuilder:** `formatBegModifiers` over the VF staves;
  `transposeKey` through `MusicSheetCalculator.transpose_calculator` (unset by default).
- **MusicSystem:** `calculateBorders`, `createSystemLine` (addMeasureLine/connectors), the
  instrument bracket/brace connectors and their box (set in `draw`). **StaffLine:** the
  AlignmentManager.
- **Staff/voice entries and notes:** `calculateXPosition`, `setMaxAccidentals`,
  `setModifierXOffsets`, `applyBordersFromVexflow`, `applyCustomNoteheads`, `color`; notes'
  `vfpitch` (constructor, `transpose`, `setAccidental`), `setIndex`, `notehead`, `setColor`,
  `setVisible`; `createInStaffClef` (VF.ClefNote).
- **MusicSheetCalculator (VexFlowMusicSheetCalculator):** `formatMeasures`,
  `calculateMeasureXLayout`, `calculateMeasureWidthFromStaffEntries`, `handleBeam`,
  `handleTuplet`, `handleTiedGraphicalNote`, `handleVoiceEntryLyrics`/`Ornaments`/
  `Articulations`/`TechnicalInstructions`, `layoutVoiceEntry` (staffline note calculator),
  `layoutStaffEntry`, `layoutGraphicalTie`, `graphicalMeasureCreatedCalculations`,
  `calculateSlurs`, `calculateGlissandi`, `calculateSingleOctaveShift`, `calculateSinglePedal`,
  `calculateWordRepetitionInstruction`, `calculateDynamicExpressionsForMultiExpression`,
  `calculateExpressionAlignements`, `calculateRehearsalMark`, `createMetronomeMark`,
  `clearRecreatedObjects` (VexFlow part), `beamsNeedUpdate`.
- **Skylines:** implement `SkyBottomLineCanvas` on the canvas backend + VexFlowMeasure and call
  `SkyBottomLineCalculator::calculate_lines` / `SkyBottomLineBatchCalculator` from
  `calculateSkyBottomLines`, replacing the empty-staff stand-in.
- **Slurs, octave shifts, pedals:** the end-note articulation placement read from
  `vfnote[0].modifiers`; `hasVfStaveNote`; `getTextBracket`; `getPedalMarking`.
- **Drawer (VexFlowMusicSheetDrawer):** `drawSheet`/`drawPage` backend handling, `drawMeasure`,
  `drawLine`, `renderLabel`, `renderRectangle`, slurs and glissandi in `drawStaffLine`,
  brackets, octave shifts, pedals, expressions; a `RenderContext` from pauta-engrave (the
  drawer currently logs hooks only). **OSMD:** backends per page, `drawer.clear`/`setZoom`,
  cursor elements per page.
- **Checks:** wedge points shared with the expression box (`GraphicalContinuousDynamicExpression::sync_line_start_from_psi`):
  confirm no VexFlow code moves a wedge box in place; then end-to-end layout parity against
  the full goldens and the call streams below.

### Golden data for phase B

- **Boxes:** `tests/golden/<fixture>.json` (pages … notes). Full goldens for the samples:
  `node tools/golden/dump.mjs --out tests/golden/samples-full <samples>` (gitignore it like
  `samples/`). `--layout` adds intermediate data to compare step by step: page/system/measure
  number labels, system lines, sky and bottom lines per staff line, expression labels, measure
  instruction/staff-entry widths and scale factor, drawn accidentals.
- **Drawing-call stream (plan):** reuse M2's recorder, don't write a second one. When M2 is
  merged, move `recorder()` and `plain()` out of `tools/golden/vexflow.mjs` into a shared
  `tools/golden/recorder.mjs` (same output: `[method, ...args]`, `["=prop", value]`,
  `measureText` entries) and give `dump.mjs` a `--calls` flag that, before `render()`, patches
  `opensheetmusicdisplay.SvgVexFlowBackend.prototype.initialize` to replace `this.ctx` with the
  recording proxy (the backend uses `this.ctx` directly as well as through `getContext()`, so
  the proxy must sit on the field). One stream per page (`calls[pageIndex]`), with
  `VF.Element.ID` reset as M2 does so ids match. The skyline sampling draws on separate
  canvas backends; record those only behind a second flag if skyline parity needs it. The
  Rust side records through pauta-engrave's recording `RenderContext` and compares with M2's
  comparator, page by page.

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
| M3 | OSMD layout: `EngravingRules`, `MusicSheetCalculator` (+VexFlow), `MusicSystemBuilder`, `SkyBottomLineCalculator`, `BoundingBox`, drawer | System breaks and notehead positions match on the fixtures. **Done 21-Nov-2026**: boxes and page call streams match on the 4 fixtures |
| M4 | Breadth: beams, ties, slurs, tuplets, ornaments, grace notes, expressions | Matches across a growing slice of `test/data`. **Done 21-Nov-2026**: all 259 samples match (boxes and call streams) |
| M5 | Cursor + interaction API (note ids, bounding boxes, colours) | piano-practice's `ScoreAdapter` can be implemented on it. **Done 21-Nov-2026** (`crates/pauta/src/score.rs`) |
| M6 | Slint `RenderContext` + app shell | A fixture renders in a window. **Done 22-Nov-2026** (`crates/pauta-viewer`, checked off-screen; see "Viewer (M6)") |
| T | Test hardening: cargo-llvm-cov coverage, unit tests per module by risk with expected values recorded from OSMD in Chrome, proptest invariants, cargo-mutants per module (never the whole workspace), one named test per kept JS quirk | Coverage gaps closed on the risky modules; surviving mutants reviewed |
| M7 | Cleanup: split the giant files, drop JS quirks no score depends on, remove paths piano-practice never reaches (tab), idiomatic API names | Goldens still match on fixtures and samples |

## Progress

- 18-Nov-2026: workspace created; `Fraction` ported with OSMD's tests plus parity cases.
- 18-Nov-2026: renamed osmd-rs -> pauta (crates osmd -> pauta, vexflow -> pauta-engrave).
- 18-Nov-2026: `Pitch` ported (14 tests, 5 of them OSMD's). M0 done: golden dumps for the 4 fixtures.
- 18-Nov-2026: M1 done (branch `m1-model`). Ported `Common` (DataObjects, Enums, FileIO on
  roxmltree/zip, StringUtil), all of `MusicalScore` outside `Graphical` (model, VoiceData with
  expressions/instructions/lyrics, MusicSource, MusicParts, ScoreIO with every
  MusicSymbolModules reader), `Graphical/EngravingRules.ts` (complete) with `DrawingEnums`, the
  model part of `OpenSheetMusicDisplay.load` and the iteration part of `Cursor`. Arena model
  with typed indices (`musical_score/ix.rs`). Cursor walk equals OSMD's on the 4 fixtures and all
  259 OSMD sample scores; OSMD's reader/cursor unit tests ported (Xml, Mxl, MusicSheetReader,
  Key, Notehead, NoteType, OSMD cursor tests).
- 19-Nov-2026: M3 phase A done (branch `m3-layout`). Ported all of `MusicalScore/Graphical/`
  except `VexFlow/`, the WebGL skyline backend and `EngravingRules.ts` (M1): BoundingBox,
  the graphical object types, MusicSheetCalculator (VexFlow overrides as `PHASE B` hooks),
  MusicSystemBuilder, GraphicalMusicSheet, MusicSheetDrawer (traversal; drawing hooks),
  skyline/bottomline calculators with the Plain batch backend, AccidentalCalculator, slurs and
  curves, glissandi, expressions, lyrics, chord symbols, octave shifts, pedals,
  DrawingParameters; `VexFlowGraphicalSymbolFactory` minus its VexFlow calls; the graphical
  side of `OpenSheetMusicDisplay.render`/`updateGraphic`/`setOptions` and `Cursor`. 239 tests;
  load + render runs through on the fixtures and all 259 samples (stand-in widths/skylines).
  `dump.mjs --layout` for intermediate layout goldens.
- 21-Nov-2026: the skyline canvas covers the pixels Chrome 158's canvas covers: `crates/pauta/src/skia`
  ports Skia's analytic anti-aliasing (edges, edge builder and clipper, AntiFillRect); text is drawn
  as skrifa's light-autohinted glyph masks (skrifa =0.48.0, Chrome's version); the WebGL skyline
  batch backend runs its shader on the CPU. Staff-line sky/bottom arrays equal OSMD's in 251 of
  259 samples. The rest: x layout (Mozart_Clarinet_Quintet_Excerpt,
  test_end_measure_clefs_staffentry_bbox), expression label widths (Beethoven_AnDieFerneGeliebte
  and its two variants, MuzioClementi_SonatinaOpus36No3_Part2), a glyph x position in a string
  number (Brahms_violin_concerto, probably the advance width), a curved 1.5 px stroke whose outline comes from tiny-skia's older
  SkStroke port (test_tab_x-alignment_triplet_plus_bend).
- 21-Nov-2026: text widths. Canvas text (OSMD label widths, the skyline canvas) is shaped word by
  word as Blink's CachingWordShaper does, so kerning pairs with a space do not apply; CJK falls
  back to Noto Sans CJK; SVG text is measured at the page's screen scale (a fractional page height
  scales by slightly under 1, which lowers the effective font size by 0.01 px). Samples: boxes
  259/259, calls 258/259; the rest is Dichterliebe01 (a tie y, not text).

- 21-Nov-2026: M5 done (branch `m5-cursor-api`). `score.rs`: everything piano-practice's
  `ScoreAdapter` does has a `Score` equivalent; scrolling the cursor into view is the app's job
  (`cursor_rect`). NoteInfo, cursor rectangles, measure starts, note heads and overlay positions
  equal the TS adapter's in Chrome on the 4 fixtures; colouring then clearing leaves all 259
  samples' boxes and call streams equal to OSMD's. A colour change redraws in 0.3 ms
  (test-score; full render 6.8 ms) and 29 ms (CharlesGounod_Meditation; full render 520 ms),
  release build.

- 22-Nov-2026: M6 done (branch `m6-slint`). `crates/pauta-viewer`: a Slint 1.19 window showing a
  score with the cursor, keys for cursor, colouring and the wrong-note overlay, re-layout on resize.
  Pages are raster tiles at the window's scale factor; checked off-screen with Slint's software
  renderer (`--headless`, `tests/headless.rs`). Run:
  `cargo run --release -p pauta-viewer -- [score.musicxml|.mxl]`.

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

- 21-Nov-2026: M3 phase B done (branch `m3-layout`). Ported `MusicalScore/Graphical/VexFlow/`
  into the phase-A types (VexFlowConverter, VexFlowMeasure with its tab and multi-rest
  variants, VexFlowMusicSheetCalculator, VexFlowMusicSheetDrawer, the SVG/canvas backends,
  VexFlowMusicSystem, brackets, AlignmentManager, VexFlowSlur, octave shifts, pedals, the
  staffline note calculator, the text measurer; the WebGL skyline batch backend with its shader
  on the CPU, since Chrome switches to it from 80 measures). Sky/bottom lines are sampled from
  measures drawn on a canvas whose rasteriser is a port of Skia m158's analytic AA scan
  converter plus Fontations glyph masks (`crates/pauta/src/skia`, `skrifa` pinned to Chrome
  158's version). Canvas text is shaped word by word as Blink does; SVG text is measured at the
  page's screen scale. Golden tooling: shared `tools/golden/recorder.mjs`, `dump.mjs --calls`,
  fixture call goldens in `tests/golden/calls/`, `tests/layout_parity.rs`, page pairs via
  `tools/golden/compare-pages.sh`. Parity: 4/4 fixtures and 259/259 samples match on boxes and
  page call streams.

## Interaction API (M5)

`crates/pauta/src/score.rs` is not a port file: `Score` wraps `OpenSheetMusicDisplay` with what
piano-practice's `ScoreAdapter` needs (notes under the cursor as the TS `NoteInfo`, cursor
control and rectangle, measure starts and navigation, colouring, note boxes and the
stave-note-group/notehead-index to note map, wrong-note overlays). Goldens:
`node tools/golden/dump.mjs --adapter --out tests/golden/adapter tests/fixtures/*.musicxml` runs
the TS adapter's logic in Chrome; `tests/score_api.rs` compares against them.

- OSMD's drawer is not idempotent (`drawLyricLines` shifts the lyric lines in place, and some
  labels are drawn before their final position is known), so `Score` never draws a page twice:
  it keeps the stream `render()` recorded and draws only the `"stavenote"` groups of recoloured
  notes again (`StaveNote::draw` alone). `samples_unchanged_after_colouring_and_clearing` checks
  on every sample that drawing every stave note again this way gives OSMD's stream.
- Colours are VexFlow styles: `GraphicalNote::set_color` (OSMD's `setColor`, whole stave note)
  and per-head `setKeyStyle`, which also colours that key's modifiers (accidental, dots,
  articulations), as VexFlow draws them in the head's style. Stems of beamed notes are drawn by
  the beam with the note's stem style, so they take the colour too (the TS adapter, colouring the
  SVG group, leaves them black).
- The TS adapter appends overlays to the first page's SVG; `Score` puts them on the page of the
  note they are placed by.

## Viewer (M6)

`crates/pauta-viewer` is a viewer and test bed for `Score`, not the practice app (no MIDI, no
practice logic). Run it with

    cargo run --release -p pauta-viewer -- [score.musicxml|score.mxl]

(default `tests/fixtures/test-score.musicxml`). Keys: Right / Left move the cursor, Home resets
it, G colours the notes at the cursor green, R marks a wrong note a semitone above the top note at
the cursor, C clears colours and overlays. The status line lists the notes at the cursor.

- **How a page reaches the screen.** Slint has no immediate-mode canvas and the long samples draw
  ~177k calls per page, so there is no Slint `RenderContext`. `Score::draw_page` replays into
  `TileFan` (`tiles.rs`), which forwards each call to pauta-engrave's tiny-skia `RasterContext`
  tiles, shifted to each tile's top; the pixels become `slint::Image`s in a `ScrollView`. Tiles
  are 1024 device pixels high at the window's scale factor: pages are endless (a 1200 x 41765 px
  page would be one 800 MB image at scale 2, beyond GPU texture limits). Tiles are drawn near the
  viewport and dropped far from it; a colour or overlay change drops the tiles of its page only.
  The cursor is a Slint `Rectangle` over the images, as OSMD's cursor `<img>` lies over the SVG,
  so a cursor move redraws nothing. Tiles match a whole-page raster up to anti-aliasing noise
  (shifted coordinates round differently in f32).
- **Window.** A new scale factor (watched as `1px / 1phx`) draws the tiles again at that
  resolution; a new viewport width lays the score out again after a 250 ms debounce, keeping the
  cursor step (colours and overlays are dropped, as `Score::render` drops them). After a cursor
  move the view scrolls as piano-practice's `scrollCursorIntoView` does.
- **Off-screen.** `pauta-viewer SCORE --headless OUT.png [--size WxH] [--scale S] [--keys
  "Right*4 G R"]` renders the window with Slint's software renderer through a minimal
  `Platform`, dispatches the keys as window events, writes the frame and prints timings.
- **Timings** (release, headless, 1248 x 900 window; the first frame includes load and layout):
  test-score 48 ms to the first frame, 2.6 ms per cursor key, 5 ms for G (scale 2: 10 and 14 ms);
  ActorPreludeSample (41765 px) 1.5 s to the first frame (load and layout 1.3 s), 6 ms per cursor
  key at scale 1 (18 ms at scale 2, mostly the software renderer filling 2496 x 1800 px), up to
  75 ms when a key scrolls to undrawn tiles or recolours (G, R, C).
- **Licence.** Slint is `GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR
  LicenseRef-Slint-Software-3.0`. pauta-viewer uses it under GPLv3 and is itself GPL-3.0-only;
  pauta and pauta-engrave do not depend on Slint and keep their BSD-3-Clause and MIT licences. An
  app shipped under another licence would take the Royalty-free licence, which asks for
  attribution (Slint's `AboutSlint` widget or a "Made with Slint" badge).
- **Windows** (not built there yet): no Linux-only paths; score fonts come from pauta-engrave's
  fontdb system loading, the status line's from Slint. The default backend is winit with femtovg
  (OpenGL); where OpenGL is missing (VMs, some remote desktops) `SLINT_BACKEND=winit-software`
  selects the software renderer. The default score path is compiled in (`CARGO_MANIFEST_DIR`), so
  a copied binary needs a score argument. The binary is a console program (timings go to the
  console).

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
