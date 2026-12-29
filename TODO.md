# TODO

Resume: read this, then `cargo check` and `cargo test`. Old detail is in git history.
GUI work: read `_shared/egui-notes.md` first.

## Status
- cargo check clean; 59 tests pass.
- v0.3.0 tagged + pushed; CHANGELOG.md kept up to date.
- 3-plot graph tab + Export PNG (png/rfd deps, export.rs) done.
- Simpson endpoint fix in integrate() (iterator double-counted i==n).
- Module split complete (see _archive/REFACTOR.md); clippy clean on all targets:
  - [x] engine/error.rs — CalcError, Display
  - [x] engine/parser.rs — Token, tokenize, Ast, Parser
  - [x] engine/matrix.rs — Matrix
  - [x] engine/functions.rs — factorial, gamma, digamma, trig1, eval_func
  - [x] engine/format.rs — format_* + helpers
  - [x] gui/calc_tab.rs — calc_tab
  - [x] gui/graph_solve.rs — graph_tab, sync_plot, solve_tab, render_png, export_graph
  - [x] gui/matrix_fractal.rs — matrix_tab, fractal_tab, render_fractal
- Done: 7 engine/calc bugs, theme (tabs, checkboxes), graph range,
  huge comb()/perm() no longer hangs, case-insensitive variable lookup,
  GUI steps 1–3 (basics, layout, tooltips / insert-at-cursor / Esc /
  Up-Down history recall / click-history restores expression),
  copy-result button (Calc tab, "Copied" feedback, 3 headless GUI tests).
- GUI polish (egui-ui-design audit):
  - Top bar: single wrapping row (no clip when narrow), one line at 680px;
    Theme combo has an accessible name.
  - Primary actions use theme selection colors: `=` (Calc) + `Render` (Fractal).
  - Responsive input widths (no fixed 280/300/320px fields); toolbars wrap.
  - Export status color-coded (Saved=good, else bad); friendlier variable errors.
  - Headless tests: screenshot_full (both themes), ascii_full_app, top_bar_wraps.

## Next
1. Useful: plot 3 functions, mouse x/y on graph, fractal zoom/drag.
2. Fractal Render still blocks the UI thread (needs a background thread / JobSystem).

## Later
- REPL: diff, int, lim, solve, matrix.
- Cargo.toml description, LICENSE, README.
