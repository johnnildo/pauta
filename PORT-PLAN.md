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

## Milestones

| # | Deliverable | Done when |
|---|---|---|
| M0 | Golden-dump harness (headless Chrome, original OSMD) | Dumps for the 4 fixtures checked in. **Done 18-Nov-2026** |
| M1 | Model + MusicXML reader + iterator: `Common/DataObjects`, `VoiceData`, `MusicSheet`, `ScoreIO`, `MusicParts` | Cursor-walk dump equals OSMD's on the fixtures. This alone feeds piano-practice's `getNotesAtCursor` |
| M2 | VexFlow core: render context, glyphs, stave, clef, key/time signature, stave note, accidental, formatter | Single-measure geometry matches |
| M3 | OSMD layout: `EngravingRules`, `MusicSheetCalculator` (+VexFlow), `MusicSystemBuilder`, `SkyBottomLineCalculator`, `BoundingBox`, drawer | System breaks and notehead positions match on the fixtures |
| M4 | Breadth: beams, ties, slurs, tuplets, ornaments, grace notes, expressions | Matches across a growing slice of `test/data` |
| M5 | Cursor + interaction API (note ids, bounding boxes, colours) | piano-practice's `ScoreAdapter` can be implemented on it |
| M6 | Slint `RenderContext` + app shell | A fixture renders in a window |

## Progress

- 18-Nov-2026: workspace created; `Fraction` ported with OSMD's tests plus parity cases.
- 18-Nov-2026: renamed osmd-rs -> pauta (crates osmd -> pauta, vexflow -> pauta-engrave).
- 18-Nov-2026: `Pitch` ported (14 tests, 5 of them OSMD's). M0 done: golden dumps for the 4 fixtures.
