# pauta — porting guide

How every file is translated. PORT-PLAN.md says what and in which order; this says how.
Read `crates/pauta/src/common/data_objects/{fraction,pitch}.rs` first: they are the
reference examples.

## Mapping

- One Rust module per source file, same folder structure, snake_case:
  `src/MusicalScore/VoiceData/SourceMeasure.ts` → `crates/pauta/src/musical_score/voice_data/source_measure.rs`;
  `vexflow/src/stavenote.js` → `crates/pauta-engrave/src/stavenote.rs`.
- Module header: `//! Port of `<path>` (OSMD 1.9.7).` or `(VexFlow 1.2.93 + OSMD VexFlowPatch)`.
  Say there what was left out or changed on purpose.
- Names: TS names in snake_case, otherwise unchanged, so a reader can grep from one to
  the other. `get Foo()` → `foo()`, `set Foo(v)` → `set_foo(v)`, `ToStringShort` →
  `to_string_short`, public field `IsGraceNote` → `is_grace_note`. Enum variants in
  CamelCase (`AccidentalEnum::DoubleSharp`), declared in the source order.
- `index.ts` / re-export files become `mod.rs` with `pub use`.

## Behaviour must match the original

- `number` → `f64` unless the value is clearly an index or count (`usize`) or an integer
  by construction (`i32`). When unsure, `f64`.
- JS semantics to reproduce: `Math.round` (use `fraction::js_round`; halves go up),
  `%` (Rust `%` on f64 matches), truthiness (`if (x)` is false for 0, NaN, "", undefined,
  null), `x || default`, `??`, `parseInt`/`parseFloat` (lenient: leading number, rest
  ignored; NaN otherwise), string→number coercion, `Array.sort` (stable since ES2019 →
  `sort_by`, never `sort_unstable`; comparator returning a number → map sign to Ordering;
  a comparator returning a boolean is a JS bug that still has defined behaviour — reproduce
  what V8 does and comment it).
- Iteration order: JS objects with integer-like keys iterate ascending (`BTreeMap`); other
  objects and `Map` iterate in insertion order (`IndexMap`). OSMD's `Dictionary` (typescript-collections)
  iterates in hash-table order: check the implementation and reproduce it where order
  is observable.
- `undefined`/`null` → `Option`. Where TS code would crash on undefined, `expect` with a
  message naming the TS line is fine.
- Exceptions: `throw` → `Result` where callers catch it, `panic!` where nothing catches it
  in OSMD either. Reproduce try/catch that swallows errors.
- Floating point: same operations in the same order. Don't simplify formulas.
- Leave out only: logging (`log.debug`/`console.*`), playback/audio, WebGL, SVG/canvas
  backends, DOM/HTML handling, AJAX/URL loading, plugins not on the render path. Keep
  everything else, including features piano-practice does not use today.
- Real fixes of OSMD bugs: don't, unless the original crashes. Mark any unavoidable
  divergence `// DIVERGENCE: <why>`.

## Object graph: arenas, not Rc

OSMD links objects both ways (note ↔ voice entry ↔ staff entry ↔ measure ↔ sheet).

- Every model type lives in a `Vec` in one owner: `MusicSheet` for the source model
  (`notes`, `voice_entries`, `source_staff_entries`, `vertical_containers`,
  `source_measures`, `instruments`, `staves`, `voices`, `ties`, `slurs`, `beams`,
  `tuplets`, expressions, instructions, …), `GraphicalMusicSheet` for the graphical model.
- References are typed indices: `pub struct NoteIx(pub u32)` etc., defined in one module
  per crate (`musical_score/ix.rs`). An `Option<NoteIx>` is a nullable reference.
- `musicSheet.SourceMeasures` order is the arena order only if OSMD never reorders or
  splices it; keep separate ordered `Vec<Ix>` lists wherever OSMD keeps an array.
- Methods that only read their own fields stay on the type. Methods that follow links
  take the owner: `fn calculate_min_note_length(&self, sheet: &MusicSheet) -> Fraction` or
  live on the owner (`sheet.note_parent_staff(n)`). Pick whatever keeps the borrow
  checker simple; mutation goes through `&mut MusicSheet` and indices.
- Reference identity (`a === b` on objects) → index equality.
- Shared mutable values: OSMD sometimes stores a `Fraction` (or array) owned by another
  object and later mutates one side (`.Add`, `.Sub`, setters). `Fraction` is `Copy` here.
  For every stored Fraction, check whether OSMD mutates it in place after sharing; if the
  aliasing changes behaviour, model it explicitly and mark `// ALIAS: <who shares it>`.

## Classes

- Inheritance with a closed set of subclasses (instructions, expressions, graphical
  objects) → an enum, or a struct with a `kind` enum plus shared fields. `instanceof`
  → `match`/`matches!`.
- OSMD's abstract graphical classes and their VexFlow subclasses (`GraphicalMeasure` +
  `VexFlowMeasure`, `MusicSheetCalculator` + `VexFlowMusicSheetCalculator`, …) become one
  concrete type each.
- Interfaces with one implementation → the concrete type. Interfaces used as plug-in
  points that the render path needs (text measurer, render context) → traits.

## XML input

`Common/FileIO/Xml.ts` (`IXmlElement`) wraps the browser DOM. Port it on top of
`roxmltree`, keeping its API (`element(name)`, `elements(name)`, `attribute(name)`,
`value`, `hasElements`, …) and its quirks (text trimming, first-match semantics). `.mxl`
via the `zip` crate, as in `Mxl.ts`.

## Dependencies

Allowed without asking: `roxmltree`, `zip`, `indexmap`, `serde` + `serde_json` (tests and
golden comparison), `ttf-parser`/`rustybuzz`/`fontdb` (text measurement), `slint` (M6).
Anything else: justify it in the commit message.

## Tests and parity

- Port OSMD's unit tests (`osmd-1.9.7/test/...`) and VexFlow's (`vexflow/tests/...`) next
  to the code they cover, when they test logic rather than pixels.
- Golden data from the original runs in headless Chrome (`tools/golden/`). Extend the
  dump scripts when a new comparison needs more data; regenerate with the script, never
  edit JSON by hand. Compare numbers with a tolerance of 1e-3 OSMD units / 1e-2 px
  unless exact equality is expected.
- `cargo test` and `cargo clippy --all-targets` clean before every commit.

## Working in the repo

- Each work stream has its own git worktree and branch; commit there in small steps
  (one or a few files per commit) with a message naming the TS files ported. End every
  commit message with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.
- Never edit another stream's crate/folder. Shared files (`Cargo.toml` workspace,
  PORT-PLAN.md, this guide): small additive edits only, mention them in the commit.
- Keep comments to what the code can't say (see `fraction.rs`): source quirks, ALIAS,
  DIVERGENCE. No narration.
