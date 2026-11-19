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

Every hook is marked `PHASE B` in the source (`grep -rn "PHASE B" crates/pauta/src`); by area:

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

## Milestones

| # | Deliverable | Done when |
|---|---|---|
| M0 | Golden-dump harness (headless Chrome, original OSMD) | Dumps for the 4 fixtures checked in. **Done 18-Nov-2026** |
| M1 | Model + MusicXML reader + iterator: `Common/DataObjects`, `VoiceData`, `MusicSheet`, `ScoreIO`, `MusicParts` | Cursor-walk dump equals OSMD's on the fixtures. This alone feeds piano-practice's `getNotesAtCursor`. **Done 18-Nov-2026** |
| M2 | VexFlow core: render context, glyphs, stave, clef, key/time signature, stave note, accidental, formatter | Single-measure geometry matches |
| M3 | OSMD layout: `EngravingRules`, `MusicSheetCalculator` (+VexFlow), `MusicSystemBuilder`, `SkyBottomLineCalculator`, `BoundingBox`, drawer | System breaks and notehead positions match on the fixtures. **Phase A (graphical layer without VexFlow) done 19-Nov-2026** |
| M4 | Breadth: beams, ties, slurs, tuplets, ornaments, grace notes, expressions | Matches across a growing slice of `test/data` |
| M5 | Cursor + interaction API (note ids, bounding boxes, colours) | piano-practice's `ScoreAdapter` can be implemented on it |
| M6 | Slint `RenderContext` + app shell | A fixture renders in a window |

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
