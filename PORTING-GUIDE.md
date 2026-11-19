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

## pauta-engrave (VexFlow) specifics

The rules above hold; these add what VexFlow's object model needs. The stave side
(`stave.rs`, `stavemodifier.rs`, `stavebarline.rs`, `clef.rs`, `keysignature.rs`,
`timesignature.rs`) is the worked example.

### Arena and ownership

- `vf::Vf` owns every object other objects point to: `notes: Vec<Note>` (every Tickable in
  voices: StaveNote and GraceNote, TabNote, GhostNote, ClefNote), `modifiers: Vec<Modifier>`
  (note modifiers), `staves`, `voices`, `tick_contexts`, `modifier_contexts`, `beams`,
  `tuplets`. Ids are `NoteId`, `ModifierId`, `StaveId`, `VoiceId`, `TickContextId`,
  `ModifierContextId`, `BeamId`, `TupletId` (`pub u32`); `vf[id]` indexes,
  `vf.add_note(n) -> NoteId` (`add_stave`, `add_voice`, ...) moves an object in.
- Objects nothing points to are plain structs owned by the caller, with methods taking
  `&Vf`/`&mut Vf`: StaveTie, Curve, StaveConnector, TextBracket, PedalMarking,
  MultiMeasureRest, Formatter, TabTie, TabSlide.
- Owned by their parent: stave modifiers by their `Stave` (`stave.modifiers`;
  `get_modifiers` returns indices into it), NoteHeads and the Stem by their note, Glyphs by
  whoever built them.
- JS back pointers (`this.stave`, `this.note`, `this.tickContext`, ...) become ids
  (`Option<StaveId>`, ...). Where the owner calls into what it owns, it passes itself instead:
  stave-modifier methods take `stave: &Stave`.
- Borrowing: to call into an owned element while passing the owner, take the `Vec` out
  (`std::mem::take`), call, put it back (`Stave::format`, `Stave::draw`). A method called that
  way must not read the field that was taken.

### Class hierarchies

- One struct per hierarchy, with the shared fields flat plus a `kind` enum of boxed subclass
  payloads:
  - `note::Note { element, <tickable.js, note.js, stemmablenote.js fields>, kind: NoteKind }`,
    `NoteKind::{Stave, Tab, Ghost, Clef}`. A GraceNote is `NoteKind::Stave` whose `StaveNote`
    carries `gracenote::GraceNote` data.
  - `modifier::Modifier { element, <modifier.js fields>, kind: ModifierKind }` with one variant
    per note modifier (Accidental, Dot, Articulation, Ornament, Annotation, Tremolo,
    StringNumber, FretHandFinger, Stroke, GraceNoteGroup, NoteSubGroup, Bend, Vibrato).
  - `stavemodifier::StaveModifier { element, padding, position, layout_metrics, width, x,
    hidden, kind: StaveModifierKind }` (Barline, Clef, KeySignature, TimeSignature,
    Repetition, StaveSection, StaveTempo, StaveText, Volta).
- Every JS file stays one module: the methods of `tickable.js` and `stemmablenote.js` are
  `impl Note` blocks in `tickable.rs` and `stemmablenote.rs`; each subclass module defines its
  payload struct and its methods.
- Virtual dispatch (`draw`, `getWidth`, `getCategory`, `preFormat`, ...) is a `match` on
  `kind` in the base type's fn (see `StaveModifier::draw`). A new kind needs one arm in each
  such fn of the base module and nothing else outside its own file. `instanceof` becomes
  `matches!(n.kind, NoteKind::Stave(_))`.
- Method signatures, named after the JS method:
  - touches only the subclass's own fields: `&self`/`&mut self` on the payload
    (`KeySignature::set_key_sig`);
  - touches base fields too: takes the whole object, `KeySignature::format(m: &mut
    StaveModifier, stave: &Stave)`, and borrows the payload and the base fields through
    separate field paths (`let k = ks_mut(m); ...; m.width += w`);
  - follows links: takes the arena and the id, `Note::get_absolute_x(vf: &Vf, id: NoteId)
    -> f64`, `StaveNote::draw(vf: &mut Vf, id: NoteId, ctx: &mut dyn RenderContext)`.
- Constructors are `new` (or `try_new` returning `vex::Result`) and return the base struct:
  `Clef::new(..) -> StaveModifier`. Create the `Element` first (`Element::with_type("Clef")`),
  then whatever the JS constructor builds, then assemble (`StaveModifier::from_parts`).

### Render context

- Passed, not stored: JS `setContext`/`checkContext`/`this.context` are gone; `draw`-like fns
  take `ctx: &mut dyn RenderContext`, and so does format-time code that measures text.
- Where VexFlow branches on the backend (`if (ctx.svg)` in stem.js) take the SVG branch. JS
  property writes on the context map to `assign_line_width`, `assign_stroke_style`,
  `assign_line_cap`.
- `openGroup(cls, id, attrs)` is `ctx.open_group(Some(cls), Some(&id), attrs)`, without the
  `vf-` prefix SVGContext adds.

### Element ids

`Element.ID` is a global counter (`"auto" + ID++`) bumped by every Element constructor:
Glyph, Stem, NoteHead, and glyphs built only to measure a width (`GlyphProps::get_width`
builds one). The ids appear in `openGroup` calls, so construct exactly the objects JS
constructs, in the same order. The counter is thread-local; `Element::set_next_id(1000)`
resets it (the golden runner does per case). Never implement `Default` for a type that holds
an `Element`: it would draw ids.

### Glyphs

- `Glyph::new(code, point)` (panics on a code the font lacks) or `Glyph::try_new`. Outline
  tokens are `o.split(' ')` with `Number(token)`; unknown command tokens (`z`, empty) are
  skipped; scale is `point * 72 / (resolution * 100)`; `render_outline` does `beginPath`,
  `moveTo(x, y)`, the outline, `fill`.
- The bounding box keeps glyph.js's quirk: a quadratic segment adds only its control point,
  a bezier only its first control point, the segment start never (see `BboxFns`). Every glyph
  width depends on it; the `glyph_metrics` golden checks all of them.
- `glyph.setStave(s)` is gone: `render_to_stave(ctx, stave, x)` takes the stave.

### Values

- Options objects (`options`, `render_options`, `font`) are plain structs with the JS field
  names; `Default` gives the JS defaults. `Vex.Merge(this.options, options)` from a caller is
  the caller building the struct with `..Default::default()` (see `StaveOptions`).
- `undefined` becomes `Option`, except numeric fields that JS only uses in arithmetic and
  comparisons, which hold NaN for `undefined` (`StaveModifier::x`, `width`; documented on the
  type). JS helpers: `vex::truthy`, `vex::js_parse_int`, `vex::parse_int_number`,
  `vex::js_number`, `vex::js_number_to_string`, `vex::js_round`, `boundingbox::js_max`/`js_min`
  (`Math.max`/`min` with NaN).
- `Flow.*` lives in `tables` (`tables::key_properties`, `tables::get_glyph_props`,
  `tables::STEM_HEIGHT`, ...); `music::Music` is `music.js`.
- Errors: `throw new Vex.RERR` becomes `vex::Result` where OSMD or VexFlow catches it or bad
  input is plausible (key, duration and time-spec parsing, `Voice::add_tickable` "Too many
  ticks"); otherwise `panic!` naming the JS file and condition.

### Golden cases

- A case is a list of ops in `tools/golden/vexflow-cases.mjs` (format at the top of that
  file). Adapt VexFlow's own tests (Factory/EasyScore rewritten with plain constructors) and
  OSMD's call patterns. `node tools/golden/vexflow.mjs [name-filter]` regenerates
  `tests/golden/vexflow/<case>.json` (commit them, never edit by hand).
- `cargo test -p pauta-engrave --test golden -- --nocapture` runs every golden through the
  op interpreter in `crates/pauta-engrave/tests/support/` with a `RecordingContext` and prints
  matched / mismatched / unsupported with the first divergence; `GOLDEN_FILTER=keysig` runs a
  subset. Calls compare by name, strings exactly, numbers within 1e-2, trailing `null`
  arguments trimmed, `closeGroup` arguments ignored; then text-measure widths, probes, and
  whether both sides threw. Only mismatches in fully supported cases fail the test.
- To support a class in the interpreter, add `tests/support/<group>_ops.rs` with
  `construct`/`call`/`get`/`set`/`constant` handlers (each returns `None` for what it does not
  know) and list them in `CONSTRUCTORS`/`CALLS`/`GETTERS`/`SETTERS`/`CONSTANTS` in
  `support/mod.rs`. `Val` has variants for every arena id (`Val::Note(NoteId)`, ...) and
  `Val::Host` for caller-owned structs.
- To look at a case, `tools/golden/compare-png.sh <case>...` writes `<case>.chrome.png`
  (headless Chrome on the original SVG) and `<case>.pauta.png` (the port through the
  interpreter and the debug raster backend, `raster` feature) into `~/tmp/pauta-m2-compare/`.
