# Changelog

All notable changes to this project are recorded in this file.

## [0.5.0] - 2026-12-29

### Changed
- GUI polish across all tabs (egui-ui-design audit):
  - Top bar is now a single wrapping row: items wrap to a second line
    in narrow windows instead of clipping, and it fits one line at
    680px. The Theme combo box has an accessible label.
  - Primary actions (`=` in Calc, `Render` in Fractal) use the theme's
    selection (accent) colors so they stand out in every theme.
  - Fixed-width inputs replaced with responsive widths so they shrink
    in narrow windows; graph/solve toolbars and the matrix-op and
    FractalKind button rows now wrap instead of overflowing.
  - Modernized theme visuals: rounded, bordered widgets with clear
    hover/active feedback, a soft window shadow, and consistent text
    sizes (Body 15 / Button 14 / Heading 18 / Small 12 / Mono 14).
  - Friendlier variable errors ("Names start with a letter or _, then
    letters/digits/_"; "The value must be a number").
  - Export status is color-coded by outcome (green "Saved", red on
    failure); the wording still carries the meaning.

### Added
- Headless GUI tests: `screenshot_full_app` (renders the full app at
  680x620 in Dark and Light and asserts no shape is clipped),
  `top_bar_wraps_at_narrow_width` (400px: no horizontal clip, top bar
  wraps), and `ascii_full_app` (headless render sanity check).

## [0.4.0] - 2026-12-29

### Added
- 3-plot graph tab (f1/f2/f3) with per-plot error display; theme
  palette now carries a `curves: [Color32; 3]` array.
- Export PNG: renders the plot area to a buffer and saves it via an
  rfd file dialog (new `export.rs` module, `png` + `rfd` deps).

### Fixed
- Simpson loop in `integrate()` double-counted the endpoint: the
  iterator refactor included `i == n`, giving the endpoint weight 3
  instead of 1 (integral of 1/(1+x^2) on [0,1] off by ~1.7e-4).

### Changed
- Module split of `engine.rs` / `gui.rs` (pure moves, no behavior
  change, public API preserved via re-exports). Progress in
  _archive/REFACTOR.md:
  - `engine/error.rs`: `CalcError` + `Display` (step 1/8)
  - `engine/parser.rs`: `Token`, `tokenize`, `Ast`, `Parser` (step 2/8)
  - `engine/matrix.rs`: `Matrix` (step 3/8)
  - `engine/functions.rs`: `factorial`, `gamma`, `digamma`, `trig1`,
    `eval_func` + helpers (step 4/8)
  - `engine/format.rs`: `format_num`, `format_ast`, `format_matrix`,
    `format_value` + helpers (step 5/8)
  - `gui/calc_tab.rs`: `calc_tab` (step 6/8)
  - `gui/graph_solve.rs`: `graph_tab`, `sync_plot`, `solve_tab`,
    `render_png`, `export_graph` (step 7/8)
  - `gui/matrix_fractal.rs`: `matrix_tab`, `fractal_tab`,
    `render_fractal` (step 8/8)

  Split complete: `engine.rs` 1418 → 415 lines, `gui.rs` 1245 → 579 lines;
  both now thin facades over small focused modules.
- Clippy clean across all targets (1 error + 11 warnings fixed):
  - `export.rs`: `font_atlas` used a loop that always returned on the
    first iteration (`ImageData` has one variant) — now takes the first
    delta image directly.
  - `plot.rs`: cache tuple `(String, bool, f64, f64, Vec<Vec<..>>)`
    factored into a `PlotCache` struct; added `Default for Plot`;
    removed a dead `let _key` allocation; let-chain for the cache hit.
  - `engine/functions.rs`: gamma coefficient literals trimmed to
    f64-exact digit count (bit-identical values).
  - `gui/calc_tab.rs`: let-chain for the recall check;
    `history.to_vec()` instead of `iter().cloned().collect()`.
  - `gui.rs`: dropped redundant `.max(0)` after `saturating_sub(1)`.
  - `field.rs`: test module moved to end of file.
  - `export.rs` tests: `as_chunks::<4>()` instead of `chunks_exact(4)`.

## [0.3.0] - 2026-12-29

### Added
- Copy button next to the live result in the Calc tab: copies the
  formatted value to the system clipboard, shows "Copied" for one
  second. Hidden for empty/invalid input.
- GUI step 3 (intuitive):
  - Tooltips with examples on every function/constant/keypad button.
  - Buttons insert at the cursor position (caret lands after the insert).
  - Esc clears the input (field keeps focus).
  - Up/Down recall history; typing ends the session; Down past the
    newest entry restores the pre-recall text.
  - Clicking a history entry restores its expression (live preview
    shows the result); clicking a variable appends its name.
- GUI step 2 (layout): centred Calc tab, full-width equal keypad,
  grouped function buttons (trig/log/round/other), large input with
  the result below.
- Headless egui tests for the copy button (shown/hidden/clipboard
  command). 37 tests pass.

### Fixed
- Huge comb()/perm() no longer hang: k > n uses symmetry, k > 1024
  uses log-gamma instead of a product.
- Variable lookup is case-insensitive (`X = 3` then `X` works; PI/E too).

## [0.2.0] - 2026-12-29

### Fixed
- Engine/calc bugs: DEG handling for inverse trig; eval_func arity
  check before body evaluation; rref pivot loop over coefficient
  columns only; format_num integer/small-value formatting; power rule
  (constant vs variable exponent); factorial derivative via
  gamma/digamma; chain rule applied once; trig corrections (cot, csc,
  acosh); limit per-side shrinking sampling with convergence check;
  integrate singularity detection.
- Theme: selection bg is a dimmed accent (readable selected tabs);
  fg stroke widths 0.0 -> 1.0 so checkbox ticks/radio dots are visible.
- Graph: aspect no longer forces equal x/y scaling (opens at x -10..10);
  auto-fit turns off when the user drags (vertical panning sticks).
- Enter on a bad expression keeps the user's text (error shown in the
  live preview).
- GUI step 1 (basics). 32 tests pass.

## [0.1.0] - 2026-12-29

### Added
- Initial release: pure-Rust calculator engine (variables, functions,
  matrices, factorial/comb/perm, deg/rad), REPL, eframe GUI with
  calc/plot/fractal tabs, plotting, fractal rendering, 4 themes.
- egui 0.38 API fixes; GUI panel clipping, graph overflow, and
  fractal rendering fixes.
