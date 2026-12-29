# TODO

Resume: read this, then `cargo check` and `cargo test`. Old detail is in git history.

## Status
- cargo check clean; 54 tests pass.
- v0.3.0 tagged + pushed; CHANGELOG.md kept up to date.
- 3-plot graph tab + Export PNG (png/rfd deps, export.rs) done.
- Simpson endpoint fix in integrate() (iterator double-counted i==n).
- Module split complete (see REFACTOR.md); clippy clean on all targets:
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

## Next
1. Useful: plot 3 functions, mouse x/y on graph, fractal zoom/drag.
2. Polish: spacing, friendly errors, small windows.

## Later
- REPL: diff, int, lim, solve, matrix.
- Cargo.toml description, LICENSE, README.

## egui 0.38 notes
- Use `egui::Panel` (no SidePanel/TopBottomPanel), `style_of`/`set_style_of`, `Id::unique`.
- Storage: `get_string`/`set_string` (get_value needs `ron`).
- `DragValue::range`; `InputState::smooth_scroll_delta()`.
- `ComboBox` uses `.show_ui`.
- Per-frame data: `IdTypeMap::insert_temp`/`get_temp` (not insert/get).
- Headless UI test: `ctx.run_ui(RawInput{..}, |ui| ..)`; clear
  `out.textures_delta` before dropping; a click = press frame, then release frame.
