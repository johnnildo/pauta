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
   Done: `crates/piano-practice`; the 19 sight-reading session tests are ported but ignored
   until slice 3, and `tests/ts_bugs.rs` holds the suspected bugs below.
2. **App shell**: Slint window on pauta-viewer's tiles, open file, MIDI via midir, practice mode
   wired end to end, keyboard navigation, status bar, logging. Tested headless with injected
   MIDI events; on Linux also through a virtual ALSA port.
   Done (22-Nov-2026, branch `app-shell`): `piano-practice [SCORE] [--midi NAME] [--no-midi]
   [--fullscreen]`, touch toolbar, status bar, keys j/k J/K Space Ctrl+O and Ctrl+G (go to a
   measure; TS went to a position), midir with reconnect by polling, MIDI timestamps on the
   session clock, rfd file dialog (XDG portal), debug log appending with rotation. Bugs 11 and
   14 fixed, velocity not used (bug 10). Tests: controller end to end, headless window (PNGs),
   virtual ALSA port (skips without `/dev/snd/seq` access, as over ssh: not yet run).
   Fixes after João's first session at the piano (22-Nov-2026, branch `app-fixes-1`):
   - **Navigation while stopped** (DIVERGENCE): the measure buttons, j/k, J/K and Ctrl+G work
     whenever a score is loaded; stopped, they only move the cursor (nothing judged). Start
     begins at the cursor with the counts at 0 (`PracticeSession::start_at_cursor`; from the
     beginning when the cursor is at the end), Restart from the beginning (`start`, as TS), Stop
     leaves the cursor. A jump after completion makes the session idle there. Disabled buttons
     are flat, darker and dimmed. Tests: `session_divergences.rs`, shell
     `navigation_by_position_and_measure`.
   - **Printed measure numbers**: status bar, debug log (`[P12 M4]`) and Ctrl+G use the score's
     numbers (MusicXML `number`, else OSMD's `SourceMeasure.MeasureNumber`; a pickup is 0), and
     the total is the last number. Read in the app (`pauta_score_adapter::measure_numbers`); pauta
     is unchanged. Tests: `pickup-score.musicxml` (crate fixture), the nocturne.
   - **Trills over several positions** (DIVERGENCE): a completed trill's pitches (±1, as TS)
     stay tolerated at the next position, as TS, and on while the trilled note sounds (its
     position's score time plus its duration); they end at the first later position at or after
     the note's end. TS kept them until the next ornament or jump. `ScoreAdapter` gained
     `cursor_timestamp_beats` (pauta: the cursor iterator's enrolled timestamp; mock:
     `MockPosition::beat`, 0 by default, so the TS tests see no time and keep TS behaviour).
     From the code, once a trill completes (the only way the cursor leaves its position) the TS
     logic already tolerated its pitches at every later position, so the wrong F5/G5s in João's
     session point to the F5 not being read as a trill then (no trill mark before the repair).
     His session log was not on the box to confirm.
   - **Trill marks**: pauta reports `OrnamentEnum::Trill` for the repaired F5s (MusicXML
     measures 7, 15, 23). A bare `<wavy-line type="start">` without `<trill-mark/>` is not a
     trill: pauta keeps the wavy line only for tab notes, so the app's adapter cannot see it
     without reading the MusicXML itself.
   - **Lag from key to cursor** (João felt it; his log showed the UI thread blocked about 55 ms
     after each note, every window judged 100 ms after the last note was *handled*). Two
     DIVERGENCEs: (a) green notes and wrong-note ellipses are drawn by the window over the
     page images (`pauta_score_adapter::Mark`, Slint rectangles, only those near the viewport)
     instead of being drawn into them, so a colour change no longer draws the page again; a
     green note is its head only (TS also greened the stem, flag and accidentals at
     completion); (b) the chord window's deadline uses the notes' event times, and a window
     that completes the position closes `hand_on_gap_ms` (40 ms) after the completing note
     instead of 100 ms after the last (an extra key within the gap is still wrong). Ornament
     steps keep the 100 ms debounce. Measured by `tests/latency.rs` (nocturne, headless
     1080 x 1920, release, i9-9900K): UI work per note-on 35 ms → under 0.1 ms, for the
     advance 52 ms → 0.1 ms, last key to cursor moved 152 ms → 41 ms (median). The debug log
     keeps `[perf] UI busy ...` per pump and `judged N ms after the last note` per window, to
     check on the piano PC. The software renderer pays about 65 µs a frame per mark (headless);
     a GPU renderer does not care.
   - **Piece library** (João: no opening files directly; import pieces, then choose one): the
     window starts on the library (`library.rs`, `dirs::data_dir()/piano-practice/library/`,
     the folder injectable): big touch rows with title (`work-title`, else `movement-title`,
     else the file name) and composer (`creator type="composer"`), sorted by composer then
     title; Import picks one or more .musicxml/.xml/.mxl files (rfd, on its own thread with
     the import), loads each with pauta before copying it, reports files that do not load and
     skips duplicates (same content); Remove asks in a confirm box. The practice view's
     Library button stops practising and goes back; Open and Ctrl+O are gone; `SCORE` on the
     command line still opens a file (development). Tests: `library.rs`, `library_window.rs`
     (headless, PNGs `library-portrait.png`, `library-remove.png`).
   - The nocturne tests (`pauta_adapter.rs` `nocturne`, shell `the_nocturne_...`) read
     `~/Documents/piano-scores/library/chopin-nocturne-op9-no2.musicxml` (or
     `$PIANO_PRACTICE_NOCTURNE`) and skip without it: it is a MuseScore user's score, not in
     the repo.
   UI version 2 (23-Nov-2026, branch `app-ui-2`, from João's approved mockup):
   - **Fullscreen, no decorations** by default (on the piano PC the window could not be
     maximised by touch); `--windowed` for development (`--fullscreen` is still accepted).
   - **Screens**: a main menu starts the app: header "Piano practice" with the MIDI status
     ("USB-MIDI connected", the ALSA client name; "No MIDI device"), four cards (Practice a piece,
     "N in your library", accent border; Note recognition; Chord training and Sight-reading greyed
     out, "Coming soon", not tappable) and Quit. Library: ◀ Menu, Import; rows show title,
     composer and "last: bar 17"; a tap opens the piece at that bar; **holding** a row (600 ms)
     asks to remove it (hint line "Hold a piece to remove it"). Practice: toolbar ◀ (stops, back
     to the library) · Start/Stop · ‹ Bar · Bar › · Loop; Stop still pauses in place; the Restart
     button is gone (Restart stays as an action); status line with the loop or practice state, the
     last result, "Bar n / total" (was "Measure") and the MIDI status. Note recognition (below).
   - **Last bar reached**: `progress.rs`, `progress.json` in the library folder, keyed by an FNV-1a
     hash of the file's content (stable across Rust versions, unlike the library's duplicate
     check), written when the cursor's bar changes in a piece opened from the library.
   - **Bar looping** (not in TS): Loop, then tap the first bar and the last on the score (either
     order, the same bar for a one-bar loop); Loop again clears it (or gives up choosing), practice
     carrying on where it is. `PracticeSession::set_loop(LoopRange)` over cursor positions (end
     `None` = the score's end, which then wraps instead of completing); completing the last
     looped position, also by rests passing by themselves, goes back through `jump_to` (dropping
     the chord window and any notes handed on), counts a new pass and scrolls. Start and Restart
     with a loop begin at its first bar, pass 1; setting a loop moves a cursor outside it to its
     start. Wrong attempts are counted per pass (`LoopPasses`, `SessionEvent::LoopPassed`); the
     status line says "Loop bars 6–7 · Pass 4: 0 wrong (last 3: 2, 1, 0)". Taps are hit-tested
     against `pauta::score::Score::measure_boxes` (new accessor: each measure's width on its first
     visible staff, from its system's top staff to its bottom one, as the cursor spans it;
     nearest within 80 px vertically), mapped to `measure_starts` through the cursor iterator's
     measure index. The band is a light accent rectangle per bar drawn over the tiles (the tiles
     are opaque white, so it cannot lie behind the notes; its 11 % tint leaves them black).
   - **Note recognition**: the TS screen on `letter_practice.rs`: 20 letters from a random seed
     (shown: "Note recognition (seed: N)"), the big letter, "3 / 20", "✓" or "✗ You played D,
     expected E", "Done! 18/20 correct, 3 mistakes", MIDI note-ons go to it while it is shown
     (any octave, black keys count as the white key below, as TS). New round restarts it.
     DIVERGENCEs: the ✓ stays shown under the next letter (TS cleared it in the same tick, so it
     never showed), and the counts update after each note (TS: only at the start and the end).
   - **Light theme**: white and #f4f4f5 surfaces, 1 px #e4e4e7 borders, 12 px radius, one accent
     (blue #2563eb) for the main-menu card, the loop band and the Loop button while choosing or
     set; Start is the only green filled button, the others are outlined with an icon and a short
     sentence-case label, at least 88 px tall; text 24 px and up. Icons are simple 24 x 24 paths
     drawn for the app (no icon set, nothing to license). Green and red note marks unchanged.
   - Tests: `loop_session.rs` (wrap-around, passes, one bar, to the end, clearing, Start and
     Restart, rests at the end, dropped hand-on), shell `a_tap_on_the_score_picks_the_bar_under_it`
     (every bar of the five fixtures, against the cursor's own rectangle),
     `a_loop_is_chosen_by_tapping_two_bars_and_played_in_passes`,
     `note_recognition_takes_the_notes_and_counts`, `library_window.rs` (menu, last bar, hold to
     remove, by dispatched touches), `screens_window.rs` (every screen at 1080 x 1920 by touch,
     João's library when present; PNGs `menu.png`, `library.png`, `remove-confirm.png`,
     `loop-tap-first.png`, `practice-loop.png`, `note-recognition.png`).
3. **Sight-reading**: generator port (goldens from the TS generator with the same seeds), metronome
   click, timing window. Chord training (a menu card for now).
4. **Polish**: settings persistence, Windows build check, packaging (AppImage / Windows installer).

The TS app's last day was spent on sight-reading timing fixes that never worked; slice 3 redesigns
that timing from the model in "Slice 3: what the timing model must satisfy" below instead of porting it.
Slice 2's wait mode also needs leftover notes handed on to the next position (suspected bug 11).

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

From reading `practice-session.ts`, `metronome.ts`, `app.ts`, the tests and the diffs of 21-28 Mar.
Tests are in `crates/piano-practice/tests/ts_bugs.rs` and assert the correct behaviour: *ignored*
means the port still behaves as TS, *fixed* means the port diverges and the test runs.
Sight-reading items have no test because that timing is not ported (slice 3); their scenarios are
for slice 3's tests. The TS suite could not be run on the box (no `node_modules`), so TS behaviour
is inferred from the code and from the port, which passes the TS tests.

**Sight-reading (beat-driven cursor, 28 Mar)**

1. **A note is judged by the position the cursor is on when it arrives, and the cursor moves
   exactly on the beat.** `scheduleAutoAdvance` fires at the end of position N, which is the onset
   of N+1: only then does it judge N, move on and update `currentBeatExpectedTime`. A note for N+1
   played on its beat or a few ms early (normal playing) is filed under N, where it does not match
   and is silently dropped (since 4106d5c); matching only looks at note-ons, so N+1 never sees it
   and misses. "One beat ahead" became "correct notes counted as misses". 79c2c74's debounce flush
   makes it certain for notes in the last 100 ms before the beat, and splits a chord rolled across
   the beat: its first notes are judged at N, the rest at N+1 (partial, so a miss). Scenario:
   60 BPM, C4 then D4, D4 at 950 ms: C4 correct, D4 miss. The TS test `playing next beat note early
   does not count as wrong` checks only that position 0 is correct and nothing is wrong, never that
   position 1 gets the note.
2. **The acceptance window never rejects anything.** `noteOn` rejects only
   `now - currentBeatExpectedTime < -timingWindowMs`, but `currentBeatExpectedTime` is the onset of
   the position the cursor is already on, never after `now` (timers do not fire early). So the
   window a note for N really gets is [t(N), t(N+1) + timer lateness]: nothing early, up to a whole
   note value late, and no rejection either way. The guard `currentBeatExpectedTime > 0` also
   turns the check off before `markPracticeStart` and, when the clock starts at 0 (the mock), for
   the whole first position. Widening it to ±300 ms (79c2c74) changed nothing.
3. **No real rating.** The beat reports `good` with offset 0 whatever the offset
   (`onTimingFeedback('good', 0)`).
4. **Two timing reports per beat, the second meaningless.** After the beat callback reports good or
   miss, `advanceCursor` calls `evaluateTiming`, which rates `noteOnTimestamp` (first note of the
   last chord window ever played, stale after a miss) against `start + (beatIndex - 1) · msPerBeat`
   (one beat per position, see 15). The UI shows the last report. The TS test `reports early timing
   when played before the beat` passes only through this path (its comment in
   `tests/practice_session.rs` walks through it).
5. **Notes during the countdown count for the first position.** 8f0f687 starts the session before
   the countdown; with the window off (2) and matched notes kept until the beat, the first note
   pressed at countdown "3" scores as correct.
6. **Rests and tied continuations drop out of the beat grid.** `updateExpectedNotes` skips them at
   once and overwrites `currentPositionDurationBeats` with the next position's, so the next beat
   comes a rest early and from the first rest on the cursor runs ahead of the metronome by the
   rests' total length. The generator writes rests from level 2 (~8 %). Scenario: [C4 q] [rest q]
   [D4 q] at 60 BPM: D4 is anchored at 1000 ms and judged at 2000 ms; the metronome puts it at
   2000 ms.
7. **Cursor and metronome are two independent relative `setTimeout` chains.** The metronome re-arms
   `msPerBeat` from inside each tick; auto-advance re-arms `durationMs` inside the previous
   callback, after the cursor move, colouring and scrolling. Each step adds its callback's
   lateness, separately in each chain, so click and cursor drift apart over a piece (main-thread
   SVG work makes it worse) and the judging instant drifts from `currentBeatExpectedTime`.
   `markPracticeStart` takes `clock.now()` inside the countdown callback, the late firing time,
   not the scheduled one. *Fixed* for the metronome: ticks aim at absolute grid times
   (`metronome_stays_on_the_grid_when_timers_fire_late`); `CountdownComplete` carries the scheduled
   time and `mark_practice_start` takes a timestamp.
8. **Ornaments and grace notes bypass the beat.** `onOrnamentComplete` counts and calls
   `advanceCursor` on input even with auto-advance, and the next beat is then scheduled from the
   stale `currentBeatExpectedTime`; `processOrnamentWindow` still counts wrong notes. Latent while
   the generator writes no ornaments.

**Both modes**

9. **Note times are taken when JS handles the event**, `clock.now()` in `noteOn`; `app.ts` ignores
   the MIDI event's own timestamp. Rendering jank becomes timing error and jitter. The port's
   `note_on` / `note_off` take the event's timestamp; slice 2 must pass midir's.
10. **Velocity is ignored.** Every note-on with velocity > 0 counts; on João's piano grazed keys
    send note-ons at velocity 8-13 inside chords (aseqdump, 22 Nov), which practice mode counts as
    wrong notes and then wants the whole chord again. *Not a bug*: slice 1 added a velocity floor
    of 20, but notes João means come that soft too (19-Apr log: a chord note at 17, a held C4 at
    15, A4 at 8), and he decided (22-Nov-2026) that velocity is not used: any note-on with
    velocity > 0 is a note, as in TS. Slice 2 removed the floor (`midi_input::note_event`).

**Chord window and practice mode**

11. **A chord window is judged against one position.** Notes of the next position that fall into
    the same window make it a wrong chord, so passages with notes under 100 ms apart (sixteenths
    at 150 BPM) cannot be played. The debounce restarts on every note, so the window has no upper
    length and a continuous stream (a fast trill) never closes it. 15902f0, f7b0322 and 78afa75
    (23 Mar) fixed this for ornament and grace endings only, forwarding the leftovers through a
    `setTimeout(0)`. *Fixed* in slice 2: the notes after those completing the position (and more
    than 40 ms after the completing note, so an extra key struck with the chord still makes it
    wrong, as TS tests) are handed on to the next position, as soon as they come; a window
    closes 1500 ms after its first note at the latest (rolled chords take up to 800 ms)
    (`consecutive_positions_inside_one_chord_window`, `a_steady_stream_of_notes_...`,
    `a_fast_repeated_note_...`, `handing_on_keeps_wrong_notes_...`, `a_slowly_rolled_chord_...`).
12. **A wrong note in the window that completes an ornament is not counted**: `processOrnamentWindow`
    returns on the last step before counting. *Ignored*: `wrong_note_in_the_window_completing_an_ornament_counts`.
13. **Ornament leftovers are cut at `pitchArray.indexOf(pitch)`**, the first occurrence of the last
    step's pitch, so with that pitch held over at the front of the window, earlier notes (even a
    wrong one) go to the next position and can be credited there. *Ignored*:
    `notes_before_the_last_ornament_step_are_not_forwarded`.
14. **`jumpTo` keeps the open chord window**: a note played just before j/k is judged at the new
    position (`start()` does not clear it either). *Fixed* in slice 2: `start` and `jump_to` drop
    it (`open_chord_window_is_dropped_on_jump`).
15. **Practice-mode timing feedback counts positions, not beats** (`evaluateTiming`, as in 4): its
    ratings are wrong for anything but a run of quarter notes (halves, eighths, dotted notes,
    skipped rests and ties). A half note then a quarter at 120 BPM, both on time, rate the quarter
    `late` by 500 ms. *Ignored*: `timing_feedback_follows_note_durations`.
16. **A score that ends in rests or tied continuations never completes** (not timing): the skip
    leaves the cursor at the end, nothing expected, status `waiting`. *Fixed*:
    `score_ending_in_a_rest_or_tie_completes`.

Checked and not a bug: legato playing (next key down before the last is up) is fine in practice
mode, since matching looks at note-ons only and a held key is not struck again
(`legato_playing_is_not_penalised`); it fails only through 11, when the next note lands inside the
same chord window.

Not a bug of the app, but worth knowing: chord notes with `<duration>0</duration>` (as in
`ornaments-score.musicxml`) read as grace notes, in OSMD and in pauta alike.

**TS tests that check less than their names say** (ported under their TS names, with a comment):

- `playing next beat note early does not count as wrong`: never checks that position 1 is credited (1).
- `note 50ms before beat is accepted`, `note played too early (before window) is rejected`,
  `note played 200ms before next beat is rejected (too early)`: each plays its note on the beat
  or after it and checks that it is accepted; nothing is played early, nothing is rejected.
- `wider window accepts more notes`: the 500 is the window (the timing-window `setup` takes
  `windowMs`), but the note is played on the beat, which a ±100 ms window accepts too.
- `note during countdown is rejected (before beat 0 window)`: plays nothing during the countdown;
  its comment says the pre-start state is wrong.
- `auto-advances through rest-only positions`: asserts nothing.
- `reports early timing when played before the beat`: passes by accident (4).

### Slice 3: what the timing model must satisfy

Two modes: a **wait mode** (today's practice mode: the cursor
waits for the right notes) and a **scored mode** at tempo, reporting each note as on time / early /
late / missed / wrong, plus note accuracy % and rhythm accuracy % for the run. Sight-reading uses
the scored mode.

- **One clock, one grid.** T0 is the scheduled time of the first beat after the countdown
  (`MetronomeEvent::CountdownComplete { at }`). A position's onset is T0 + its score timestamp in
  beats × ms per beat, taken from the score, not summed over the positions the cursor visits, so
  rests, ties, grace notes and skipped positions keep their place. Metronome clicks, cursor and
  judging all derive from it; every deadline is absolute (start + beat offset), never re-armed
  relative to a callback.
- **MIDI timestamps, not callbacks.** Every note-on/off carries its MIDI timestamp on the app clock
  (`note_on(pitch, at)` already takes it). The same input must give the same result with
  `MockClock::with_latency` at 0 and at 30 ms.
- **Notes go to scheduled onsets, not to the cursor.** Each onset is assigned to the nearest
  scheduled note onset within a tempo-scaled window, at most half the gap to each neighbour (so
  windows never overlap). A note in no window is wrong (or ignored: a setting) and is never
  consumed by a neighbour. Before T0 − window (the countdown) nothing counts. No `0` sentinels:
  use `Option`.
- **A chord is one onset with a roll tolerance**: the note-ons assigned to one position within the
  roll tolerance of its first note, no debounce. Complete in its window: on time / early / late
  from the offset of the chord's first note to the onset; incomplete: missed, naming what is missing.
- **Judging when the window closes.** Position N is final at its window's end, a deadline on the
  grid; a late wake-up judges by timestamps, so lateness cannot change the verdict. Exactly one
  result per position.
- **The cursor is display only.** Its movement (at the onset, or a little before) is decoupled from
  judging.
- **Input hygiene.** Velocity is not used (bug 10); legato (overlapping notes) and held
  keys must not count against the player; a same-pitch repeat needs its note-off and a new note-on.
- **Ornaments and grace notes** either stay out of scored exercises (the generator writes none
  today) or are judged as a sequence inside their position's window; they never move the cursor.
- **Stop / restart** cancel every timer; a restart lays a new grid.
- **Audio click latency** is calibrated by a tap-along (the player taps with the click; the mean
  offset shifts the click's schedule), so judged times and heard clicks agree.
- **Scenarios** (each one TS gets wrong): next note on its beat or 50 ms early is credited to the
  next position; a note in the last 100 ms before a beat; a chord rolled across the beat stays one
  chord; a note 250 ms late with a ±300 ms window counts, 400 ms late misses; a note during the
  countdown does not count; a rest between notes keeps cursor and metronome together over 16 bars;
  40 beats with 5-30 ms timer latency do not drift; halves, eighths and dotted notes rate correctly;
  the same pitch on two consecutive positions (re-struck vs held); two positions closer than the
  window (fast sixteenths) split at the midpoint.
- **Wait mode** (open question for slice 2): bug 11 calls for the same idea there, judging by
  timestamps and handing notes past the current position on to the next one in general, not only
  after ornaments.
