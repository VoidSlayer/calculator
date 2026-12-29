# Changelog

All notable changes to this project are recorded in this file.

## [Unreleased]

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
  REFACTOR.md:
  - `engine/error.rs`: `CalcError` + `Display` (step 1/8)
  - `engine/parser.rs`: `Token`, `tokenize`, `Ast`, `Parser` (step 2/8)
  - `engine/matrix.rs`: `Matrix` (step 3/8)
  - `engine/functions.rs`: `factorial`, `gamma`, `digamma`, `trig1`,
    `eval_func` + helpers (step 4/8)
  - `engine/format.rs`: `format_num`, `format_ast`, `format_matrix`,
    `format_value` + helpers (step 5/8)
  - `gui/calc_tab.rs`: `calc_tab` (step 6/8)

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
