# piano-practice in Rust: plan

Port of the Electron/TypeScript app in `~/repos/Typescript/Desktop/piano-practice` (spec: its
`FEATURES.md`, its unit tests and its source) onto pauta. Unlike the library this is not a
line-by-line port: the practice logic is translated faithfully (its tests are the spec), while
the shell (window, MIDI, files, audio) is written fresh for Rust.

## Where

`crates/piano-practice` in this workspace, a binary plus a lib for tests. It uses `pauta::score::Score`
through a `ScoreAdapter` trait and the page tiling and scrolling from `crates/pauta-viewer` (made
reusable where needed). GPL-3.0-only, like pauta-viewer, because of Slint.

## Mapping

| TypeScript | Rust |
|---|---|
| `clock.ts`, test `mock-clock.ts` | `Clock` trait, real clock + mock clock driven by the UI timer / tests |
| `score-adapter.ts`, test `mock-score-adapter.ts` | `ScoreAdapter` trait; `PautaScoreAdapter` over `Score`; mock for tests |
| `practice-engine.ts` | pure functions, same names in snake_case |
| `practice-session.ts` | `PracticeSession` state machine (chord window, ornaments, grace, ties, tolerance, sight-reading timing) |
| `letter-practice.ts` | note-recognition mode |
| `metronome.ts` | metronome on the `Clock`; audible click via an audio crate |
| `generator/*` (tonal.js, mulberry32) | own small theory module (only `Scale.get` is used); same seeded RNG so a seed gives the same exercise as TS |
| `main/mxl.ts` | not needed (pauta reads MXL) |
| JZZ MIDI (Web MIDI) | `midir` (ALSA on Linux, WinMM on Windows): prefer real devices over "Midi Through", auto-reconnect |
| `index.html` + `app.ts` | Slint window: menu (open score, note recognition, sight-reading), start/stop, level and seed, status bar, keys j/k, J/K, Ctrl+G |
| debug log `~/.config/piano-practice/debug.log` | same file and format, platform config dir |

## Slices

1. **Practice core** (no UI): clock, ScoreAdapter trait + mock + pauta adapter, practice-engine,
   practice-session, letter practice, metronome logic. All TS unit tests ported and passing
   (practice-engine, practice-session, letter-practice). Adapter checked against the fixtures.
2. **App shell**: Slint window on pauta-viewer's tiles, open file, MIDI via midir, practice mode
   wired end to end, keyboard navigation, status bar, logging. Tested headless with injected
   MIDI events; on Linux also through a virtual ALSA port.
3. **Sight-reading**: generator port (goldens from the TS generator with the same seeds), metronome
   click, timing window, note-recognition screen.
4. **Polish**: settings persistence, Windows build check, packaging (AppImage / Windows installer).

The TS app's last day was spent on sight-reading timing fixes; slice 3 takes the logic as it stands
at its last commit and records open questions rather than redesigning it.

## Known timing bugs (João, 22-Nov-2026)

The TS app has timing bugs that the earlier Claude sessions kept failing to fix; the churn is
in sight-reading (about ten fixes on 28-Mar), with earlier chord-window fixes (21-23 Mar). So
timing code is not ported blind:

- Slice 1 ports the practice-mode logic and its tests faithfully, but reviews every timing path
  (chord-window debounce, setTimeout chains, flush, metronome, beat evaluation) and records the
  suspected bugs below with evidence (a failing test where possible), instead of copying them.
- Slice 3 redesigns sight-reading timing from an explicit model: MIDI events carry their own
  timestamps (midir gives microseconds), beats are scheduled times, and acceptance windows are
  computed from both. That replaces judging notes by when a timer callback happens to run.

### Suspected bugs

(filled in by slice 1)
