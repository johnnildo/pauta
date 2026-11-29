# Licences

Copyright (c) 2026 João Milasch, for the Rust port and the code written for it.

Each crate is licensed on its own, as its `Cargo.toml` states:

| Crate | Licence | Text |
|---|---|---|
| `crates/pauta` | BSD-3-Clause, as OpenSheetMusicDisplay, from which it is ported | [LICENSES/OSMD-BSD-3-Clause.txt](LICENSES/OSMD-BSD-3-Clause.txt) |
| `crates/pauta-engrave` | MIT, as VexFlow, from which it is ported | [LICENSES/VexFlow-MIT.txt](LICENSES/VexFlow-MIT.txt) |
| `crates/pauta-viewer` | GPL-3.0-only (it uses Slint under its GPL licence) | [LICENSES/GPL-3.0-only.txt](LICENSES/GPL-3.0-only.txt) |
| `crates/piano-practice` | GPL-3.0-only (it uses Slint under its GPL licence) | [LICENSES/GPL-3.0-only.txt](LICENSES/GPL-3.0-only.txt) |

The ported crates are derived works: the original copyright notices in `LICENSES/`
(Copyright 2019 PhonicScore; Copyright (c) 2010 Mohit Muthanna Cheppudira) apply to them
alongside the copyright above, under the same licence terms.

The notation glyph outlines in `crates/pauta-engrave/src/fonts/vexflow_font.rs` are VexFlow's
music font, which VexFlow derived from the Gonville font by Simon Tatham, and come under
VexFlow's MIT licence as VexFlow distributes them.

Everything else in the repository (tools, tests, documentation) is MIT, under the terms in
[LICENSES/VexFlow-MIT.txt](LICENSES/VexFlow-MIT.txt) with the copyright line above.
