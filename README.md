# pauta

A Rust port of [OpenSheetMusicDisplay](https://github.com/opensheetmusicdisplay/opensheetmusicdisplay)
1.9.7 and the [VexFlow](https://github.com/0xfe/vexflow) 1.2.93 subset it draws with, plus a piano
practice app built on it. *Pauta* is Portuguese for the musical staff.

Work in progress, for my own use. Not affiliated with PhonicScore or the VexFlow project.

Built with heavy help from an AI coding assistant (Claude), under my direction and review.

## Crates

| Crate | What it is | Licence |
|---|---|---|
| `pauta` | Score model, MusicXML/MXL reader, layout and cursor (the OSMD part) | BSD-3-Clause |
| `pauta-engrave` | Note formatting and drawing (the VexFlow part, with OSMD's VexFlowPatch) | MIT |
| `pauta-viewer` | A Slint window showing a rendered score with the practice cursor | GPL-3.0-only |
| `piano-practice` | Practise MusicXML scores on a MIDI piano: cursor, right/wrong note feedback, loops, sight-reading exercises | GPL-3.0-only |

The port keeps one Rust module per OSMD source file, with OSMD's names in snake_case, so each
function can be compared with its original. See `PORT-PLAN.md` and `PORTING-GUIDE.md`.

## Building

```sh
cargo run --release -p piano-practice
cargo test --release
```

The golden files under `tests/golden` were produced by running the original OSMD and VexFlow on
their own test scores and are used to check the port's output against them.

## Licence

See [LICENSE.md](LICENSE.md). Each crate carries its own licence; the original OSMD and VexFlow
notices are kept in `LICENSES/`.
